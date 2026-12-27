// SPDX-License-Identifier: GPL-3.0-only
//! Source frames follow polls across scheduler threads. The inspector keeps
//! at most one live wait per task. It never retains futures or their inputs.
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs::{self, File};
use std::future::{poll_fn, Future};
use std::io::{self, Write};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

#[path = "../bootstrap/snapshot_file.rs"]
mod snapshot_file;

const LIMIT: usize = 1024;
const DEPTH: usize = 64;

#[derive(Clone, Copy)]
pub struct Site {
    pub file: &'static str,
    pub line: usize,
    pub column: usize,
    pub function: &'static str,
}

impl Site {
    fn label(&self) -> String {
        format!(
            "{}:{}:{} in {}",
            self.file, self.line, self.column, self.function
        )
    }
}

type Location = &'static Site;

#[derive(Clone, Copy)]
struct Context {
    id: u64,
    // The inspector can be disabled, or omit a child when its table is full.
    // Allocate a diagnostic label independently, only for children that log.
    label: u64,
    spawn: Option<Location>,
}

thread_local! {
    static FRAMES: RefCell<Vec<Location>> = const { RefCell::new(Vec::new()) };
    static OMITTED: Cell<usize> = const { Cell::new(0) };
    static TASK: Cell<Context> = const { Cell::new(Context { id: 1, label: 0, spawn: None }) };
}

/// Return the same diagnostic number on every poll of a RustV child.
#[doc(hidden)]
pub fn task_id() -> Option<u64> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static NEXT: AtomicUsize = AtomicUsize::new(1);
    let mut context = TASK.get();
    if context.id == 1 {
        return None;
    }
    if context.label == 0 {
        loop {
            context.label = NEXT.fetch_add(1, Ordering::Relaxed) as u64;
            if context.label != 0 {
                break;
            }
        }
        TASK.set(context);
    }
    Some(context.label)
}

pub struct Frame(bool);

impl Frame {
    #[inline]
    pub fn enter(site: Location) -> Self {
        FRAMES.with_borrow_mut(|stack| {
            if stack.len() == DEPTH {
                OMITTED.set(OMITTED.get() + 1);
                Frame(false)
            } else {
                stack.push(site);
                Frame(true)
            }
        })
    }
}

impl Drop for Frame {
    #[inline]
    fn drop(&mut self) {
        if self.0 {
            FRAMES.with_borrow_mut(|stack| {
                stack.pop();
            });
        } else {
            OMITTED.set(OMITTED.get() - 1);
        }
    }
}

#[inline]
fn current() -> Option<Location> {
    FRAMES.with_borrow(|stack| stack.last().copied())
}

#[inline]
pub fn at(site: Location) {
    if OMITTED.get() == 0 {
        FRAMES.with_borrow_mut(|stack| {
            if let Some(frame) = stack.last_mut() {
                *frame = site;
            }
        });
    }
}

// A scope guard across an await would stay on the thread that first polled
// the future, then pop an unrelated caller if the task migrated.
#[inline]
pub fn frame<'a, F: Future + 'a>(
    mut site: Location,
    mut pinned: std::pin::Pin<&'a mut F>,
) -> impl Future<Output = F::Output> + 'a {
    poll_fn(move |cx| {
        let guard = Frame::enter(site);
        let status = pinned.as_mut().poll(cx);
        if guard.0 {
            site = current().unwrap();
        }
        status
    })
}

fn diagnostics() {
    if std::env::var_os("RUSTV_RAW_ERRORS").as_deref() == Some(std::ffi::OsStr::new("1")) {
        return;
    }
    let fallback = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let handled = FRAMES
            .try_with(|frames| {
                let Ok(stack) = frames.try_borrow() else {
                    return false;
                };
                let Some((site, callers)) = stack.split_last() else {
                    return false;
                };
                let mut message = String::new();
                let reason = info
                    .payload_as_str()
                    .unwrap_or("native panic without a text message");
                if OMITTED.get() > 0 {
                    writeln!(
                        message,
                        "RustV panic: {reason} ({} innermost frames unavailable)",
                        OMITTED.get()
                    )
                    .unwrap();
                    writeln!(message, "  last known frame {}", site.label()).unwrap();
                } else {
                    writeln!(message, "{}: {reason}", site.label()).unwrap();
                }
                for caller in callers.iter().rev() {
                    writeln!(message, "  called from {}", caller.label()).unwrap();
                }
                if let Some(spawn) = TASK.get().spawn {
                    writeln!(message, "  spawned at {}", spawn.label()).unwrap();
                }
                eprint!("{message}");
                true
            })
            .unwrap_or(false);
        if !handled {
            fallback(info);
        }
    }));
}

#[derive(Clone, Copy)]
struct Waiting {
    site: Option<Location>,
    start: Instant,
    operation: &'static str,
    queue: Option<(usize, usize)>,
    sequence: u64,
}

struct Task {
    parent: Option<u64>,
    spawn: Option<Location>,
    wait: Option<Waiting>,
}

#[derive(Default)]
struct Registry {
    tasks: BTreeMap<u64, Task>,
    sequence: u64,
    dropped: usize,
    finished: bool,
}

static LIVE: OnceLock<Mutex<Registry>> = OnceLock::new();

impl Registry {
    fn insert(&mut self, parent: Option<u64>, spawn: Option<Location>) -> u64 {
        self.sequence += 1;
        if self.tasks.len() == LIMIT {
            self.dropped += 1;
            return 0;
        }
        self.tasks.insert(
            self.sequence,
            Task {
                parent,
                spawn,
                wait: None,
            },
        );
        self.sequence
    }

    fn snapshot(&self) -> String {
        fn site(location: Option<Location>) -> String {
            let Some(s) = location else {
                return "null".into();
            };
            format!(
                r#"{{"file":{},"line":{},"column":{},"function":{}}}"#,
                crate::json::quote(s.file),
                s.line,
                s.column,
                crate::json::quote(s.function)
            )
        }
        let mut text = format!(
            r#"{{"schema":1,"pid":{},"finished":{},"omitted":{},"tasks":["#,
            std::process::id(),
            self.finished,
            self.dropped
        );
        for (i, (id, task)) in self.tasks.iter().enumerate() {
            if i != 0 {
                text.push(',');
            }
            let parent = task
                .parent
                .map_or_else(|| "null".to_owned(), |v| v.to_string());
            write!(
                text,
                r#"{{"id":{id},"parent":{parent},"spawn":{},"wait":"#,
                site(task.spawn)
            )
            .unwrap();
            if let Some(wait) = task.wait {
                write!(
                    text,
                    r#"{{"operation":{},"milliseconds":{},"site":{}"#,
                    crate::json::quote(wait.operation),
                    wait.start.elapsed().as_millis(),
                    site(wait.site)
                )
                .unwrap();
                if let Some((queued, capacity)) = wait.queue {
                    write!(text, r#","queued":{queued},"capacity":{capacity}"#).unwrap();
                }
                text.push('}');
            } else {
                text.push_str("null");
            }
            text.push('}');
        }
        text.push_str("]}\n");
        text
    }
}

struct Job(Context);

impl Drop for Job {
    fn drop(&mut self) {
        if let Some(live) = LIVE.get() {
            let mut registry = live.lock().unwrap();
            if self.0.id == 0 {
                registry.dropped -= 1;
            } else {
                registry.tasks.remove(&self.0.id);
            }
        }
    }
}

struct Restore(Context);

impl Drop for Restore {
    fn drop(&mut self) {
        TASK.set(self.0);
    }
}

// Capture the parent while creating the child, before it can be polled.
pub fn child<F: Future>(future: F) -> impl Future<Output = F::Output> {
    let spawn = current().or(TASK.get().spawn);
    let id = LIVE.get().map_or(0, |registry| {
        registry.lock().unwrap().insert(Some(TASK.get().id), spawn)
    });
    let job = Job(Context { id, label: 0, spawn });
    async move {
        let mut job = job;
        let mut pinned = std::pin::pin!(future);
        poll_fn(|cx| {
            let _reset = Restore(TASK.replace(job.0));
            let _frame = job.0.spawn.map(Frame::enter);
            let result = pinned.as_mut().poll(cx);
            job.0.label = TASK.get().label;
            result
        })
        .await
    }
}

pub struct Wait(Option<(u64, u64)>);

impl Drop for Wait {
    fn drop(&mut self) {
        if let Some((id, sequence)) = self.0 {
            let mut registry = LIVE.get().unwrap().lock().unwrap();
            if let Some(task) = registry.tasks.get_mut(&id) {
                if task.wait.is_some_and(|w| w.sequence == sequence) {
                    task.wait = None;
                }
            }
        }
    }
}

#[inline]
pub fn waiting(operation: &'static str, queue: impl FnOnce() -> Option<(usize, usize)>) -> Wait {
    let Some(live) = LIVE.get() else {
        return Wait(None);
    };
    let id = TASK.get().id;
    let queue = queue();
    let mut registry = live.lock().unwrap();
    registry.sequence += 1;
    let sequence = registry.sequence;
    if let Some(task) = registry.tasks.get_mut(&id) {
        task.wait = Some(Waiting {
            sequence,
            site: current(),
            start: Instant::now(),
            operation,
            queue,
        });
        Wait(Some((id, sequence)))
    } else {
        Wait(None)
    }
}

pub struct Session(Option<std::thread::JoinHandle<()>>);

impl Drop for Session {
    fn drop(&mut self) {
        if let Some(writer) = self.0.take() {
            if let Ok(mut registry) = LIVE.get().unwrap().lock() {
                registry.finished = true;
                registry.tasks.remove(&1);
            }
            writer.thread().unpark();
            let _ = writer.join();
        }
    }
}

fn publish(path: &PathBuf, snapshot: String) -> io::Result<()> {
    let mut temp = path.as_os_str().to_owned();
    temp.push(format!(".{}.tmp", std::process::id()));
    let mut output = File::create_new(&temp)?;
    let result = output.write_all(snapshot.as_bytes());
    drop(output);
    let result = result.and_then(|_| snapshot_file::access(|| fs::rename(&temp, path)));
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

pub fn start() -> Session {
    diagnostics();
    let Some(path) = std::env::var_os("RUSTV_TASK_SNAPSHOT").map(PathBuf::from) else {
        return Session(None);
    };
    let mut registry = Registry::default();
    registry.insert(None, None);
    let mut output = File::create_new(&path)
        .unwrap_or_else(|e| panic!("cannot create task snapshot {}: {e}", path.display()));
    output
        .write_all(registry.snapshot().as_bytes())
        .expect("write task snapshot");
    drop(output);
    let live = LIVE.get_or_init(|| Mutex::new(registry));
    let writer = std::thread::Builder::new()
        .name("rustv-task-snapshot".into())
        .spawn(move || loop {
            std::thread::park_timeout(Duration::from_millis(25));
            let (snapshot, done) = {
                let registry = live.lock().unwrap();
                (registry.snapshot(), registry.finished)
            };
            if let Err(e) = publish(&path, snapshot) {
                eprintln!("cannot update task snapshot {}: {e}", path.display());
                break;
            }
            if done {
                break;
            }
        })
        .expect("start task inspector");
    Session(Some(writer))
}

// Evaluate an operand exactly once and install its source position after
// any nested argument calls, immediately before the consuming operation.
#[inline(always)]
pub fn located<T>(site: Location, value: T) -> T {
    at(site);
    value
}
