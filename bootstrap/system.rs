use std::path::PathBuf;

#[derive(Clone)]
pub struct RvMount {
    pub p_id: u64,
    pub p_parent: u64,
    pub p_root: PathBuf,
    pub p_target: PathBuf,
    pub p_source: PathBuf,
    pub p_kind: String,
    pub p_major: u64,
    pub p_minor: u64,
}
#[derive(Clone)]
pub struct RvSpace {
    pub p_unit: u64,
    pub p_blocks: u64,
    pub p_free: u64,
    pub p_available: u64,
    pub p_files: u64,
    pub p_files_free: u64,
    pub p_files_available: u64,
}

#[cfg(target_os = "linux")]
fn mount_path(raw: &[u8]) -> PathBuf {
    use std::os::unix::ffi::OsStringExt;
    let mut path = Vec::with_capacity(raw.len());
    let mut i = 0;
    while i < raw.len() {
        if raw[i] == b'\\' && i + 4 <= raw.len() {
            let escaped = match &raw[i + 1..i + 4] {
                b"040" => Some(b' '),
                b"011" => Some(b'\t'),
                b"012" => Some(b'\n'),
                b"134" => Some(b'\\'),
                _ => None,
            };
            if let Some(ch) = escaped {
                path.push(ch);
                i += 4;
                continue;
            }
        }
        path.push(raw[i]);
        i += 1;
    }
    PathBuf::from(std::ffi::OsString::from_vec(path))
}

#[cfg(target_os = "linux")]
fn parse_mount(line: &[u8]) -> Result<RvMount, String> {
    let f: Vec<_> = line.split(|&b| b == b' ').collect();
    let sep = f
        .iter()
        .enumerate()
        .skip(6)
        .find(|(_, v)| **v == b"-")
        .map(|(i, _)| i)
        .ok_or("missing mountinfo separator")?;
    if f.len() != sep + 4 {
        return Err("incomplete mountinfo record".into());
    }
    let number = |b: &[u8]| {
        std::str::from_utf8(b)
            .ok()
            .and_then(|s| s.parse::<u64>().ok())
            .ok_or("invalid mountinfo number")
    };
    let colon = f[2]
        .iter()
        .position(|&b| b == b':')
        .ok_or("invalid device number")?;
    Ok(RvMount {
        p_id: number(f[0])?,
        p_parent: number(f[1])?,
        p_major: number(&f[2][..colon])?,
        p_minor: number(&f[2][colon + 1..])?,
        p_root: mount_path(f[3]),
        p_target: mount_path(f[4]),
        p_kind: std::str::from_utf8(f[sep + 1])
            .map_err(|_| "invalid filesystem type")?
            .into(),
        p_source: mount_path(f[sep + 2]),
    })
}

pub async fn rv_mounts() -> Result<RvList<RvMount>, String> {
    #[cfg(target_os = "linux")]
    {
        worker(|| {
            use std::io::BufRead;
            let f = std::fs::File::open("/proc/self/mountinfo").map_err(|e| e.to_string())?;
            let mut mounts = Vec::new();
            for line in std::io::BufReader::new(f).split(b'\n') {
                mounts.push(parse_mount(&line.map_err(|e| e.to_string())?)?);
            }
            Ok(RvList::new(mounts))
        })
        .await
    }
    #[cfg(not(target_os = "linux"))]
    {
        Err("mount enumeration is unavailable on this platform".into())
    }
}

#[cfg(target_os = "linux")]
fn query_space(path: &std::path::Path) -> Result<RvSpace, String> {
    let [p_unit, p_blocks, p_free, p_available, p_files, p_files_free, p_files_available] =
        rustv_sys::statvfs(&path).map_err(|e| e.to_string())?;
    Ok(RvSpace {
        p_unit,
        p_blocks,
        p_free,
        p_available,
        p_files,
        p_files_free,
        p_files_available,
    })
}

pub async fn rv_space(path: PathBuf) -> Result<RvSpace, String> {
    #[cfg(target_os = "linux")]
    {
        worker(move || query_space(&path)).await
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = path;
        Err("filesystem statistics unavailable on this platform".into())
    }
}

#[cfg(target_os = "linux")]
fn bounded_probe<T: Send + 'static>(
    ms: u64,
    query: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc;
    static ACTIVE: AtomicUsize = AtomicUsize::new(0);
    if ms == 0 {
        return Err("probe deadline expired".into());
    }
    let mut active = ACTIVE.load(Ordering::Acquire);
    loop {
        if active >= 8 {
            return Err("all probe workers are busy".into());
        }
        match ACTIVE.compare_exchange_weak(active, active + 1, Ordering::AcqRel, Ordering::Acquire)
        {
            Ok(_) => break,
            Err(current) => active = current,
        }
    }
    struct Slot;
    impl Drop for Slot {
        fn drop(&mut self) {
            ACTIVE.fetch_sub(1, Ordering::Release);
        }
    }
    let slot = Slot;
    let (tx, rx) = mpsc::sync_channel(1);
    thread::Builder::new()
        .spawn(move || {
            let answer = query();
            drop(slot);
            let _ = tx.send(answer);
        })
        .map_err(|e| e.to_string())?;
    rx.recv_timeout(Duration::from_millis(ms))
        .map_err(|e| e.to_string())?
}

pub async fn rv_space_with_timeout(path: PathBuf, ms: u64) -> Result<RvSpace, String> {
    #[cfg(target_os = "linux")]
    {
        worker(move || bounded_probe(ms, move || query_space(&path))).await
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (path, ms);
        Err("filesystem statistics unavailable on this platform".into())
    }
}

pub async fn rv_args() -> RvList<PathBuf> {
    RvList::new(std::env::args_os().skip(1).map(PathBuf::from).collect())
}
pub async fn rv_path(text: String) -> PathBuf {
    PathBuf::from(text)
}
pub async fn rv_path_text(path: PathBuf) -> Result<String, String> {
    path.into_os_string()
        .into_string()
        .map_err(|_| "path contains non-UTF-8 bytes".into())
}
pub async fn rv_csv_row(cells: RvList<String>) -> String {
    cells
        .elements()
        .map(|s| {
            if s.contains([',', '"', '\r', '\n']) {
                format!("\"{}\"", s.replace('"', "\"\""))
            } else {
                s
            }
        })
        .collect::<Vec<_>>()
        .join(",")
}
pub async fn rv_json_string(text: String) -> String {
    use std::fmt::Write;
    let mut out = String::from("\"");
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c < ' ' => {
                write!(out, "\\u{:04x}", u32::from(c)).unwrap();
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

pub async fn rv_text_join(parts: RvList<String>, separator: String) -> String {
    parts.0.join(&separator)
}
pub async fn rv_text_split(text: String, separator: String) -> RvList<String> {
    RvList::new(text.split(&separator).map(str::to_owned).collect())
}
pub async fn rv_parse_int(text: String) -> Result<u64, String> {
    text.parse::<u64>().map_err(|e| e.to_string())
}
pub async fn rv_stdout_terminal() -> bool {
    use std::io::IsTerminal;
    std::io::stdout().is_terminal()
}
pub async fn rv_stderr(message: String) {
    worker(move || eprintln!("{message}")).await
}

pub async fn rv_text_words(text: String) -> RvList<String> {
    RvList::new(text.split_whitespace().map(str::to_owned).collect())
}

pub async fn rv_text_contains(text: String, part: String) -> bool {
    text.contains(&part)
}
pub async fn rv_text_replace(text: String, from: String, to: String) -> String {
    text.replace(&from, &to)
}
