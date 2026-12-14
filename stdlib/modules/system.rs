// SPDX-License-Identifier: GPL-3.0-only
//! Explicit desktop requests on a blocking worker. Programs supply text,
//! never the command or script that handles it.
use rustv_std::worker;
use std::{
    io::{self, Read, Write},
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

const CLIP_LIMIT: usize = 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(8);

// Use only one pipe at a time. Do not wait for a background clipboard
// owner to close inherited stdout after the foreground writer exits.
fn helper(mut command: Command, input: Option<&str>, read: bool) -> io::Result<String> {
    let mut child = command
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(if read { Stdio::piped() } else { Stdio::null() })
        .stderr(Stdio::null())
        .spawn()?;
    let deadline = Instant::now() + TIMEOUT;
    let mut operation = || -> io::Result<String> {
        let (sender, receiver) = mpsc::sync_channel(1);
        let mut stdin = child.stdin.take();
        let stdout = child.stdout.take();
        let data = input.map(str::to_owned);
        thread::Builder::new()
            .name("rustv-desktop".into())
            .spawn(move || {
                let io = || -> io::Result<String> {
                    if let (Some(mut stream), Some(bytes)) = (stdin.take(), data) {
                        stream.write_all(bytes.as_bytes())?;
                    }
                    let mut bytes = Vec::new();
                    if let Some(out) = stdout {
                        out.take((CLIP_LIMIT + 1) as u64).read_to_end(&mut bytes)?;
                        if bytes.len() > CLIP_LIMIT {
                            return Err(io::Error::other("clipboard text exceeds 1 MiB"));
                        }
                    }
                    String::from_utf8(bytes)
                        .map_err(|_| io::Error::other("expected UTF-8 clipboard text"))
                };
                let _ = sender.send(io());
            })?;
        let output = receiver
            .recv_timeout(TIMEOUT)
            .map_err(|_| io::ErrorKind::TimedOut)??;
        loop {
            if let Some(result) = child.try_wait()? {
                return if result.success() {
                    Ok(output)
                } else {
                    Err(io::Error::other(format!(
                        "desktop helper exited with {result}"
                    )))
                };
            }
            if Instant::now() >= deadline {
                return Err(io::ErrorKind::TimedOut.into());
            }
            thread::sleep(Duration::from_millis(10));
        }
    };
    let result = operation();
    if result.is_err() {
        let _ = child.kill();
        let _ = child.wait();
    }
    result
}

#[cfg(target_os = "linux")]
fn clipboard(input: Option<String>) -> Result<String, String> {
    let read = input.is_none();
    let mut choices = Vec::<(&str, &[&str])>::new();
    if std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty()) {
        choices.push(if read {
            ("wl-paste", &["--no-newline", "--type", "text"])
        } else {
            ("wl-copy", &["--type", "text/plain;charset=utf-8"])
        });
    }
    if std::env::var_os("DISPLAY").is_some_and(|v| !v.is_empty()) {
        choices.push((
            "xclip",
            if read {
                &["-selection", "clipboard", "-out"]
            } else {
                &["-selection", "clipboard", "-in"]
            },
        ));
        choices.push((
            "xsel",
            if read {
                &["--clipboard", "--output"]
            } else {
                &["--clipboard", "--input"]
            },
        ));
    }
    if choices.is_empty() {
        return Err("clipboard needs a Wayland or X11 desktop session".into());
    }
    for (program, args) in choices {
        let mut command = Command::new(program);
        command.args(args);
        match helper(command, input.as_deref(), read) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            result => return result.map_err(|e| format!("clipboard via {program}: {e}")),
        }
    }
    Err("clipboard needs wl-clipboard on Wayland or xclip or xsel on X11".into())
}

#[cfg(target_os = "linux")]
fn notify(title: String, body: String) -> Result<(), String> {
    // Notification daemons can interpret markup in the body.
    let plain = body
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    let mut command = Command::new("notify-send");
    command.args(["--app-name=RustV", "--", &title, &plain]);
    helper(command, None, false)
        .map(|_| ())
        .map_err(|e| format!("notification via notify-send: {e}"))
}

#[cfg(target_os = "macos")]
fn clipboard(input: Option<String>) -> Result<String, String> {
    let mut command = Command::new(if input.is_some() {
        "/usr/bin/pbcopy"
    } else {
        "/usr/bin/pbpaste"
    });
    command.env("LC_ALL", "en_US.UTF-8");
    helper(command, input.as_deref(), input.is_none()).map_err(|e| format!("clipboard: {e}"))
}

#[cfg(target_os = "macos")]
fn notify(title: String, body: String) -> Result<(), String> {
    let mut command = Command::new("/usr/bin/osascript");
    command.args([
        "-e",
        "on run argv\ndisplay notification (item 2 of argv) with title (item 1 of argv)\nend run",
        "--",
        &title,
        &body,
    ]);
    helper(command, None, false)
        .map(|_| ())
        .map_err(|e| format!("notification: {e}"))
}

#[cfg(windows)]
fn windows_helper(script: &str) -> Result<Command, String> {
    use std::os::windows::process::CommandExt;
    let root = std::env::var_os("SystemRoot").ok_or("missing Windows SystemRoot")?;
    let mut command = Command::new(
        std::path::PathBuf::from(root).join(r"System32\WindowsPowerShell\v1.0\powershell.exe"),
    );
    command.creation_flags(0x08000000); // CREATE_NO_WINDOW
    command.args(["-NoProfile", "-NonInteractive", "-STA", "-Command"]);
    command.arg(format!(
        "$ErrorActionPreference='Stop'\n[Console]::InputEncoding=[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)\nAdd-Type -AssemblyName System.Windows.Forms\n{script}"
    ));
    Ok(command)
}

#[cfg(windows)]
fn clipboard(input: Option<String>) -> Result<String, String> {
    let command = windows_helper(if input.is_some() {
        r"$value=[Console]::In.ReadToEnd()
if ($value.Length) { [Windows.Forms.Clipboard]::SetText($value) }
else { [Windows.Forms.Clipboard]::Clear() }"
    } else {
        "[Console]::Write([Windows.Forms.Clipboard]::GetText())"
    })?;
    helper(command, input.as_deref(), input.is_none()).map_err(|e| format!("clipboard: {e}"))
}

#[cfg(windows)]
fn notify(title: String, body: String) -> Result<(), String> {
    let command = windows_helper(
        r"
Add-Type -AssemblyName System.Drawing
$note=[Console]::In.ReadToEnd() | ConvertFrom-Json
$icon=[Windows.Forms.NotifyIcon]::new()
try {
    $icon.Icon=[Drawing.SystemIcons]::Information
    $icon.Visible=$true
    $icon.ShowBalloonTip(2500,$note.title,$note.body,[Windows.Forms.ToolTipIcon]::Info)
    Start-Sleep -Milliseconds 2700
} finally { $icon.Dispose() }",
    )?;
    let data = serde_json::json!({"title":title, "body":body}).to_string();
    helper(command, Some(&data), false)
        .map(|_| ())
        .map_err(|e| format!("notification: {e}"))
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
fn clipboard(_: Option<String>) -> Result<String, String> {
    Err("clipboard unavailable on this target".into())
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
fn notify(_: String, _: String) -> Result<(), String> {
    Err("notifications unavailable on this target".into())
}

pub async fn rv_copy_text(value: String) -> Result<(), String> {
    if value.len() > CLIP_LIMIT || value.contains('\0') {
        return Err("clipboard text must fit in 1 MiB and contain no NUL".into());
    }
    worker(move || clipboard(Some(value)).map(|_| ())).await
}

pub async fn rv_clipboard_text() -> Result<String, String> {
    worker(move || clipboard(None)).await
}

pub async fn rv_notify(title: String, body: String) -> Result<(), String> {
    if title.trim().is_empty()
        || title.len() > 128
        || body.len() > 4096
        || title.contains('\0')
        || body.contains('\0')
    {
        return Err(
            "notification needs a title up to 128 bytes, a body up to 4096 bytes and no NUL".into(),
        );
    }
    worker(move || notify(title, body)).await
}
