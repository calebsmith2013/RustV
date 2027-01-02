// SPDX-License-Identifier: GPL-3.0-only
//! Compile-time assets. Read each file once so the freshness receipt and
//! backend consume exactly the same bytes, even during an editor save.
use super::Result;
#[cfg(not(rv_scanner))]
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

#[cfg(not(rv_scanner))]
const MAX_FILES: usize = 512;
#[cfg(not(rv_scanner))]
const MAX_SIZE: usize = 32 * 1024 * 1024;

#[derive(Default)]
pub(super) struct Assets {
    files: Vec<File>,
    size: usize,
    bundled: bool,
}

struct File {
    source: PathBuf,
    name: String,
    path: PathBuf,
    data: Vec<u8>,
    bytes: bool,
    text: bool,
}

#[cfg(rv_scanner)]
pub(super) fn relative(literal: &str) -> Result<&str> {
    let (start, end) = super::scanner::rv_asset_relative(literal.into())?;
    Ok(&literal[start as usize..end as usize])
}

#[cfg(not(rv_scanner))]
pub(super) fn relative(literal: &str) -> Result<&str> {
    let name = literal
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .ok_or("an embedded file needs a quoted, literal asset path")?;
    // The scanner has already quoted escapes. Require the same spelling
    // on every platform, including the browser's virtual file table.
    if name.len() > 1024
        || name.contains(['\\', ':'])
        || name.chars().any(char::is_control)
        || name.split('/').any(|part| matches!(part, "" | "." | ".."))
    {
        return Err("use a relative asset path such as \"art/bird.png\" without escapes, empty components, . or ..".into());
    }
    Ok(name)
}

// Watch mode, packaging, test previews and locks need literal paths even
// for sources they are not compiling. Only watch mode includes fixtures.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn embedded_paths(words: Vec<String>) -> impl Iterator<Item = String> {
    #[cfg(rv_scanner)]
    {
        use super::scanner::{rv_watch_inputs, RvList};
        rv_watch_inputs(RvList::new(words), false).into_vec().into_iter().map(|(_, path)| path)
    }
    #[cfg(not(rv_scanner))]
    (0..words.len().saturating_sub(2)).filter_map(move |i| {
        embedded_path(&words[i..i+3]).map(str::to_owned)
    })
}

#[cfg(all(not(target_arch = "wasm32"), not(rv_scanner)))]
pub(super) fn embedded_path(call: &[String]) -> Option<&str> {
    match call {
        [name, open, file]
            if matches!(name.as_str(), "embed_text" | "embed_bytes") && open == "(" =>
        {
            relative(file).ok()
        }
        _ => None,
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn read(source: &Path, name: &str, available: usize) -> Result<(PathBuf, Vec<u8>)> {
    use std::io::Read as _;
    let base = source.parent().ok_or("missing source directory")?;
    let path = base.join(name).canonicalize().map_err(|e| e.to_string())?;
    if !path.starts_with(base) {
        return Err("asset must stay inside the source directory".into());
    }
    let meta = path.metadata().map_err(|e| e.to_string())?;
    if !meta.is_file() {
        return Err("expected a regular file".into());
    }
    let limit = "embedded files exceed the 32 MiB project limit";
    if meta.len() > available as u64 {
        return Err(limit.into());
    }
    let mut data = Vec::with_capacity(meta.len() as usize);
    std::fs::File::open(&path)
        .and_then(|file| file.take(available as u64 + 1).read_to_end(&mut data))
        .map_err(|e| e.to_string())?;
    if data.len() > available {
        return Err(limit.into());
    }
    Ok((path, data))
}

#[cfg(target_arch = "wasm32")]
fn read(_: &Path, name: &str, _: usize) -> Result<(PathBuf, Vec<u8>)> {
    // The browser checks names and data against explicit attachments.
    // Its Rust view resolves includes relative to the downloaded module.
    Ok((name.into(), Vec::new()))
}

impl Assets {
    // A built-in RustV module has its own namespace and can only see
    // files supplied by the compiler, even when used from a project
    // with an identically named source or attachment.
    pub(super) fn bundled(source: &Path, name: &str, data: &[u8]) -> Self {
        Self {
            files: vec![File {
                source: source.to_owned(),
                name: name.into(),
                path: source.with_file_name(name),
                data: data.to_vec(),
                bytes: false,
                text: false,
            }],
            size: data.len(),
            bundled: true,
        }
    }

    pub(super) fn expression(
        &mut self,
        source: &Path,
        literal: &str,
        text: bool,
    ) -> Result<String> {
        let name = relative(literal)?;
        // Resolve the declaring source too. Two links in one project can
        // name modules with different adjacent assets.
        #[cfg(not(target_arch = "wasm32"))]
        let origin = (!self.bundled)
            .then(|| source.canonicalize())
            .transpose()
            .map_err(|e| e.to_string())?;
        #[cfg(not(target_arch = "wasm32"))]
        let source = origin.as_deref().unwrap_or(source);
        let cached = self
            .files
            .iter()
            .position(|f| f.source.parent() == source.parent() && f.name == name);
        #[cfg(rv_scanner)]
        {
            let label = || format!("{name:?}");
            let id = super::scanner::rv_asset_slot(
                cached.map(|i| i as u64), self.bundled, self.files.len() as u64, self.size as u64,
                label, |room| {
                    let (path, data) = read(source, name, room as usize)?;
                    self.size += data.len();
                    self.files.push(File {
                        source: source.to_owned(), name: name.into(), path, data,
                        text: false, bytes: false,
                    });
                    Ok(())
                },
            )?;
            let file = &mut self.files[id as usize];
            let call = super::scanner::rv_asset_access(
                id, text, || file.text || std::str::from_utf8(&file.data).is_ok(), label,
            )?;
            file.text |= text;
            file.bytes |= !text;
            Ok(call)
        }
        #[cfg(not(rv_scanner))]
        {
            let id = match cached {
                Some(i) => i,
                None if self.bundled => return Err(format!("missing bundled asset {name:?}")),
                None => {
                    if self.files.len() == MAX_FILES {
                        return Err("a program can embed at most 512 assets".into());
                    }
                    let (path, data) = read(source, name, MAX_SIZE - self.size)
                        .map_err(|e| format!("cannot embed {name:?}: {e}"))?;
                    self.size += data.len();
                    self.files.push(File {
                        source: source.to_owned(),
                        name: name.into(),
                        path,
                        data,
                        text: false,
                        bytes: false,
                    });
                    self.files.len() - 1
                }
            };
            let file = &mut self.files[id];
            if text {
                if !file.text && std::str::from_utf8(&file.data).is_err() {
                    return Err(format!("embed_text requires UTF-8 in {name:?}"));
                }
                file.text = true;
                Ok(format!("__rustv_text_{id}()"))
            } else {
                file.bytes = true;
                Ok(format!("__rustv_bytes_{id}()"))
            }
        }
    }

    pub(super) fn check_output(&self, output: &Path) -> Result<()> {
        for file in &self.files {
            super::check_output(&file.path, output)
                .map_err(|e| format!("{e} asset {:?}", file.name))?;
        }
        Ok(())
    }

    #[cfg(any(bundled_driver, portable_sdk))]
    pub(super) fn inputs(&self) -> impl Iterator<Item = (&Path, &[u8])> {
        self.files
            .iter()
            .map(|file| (file.path.as_path(), file.data.as_slice()))
    }

    pub(super) fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn attachments(&self) -> impl ExactSizeIterator<Item = (&Path, &str, &[u8])> {
        self.files
            .iter()
            .map(|f| (f.source.as_path(), f.name.as_str(), f.data.as_slice()))
    }

    // Self-contained emitted modules can move away from their project.
    // Application builds stage binary files to keep large assets out of
    // the Rust parser. The generated names give no host paths to the game.
    pub(super) fn append(&self, code: &mut String, inline: bool) {
        #[cfg(rv_scanner)]
        for (id, file) in self.files.iter().enumerate() {
            let web_path = (cfg!(target_arch = "wasm32") && !self.bundled)
                .then(|| format!("{:?}", file.source.with_file_name(&file.name)));
            *code = super::scanner::rv_asset_definition(
                std::mem::take(code), id as u64, file.bytes, file.text, inline || self.bundled,
                web_path, file.data.len() as u64, |i| u64::from(file.data[i as usize]),
            );
        }
        #[cfg(not(rv_scanner))]
        for (id, file) in self.files.iter().enumerate() {
            write!(code, "\nfn __rustv_data_{id}() -> &'static [u8] {{ ").unwrap();
            if cfg!(target_arch = "wasm32") && !self.bundled {
                let relative = file.source.with_file_name(&file.name);
                write!(code, "include_bytes!({relative:?})").unwrap();
            } else if inline || self.bundled {
                code.push_str("b\"");
                for b in &file.data {
                    write!(code, "\\x{b:02x}").unwrap();
                }
                code.push('"');
            } else {
                write!(
                    code,
                    "include_bytes!(concat!(env!(\"RUSTV_EMBED_DIR\"), \"/asset-{id}\"))"
                )
                .unwrap();
            }
            code.push_str(" }\n");
            if file.bytes {
                writeln!(
                    code,
                    "fn __rustv_bytes_{id}() -> std::sync::Arc<[u8]> {{
    static VALUE: std::sync::OnceLock<std::sync::Arc<[u8]>> = std::sync::OnceLock::new();
    VALUE.get_or_init(|| std::sync::Arc::from(__rustv_data_{id}())).clone()
}}"
                )
                .unwrap();
            }
            if file.text {
                writeln!(
                    code,
                    "fn __rustv_text_{id}() -> String {{
    std::str::from_utf8(__rustv_data_{id}()).expect(\"embedded UTF-8\").to_owned()
}}"
                )
                .unwrap();
            }
        }
    }

    pub(super) fn stage(
        &self,
        directory: &Path,
        command: &mut std::process::Command,
    ) -> Result<()> {
        if self.files.is_empty() {
            return Ok(());
        }
        for (id, file) in self.files.iter().enumerate() {
            #[cfg(rv_scanner)]
            let name = super::scanner::rv_asset_filename(id as u64);
            #[cfg(not(rv_scanner))]
            let name = format!("asset-{id}");
            std::fs::write(directory.join(name), &file.data)
                .map_err(|e| format!("cannot stage asset {:?}: {e}", file.name))?;
        }
        let root = directory.canonicalize().map_err(|e| e.to_string())?;
        command.env(
            "RUSTV_EMBED_DIR",
            root.to_str().ok_or("temporary asset path must be UTF-8")?,
        );
        Ok(())
    }
}
