// SPDX-License-Identifier: GPL-3.0-only
//! Bounded file and thread adapters. Workers return subtrees in separate
//! mailboxes so concurrent callers can each commit in file order.
use super::super::io::Reader;
use super::{engine, engine::native::View, Blake3};
use rustv_std::{prelude::TaskFuture, worker};
use std::collections::VecDeque;
use std::fs::File;
use std::io::{self, Read};
use std::path::PathBuf;
use std::sync::{mpsc, Arc, Mutex};
use std::thread;

fn read_more(state: engine::rv_Blake3, mut input: impl Read) -> io::Result<Blake3> {
    let page = std::cell::RefCell::new(vec![0; engine::rv__b3_batch() as usize]);
    let result = engine::rv_read(
        state,
        || match input.read(&mut page.borrow_mut()) {
            Ok(n) => Ok(Some(n as u64)),
            Err(e) if e.kind() == io::ErrorKind::Interrupted => Ok(None),
            Err(e) => Err(e.to_string()),
        },
        |state, count| engine::rv__b3_feed(state, View::Read(&page.borrow()[..count as usize])),
    )
    .map_err(io::Error::other)?;
    Ok(Blake3(Arc::new(result)))
}

pub fn rv_read(state: Blake3, stream: Reader) -> TaskFuture<Result<Blake3, String>> {
    Box::pin(worker(move || {
        stream.with_reader(|input| read_more(Arc::unwrap_or_clone(state.0), input))
    }))
}

type Done = (engine::rv__B3Branch, Vec<u8>);

struct Work {
    job: engine::rv__B3Job,
    page: Vec<u8>,
    reply: mpsc::Sender<Done>,
}

struct Workers {
    send: Option<mpsc::SyncSender<Work>>,
    handles: Vec<thread::JoinHandle<()>>,
}

impl Drop for Workers {
    fn drop(&mut self) {
        // Also runs on partial startup. Close the queue before joining.
        self.send.take();
        for handle in self.handles.drain(..) {
            let _ = handle.join();
        }
    }
}

#[derive(Clone)]
pub struct Pool(Arc<Workers>);

fn start(threads: u64) -> Result<Pool, String> {
    let n = engine::rv_pool(threads, usize::BITS.into(), || {
        thread::available_parallelism().ok().map(|n| n.get() as u64)
    })? as usize;
    let (send, receive) = mpsc::sync_channel::<Work>(n);
    let receive = Arc::new(Mutex::new(receive));
    let mut pool = Workers {
        send: Some(send),
        handles: Vec::new(),
    };
    for _ in 0..n {
        let inbox = Arc::clone(&receive);
        let handle = thread::Builder::new()
            .name("rustv-hash".into())
            .spawn(move || loop {
                let next = inbox.lock().unwrap_or_else(|e| e.into_inner()).recv();
                let Ok(work) = next else { break };
                let branch = engine::rv__b3_worker(work.job, View::Read(&work.page));
                let _ = work.reply.send((branch, work.page));
            })
            .map_err(|e| e.to_string())?;
        pool.handles.push(handle);
    }
    Ok(Pool(Arc::new(pool)))
}

pub fn rv_pool(threads: u64) -> TaskFuture<Result<Pool, String>> {
    Box::pin(worker(move || start(threads)))
}

fn stopped() -> io::Error {
    io::Error::other("hash worker stopped")
}

fn parallel(state: engine::rv_Blake3, mut file: File, pool: &Workers) -> io::Result<Blake3> {
    use engine::rv__FileStep as Step;

    let size = file.metadata()?.len();
    let prefix = engine::rv__b3_prefix(state.clone());
    let batch = engine::rv__b3_batch();
    let mut pending = VecDeque::<mpsc::Receiver<Done>>::new();
    let mut recycled = None;
    let mut transfer = |state: engine::rv_Blake3, step| -> io::Result<engine::rv_Blake3> {
        match step {
            Step::v_Feed(count) => {
                let mut part = vec![0; count as usize];
                crate::io::fill_input(&mut file, &mut part, false)?;
                Ok(engine::rv__b3_feed(state, View::Read(&part)))
            }
            Step::v_Begin => Ok(engine::rv__b3_begin(state)),
            Step::v_Submit(index) => {
                let mut page = recycled.take().unwrap_or_else(|| vec![0; batch as usize]);
                crate::io::fill_input(&mut file, &mut page, false)?;
                let job = engine::rv__b3_job(state.clone(), index);
                let (reply, result) = mpsc::channel();
                pool.send
                    .as_ref()
                    .ok_or_else(stopped)?
                    .send(Work { job, page, reply })
                    .map_err(|_| stopped())?;
                pending.push_back(result);
                Ok(state)
            }
            Step::v_Join(reuse) => {
                let oldest = pending.pop_front().ok_or_else(stopped)?;
                let (branch, page) = oldest.recv().map_err(|_| stopped())?;
                if reuse {
                    recycled = Some(page);
                }
                Ok(engine::rv__b3_join(state, branch))
            }
        }
    };
    let state = engine::rv_mapped(
        state,
        size,
        prefix,
        batch,
        pool.handles.len() as u64,
        |state, step| transfer(state, step).map_err(|e| e.to_string()),
    )
    .map_err(io::Error::other)?;
    read_more(state, file)
}

pub fn rv_mapped(state: Blake3, path: PathBuf, pool: Pool) -> TaskFuture<Result<Blake3, String>> {
    Box::pin(worker(move || {
        File::open(path)
            .and_then(|file| parallel(Arc::unwrap_or_clone(state.0), file, &pool.0))
            .map_err(|e| e.to_string())
    }))
}
