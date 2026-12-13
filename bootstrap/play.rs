// SPDX-License-Identifier: GPL-3.0-only
//! Serve one compiled page on loopback. No route maps URLs to user files.
use super::{
    driver_path,
    launch::{self, option, Work},
    sdk,
    watch::{self, Watch},
    workspace, Result,
};
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const SHELL: &[u8] = include_bytes!("../web/preview.html");
const PLAY: &str = "usage: rustv play [PROJECT] [--native | --compiled] [--no-open] [--once] [--port N] [--interval MS] [--replay FILE] [-- ARG...]";
const PACKAGE: &str = "usage: rustv package [PROJECT] [--native | --compiled] [-o OUTPUT] [--replay FILE] [--controls TEXT] [-- ARG...]";

struct Game {
    inputs: Vec<OsString>,
    compiled: bool,
    native: bool,
    replay: Option<PathBuf>,
    controls: Option<OsString>,
    args: Vec<OsString>,
}

impl Game {
    fn build(&self, output: &Path) -> Result<()> {
        let mut cmd = Command::new(driver_path()?);
        if self.native {
            cmd.args(["build", "-O"]);
        } else {
            cmd.arg("web");
            if !self.compiled {
                cmd.arg("--playground");
            }
            if let Some(replay) = &self.replay {
                cmd.arg("--replay").arg(replay);
            }
            if let Some(controls) = &self.controls {
                cmd.arg("--controls").arg(controls);
            }
        }
        cmd.args(&self.inputs).arg("-o").arg(output);
        if !self.args.is_empty() {
            cmd.arg("--").args(&self.args);
        }
        let result = cmd
            .output()
            .map_err(|e| format!("cannot start the compiler: {e}"))?;
        if !result.status.success() {
            let message = String::from_utf8_lossy(&result.stderr);
            return Err(if message.trim().is_empty() {
                format!("build failed ({})", result.status)
            } else {
                message.trim().trim_start_matches("rustv: ").to_owned()
            });
        }
        Ok(())
    }

    fn page(&self) -> Result<Vec<u8>> {
        let scratch = Work::new(&std::env::temp_dir())?;
        let output = scratch.0.join("player.html");
        self.build(&output)?;
        fs::read(&output).map_err(|e| format!("cannot read preview: {e}"))
    }

    fn destination(&self, package: bool, output: Option<OsString>) -> Result<PathBuf> {
        if let Some(output) = output {
            return Ok(output.into());
        }
        let extension = if self.native {
            std::env::consts::EXE_SUFFIX
        } else {
            ".html"
        };
        if let Some(project) = workspace::resolve(&self.inputs)? {
            return project.artifact(if package { "dist" } else { "build" }, extension);
        }
        let input = Path::new(
            self.inputs
                .first()
                .ok_or("supply a source file or project")?,
        );
        let mut name = input
            .file_stem()
            .ok_or("expected a source filename")?
            .to_owned();
        name.push(extension);
        Ok(input.with_file_name(name))
    }
}

pub(super) fn run(mut args: Vec<OsString>, package: bool) -> Result<()> {
    let usage = if package { PACKAGE } else { PLAY };
    let trailing = if let Some(i) = args.iter().position(|s| s == "--") {
        let tail = args.split_off(i + 1);
        args.pop();
        tail
    } else {
        vec![]
    };
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("{usage}");
        return Ok(());
    }
    let native = watch::take(&mut args, "--native");
    let compiled = watch::take(&mut args, "--compiled");
    let browser = watch::take(&mut args, "--web");
    if native && (compiled || browser) || compiled && browser {
        return Err(usage.into());
    }
    if !package && native {
        if args.iter().any(|s| {
            matches!(
                s.to_str(),
                Some("--no-open" | "--port" | "--once" | "--interval" | "-o" | "--controls")
            )
        }) {
            return Err(usage.into());
        }
        let mut run = vec!["run".into()];
        run.extend(args);
        run.push("--".into());
        run.extend(trailing);
        return launch::run(run);
    }
    let once = package || watch::take(&mut args, "--once");
    let no_open = package || watch::take(&mut args, "--no-open");
    let output = if once { option(&mut args, "-o")? } else { None };
    let (port, interval) = if once {
        (0, Duration::ZERO)
    } else {
        let port = option(&mut args, "--port")?
            .map(|v| {
                v.to_str()
                    .and_then(|s| s.parse::<u16>().ok())
                    .ok_or("expected a port from 0 to 65535")
            })
            .transpose()?
            .unwrap_or(0);
        (port, watch::interval(&mut args)?)
    };
    let replay = option(&mut args, "--replay")?.map(PathBuf::from);
    let controls = option(&mut args, "--controls")?;
    if native && (replay.is_some() || controls.is_some() || !trailing.is_empty())
        || args.iter().any(|s| s.as_encoded_bytes().starts_with(b"-"))
    {
        return Err(usage.into());
    }
    let game = Game {
        inputs: args,
        native,
        compiled,
        replay,
        controls,
        args: trailing,
    };
    if once {
        let output = game.destination(package, output)?;
        if !native && output.extension() != Some(OsStr::new("html")) {
            return Err("choose an .html output".into());
        }
        if output.symlink_metadata().is_ok_and(|info| !info.is_file()) {
            return Err(format!("expected a regular file: {}", output.display()));
        }
        game.build(&output)?;
        let kind = if native {
            "native program"
        } else if compiled {
            "compiled HTML"
        } else {
            "offline HTML with RustV source and embedded assets"
        };
        println!("Built {} ({kind})", output.display());
        if !no_open {
            sdk::open(&sdk::file_url(&output)?)?;
        }
        return Ok(());
    }
    serve(game, port, interval, no_open)
}

#[derive(Default, Clone)]
struct Preview {
    generation: u64,
    error: String,
    page: Arc<Vec<u8>>,
}

impl Preview {
    fn publish(&mut self, result: Result<Vec<u8>>) {
        match result {
            Ok(page) => {
                self.page = Arc::new(page);
                self.generation += 1;
                self.error.clear();
                println!("Lantern preview {} ready", self.generation);
            }
            Err(message) => {
                eprintln!("{message}");
                self.error = message;
            }
        }
    }

    fn reply(&self, stream: &mut TcpStream, path: &str) -> std::io::Result<()> {
        let status = format!("{}\n{}", self.generation, self.error);
        let (code, kind, bytes) = match path.split('?').next().unwrap_or("") {
            "/" => ("200 OK", "text/html", SHELL),
            "/player" if self.generation > 0 => ("200 OK", "text/html", self.page.as_slice()),
            "/state" => ("200 OK", "text/plain", status.as_bytes()),
            _ => ("404 Not Found", "text/plain", b"Not found".as_slice()),
        };
        write!(stream,"HTTP/1.1 {code}\r\nContent-Type: {kind}; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nX-Content-Type-Options: nosniff\r\nCross-Origin-Resource-Policy: same-origin\r\nContent-Security-Policy: frame-ancestors 'self'\r\nConnection: close\r\n\r\n",bytes.len())?;
        stream.write_all(bytes)
    }
}

fn handle(mut stream: TcpStream, preview: &Mutex<Preview>, origin: &str) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_millis(800)))?;
    stream.set_write_timeout(Some(Duration::from_secs(5)))?;
    let mut data = [0u8; 8192];
    let mut n = 0;
    while n < data.len() && !data[..n].windows(4).any(|w| w == b"\r\n\r\n") {
        let size = stream.read(&mut data[n..])?;
        if size == 0 {
            return Ok(());
        }
        n += size;
    }
    let Some((header, _)) = std::str::from_utf8(&data[..n])
        .ok()
        .and_then(|s| s.split_once("\r\n\r\n"))
    else {
        return Ok(());
    };
    let mut headers = header.lines();
    let mut line = headers.next().unwrap_or("").split_whitespace();
    let (method, path) = (line.next(), line.next().unwrap_or(""));
    let mut local = false;
    let mut valid = method == Some("GET");
    for item in headers {
        let Some((key, value)) = item.split_once(':') else {
            continue;
        };
        let value = value.trim();
        if key.eq_ignore_ascii_case("host") {
            valid &= !local && value == origin;
            local = true;
        } else if key.eq_ignore_ascii_case("origin") {
            valid &= value == format!("http://{origin}");
        } else if key.eq_ignore_ascii_case("sec-fetch-site") {
            valid &= matches!(value, "none" | "same-origin");
        }
    }
    if !local || !valid {
        return stream.write_all(
            b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        );
    }
    let page = preview.lock().unwrap().clone();
    page.reply(&mut stream, path)
}

fn serve(game: Game, port: u16, interval: Duration, no_open: bool) -> Result<()> {
    let watch = || Watch::new(&game.inputs, false, game.replay.as_slice());
    let mut inputs = watch()?;
    let listener = TcpListener::bind(("127.0.0.1", port))
        .map_err(|e| format!("cannot start a local preview: {e}"))?;
    let address = listener
        .local_addr()
        .map_err(|e| e.to_string())?
        .to_string();
    let url = format!("http://{address}/");
    let state = Arc::new(Mutex::new(Preview::default()));
    let initial = game.page();
    state.lock().unwrap().publish(initial);
    // Fixed workers let the browser preconnect while another request serves
    // the player. Neither waiting for headers nor a rebuild holds the lock.
    for _ in 0..3 {
        let server = listener.try_clone().map_err(|e| e.to_string())?;
        let (state, address) = (state.clone(), address.clone());
        std::thread::spawn(move || {
            for stream in server.incoming().flatten() {
                let _ = handle(stream, &state, &address);
            }
        });
    }
    println!(
        "Lantern preview at {url}\nWatching source and embedded assets. Press Ctrl+C to stop."
    );
    if !no_open {
        std::thread::spawn(move || {
            if let Err(message) = sdk::open(&url) {
                eprintln!("{message}");
            }
        });
    }
    loop {
        std::thread::sleep(interval);
        if inputs.changed() {
            let page = match watch() {
                Ok(next) => {
                    inputs = next;
                    game.page()
                }
                Err(e) => Err(e),
            };
            state.lock().unwrap().publish(page);
        }
    }
}
