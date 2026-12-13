// Framed transport shared by Unix sockets and Windows named pipes.
async fn bounded<T>(
    ms: u64,
    operation: impl std::future::Future<Output = io::Result<T>>,
) -> Result<T, String> {
    if ms == 0 {
        return operation.await.map_err(|error| error.to_string());
    }
    tokio::time::timeout(Duration::from_millis(ms), operation)
        .await
        .map_err(|_| "local socket operation timed out".to_string())?
        .map_err(|error| error.to_string())
}

pub async fn rv_local_timeout(stream: LocalStream, timeout_ms: u64) {
    stream.timeout_ms.store(timeout_ms, Ordering::Relaxed);
}

pub async fn rv_local_write_line(stream: LocalStream, line: String) -> Result<(), String> {
    bounded(stream.timeout_ms.load(Ordering::Relaxed), async {
        let mut writer = stream.writer.lock().await;
        writer.write_all(line.as_bytes()).await?;
        writer.write_all(b"\n").await?;
        writer.flush().await
    })
    .await
}

pub async fn rv_local_read_line(
    stream: LocalStream,
    max_bytes: u64,
) -> Result<Option<String>, String> {
    bounded(stream.timeout_ms.load(Ordering::Relaxed), async {
        let mut reader = stream.reader.lock().await;
        let mut data = Vec::new();
        loop {
            let available = reader.fill_buf().await?;
            if available.is_empty() {
                if data.is_empty() {
                    return Ok(None);
                }
                break;
            }
            let newline = available.iter().position(|byte| *byte == b'\n');
            let count = newline.unwrap_or(available.len());
            if (data.len() as u64).saturating_add(count as u64) > max_bytes {
                return Err(io::Error::other("local socket frame exceeds size limit"));
            }
            data.extend_from_slice(&available[..count]);
            reader.consume(count + usize::from(newline.is_some()));
            if newline.is_some() {
                break;
            }
        }
        if data.last() == Some(&b'\r') {
            data.pop();
        }
        String::from_utf8(data)
            .map(Some)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
    })
    .await
}

pub async fn rv_local_exchange_line(stream: LocalStream, line: String) -> Result<String, String> {
    rv_local_write_line(stream.clone(), line).await?;
    rv_local_read_line(stream, 65536)
        .await?
        .ok_or_else(|| "connection closed before returning a line".to_string())
}
