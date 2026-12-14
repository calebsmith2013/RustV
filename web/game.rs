// SPDX-License-Identifier: GPL-3.0-only
//! A Worker owns the whole WebAssembly instance. Each message polls the
//! program once, ending at the next frame boundary or at program exit.
use super::replay_format::{Step, BUTTONS, BYTE_LIMIT};
use super::*;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::path::PathBuf;
use std::pin::Pin;
use std::task::{Context, Poll, Waker};

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Options {
    args: Vec<PathBuf>,
    stdin: String,
    replay: Option<String>,
    record: bool,
    saves: Option<String>,
}

#[derive(Serialize)]
struct Game {
    number: u64,
    title: String,
    fps: u64,
    audio: bool,
    text: bool,
    volume: f32,
    replay: Option<u64>,
    record: bool,
}

#[derive(Default, Serialize)]
struct Response {
    status: Option<u8>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    console: bool,
    error: Option<String>,
    game: Option<Game>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    still: bool,
    width: usize,
    height: usize,
    samples: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    file: Option<(String, usize)>,
    segment: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    recorded: Option<Step>,
    #[serde(skip_serializing_if = "Option::is_none")]
    saves: Option<crate::storage::Saves>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    invalid_saves: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    buttons: Option<&'static [&'static str]>,
    #[serde(skip_serializing_if = "String::is_empty")]
    stdout: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    stderr: String,
}

#[derive(Default)]
struct Browser {
    bytes: Vec<u8>,
    reply: Response,
    audio: Vec<f32>,
    file: Option<Arc<[u8]>>,
    image: Option<FrameCapture>,
    drawing: Option<rv_Frame>,
    options: Options,
    consumed: usize,
    input: Option<Step>,
    running: bool,
    printed: usize,
}

type Program = Pin<Box<dyn Future<Output = Result<u8, String>>>>;

thread_local! {
    static STATE: RefCell<Browser> = RefCell::default();
    static APP: RefCell<Option<Program>> = const { RefCell::new(None) };
}

pub fn arguments() -> Vec<PathBuf> {
    STATE.with_borrow(|b| b.options.args.clone())
}

pub fn read_line() -> Option<String> {
    STATE.with_borrow_mut(|b| {
        let remaining = &b.options.stdin[b.consumed..];
        if remaining.is_empty() {
            return None;
        }
        if let Some((line, _)) = remaining.split_once('\n') {
            b.consumed += line.len() + 1;
            Some(line.strip_suffix('\r').unwrap_or(line).to_owned())
        } else {
            b.consumed += remaining.len();
            Some(remaining.to_owned())
        }
    })
}

pub fn write(text: &str, error: bool, newline: bool) {
    STATE.with_borrow_mut(|b| {
        const MAX: usize = 64 * 1024;
        if b.printed >= MAX {
            return;
        }
        let output = if error {
            &mut b.reply.stderr
        } else {
            &mut b.reply.stdout
        };
        b.printed = b.printed.saturating_add(text.len()).saturating_add(usize::from(newline));
        if b.printed > MAX {
            output.push_str("[output limit reached]\n");
        } else {
            output.push_str(text);
            if newline {
                output.push('\n');
            }
        }
    });
}

// Keep the most recent write alive only until the host asks for the
// next input slot. The browser offers a download on an explicit click.
pub fn offer_file(path: String, data: Arc<[u8]>) {
    STATE.with_borrow_mut(|b| {
        if data.len() > 8 * 1024 * 1024 {
            b.reply.error = Some("Web game output files must fit in 8 MiB".into());
            return;
        }
        let name = path.rsplit(['/', '\\']).next().unwrap_or("");
        let name = if name.len() > 240 { "rustv-output.bin" } else { name };
        b.reply.file = Some((name.into(), data.len()));
        b.file = Some(data);
    });
}

pub fn file_bytes() -> *const u8 {
    STATE.with_borrow(|b| b.file.as_ref().map_or(std::ptr::null(), |data| data.as_ptr()))
}

// Only these buffers cross the JS boundary. Pointers are offsets in the
// instance's own linear memory and are read before the next host call.
pub fn reserve(len: usize) -> *mut u8 {
    STATE.with_borrow_mut(|b| {
        // A serialized tape can be escaped a second time in Options.
        if len > BYTE_LIMIT * 6 + 64 * 1024 {
            return std::ptr::null_mut();
        }
        b.file = None;
        b.bytes.resize(len, 0);
        b.bytes.as_mut_ptr()
    })
}

pub fn message() -> *const u8 {
    STATE.with_borrow(|b| b.bytes.as_ptr())
}

pub fn pixels() -> *const u8 {
    STATE.with_borrow(|b| {
        b.image
            .as_ref()
            .map_or(std::ptr::null(), |image| image.rgba().as_ptr())
    })
}

pub fn samples() -> *const f32 {
    STATE.with_borrow(|b| b.audio.as_ptr())
}

pub trait WebExit {
    fn finish(self) -> Result<u8, String>;
}
impl WebExit for () {
    fn finish(self) -> Result<u8, String> {
        Ok(0)
    }
}
impl WebExit for u64 {
    fn finish(self) -> Result<u8, String> {
        Ok(self.try_into().unwrap_or(1))
    }
}
impl<T: WebExit> WebExit for Result<T, String> {
    fn finish(self) -> Result<u8, String> {
        self?.finish()
    }
}

pub fn start<T: WebExit>(main: impl Future<Output = T> + 'static, console: bool) -> usize {
    let options = STATE.with_borrow(|b| serde_json::from_slice::<Options>(&b.bytes));
    let mut options = match options {
        Ok(value) => value,
        Err(error) => return respond(Err(error.to_string())),
    };
    if console {
        if options.record || options.replay.is_some() {
            return respond(Err("a console program has no input to record or replay".into()));
        }
        let size = options.args.iter().map(|arg| arg.as_os_str().len()).sum::<usize>()
            + options.args.len().saturating_sub(1) + options.stdin.len();
        if options.args.len() > 256 || size > 32 * 1024 {
            return respond(Err("use up to 256 arguments and 32 KiB of input".into()));
        }
    }
    let saves = if options.record || options.replay.is_some() {
        None
    } else {
        options.saves.take()
    };
    let invalid_saves = !crate::storage::restore(saves.as_deref());
    STATE.replace(Browser {
        options,
        input: Some(Step::default()),
        reply: Response {
            console,
            buttons: (!console).then_some(&BUTTONS),
            invalid_saves,
            ..Response::default()
        },
        ..Browser::default()
    });
    APP.replace(Some(Box::pin(async move { main.await.finish() })));
    advance()
}

pub fn step() -> usize {
    let input = STATE.with_borrow(|b| serde_json::from_slice::<Step>(&b.bytes));
    let input = match input {
        Ok(value) => value,
        Err(error) => return respond(Err(error.to_string())),
    };
    if let Err(error) = input.check() {
        return respond(Err(error));
    }
    STATE.with_borrow_mut(|b| b.input = Some(input));
    advance()
}

// A still can be produced by a helper, and later drawings can change it
// through a cloned handle. Take the pixels only once, when main returns.
pub(super) fn remember(frame: &rv_Frame, drawn: bool) {
    STATE.with_borrow_mut(|b| {
        if !b.running && b.drawing.as_ref().is_none_or(|old| drawn && !Arc::ptr_eq(&old.0, &frame.0)) {
            b.drawing = Some(frame.clone());
        }
    });
}

fn finish(result: Result<u8, String>) -> Result<u8, String> {
    let status = match result {
        Err(message) if STATE.with_borrow(|b| b.reply.console) => {
            write(&format!("Error: {message}"), true, true);
            return Ok(1);
        }
        other => other?,
    };
    STATE.with_borrow_mut(|b| {
        if !b.running && !b.reply.console {
            if b.options.record || b.options.replay.is_some() {
                return Err("a still drawing has no input to record or replay".into());
            }
            if status != 0 {
                return Err(format!("drawing exited with code {status}"));
            }
            let last = b.drawing.take().ok_or("the program did not create a canvas")?;
            let frame = FrameCapture::from_frame(&last.lock());
            b.reply.width = frame.width();
            b.reply.height = frame.height();
            b.reply.still = true;
            b.image = Some(frame);
        }
        Ok(status)
    })
}

fn advance() -> usize {
    let Some(mut program) = APP.take() else {
        return respond(Err("The Lantern game has stopped".into()));
    };
    match program
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()))
    {
        Poll::Pending if STATE.with_borrow(|b| b.reply.game.is_some()) => {
            APP.replace(Some(program));
            respond(Ok(None))
        }
        Poll::Pending => respond(Err("Only lantern.run can suspend a web program".into())),
        Poll::Ready(out) => respond(finish(out).map(Some)),
    }
}

fn respond(result: Result<Option<u8>, String>) -> usize {
    STATE.with_borrow_mut(|b| {
        let mut reply = std::mem::take(&mut b.reply);
        match result {
            Ok(status) => reply.status = status,
            Err(message) => reply.error = Some(message),
        }
        if reply.error.is_none() && reply.status.unwrap_or_default() == 0 {
            reply.saves = crate::storage::take_changes();
        }
        if reply.status.is_some() || reply.error.is_some() {
            reply.game = None;
        }
        b.bytes.clear();
        serde_json::to_writer(&mut b.bytes, &reply).expect("serializable frame");
        b.bytes.len()
    })
}

pub async fn rv_run<S, F>(window: rv_Window, mut state: S, mut callback: F) -> Result<(), String>
where
    F: AsyncFnMut(rv_Frame, rv_Input, S) -> Result<Option<S>, String>,
{
    let (width, height) = check_window(&window)?;
    if window.p_fullscreen || window.p_capture_mouse {
        return Err("Web games start in a page. Leave fullscreen and capture_mouse off".into());
    }
    if STATE.with_borrow_mut(|b| std::mem::replace(&mut b.running, true)) {
        return Err("Call lantern.run once in a web game".into());
    }
    let mut stream = match STATE.with_borrow_mut(|b| {
        b.drawing = None;
        b.options.replay.take()
    }) {
        Some(source) => replay::Stream::play(source.as_bytes(), &window)?,
        None => replay::Stream::Live,
    };
    let page = rv_frame(window.p_width, window.p_height).await?;
    let record = stream.length().is_none() && STATE.with_borrow(|b| b.options.record);
    let dt = 1.0 / window.p_fps as f32;
    let mut text_input = window.p_text_input;
    let mut audio = Audio::new(44100, window.p_volume);
    let mut voices = Vec::new();
    let (mut keys, mut buttons) = (0, 0);
    let mut previous = replay::Previous::default();
    let mut number = 0;
    let mut seconds = 0.0_f64;
    loop {
        let step = std::future::poll_fn(|_| {
            STATE.with_borrow_mut(|b| b.input.take().map_or(Poll::Pending, Poll::Ready))
        })
        .await;
        let commands = effects::Commands::new(window.p_audio, &voices);
        let mut event = rv_Input {
            p_frame: number,
            p_dt: dt,
            p_elapsed: seconds as f32,
            p_mouse_x: 0.0,
            p_mouse_y: 0.0,
            p_mouse_dx: 0.0,
            p_mouse_dy: 0.0,
            p_wheel: 0.0,
            p_left: false,
            p_right: false,
            p_clicked: false,
            p_click_x: 0.0,
            p_click_y: 0.0,
            p_left_pressed: false,
            p_left_released: false,
            p_right_pressed: false,
            p_right_released: false,
            p_gamepad: false,
            p_focused: true,
            p_focus_lost: false,
            p_focus_gained: false,
            p_audio: window.p_audio,
            p_fullscreen: false,
            p_captured: false,
            p_maximized: false,
            p_minimized: false,
            p_resized: number == 0,
            p_text: String::new(),
            down: 0,
            pressed: 0,
            repeated: 0,
            released: 0,
            pad: gamepad::Gamepad::default(),
            contacts: Default::default(),
            commands: commands.clone(),
        };
        if stream.length().is_some() {
            stream.tick(&mut event, keys, buttons)?;
        } else {
            replay::apply_step(&mut event, &step, true, dt, keys, buttons, &mut previous);
            if !text_input {
                event.p_text.clear();
            }
        }
        keys = event.down;
        buttons = event.pad.down;
        let elapsed = event.p_dt;
        seconds += f64::from(elapsed);
        if record {
            STATE.with_borrow_mut(|b| b.reply.recorded = Some(replay::capture(&event)));
        }
        let next = callback(page.clone(), event, state).await;
        // Limit device catch-up without discarding the elapsed time seen by
        // the simulation. Playback is interleaved stereo at 44.1 kHz.
        let slice = elapsed.min(0.25);
        if window.p_audio {
            lantern_engine::rustv_audio_begin(&mut audio, slice);
        }
        let had_voices = !voices.is_empty();
        commands.finish(
            next.is_ok(),
            &mut audio,
            &mut text_input,
            &mut voices,
            slice,
        );
        let next = next?;
        let image = FrameCapture::from_frame(&page.lock());
        STATE.with_borrow_mut(|b| {
            b.image = Some(image);
            b.reply.width = width;
            b.reply.height = height;
            b.audio.clear();
            if window.p_audio {
                let mix = lantern_engine::rustv_audio_samples(&mut audio);
                // Tone bursts may extend beyond this update. The next
                // segment still starts on the simulation time line.
                if had_voices || !voices.is_empty() {
                    b.reply.segment = (slice * 44100.0) as usize;
                }
                if b.reply.segment > 0 || mix.iter().any(|&sample| sample != 0.0) {
                    b.audio.extend_from_slice(mix);
                }
            }
            b.reply.samples = b.audio.len();
            b.reply.game = Some(Game {
                number,
                title: window.p_title.clone(),
                fps: window.p_fps,
                audio: window.p_audio,
                text: text_input,
                volume: window.p_volume,
                replay: stream.length(),
                record,
            });
        });
        number += 1;
        let Some(next) = next else { break };
        if stream.length() == Some(number) {
            break;
        }
        state = next;
    }
    Ok(())
}
