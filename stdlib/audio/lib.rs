#![forbid(unsafe_code)]
use std::{fs::File, io::BufReader, path::PathBuf};

pub fn rv_play_wav(path: PathBuf) -> rustv_std::prelude::TaskFuture<Result<(), String>> {
    Box::pin(rustv_std::worker(move || {
        let file = File::open(path).map_err(|error| error.to_string())?;
        let source = rodio::Decoder::new_wav(BufReader::new(file)).map_err(|e| e.to_string())?;
        let (_stream, handle) = rodio::OutputStream::try_default().map_err(|e| e.to_string())?;
        let sink = rodio::Sink::try_new(&handle).map_err(|e| e.to_string())?;
        sink.append(source);
        sink.sleep_until_end();
        Ok(())
    }))
}
