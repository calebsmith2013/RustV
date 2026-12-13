// SPDX-License-Identifier: GPL-3.0-only
//! Reuse the offline manual's compiler and player. Read their JSON string
//! assignments as data. Neither Node nor a running browser is needed.
use super::super::{json, PlaygroundCalls};
use super::{encode, Libraries, Result, WebInputs, Work};
use std::fs;
use std::path::{Path, PathBuf};

pub(crate) struct Playground {
    pub(crate) source: PathBuf,
    output: PathBuf,
    compiled: PathBuf,
    options: WebInputs,
}

pub(crate) struct Page {
    output: PathBuf,
    compiled: PathBuf,
    options: String,
}

fn read(path: &Path) -> Result<String> {
    fs::read_to_string(path).map_err(|e| format!("{}: {e}\nBuild the offline manual with make docs or set RUSTV_DOCS to its extracted folder.", path.display()))
}

fn assignment(folder: &Path, file: &str, key: &str) -> Result<String> {
    let path = folder.join(file);
    let invalid = || format!("invalid playground data in {}", path.display());
    let contents = read(&path)?;
    let value = contents
        .trim()
        .strip_prefix(&format!("const {key} = "))
        .and_then(|s| s.strip_suffix(';'))
        .ok_or_else(invalid)?;
    // The compiler is several MiB of unescaped base64. Its alphabet is
    // checked before use. Avoid decoding it one JSON scalar at a time.
    if key == "RUSTV_COMPILER" {
        return value
            .strip_prefix('"')
            .and_then(|s| s.strip_suffix('"'))
            .map(str::to_owned)
            .ok_or_else(invalid);
    }
    match json::parse(value.as_bytes()).map_err(|_| invalid())? {
        json::Value::Text(text) => Ok(text),
        _ => Err(invalid()),
    }
}

// Names must remain safe to download as a project on another platform.
// The asset reader has already excluded absolute paths, . and .. parts.
fn portable(name: &str) -> bool {
    name.len() <= 240
        && !name.contains(['"', '*', '?', '<', '>', '|'])
        && name.split('/').all(|part| {
            let stem = part
                .split('.')
                .next()
                .unwrap_or_default()
                .to_ascii_lowercase();
            !part.ends_with(['.', ' '])
                && !matches!(stem.as_str(), "con" | "aux" | "nul" | "prn")
                && !matches!(
                    stem.as_bytes(),
                    [b'c', b'o', b'm', b'1'..=b'9'] | [b'l', b'p', b't', b'1'..=b'9']
                )
        })
}

impl Playground {
    pub(super) fn new(
        sdk: &Path,
        source: PathBuf,
        output: PathBuf,
        options: WebInputs,
    ) -> Result<Self> {
        let site = std::env::var_os("RUSTV_DOCS")
            .filter(|path| !path.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| sdk.with_file_name("site"));
        if fs::metadata(&source).is_ok_and(|m| m.len() > 32768) {
            return Err("the playground supports up to 32 KiB of RustV source".into());
        }
        Ok(Self {
            source,
            output,
            compiled: site.join("compiled"),
            options,
        })
    }

    pub(crate) fn calls(&self) -> Result<PlaygroundCalls> {
        let manifest = json::parse(read(&self.compiled.join("playground.json"))?.as_bytes())?;
        let version = include_str!("../VERSION").trim();
        if manifest.field("version")?.text()? != version {
            return Err(format!(
                "use the RustV {version} offline manual for this export"
            ));
        }
        let mut names = PlaygroundCalls::default();
        let calls = manifest.field("calls")?.list()?;
        let enums = manifest.field("enums")?.list()?;
        for call in calls.iter().chain(enums) {
            let (module, member) = call
                .text()?
                .split_once('.')
                .ok_or("invalid playground manifest")?;
            names
                .modules
                .entry(module.to_owned())
                .or_default()
                .insert(member.to_owned());
        }
        for name in manifest.field("nativeCore")?.list()? {
            names.native_core.insert(name.text()?.to_owned());
        }
        Ok(names)
    }

    pub(crate) fn prepare(mut self, source: &str, libraries: &Libraries) -> Result<Page> {
        if source.len() > 32768 {
            return Err("the playground supports up to 32 KiB of RustV source".into());
        }
        if !libraries.lantern || !(libraries.game_loop || libraries.canvas) {
            return Err(
                "web builds need use lantern and a call to lantern.frame, lantern.sketch or lantern.run".into(),
            );
        }
        if self.options.replay.is_some() && !libraries.game_loop {
            return Err("a still drawing has no input to replay".into());
        }
        if libraries.external || !libraries.packages.is_empty() {
            return Err("playground games support standard and Lantern imports only".into());
        }

        // Match docs/project.js, including field order. Repeated embeds
        // share one copy. Never enumerate other files in the project.
        self.options.use_starter_hint(source);
        let mut fields = self.options.fields(true);
        fields.insert(0, format!("\"source\":\"{}\"", encode(source.as_bytes())));
        libraries.assets.check_output(&self.output)?;
        let attachments = libraries.assets.attachments();
        if attachments.len() > 32 {
            return Err("the playground supports up to 32 assets".into());
        }
        let mut names = vec!["main.rv".to_string()];
        let mut files = Vec::new();
        let mut total = 0;
        for (name, data) in attachments {
            let key = name.to_lowercase();
            if !portable(name)
                || names.iter().any(|other| {
                    other == &key
                        || other.starts_with(&format!("{key}/"))
                        || key.starts_with(&format!("{other}/"))
                })
            {
                return Err(format!(
                    "choose a portable, distinct playground asset name for {name:?}"
                ));
            }
            names.push(key);
            total += data.len();
            if data.len() > 131072 || total > 1048576 {
                return Err("keep playground assets under 128 KiB each and 1 MiB in total".into());
            }
            files.push(format!(
                "[\"{}\",\"{}\"]",
                encode(name.as_bytes()),
                encode(data)
            ));
        }
        if !files.is_empty() {
            fields.push(format!("\"files\":[{}]", files.join(",")));
        }

        Ok(Page {
            output: self.output,
            compiled: self.compiled,
            options: format!("{{{}}}", fields.join(",")),
        })
    }
}

impl Page {
    // Load the large runtime only after the program has passed type checking.
    pub(crate) fn publish(self) -> Result<()> {
        let player = assignment(&self.compiled, "player.js", "RUSTV_PLAYER")?;
        let compiler = assignment(&self.compiled, "compiler.js", "RUSTV_COMPILER")?;
        let unpadded = compiler.trim_end_matches('=');
        if !compiler.starts_with("AGFzbQEAAA")
            || compiler.len() % 4 != 0
            || compiler.len() - unpadded.len() > 2
            || !unpadded
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/'))
            || player.matches("@@PROGRAM@@").count() != 1
            || player.matches("@@OPTIONS@@").count() != 1
        {
            return Err("incomplete playground compiler or player".into());
        }
        let html = player
            .replace("@@OPTIONS@@", &self.options)
            .replace("@@PROGRAM@@", &compiler);
        let parent = self
            .output
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let staging = Work::new(parent)?;
        let file = staging.0.join("output");
        fs::write(&file, html)
            .and_then(|_| fs::rename(file, &self.output))
            .map_err(|e| format!("cannot write {}: {e}", self.output.display()))?;
        println!(
            "Built {} (playground HTML with source and embedded assets)",
            self.output.display()
        );
        Ok(())
    }
}
