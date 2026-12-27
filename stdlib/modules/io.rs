//! Bounded, line-oriented terminal input. Prompts are flushed before reading.
use rustv_std::{prelude::TaskFuture, worker};
use std::io;

#[cfg(unix)]
pub(crate) mod terminal {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/terminal_unix.rs"));
}
#[cfg(windows)]
pub(crate) mod terminal {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/terminal_windows.rs"));
}
pub(crate) mod session {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/terminal_session.rs"));
}
#[path = "io/io_handle.rs"]
mod handle;
#[path = "io/io_read.rs"]
mod read;
#[cfg(windows)]
pub(crate) use read::rustv::rv__console_window;
#[path = "io/io_write.rs"]
mod publish;
#[path = "io/io_stream.rs"]
mod stream;
pub use stream::*;
#[path = "io/io_writer.rs"]
mod writer;
pub use writer::*;

// Keep the one-shot native callback signatures, including non-Clone results.
pub use stream::rv_with_reader;
pub use writer::rv_with_writer;

fn prompted(input: &mut dyn io::BufRead, prompt: &str, secret: bool) -> Result<Option<String>, String> {
    let mut line = String::new();
    let ask = |newline, budget| {
        {
            let mut out = io::stdout().lock();
            if newline {
                write_span(&mut out, prompt.as_bytes())?;
                write_message(&mut out, "\n")?;
            } else {
                write_message(&mut out, prompt)?;
            }
        }
        line = stream::line_bytes(input, budget).map_err(|e| e.to_string())?;
        Ok(line.len() as u64)
    };
    let present = if secret {
        read::rustv::rv_secret_line(ask)?
    } else {
        read::rustv::rv_prompt_line(ask)?
    };
    Ok(present.then(|| {
        let end = read::rustv::rv__ending(line.len() as u64, |i| line.as_bytes()[i as usize].into());
        line.truncate(end as usize);
        line
    }))
}

pub fn rv_prompt_line(prompt: String) -> TaskFuture<Result<Option<String>, String>> {
    Box::pin(worker(move || prompted(&mut io::stdin().lock(), &prompt, false)))
}

#[cfg(any(unix, windows))]
pub fn rv_secret_line(prompt: String) -> TaskFuture<Result<Option<String>, String>> {
    Box::pin(worker(move || terminal::secret(prompt)))
}

#[cfg(not(any(unix, windows)))]
pub fn rv_secret_line(_: String) -> TaskFuture<Result<Option<String>, String>> {
    Box::pin(async { Err("private terminal input is unavailable on this target".into()) })
}

include!("io/io_local.rs");

// Record literals inline the two private constructor calls.
#[allow(dead_code, unused_parens, unused_braces, unused_variables, non_camel_case_types, non_snake_case)]
pub(super) mod pipelines {
    use crate as rustv_modules;
    use rustv_std::prelude::*;
    // These opaque types only occur in the private fields of generated records.
    pub(crate) type rv_InputHandle = super::handle::Handle<std::io::BufReader<std::fs::File>>;
    pub(crate) type rv_OutputHandle = super::handle::Handle<super::writer::Staged>;

    mod host {
        use super::rv__Channel as Channel;
        use std::io::{self, IsTerminal};

        pub(super) async fn rv_terminal(channel: Channel) -> bool {
            match channel {
                Channel::v_Input => io::stdin().is_terminal(),
                Channel::v_Output => io::stdout().is_terminal(),
                Channel::v_Diagnostic => io::stderr().is_terminal(),
            }
        }
    }

    include!(concat!(env!("RUSTV_CORE_DIR"), "/io.rs"));
}
pub use pipelines::*;
