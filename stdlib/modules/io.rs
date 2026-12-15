//! Bounded, line-oriented terminal input. Prompts are flushed before reading.
use rustv_std::{prelude::TaskFuture, worker};
use std::io::{self, BufRead, Read, Write};

#[path = "io_handle.rs"]
mod handle;
#[path = "io_stream.rs"]
mod stream;
pub use stream::*;
#[path = "io_writer.rs"]
mod writer;
pub use writer::*;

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

#[cfg(unix)]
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

#[cfg(not(any(unix,windows)))]
pub fn rv_secret_line(_: String) -> TaskFuture<Result<Option<String>, String>> {
    Box::pin(async { Err("private terminal input currently requires Linux".into()) })
}

include!("io_local.rs");

#[cfg(windows)]
pub fn rv_secret_line(prompt:String)->TaskFuture<Result<Option<String>,String>> {
    use std::io::{IsTerminal, Read};
    use windows_sys::Win32::{Foundation::HANDLE,System::Console::{GetStdHandle,GetConsoleMode,SetConsoleMode,STD_INPUT_HANDLE,ENABLE_ECHO_INPUT}};
    Box::pin(worker(move || {
        struct Restore(HANDLE,u32);
        impl Drop for Restore {fn drop(&mut self){unsafe {SetConsoleMode(self.0,self.1);}}}
        let input=io::stdin();
        let _restore=if input.is_terminal() {
            unsafe {
                let h=GetStdHandle(STD_INPUT_HANDLE);
                let mut mode=0;
                if GetConsoleMode(h,&mut mode)==0 || SetConsoleMode(h,mode & !ENABLE_ECHO_INPUT)==0 {return Err(io::Error::last_os_error().to_string());}
                Some(Restore(h,mode))
            }
        }else{None};
        let mut out=io::stdout().lock();
        writeln!(out,"{prompt}").and_then(|_|out.flush()).map_err(|e|e.to_string())?;
        drop(out);
        let mut line=String::new();
        let count=input.lock().take(65537).read_line(&mut line).map_err(|e|e.to_string())?;
        if count>65536 {return Err("secret exceeds 64 KiB".into());}
        Ok((count!=0).then(||line.trim_end_matches(['\r','\n']).to_owned()))
    }))
}

#[allow(unused_parens, unused_braces, unused_variables, non_camel_case_types, non_snake_case)]
mod pipelines {
    use crate as rustv_modules;
    use rustv_std::prelude::*;
    include!(concat!(env!("RUSTV_CORE_DIR"), "/io.rs"));
}
pub use pipelines::*;
