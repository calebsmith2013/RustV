// SPDX-License-Identifier: GPL-3.0-only
//! Compile-time assets. Read each file once so the freshness receipt and
//! backend consume exactly the same bytes, even during an editor save.
use super::Result;
#[cfg(not(rv_scanner))]
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
#[cfg(not(target_arch = "wasm32"))]
use std::{collections::BTreeMap, fs::File as InputFile, io::Read, sync::Arc};

#[cfg(not(rv_scanner))]
const MAX_FILES: usize = 512;
#[cfg(not(rv_scanner))]
const MAX_SIZE: usize = 32 * 1024 * 1024;

#[derive(Default)]
pub(super) struct Assets {
    files: Vec<File>,
    size: usize,
    bundled: bool,
    #[cfg(not(target_arch = "wasm32"))]
    sources: BTreeMap<PathBuf, SourceScope>,
    #[cfg(not(target_arch = "wasm32"))]
    missing_sources: BTreeMap<PathBuf, String>,
}

/// The source text and its adjacent assets share this retained directory.
#[cfg(not(target_arch = "wasm32"))]
pub(super) struct SourceScope {
    root: Arc<InputFile>,
    relative: PathBuf,
    canonical: PathBuf,
}

#[cfg(not(target_arch = "wasm32"))]
impl SourceScope {
    pub(super) fn from_unit(root: Arc<InputFile>, canonical: PathBuf, relative: PathBuf) -> Result<Self> {
        Ok(Self { root, relative, canonical })
    }

    fn explicit(source: &Path) -> Result<Self> {
        let canonical = source.canonicalize().map_err(|e| format!("{}: {e}", source.display()))?;
        let parent = canonical.parent().ok_or("missing source directory")?;
        let relative = PathBuf::from(canonical.file_name().ok_or("missing source file name")?);
        let root = Arc::new(super::bundle_scope::open_root(parent)
            .map_err(|e| format!("{}: {e}", parent.display()))?);
        Ok(Self { root, relative, canonical })
    }

    fn buffer(source: &Path) -> Result<Self> {
        let parent = source.parent().filter(|path| !path.as_os_str().is_empty()).unwrap_or(Path::new("."));
        let parent = parent.canonicalize().map_err(|e| format!("{}: {e}", parent.display()))?;
        let relative = PathBuf::from(source.file_name().ok_or("missing source file name")?);
        let root = Arc::new(super::bundle_scope::open_root(&parent)
            .map_err(|e| format!("{}: {e}", parent.display()))?);
        Ok(Self { root, canonical: parent.join(&relative), relative })
    }

    fn source(&self) -> Result<InputFile> {
        super::bundle_scope::open_under(&self.root, &self.relative)
            .map_err(|e| format!("{}: {e}", self.canonical.display()))
    }

    fn asset(&self, name: &str) -> Result<(PathBuf, InputFile)> {
        let relative = self.relative.parent().unwrap_or(Path::new("")).join(name);
        let file = super::bundle_scope::open_under(&self.root, &relative)
            .map_err(|e| format!("asset path needs regular files and directories under the source directory: {}: {e}",
                self.canonical.parent().unwrap().join(name).display()))?;
        Ok((self.canonical.parent().unwrap().join(name), file))
    }

    fn clone_scope(&self) -> Result<Self> {
        Self::from_unit(self.root.clone(), self.canonical.clone(), self.relative.clone())
    }

    fn same_root(&self, other: &Self) -> bool {
        if Arc::ptr_eq(&self.root, &other.root) { return true; }
        let (Ok(left), Ok(right)) = (self.root.metadata(), other.root.metadata()) else { return false; };
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            return left.dev() == right.dev() && left.ino() == right.ino();
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            return left.volume_serial_number().zip(left.file_index())
                .zip(right.volume_serial_number().zip(right.file_index()))
                .is_some_and(|(a, b)| a == b);
        }
        #[cfg(not(any(unix, windows)))]
        { false }
    }
}

struct File {
    source: PathBuf,
    #[cfg(not(target_arch = "wasm32"))]
    scope: Option<SourceScope>,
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
fn read(scope: &SourceScope, name: &str, available: usize) -> Result<(PathBuf, Vec<u8>)> {
    let (path, file) = scope.asset(name)?;
    let meta = file.metadata().map_err(|e| e.to_string())?;
    let limit = "embedded files exceed the 32 MiB project limit";
    if meta.len() > available as u64 {
        return Err(limit.into());
    }
    let mut data = Vec::with_capacity(meta.len() as usize);
    file.take(available as u64 + 1).read_to_end(&mut data)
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
    #[cfg(not(target_arch = "wasm32"))]
    fn scope(&self, source: &Path, project: Option<&super::workspace::Project>) -> Result<SourceScope> {
        let mut scope = match project {
            Some(project) => project.source_scope(source),
            None => SourceScope::explicit(source),
        }?;
        self.share_root(&mut scope);
        Ok(scope)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn share_root(&self, scope: &mut SourceScope) {
        if let Some(existing) = self.sources.values().find(|existing| {
            existing.canonical.parent() == scope.canonical.parent() && existing.same_root(scope)
        }) {
            scope.root = existing.root.clone();
        }
    }

    /// Read the selected source and retain its parent capability for embeds.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn read_source(&mut self, source: &Path, project: Option<&super::workspace::Project>) -> Result<String> {
        self.read_source_as(source, source, project)
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn read_source_as(&mut self, parser_path: &Path, selected_path: &Path,
        project: Option<&super::workspace::Project>) -> Result<String> {
        let scope = self.scope(selected_path, project)?;
        let mut text = String::new();
        scope.source()?.read_to_string(&mut text)
            .map_err(|e| format!("{}: {e}", selected_path.display()))?;
        self.missing_sources.remove(parser_path);
        self.sources.insert(parser_path.to_owned(), scope);
        Ok(text)
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn bind_source(&mut self, source: &Path, project: Option<&super::workspace::Project>) -> Result<PathBuf> {
        let scope = self.scope(source, project)?;
        scope.source()?;
        let canonical = scope.canonical.clone();
        self.missing_sources.remove(source);
        self.sources.insert(source.to_owned(), scope);
        Ok(canonical)
    }

    /// An editor buffer supplies its own text; capture its disk location now.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn bind_buffer(&mut self, source: &Path, project: Option<&super::workspace::Project>) -> Result<()> {
        let captured = match project {
            Some(project) if project.files.iter().any(|file| file == source) => project.source_scope(source),
            _ if source.exists() => SourceScope::explicit(source),
            _ => SourceScope::buffer(source),
        };
        match captured {
            Ok(mut scope) => {
                self.share_root(&mut scope);
                self.missing_sources.remove(source);
                self.sources.insert(source.to_owned(), scope);
            }
            Err(reason) => {
                self.sources.remove(source);
                self.missing_sources.insert(source.to_owned(), reason);
            }
        }
        Ok(())
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn clone_sources(&self) -> Result<Self> {
        let mut copy = Self::default();
        for (path, scope) in &self.sources {
            copy.sources.insert(path.clone(), scope.clone_scope()?);
        }
        copy.missing_sources = self.missing_sources.clone();
        Ok(copy)
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn source_path(&self, source: &Path) -> Result<&Path> {
        self.sources.get(source).map(|scope| scope.canonical.as_path())
            .ok_or_else(|| format!("missing source snapshot {}", source.display()))
    }

    // A built-in RustV module has its own namespace and can only see
    // files supplied by the compiler, even when used from a project
    // with an identically named source or attachment.
    pub(super) fn bundled(source: &Path, name: &str, data: &[u8]) -> Self {
        Self {
            files: vec![File {
                source: source.to_owned(),
                #[cfg(not(target_arch = "wasm32"))]
                scope: None,
                name: name.into(),
                path: source.with_file_name(name),
                data: data.to_vec(),
                bytes: false,
                text: false,
            }],
            size: data.len(),
            bundled: true,
            #[cfg(not(target_arch = "wasm32"))]
            sources: BTreeMap::new(),
            #[cfg(not(target_arch = "wasm32"))]
            missing_sources: BTreeMap::new(),
        }
    }

    pub(super) fn expression(
        &mut self,
        source: &Path,
        literal: &str,
        text: bool,
    ) -> Result<String> {
        let name = relative(literal)?;
        #[cfg(not(target_arch = "wasm32"))]
        let scope = if self.bundled { None } else {
            Some(self.sources.get(source)
                .ok_or_else(|| format!("cannot embed {name:?}: {}", self.missing_sources.get(source)
                    .map(String::as_str).unwrap_or("missing source snapshot")))?
                .clone_scope()?)
        };
        #[cfg(not(target_arch = "wasm32"))]
        let source = scope.as_ref().map_or(source, |scope| scope.canonical.as_path());
        let reader = |room: usize| {
            #[cfg(not(target_arch = "wasm32"))]
            { read(scope.as_ref().expect("source snapshot"), name, room) }
            #[cfg(target_arch = "wasm32")]
            { read(source, name, room) }
        };
        let cached = self.files.iter().position(|file| {
            if file.name != name { return false; }
            #[cfg(not(target_arch = "wasm32"))]
            if let (Some(previous), Some(current)) = (file.scope.as_ref(), scope.as_ref()) {
                return Arc::ptr_eq(&previous.root, &current.root)
                    && previous.relative.parent() == current.relative.parent();
            }
            file.source.parent() == source.parent()
        });
        #[cfg(rv_scanner)]
        {
            let label = || format!("{name:?}");
            let id = super::scanner::rv_asset_slot(
                cached.map(|i| i as u64), self.bundled, self.files.len() as u64, self.size as u64,
                label, |room| {
                    let (path, data) = reader(room as usize)?;
                    self.size += data.len();
                    self.files.push(File {
                        source: source.to_owned(), name: name.into(), path, data,
                        #[cfg(not(target_arch = "wasm32"))]
                        scope: scope.as_ref().map(SourceScope::clone_scope).transpose()?,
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
                    let (path, data) = reader(MAX_SIZE - self.size)
                        .map_err(|e| format!("cannot embed {name:?}: {e}"))?;
                    self.size += data.len();
                    self.files.push(File {
                        source: source.to_owned(),
                        #[cfg(not(target_arch = "wasm32"))]
                        scope: scope.as_ref().map(SourceScope::clone_scope).transpose()?,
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

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::Assets;
    #[cfg(unix)]
    use crate::workspace::Project;
    use std::{fs, path::Path};
    #[cfg(unix)]
    use std::os::unix::fs::symlink;

    #[cfg(unix)]
    #[test]
    fn source_and_asset_names_cannot_redirect_a_project_snapshot() {
        let base = std::env::temp_dir().join(format!("rustv-embed-scope-{}", std::process::id()));
        fs::create_dir(&base).unwrap();
        let result = (|| {
            let root = base.join("project");
            let outside = base.join("outside");
            fs::create_dir(&root)?;
            fs::create_dir(root.join("art"))?;
            fs::create_dir(&outside)?;
            let source = root.join("main.rv");
            fs::write(&source, "fn main() { print(embed_text(\"art/data\")); }")?;
            fs::write(root.join("art/data"), b"public")?;
            fs::write(outside.join("data"), b"secret")?;
            fs::write(outside.join("other"), b"secret")?;
            let project = Project::load(&root).map_err(std::io::Error::other)?;
            let mut assets = Assets::default();
            let text = assets.read_source(&source, Some(&project)).map_err(std::io::Error::other)?;
            assert!(text.contains("embed_text"));
            let moved = base.join("moved");
            fs::rename(&root, &moved)?;
            symlink(&outside, &root)?;
            assets.expression(&source, "\"art/data\"", true).map_err(std::io::Error::other)?;
            assert_eq!(assets.files[0].data, b"public");
            fs::rename(moved.join("art"), moved.join("saved-art"))?;
            symlink(&outside, moved.join("art"))?;
            assert!(assets.expression(&source, "\"art/other\"", true).is_err());
            fs::remove_file(moved.join("art"))?;
            fs::rename(moved.join("saved-art"), moved.join("art"))?;
            symlink(outside.join("data"), moved.join("art/final"))?;
            assert!(assets.expression(&source, "\"art/final\"", true).is_err());
            Ok::<(), std::io::Error>(())
        })();
        fs::remove_dir_all(&base).unwrap();
        result.unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn explicit_source_keeps_its_original_asset_directory() {
        let base = std::env::temp_dir().join(format!("rustv-embed-explicit-{}", std::process::id()));
        fs::create_dir(&base).unwrap();
        let result = (|| {
            let root = base.join("source");
            let outside = base.join("outside");
            fs::create_dir(&root)?;
            fs::create_dir(&outside)?;
            let source = root.join("app.rv");
            fs::write(&source, "fn main() { print(embed_text(\"data\")); }")?;
            fs::write(root.join("data"), b"public")?;
            fs::write(outside.join("data"), b"secret")?;
            let mut assets = Assets::default();
            assets.read_source(&source, None).map_err(std::io::Error::other)?;
            fs::rename(&root, base.join("saved"))?;
            symlink(&outside, &root)?;
            assets.expression(&source, "\"data\"", true).map_err(std::io::Error::other)?;
            assert_eq!(assets.files[0].data, b"public");
            assert!(assets.source_path(Path::new("missing")).is_err());
            Ok::<(), std::io::Error>(())
        })();
        fs::remove_dir_all(&base).unwrap();
        result.unwrap();
    }

    #[test]
    fn unsaved_editor_buffer_can_embed_an_adjacent_asset() {
        let base = std::env::temp_dir().join(format!("rustv-embed-buffer-{}", std::process::id()));
        fs::create_dir(&base).unwrap();
        let source = base.join("unsaved.rv");
        fs::write(base.join("data"), b"buffer asset").unwrap();
        let mut assets = Assets::default();
        assets.bind_buffer(&source, None).unwrap();
        assets.expression(&source, "\"data\"", true).unwrap();
        assert_eq!(assets.files[0].data, b"buffer asset");
        assert!(!Path::new(&source).exists());
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn cache_uses_the_pinned_directory_identity() {
        let base = std::env::temp_dir().join(format!("rustv-embed-cache-{}", std::process::id()));
        fs::create_dir(&base).unwrap();
        let result = (|| {
            let folder = base.join("source");
            fs::create_dir(&folder)?;
            let first = folder.join("a.rv");
            fs::write(&first, "fn a() { embed_text(\"data\"); }")?;
            fs::write(folder.join("data"), b"first")?;
            let mut assets = Assets::default();
            assets.read_source(&first, None).map_err(std::io::Error::other)?;
            fs::rename(&folder, base.join("saved"))?;
            fs::create_dir(&folder)?;
            let second = folder.join("b.rv");
            fs::write(&second, "fn b() { embed_text(\"data\"); }")?;
            fs::write(folder.join("data"), b"second")?;
            assets.read_source(&second, None).map_err(std::io::Error::other)?;
            assets.expression(&first, "\"data\"", true).map_err(std::io::Error::other)?;
            assets.expression(&second, "\"data\"", true).map_err(std::io::Error::other)?;
            assert_eq!(assets.files.iter().map(|file| file.data.as_slice()).collect::<Vec<_>>(),
                [b"first".as_slice(), b"second".as_slice()]);
            Ok::<(), std::io::Error>(())
        })();
        fs::remove_dir_all(&base).unwrap();
        result.unwrap();
    }
}
