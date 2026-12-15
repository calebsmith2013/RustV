// SPDX-License-Identifier: GPL-3.0-only
// An immutable cursor into a byte snapshot. Reading a value shares the
// allocation. Feeding a chunk retains only the unconsumed suffix.
#[derive(Clone)]
pub struct Stream {
    data: std::sync::Arc<[u8]>,
    position: usize,
    base: u64,
    record: u64,
    sealed: bool,
}

impl Stream {
    fn new(data: std::sync::Arc<[u8]>, sealed: bool) -> Self {
        Self {
            data,
            position: 0,
            base: 0,
            record: 0,
            sealed,
        }
    }

    fn offset(&self) -> u64 {
        self.base + self.position as u64
    }

    fn next<T: serde::de::DeserializeOwned>(mut self) -> Result<Option<(T, Stream)>, String> {
        let input = &self.data[self.position..];
        let Some(start) = input
            .iter()
            .position(|b| !matches!(b, b' ' | b'\r' | b'\n' | b'\t'))
        else {
            return Ok(None);
        };
        let mut values =
            serde_json::Deserializer::from_slice(input).into_iter::<&serde_json::value::RawValue>();
        let raw = match values.next() {
            None => return Ok(None),
            Some(Err(e)) if !self.sealed && e.is_eof() => return Ok(None),
            Some(Err(e)) => {
                return Err(format!(
                    "record {} at byte {}: {e}",
                    self.record + 1,
                    self.offset() + start as u64
                ))
            }
            Some(Ok(raw)) => raw,
        };
        // A numeric prefix such as 1 can grow into 12.5 in the next chunk.
        let n = values.byte_offset();
        if !self.sealed && n == input.len() && matches!(input[start], b'-' | b'0'..=b'9') {
            return Ok(None);
        }
        let item = decode_json(raw.get().as_bytes(), "$").map_err(|e| {
            format!(
                "record {} at byte {}: {e}",
                self.record + 1,
                self.offset() + start as u64
            )
        })?;
        self.position += n;
        self.record += 1;
        Ok(Some((item, self)))
    }
}

pub async fn rv_stream(text: String) -> Stream {
    Stream::new(text.into_bytes().into(), true)
}

pub async fn rv_stream_bytes(data: std::sync::Arc<[u8]>) -> Stream {
    Stream::new(data, true)
}

pub async fn rv_buffer() -> Stream {
    Stream::new(std::sync::Arc::from([]), false)
}

pub async fn rv_feed(stream: Stream, chunk: std::sync::Arc<[u8]>) -> Result<Stream, String> {
    if stream.sealed {
        return Err("cannot feed a finished JSON stream".into());
    }
    if chunk.is_empty() {
        return Ok(stream);
    }
    stream
        .base
        .checked_add(stream.data.len() as u64)
        .and_then(|end| end.checked_add(chunk.len() as u64))
        .ok_or("JSON stream offset overflow")?;
    let unread = &stream.data[stream.position..];
    let data = if unread.is_empty() {
        chunk
    } else {
        let mut data = Vec::new();
        data.try_reserve(
            unread
                .len()
                .checked_add(chunk.len())
                .ok_or("JSON buffer too large")?,
        )
        .map_err(|_| "JSON buffer too large")?;
        data.extend_from_slice(unread);
        data.extend_from_slice(&chunk);
        data.into()
    };
    Ok(Stream {
        data,
        position: 0,
        base: stream.offset(),
        ..stream
    })
}

pub async fn rv_finish(stream: Stream) -> Stream {
    Stream {
        sealed: true,
        ..stream
    }
}

pub async fn rv_offset(stream: Stream) -> u64 {
    stream.offset()
}

pub async fn rv_buffered(stream: Stream) -> u64 {
    (stream.data.len() - stream.position) as u64
}

pub async fn rv_next(stream: Stream) -> Result<Option<(Value, Stream)>, String> {
    stream.next()
}

pub async fn rv_next_record<T: serde::de::DeserializeOwned>(
    stream: Stream,
) -> Result<Option<(T, Stream)>, String> {
    stream.next()
}

pub async fn rv_decode_lines<T: serde::de::DeserializeOwned>(
    text: String,
) -> Result<super::RvList<T>, String> {
    let mut result = Vec::new();
    for (row, line) in text.lines().enumerate() {
        if line.bytes().all(|b| matches!(b, b' ' | b'\r' | b'\t')) {
            continue;
        }
        let value =
            decode_json(line.as_bytes(), "$").map_err(|e| format!("JSON line {}: {e}", row + 1))?;
        result.push(value);
    }
    Ok(super::RvList::from_vec(result))
}

pub async fn rv_encode_lines<T: serde::Serialize>(
    values: super::RvList<T>,
) -> Result<String, String> {
    let mut text = Vec::new();
    for (i, item) in values.as_slice().iter().enumerate() {
        serde_json::to_writer(&mut text, item).map_err(|e| format!("JSON line {}: {e}", i + 1))?;
        text.push(b'\n');
    }
    String::from_utf8(text).map_err(|err| err.to_string())
}
