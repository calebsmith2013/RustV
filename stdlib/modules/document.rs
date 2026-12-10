//! Plaintext extraction with the Linux SDK's isolated document engines.
use rustv_std::{prelude::TaskFuture, worker};
use std::{
    fs,
    io::{Read, Seek, SeekFrom},
    path::PathBuf,
    process::{Command, Stdio},
    sync::Arc,
    time::{Duration, Instant},
};

const MAX_INPUT: usize = 64 << 20;
const MAX_OUTPUT: u64 = 32 << 20;

pub fn rv_extract(
    sdk: PathBuf,
    extension: String,
    input: Arc<[u8]>,
) -> TaskFuture<Result<String, String>> {
    rv_extract_for(sdk, extension, input, 120000)
}
pub fn rv_extract_for(
    sdk: PathBuf,
    extension: String,
    input: Arc<[u8]>,
    timeout_ms: u64,
) -> TaskFuture<Result<String, String>> {
    Box::pin(worker(move || {
        extract(
            sdk,
            &extension,
            &input,
            Duration::from_millis(timeout_ms.min(120000)),
        )
        .map_err(|e| e.to_string())
    }))
}

fn extract(
    sdk: PathBuf,
    extension: &str,
    input: &[u8],
    timeout: Duration,
) -> Result<String, Box<dyn std::error::Error>> {
    if input.len() > MAX_INPUT {
        return Err("document exceeds the 64 MiB input limit".into());
    }
    let suffix = extension.to_ascii_lowercase();
    if !signature_matches(&suffix, input) {
        return Err("document signature differs from its extension".into());
    }
    let input_name = format!("/work/document.{suffix}");
    let converter = match suffix.as_str() {
        "pdf" => vec![
            "/usr/bin/pdftotext",
            "-enc",
            "UTF-8",
            "-nopgbrk",
            &input_name,
            "/work/document.txt",
        ],
        "doc" | "docx" | "odt" | "rtf" => vec![
            "/usr/bin/libreoffice",
            "--headless",
            "--nologo",
            "--nodefault",
            "--nolockcheck",
            "--norestore",
            "-env:UserInstallation=file:///work/profile",
            "--convert-to",
            "txt:Text (encoded):UTF8",
            "--outdir",
            "/work",
            &input_name,
        ],
        "epub" | "mobi" | "azw" | "azw3" | "fb2" | "chm" => {
            vec!["/usr/bin/ebook-convert", &input_name, "/work/document.txt"]
        }
        _ => return Err(format!("unsupported document extension {extension:?}").into()),
    };
    let root = sdk
        .join("engines")
        .canonicalize()
        .map_err(|e| format!("cannot find SDK document engines: {e}"))?;
    let libs = root.join("usr/lib/x86_64-linux-gnu");
    let temp = tempfile::tempdir()?;
    let source = temp.path().join("source");
    fs::write(&source, input)?;
    let mut output = tempfile::tempfile()?;
    let mut command = Command::new(libs.join("ld-linux-x86-64.so.2"));
    command
        .arg("--library-path")
        .arg(&libs)
        .arg(root.join("usr/bin/bwrap"))
        .env_clear()
        .args([
            "--unshare-all",
            "--die-with-parent",
            "--new-session",
            "--cap-drop",
            "ALL",
            "--ro-bind",
        ])
        .arg(&root)
        .arg("/")
        .args([
            "--proc",
            "/proc",
            "--dev",
            "/dev",
            "--size",
            "167772160",
            "--tmpfs",
            "/work",
            "--size",
            "67108864",
            "--tmpfs",
            "/tmp",
            "--size",
            "33554432",
            "--tmpfs",
            "/dev/shm",
            "--ro-bind",
        ])
        .arg(&source)
        .arg(&input_name)
        .args([
            "--chdir",
            "/work",
            "--setenv",
            "HOME",
            "/work",
            "--setenv",
            "PATH",
            "/usr/bin:/bin",
            "--setenv",
            "LANG",
            "C.UTF-8",
            "--setenv",
            "TZ",
            "UTC",
            "--setenv",
            "QT_QPA_PLATFORM",
            "offscreen",
            "--setenv",
            "SAL_USE_VCLPLUGIN",
            "svp",
            "--setenv",
            "DBUS_SESSION_BUS_ADDRESS",
            "/dev/null",
            "--",
            "/usr/bin/prlimit",
            "--as=4294967296",
            "--core=0",
            "--cpu=120",
            "--fsize=33554432",
            "--nofile=256",
            "--nproc=512",
            "--",
            "/bin/sh",
            "-ec",
            "\"$@\" >/dev/null; exec /bin/cat /work/document.txt",
            "document-extract",
        ])
        .args(converter)
        .stdin(Stdio::null())
        .stdout(Stdio::from(output.try_clone()?))
        .stderr(Stdio::null());
    let mut child = command
        .spawn()
        .map_err(|e| format!("cannot start bundled document sandbox: {e}"))?;
    let started = Instant::now();
    loop {
        let status = match child.try_wait() {
            Ok(status) => status,
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(error.into());
            }
        };
        if let Some(status) = status {
            if !status.success() {
                return Err(
                    format!("bundled document sandbox or converter exited with {status}").into(),
                );
            }
            break;
        }
        if started.elapsed() >= timeout {
            let _ = child.kill();
            let _ = child.wait();
            return Err("document conversion exceeded its timeout".into());
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    output.seek(SeekFrom::Start(0))?;
    let mut result = String::new();
    output.take(MAX_OUTPUT + 1).read_to_string(&mut result)?;
    if result.len() as u64 > MAX_OUTPUT {
        return Err("document exceeds the output limit".into());
    }
    Ok(result)
}

fn signature_matches(suffix: &str, input: &[u8]) -> bool {
    let zip = input.starts_with(b"PK\x03\x04") || input.starts_with(b"PK\x05\x06");
    match suffix {
        "pdf" => input[..input.len().min(1024)]
            .windows(5)
            .any(|s| s == b"%PDF-"),
        "doc" => input.starts_with(&[0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1]),
        "docx" | "odt" | "epub" => zip,
        "rtf" => input
            .strip_prefix(&[0xef, 0xbb, 0xbf])
            .unwrap_or(input)
            .starts_with(br"{\rtf"),
        "chm" => input.starts_with(b"ITSF"),
        "fb2" => {
            let sample = &input[..input.len().min(16384)];
            let marker = b"<fictionbook";
            sample
                .windows(marker.len())
                .any(|s| s.eq_ignore_ascii_case(marker))
                || sample.windows(marker.len() * 2).any(|s| {
                    [0, 1].iter().any(|&index| {
                        s.chunks_exact(2).zip(marker).all(|(pair, c)| {
                            pair[1 - index] == 0 && pair[index].eq_ignore_ascii_case(c)
                        })
                    })
                })
        }
        "azw" | "azw3" | "mobi" => {
            input.len() > 68 && (&input[60..68] == b"BOOKMOBI" || input.starts_with(b"TPZ0") || zip)
        }
        _ => false,
    }
}
fn installed_converters(sdk: &std::path::Path) -> Option<[bool; 3]> {
    let bin = sdk.join("engines/usr/bin");
    let present = |name: &str| {
        let Ok(metadata) = fs::metadata(bin.join(name)) else {
            return false;
        };
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            metadata.is_file() && metadata.permissions().mode() & 0o111 != 0
        }
        #[cfg(not(unix))]
        {
            metadata.is_file()
        }
    };
    (present("bwrap") && present("prlimit")).then(|| {
        [
            present("pdftotext"),
            present("libreoffice"),
            present("ebook-convert"),
        ]
    })
}
pub fn rv_capabilities(sdk: PathBuf) -> TaskFuture<String> {
    Box::pin(worker(move || match installed_converters(&sdk) {
        None => "unavailable (requires bwrap and prlimit)".into(),
        Some(tools) => ["pdf", "office", "ebook"]
            .into_iter()
            .zip(tools)
            .map(|(format, present)| {
                format!(
                    "{format}={}",
                    if present { "available" } else { "unavailable" }
                )
            })
            .collect::<Vec<_>>()
            .join(", "),
    }))
}
pub fn rv_profile(sdk: PathBuf) -> TaskFuture<Result<String, String>> {
    Box::pin(worker(move || {
        use sha1::{Digest, Sha1};
        let tools = installed_converters(&sdk).unwrap_or_default();
        let formats: Vec<_> = ["pdf", "office", "ebook"]
            .into_iter()
            .zip(tools)
            .filter_map(|(format, present)| present.then_some(format))
            .collect();
        if formats.is_empty() {
            return Ok("none".into());
        }
        let manifest = fs::read(sdk.join("engines/usr/share/rustv-engine-packages.tsv"))
            .map_err(|e| format!("cannot read SDK engine inventory: {e}"))?;
        let hash = format!("{:x}", Sha1::digest(&manifest));
        Ok(format!("{}-{}", formats.join("-"), &hash[..12]))
    }))
}
