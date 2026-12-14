// SPDX-License-Identifier: GPL-3.0-only
//! Opt-in local link cache for portable builds. One slot per program and
//! target. Entries are data, never executed in place. Hits still pass the
//! normal checks and the all-target staging barrier.
use sha2::{Digest, Sha256};
use std::env;
use std::ffi::OsStr;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

type Hash = [u8; 32];

// Inserting a file before a module should not change its generated symbol
// names. Use the whole project-relative path, including nested directories.
pub(super) fn module_id(
    root: &Path,
    path: &Path,
    used: &mut std::collections::BTreeSet<u64>,
) -> u64 {
    let relative = path.strip_prefix(root).unwrap_or(path);
    let mut hash = Sha256::new();
    for component in relative.components() {
        field(&mut hash, component.as_os_str().as_encoded_bytes());
    }
    let mut id = u64::from_le_bytes(hash.finalize()[..8].try_into().unwrap());
    while !used.insert(id) {
        id = id.wrapping_add(1);
    }
    id
}

// rustc tracks source paths as well as their contents.
// Reuse the name, never the contents. A busy or stale name belongs to
// someone else, so that build can still use the normal private stage.
pub(super) struct ModuleFile(pub(super) PathBuf);

impl ModuleFile {
    pub(super) fn claim(dir: &Path, module: &str) -> super::Result<Option<Self>> {
        fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let path = std::path::absolute(dir)
            .map_err(|e| format!("{}: {e}", dir.display()))?
            .join("rustv-module.rs");
        let mut options = fs::OpenOptions::new();
        options.create_new(true).write(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = match options.open(&path) {
            Ok(file) => file,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => return Ok(None),
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        let owned = Self(path);
        let result = file.write_all(module.as_bytes());
        drop(file);
        result.map_err(|e| format!("{}: {e}", owned.0.display()))?;
        Ok(Some(owned))
    }
}

impl Drop for ModuleFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

// Stdin has no persistent source identity. Changing even one literal can
// therefore invalidate otherwise reusable work across the application.
// Keep each program and target separate while sharing that stable name.
pub(super) fn application(
    backend: &mut std::process::Command,
    root: &Path,
    plan: &super::LinkPlan<'_>,
    output: &Path,
) -> super::Result<Option<ModuleFile>> {
    let mut hash = Sha256::new();
    name(&mut hash, &env::current_dir().map_err(|e| e.to_string())?);
    if let Some(manifest) = &plan.portable.program_manifest {
        field(&mut hash, b"program");
        name(&mut hash, manifest);
    } else {
        name(&mut hash, plan.input);
    }
    field(
        &mut hash,
        output.file_name().unwrap_or_default().as_encoded_bytes(),
    );
    field(&mut hash, &[u8::from(plan.optimize)]);
    let slot = format!("{:x}", hash.finalize());
    let dir = root.join("rustv-app").join(&slot[..24]);
    let mut option = std::ffi::OsString::from("incremental=");
    option.push(&dir);
    // Several targets can be in flight. Keep the number of intermediate
    // files close to a non-incremental development build.
    backend.arg("-C").arg(option).arg("-Ccodegen-units=16");
    let owned = ModuleFile::claim(&dir, plan.code)?;
    if let Some(file) = &owned {
        let mut remap = std::ffi::OsString::from("--remap-path-prefix=");
        remap.push(&file.0);
        remap.push("=rustv/app.rs");
        backend.arg(remap);
    }
    Ok(owned)
}

fn field(hash: &mut Sha256, bytes: &[u8]) {
    hash.update((bytes.len() as u64).to_le_bytes());
    hash.update(bytes);
}

fn name(hash: &mut Sha256, path: &Path) {
    field(hash, path.as_os_str().as_encoded_bytes());
}

// An incremental application can keep the same backend input after an
// edit. Hash the resolved library sets too. An unused import can change
// --extern without appearing anywhere in the generated source.
fn translation_inputs(hash: &mut Sha256, plan: &super::LinkPlan<'_>) {
    field(hash, b"RustV application translation 1");
    let libraries = plan.libraries;
    let mut modules: Vec<_> = libraries.standard.iter().collect();
    modules.sort_unstable();
    field(hash, &(modules.len() as u64).to_le_bytes());
    for module in modules {
        field(hash, module.as_bytes());
    }
    field(hash, &(libraries.packages.len() as u64).to_le_bytes());
    for package in &libraries.packages {
        field(hash, package.as_bytes());
    }
    field(hash, &[u8::from(plan.partition)]);
}

// SDKs and system toolchains are trusted build inputs. Detect additions,
// removals and replacements in the library search paths without reading
// gigabytes of identical library data on every invocation.
fn stamp(hash: &mut Sha256, path: &Path) -> io::Result<()> {
    let m = fs::symlink_metadata(path)?;
    name(hash, path);
    if m.is_dir() {
        hash.update([0]);
        let mut entries = fs::read_dir(path)?
            .map(|entry| entry.map(|file| file.path()))
            .collect::<io::Result<Vec<_>>>()?;
        entries.sort_unstable();
        hash.update((entries.len() as u64).to_le_bytes());
        for entry in entries {
            stamp(hash, &entry)?;
        }
    } else if m.is_file() {
        hash.update([1]);
        hash.update(m.len().to_le_bytes());
        let time = m
            .modified()?
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|_| io::ErrorKind::Unsupported)?;
        hash.update(time.as_nanos().to_le_bytes());
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            hash.update(m.dev().to_le_bytes());
            hash.update(m.ino().to_le_bytes());
            hash.update(m.ctime().to_le_bytes());
            hash.update(m.ctime_nsec().to_le_bytes());
            hash.update(m.mode().to_le_bytes());
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            hash.update(m.creation_time().to_le_bytes());
            hash.update(m.file_attributes().to_le_bytes());
        }
    } else {
        return Err(io::ErrorKind::Unsupported.into());
    }
    Ok(())
}

fn executable(value: &OsStr) -> Option<PathBuf> {
    let path = Path::new(value);
    if path.components().count() > 1 {
        return path.canonicalize().ok();
    }
    let mut name = value.to_owned();
    if path.extension().is_none() {
        name.push(env::consts::EXE_SUFFIX);
    }
    env::split_paths(&env::var_os("PATH")?)
        .map(|p| p.join(&name))
        .find(|p| p.is_file())?
        .canonicalize()
        .ok()
}

pub struct Cache {
    root: PathBuf,
    slot: String,
    inputs: Sha256,
    sysroot: PathBuf,
    driver: PathBuf,
}

impl Cache {
    pub fn open(
        root: &Path,
        sources: &[(&Path, String)],
        output: &Path,
        plan: &super::LinkPlan<'_>,
    ) -> Option<Self> {
        if env::var_os("RUSTV_FORCE_REBUILD").is_some()
            || env::var_os("RUSTV_INCREMENTAL_DIR").is_some_and(|s| !s.is_empty())
        {
            return None;
        }
        let mut hash = Sha256::new();
        let manifest = plan.portable.program_manifest.as_deref();
        if manifest.is_some() {
            field(&mut hash, b"RustV manifest link 1");
        } else {
            field(&mut hash, b"RustV portable link 1");
        }
        name(&mut hash, &env::current_dir().ok()?);
        field(&mut hash, output.file_name()?.as_encoded_bytes());
        // Replace the program's previous link on a source-list edit. The
        // complete list remains part of the validity check inside that slot.
        let program = manifest.map(|manifest| {
            name(&mut hash, manifest);
            let slot = format!("{:x}", hash.clone().finalize());
            field(&mut hash, &(sources.len() as u64).to_le_bytes());
            slot
        });
        for (file, _) in sources {
            name(&mut hash, file);
        }
        let slot = program.unwrap_or_else(|| format!("{:x}", hash.clone().finalize()));
        // Only ordinary incremental applications use the translated
        // input key. Translation, diagnostics and pack validation have
        // already run. Keep the source key for other link modes.
        if plan.portable.incremental.is_some()
            && !(plan.host || plan.native || plan.shared || plan.checking)
            && !plan.libraries.lantern
        {
            translation_inputs(&mut hash, plan);
        } else {
            field(&mut hash, b"RustV source contents 1");
            for (_, source) in sources {
                field(&mut hash, source.as_bytes());
            }
        }
        // The translation and the linker share an immutable snapshot of each
        // asset. Hash that snapshot even when the source itself is unchanged.
        field(
            &mut hash,
            &[
                u8::from(plan.optimize),
                u8::from(plan.portable.incremental.is_some()),
            ],
        );
        field(&mut hash, plan.code.as_bytes());
        for (file, data) in plan.libraries.assets.inputs() {
            name(&mut hash, file);
            field(&mut hash, data);
        }
        let driver = super::driver_path().ok()?;
        name(&mut hash, &driver);
        field(&mut hash, &fs::read(&driver).ok()?);
        let sysroot = super::targets::sysroot().ok()?;
        stamp(
            &mut hash,
            &sysroot
                .join("bin")
                .join(format!("rustc{}", env::consts::EXE_SUFFIX)),
        )
        .ok()?;
        let mut vars: Vec<_> = env::vars_os().collect();
        vars.sort_unstable();
        for (key, value) in vars {
            let key_text = key.to_str()?.to_ascii_uppercase();
            if [
                "LD_",
                "DYLD_",
                "LLD_",
                "LLVM_",
                "RUSTC_",
                "LIBRARY_PATH",
                "COMPILER_PATH",
                "GCC_EXEC_PREFIX",
            ]
            .iter()
            .any(|s| key_text.starts_with(s))
            {
                return None;
            }
            if [
                "PATH",
                "SDKROOT",
                "DEVELOPER_DIR",
                "MACOSX_DEPLOYMENT_TARGET",
                "RUSTV_CA_BUNDLE",
                "RUSTFLAGS",
                "RUSTUP_TOOLCHAIN",
                "RUSTUP_HOME",
                "SOURCE_DATE_EPOCH",
                "LIB",
                "INCLUDE",
                "SYSTEMROOT",
            ]
            .contains(&key_text.as_str())
                || key_text.starts_with("ZIG_")
                || key_text == "ZIG"
            {
                field(&mut hash, key.as_encoded_bytes());
                field(&mut hash, value.as_encoded_bytes());
            }
        }
        Some(Self {
            root: root.join("rustv-v1"),
            slot,
            inputs: hash,
            sysroot,
            driver,
        })
    }

    pub fn entry(&self, lib: &Path, target: &str) -> Option<Entry> {
        let key = format!(
            "CARGO_TARGET_{}_LINKER",
            target.replace('-', "_").to_ascii_uppercase()
        );
        if env::var_os(key).is_some() {
            return None;
        }
        let mut hash = self.inputs.clone();
        field(&mut hash, target.as_bytes());
        let manifest = fs::read_to_string(lib.join("sdk.version")).ok()?;
        field(&mut hash, manifest.as_bytes());
        if manifest.lines().any(|line| line == "prebuilt-runtime") {
            stamp(&mut hash, &super::platform_runtime::lld(&self.sysroot)).ok()?;
            if !target.ends_with("-apple-darwin") {
                stamp(&mut hash, &lib.join("runtime")).ok()?;
            }
        }
        for file in ["VERSION", "stdlib-deps"] {
            stamp(&mut hash, &lib.join(file)).ok()?;
        }
        // The entire pack root is a rustc search path. An extra candidate
        // here can affect resolution even if the required rlibs are intact.
        let mut libraries = Vec::new();
        for file in fs::read_dir(lib).ok()? {
            let path = file.ok()?.path();
            if matches!(
                path.extension().and_then(OsStr::to_str),
                Some("rlib" | "rmeta" | "so" | "a" | "dylib" | "lib" | "dll")
            ) {
                libraries.push(path);
            }
        }
        libraries.sort_unstable();
        for library in libraries {
            stamp(&mut hash, &library).ok()?;
        }
        if lib.join("packages").try_exists().ok()? {
            stamp(&mut hash, &lib.join("packages")).ok()?;
        }
        let local = super::targets::target_sysroot(lib, &manifest);
        let sysroot = local.as_ref().unwrap_or(&self.sysroot);
        stamp(
            &mut hash,
            &sysroot.join("lib/rustlib").join(target).join("lib"),
        )
        .ok()?;
        let adapter = lib.join(format!("{target}-cc{}", env::consts::EXE_SUFFIX));
        if adapter.try_exists().ok()? {
            stamp(&mut hash, &adapter).ok()?;
            let bundled = self
                .driver
                .with_file_name("toolchain")
                .join("zig")
                .join(format!("zig{}", env::consts::EXE_SUFFIX));
            let zig = match env::var_os("ZIG") {
                Some(path) => executable(&path)?,
                None if bundled.is_file() => bundled,
                None => executable(OsStr::new("zig"))?,
            };
            stamp(&mut hash, &zig).ok()?;
        }
        let path = self.root.join(target).join(format!("{}.rvc", self.slot));
        Some(Entry {
            path,
            key: hash.finalize().into(),
        })
    }
}

#[derive(PartialEq)]
pub struct Entry {
    path: PathBuf,
    key: Hash,
}

// Keep the v1 digest (mode followed by executable bytes). Hash the same
// chunks we write, so neither a hit nor a store needs a second full read.
fn copy_payload(input: &mut File, output: &mut File, mode: u32) -> io::Result<Hash> {
    let mut hash = Sha256::new();
    hash.update(mode.to_le_bytes());
    let mut buffer = vec![0_u8; 128 * 1024];
    let mut empty = true;
    loop {
        match input.read(&mut buffer) {
            Ok(0) if empty => return Err(io::ErrorKind::UnexpectedEof.into()),
            Ok(0) => return Ok(hash.finalize().into()),
            Ok(n) => {
                let bytes = &buffer[..n];
                output.write_all(bytes)?;
                hash.update(bytes);
                empty = false;
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
}

impl Entry {
    pub fn restore(&self, staged: &Path) -> bool {
        if self.read(staged).unwrap_or(false) {
            return true;
        }
        let _ = fs::remove_file(staged);
        false
    }

    fn read(&self, staged: &Path) -> io::Result<bool> {
        if !self.path.symlink_metadata()?.is_file() {
            return Ok(false);
        }
        let mut input = File::open(&self.path)?;
        let mut key = [0; 32];
        input.read_exact(&mut key)?;
        if key != self.key {
            return Ok(false);
        }
        let mut expected = [0; 32];
        let mut permissions = [0; 4];
        input.read_exact(&mut expected)?;
        input.read_exact(&mut permissions)?;
        let mode = u32::from_le_bytes(permissions);
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(mode & 0o777);
        }
        let mut output = options.open(staged)?;
        Ok(copy_payload(&mut input, &mut output, mode)? == expected)
    }

    // A private temporary file makes concurrent stores and interrupted writes
    // safe. Cache failures never replace an actual compiler diagnostic.
    pub fn store(&self, staged: &Path) -> io::Result<()> {
        fs::create_dir_all(self.path.parent().ok_or(io::ErrorKind::InvalidInput)?)?;
        let mut options = OpenOptions::new();
        options.create_new(true).write(true);
        #[cfg(unix)]
        let mode = {
            use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
            options.mode(0o600);
            staged.metadata()?.mode() & 0o777
        };
        #[cfg(not(unix))]
        let mode = 0_u32;
        let temp = self
            .path
            .with_extension(format!("{}.tmp", std::process::id()));
        let mut output = options.open(&temp)?;
        let write = || -> io::Result<()> {
            output.write_all(&self.key)?;
            output.write_all(&[0; 32])?;
            output.write_all(&mode.to_le_bytes())?;
            let digest = copy_payload(&mut File::open(staged)?, &mut output, mode)?;
            output.seek(SeekFrom::Start(self.key.len() as u64))?;
            output.write_all(&digest)?;
            drop(output);
            fs::rename(&temp, &self.path)
        };
        let result = write();
        if result.is_err() {
            let _ = fs::remove_file(temp);
        }
        result
    }
}
