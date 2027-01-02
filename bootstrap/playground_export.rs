// SPDX-License-Identifier: GPL-3.0-only
//! Reuse the offline manual's compiler and player. Read their JSON string
//! assignments as data. Neither Node nor a running browser is needed.
use super::super::{json, package_scope::Packages, PlaygroundCalls};
#[cfg(rv_scanner)]
use super::super::scanner;
use super::{encode, Libraries, Result, WebInputs, Work};
use std::fs;
use std::path::{Path, PathBuf};

pub(crate) struct Playground {
    pub(crate) sources: Vec<PathBuf>,
    pub(crate) ownership: Packages,
    pub(crate) project: Option<super::super::workspace::Project>,
    entry: PathBuf,
    output: PathBuf,
    compiled: PathBuf,
    options: WebInputs,
}

pub(crate) struct Page {
    console: bool,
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
        json::Text(text) => Ok(text),
        _ => Err(invalid()),
    }
}

// Names must remain safe to download as a project on another platform.
// The asset reader has already excluded absolute paths, . and .. parts.
#[cfg(rv_scanner)]
pub(crate) fn portable(name: &str) -> bool {
    super::super::scanner::rv_bundle_path(name.to_owned())
}

#[cfg(not(rv_scanner))]
pub(crate) fn portable(name: &str) -> bool {
    name.len() <= 240 && name.split('/').all(|part| super::super::bundle::component(part).is_ok())
}

impl Playground {
    pub(super) fn new(
        sdk: &Path,
        sources: Vec<PathBuf>,
        ownership: Packages,
        entry: PathBuf,
        output: PathBuf,
        options: WebInputs,
        project: Option<super::super::workspace::Project>,
    ) -> Result<Self> {
        let site = super::super::sdk::site(sdk);
        let mut seen = std::collections::BTreeSet::new();
        let mut total = 0;
        for file in &sources {
            let id = file
                .canonicalize()
                .map_err(|e| format!("{}: {e}", file.display()))?;
            if !seen.insert(id) {
                return Err(format!("duplicate playground source {}", file.display()));
            }
            let size = fs::metadata(file).map_err(|e| e.to_string())?.len();
            #[cfg(rv_scanner)]
            { total = scanner::rv_web_source_size(total, size)?; }
            #[cfg(not(rv_scanner))]
            {
                total += size;
                if size > 32768 || total > 131072 {
                    return Err("the playground supports up to 32 KiB per file and 128 KiB of RustV source in total".into());
                }
            }
        }
        Ok(Self {
            sources,
            ownership,
            project,
            entry,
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

    pub(crate) fn prepare(
        mut self,
        sources: &[(&Path, String)],
        libraries: &Libraries,
    ) -> Result<Page> {
        #[cfg(rv_scanner)]
        sources.iter().try_fold(0, |total, (_, source)| {
            scanner::rv_web_source_size(total, source.len() as u64)
        })?;
        #[cfg(not(rv_scanner))]
        if sources.iter().any(|(_, s)| s.len() > 32768)
            || sources.iter().map(|(_, s)| s.len()).sum::<usize>() > 131072
        {
            return Err("the playground supports up to 32 KiB per file and 128 KiB of RustV source in total".into());
        }
        let source = &sources
            .iter()
            .find(|(p, _)| *p == self.entry)
            .ok_or("missing project entry")?
            .1;
        self.options.check(libraries)?;
        if libraries.external || !libraries.packages.is_empty() {
            return Err("playground games support standard and Lantern imports only".into());
        }

        // Match docs/project.js, including field order. Repeated embeds
        // share one copy. Never enumerate other files in the project.
        self.options.use_starter_hint(source);
        let console = self.options.console;
        let mut fields = self.options.fields(true);
        fields.insert(0, format!("\"source\":\"{}\"", encode(source.as_bytes())));
        libraries.assets.check_output(&self.output)?;
        // Give a source and its adjacent assets the same relative directory.
        // External dependencies get a synthetic name to keep local host
        // paths and parent components out of the distributed project.
        let entry = libraries.assets.source_path(&self.entry)?;
        let root = entry.parent().ok_or("missing entry directory")?;
        let mut directories = std::collections::BTreeMap::new();
        let mut attachments = Vec::new();
        for (file, body) in sources {
            let path = libraries.assets.source_path(file)?;
            let dir = path.parent().ok_or("missing source directory")?;
            if !directories.contains_key(dir) {
                let prefix = if dir == root {
                    String::new()
                } else if let Ok(relative) = dir.strip_prefix(root) {
                    format!(
                        "{}/",
                        relative
                            .to_str()
                            .ok_or("use UTF-8 source directories")?
                            .replace(std::path::MAIN_SEPARATOR, "/")
                    )
                } else {
                    format!("dependencies/{}/", directories.len() + 1)
                };
                directories.insert(dir.to_owned(), prefix);
            }
            if path != entry {
                let name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .ok_or("use UTF-8 source names")?;
                attachments.push((format!("{}{name}", directories[dir]), body.as_bytes()));
            }
        }
        for (file, name, data) in libraries.assets.attachments() {
            let dir = file
                .parent()
                .and_then(|p| directories.get(p))
                .ok_or("unknown asset source")?;
            if name.ends_with(".rv") {
                return Err(format!("choose a portable asset name for {name:?}. The .rv extension is reserved for project sources"));
            }
            attachments.push((format!("{dir}{name}"), data));
        }
        #[cfg(rv_scanner)]
        if let Some(files) = scanner::rv_web_attachments(
            attachments.len() as u64,
            |i| attachments[i as usize].0.clone(),
            |i| attachments[i as usize].1.len() as u64,
            |i| attachments[i as usize].1.into(),
            |i| format!("{:?}", attachments[i as usize].0),
        )? {
            fields.push(files);
        }
        #[cfg(not(rv_scanner))]
        {
            if attachments.len() > 32 {
                return Err("the playground supports up to 32 attached sources and assets".into());
            }
            let mut names = vec!["main.rv".to_string()];
            let mut files = Vec::new();
            let mut total = 0;
            for (name, data) in attachments {
                let key = name.to_lowercase();
                if !portable(&name)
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
        }

        Ok(Page {
            console,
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
        #[cfg(rv_scanner)]
        let html = scanner::rv_web_page(player, self.console, true, self.options, || {
            assignment(&self.compiled, "compiler.js", "RUSTV_COMPILER")
        })?;
        #[cfg(not(rv_scanner))]
        let html = {
            if self.console && !player.contains("id=\"console-app\"") {
                return Err("--console needs a matching offline manual. Update the SDK or run make docs.".into());
            }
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
            player
                .replace("@@OPTIONS@@", &self.options)
                .replace("@@PROGRAM@@", &compiler)
        };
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
