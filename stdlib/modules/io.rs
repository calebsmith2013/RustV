//! Bounded, line-oriented terminal input. Prompts are flushed before reading.
use rustv_std::{prelude::TaskFuture, worker};
use std::io::{self, BufRead, Read, Write};

pub fn rv_read_line() -> TaskFuture<Result<Option<String>, String>> {
    Box::pin(worker(|| {
        let mut line = String::new();
        if io::stdin().lock().read_line(&mut line).map_err(|e| e.to_string())? == 0 {
            return Ok(None);
        }
        if line.ends_with('\n') {
            line.pop();
            if line.ends_with('\r') {
                line.pop();
            }
        }
        Ok(Some(line))
    }))
}

pub fn rv_write_line(line: String) -> TaskFuture<Result<(), String>> {
    Box::pin(worker(move || {
        let mut out = io::stdout().lock();
        writeln!(out, "{line}").and_then(|_| out.flush()).map_err(|e| e.to_string())
    }))
}

pub fn rv_prompt_line(prompt: String) -> TaskFuture<Result<Option<String>, String>> {
    Box::pin(worker(move || {
        {
            let mut out = io::stdout().lock();
            out.write_all(prompt.as_bytes())
                .and_then(|_| out.flush())
                .map_err(|e| e.to_string())?;
        }
        let mut line = String::new();
        let count = io::stdin()
            .lock()
            .take(65537)
            .read_line(&mut line)
            .map_err(|e| e.to_string())?;
        if count > 65536 {
            return Err("terminal input exceeds 64 KiB".into());
        }
        Ok((count != 0).then(|| line.trim_end_matches(['\r', '\n']).to_owned()))
    }))
}

#[cfg(target_os = "linux")]
pub fn rv_secret_line(prompt: String) -> TaskFuture<Result<Option<String>, String>> {
    use rustix::termios::{self, LocalModes, OptionalActions};
    use std::io::IsTerminal;
    Box::pin(worker(move || {
        let stdin = io::stdin();
        let original = if stdin.is_terminal() {
            let settings = termios::tcgetattr(&stdin).map_err(|e| e.to_string())?;
            let mut hidden = settings.clone();
            hidden.local_modes.remove(LocalModes::ECHO);
            termios::tcsetattr(&stdin, OptionalActions::Now, &hidden).map_err(|e| e.to_string())?;
            Some(settings)
        } else {
            None
        };
        let result = (|| -> io::Result<Option<String>> {
            let mut out = io::stdout().lock();
            writeln!(out, "{prompt}")?;
            out.flush()?;
            drop(out);
            let mut value = String::new();
            let count = stdin.lock().take(65537).read_line(&mut value)?;
            if count > 65536 {
                return Err(io::Error::other("secret exceeds 64 KiB"));
            }
            Ok((count != 0).then(|| value.trim_end_matches(['\r', '\n']).to_owned()))
        })();
        if let Some(settings) = original {
            termios::tcsetattr(&stdin, OptionalActions::Now, &settings)
                .map_err(|e| e.to_string())?;
        }
        result.map_err(|e| e.to_string())
    }))
}

#[cfg(not(target_os = "linux"))]
pub fn rv_secret_line(_: String) -> TaskFuture<Result<Option<String>, String>> {
    Box::pin(async { Err("private terminal input currently requires Linux".into()) })
}

include!("io_local.rs");
