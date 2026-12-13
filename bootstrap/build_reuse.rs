// Freshness for executables built with the bundled Linux backend. The receipt
// lives on the executable inode and is published with it in one rename.
use rustix::fs::{fgetxattr, fsetxattr, OFlags, XattrFlags};
use sha2::{Digest, Sha256};
use std::env;
use std::fs::{self, File, Metadata, OpenOptions};
use std::io::{self, ErrorKind};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

const ATTRIBUTE: &str = "user.rustv.build.v1";
type Hash = [u8; 32];

fn field(hash: &mut Sha256, data: &[u8]) {
    hash.update((data.len() as u64).to_le_bytes());
    hash.update(data);
}

fn stamp(hash: &mut Sha256, path: &Path, metadata: &Metadata) {
    field(hash, path.as_os_str().as_bytes());
    for value in [
        metadata.dev(),
        metadata.ino(),
        metadata.size(),
        metadata.mode() as u64,
        metadata.mtime() as u64,
        metadata.mtime_nsec() as u64,
        metadata.ctime() as u64,
        metadata.ctime_nsec() as u64,
    ] {
        hash.update(value.to_le_bytes());
    }
}

fn scan(hash: &mut Sha256, path: &Path) -> io::Result<()> {
    let entry = path.symlink_metadata()?;
    let metadata = path.metadata()?;
    if metadata.is_file() {
        stamp(hash, path, &metadata);
    } else if metadata.is_dir() && !entry.is_symlink() {
        let mut children = fs::read_dir(path)?
            .map(|e| e.map(|e| e.path()))
            .collect::<io::Result<Vec<_>>>()?;
        children.sort_unstable();
        for child in children {
            scan(hash, &child)?;
        }
    } else {
        return Err(ErrorKind::Unsupported.into());
    }
    Ok(())
}

fn sdk_inputs(sdk: &Path) -> io::Result<Hash> {
    let mut hash = Sha256::new();
    // Include the library search directories as installed, including extra
    // libraries or replaced symlink targets that could change resolution.
    let mut root_libs = Vec::new();
    for entry in fs::read_dir(sdk)? {
        let entry = entry?;
        if entry.file_name().as_bytes().starts_with(b"lib") {
            root_libs.push(entry.path());
        }
    }
    root_libs.sort_unstable();
    for file in root_libs {
        scan(&mut hash, &file)?;
    }
    let visual = sdk.join("lantern-engine");
    if visual.try_exists()? {
        scan(&mut hash, &visual)?;
    }
    for name in [
        "rustv1",
        "sdk.version",
        "packages",
        "stdlib-deps",
        "backend/bin",
        "backend/lib",
        "backend/native",
        "backend/runtime",
        "backend/rustv-linker",
    ] {
        scan(&mut hash, &sdk.join(name))?;
    }
    Ok(hash.finalize().into())
}

pub struct BuildKey {
    sdk: PathBuf,
    sdk_hash: Hash,
    key: Hash,
}

// Output aliases and special files retain the underlying linker's semantics.
pub fn replaceable_output(path: &Path) -> bool {
    match path.symlink_metadata() {
        Ok(meta) => meta.is_file() && meta.nlink() == 1,
        Err(err) => err.kind() == ErrorKind::NotFound,
    }
}

impl BuildKey {
    pub fn capture(
        sources: &[(&Path, String)], output: &Path, optimize: bool, assets: &super::assets::Assets,
    ) -> Option<Self> {
        if env::var_os("RUSTV_FORCE_REBUILD").is_some()
            || env::var_os("RUSTV_INCREMENTAL_DIR").is_some()
        {
            return None;
        }
        let driver = super::driver_path().ok()?;
        let sdk = driver.parent()?.to_owned();
        if !sdk.join("backend").is_dir() {
            return None;
        }
        if !replaceable_output(output) {
            return None;
        }
        let mut hash = Sha256::new();
        field(&mut hash, b"RustV bundled build v1");
        field(&mut hash, &[u8::from(optimize)]);
        stamp(&mut hash, &driver, &fs::metadata("/proc/self/exe").ok()?);
        field(&mut hash, env::current_dir().ok()?.as_os_str().as_bytes());
        field(&mut hash, output.as_os_str().as_bytes());
        field(
            &mut hash,
            &std::thread::available_parallelism()
                .ok()?
                .get()
                .to_le_bytes(),
        );
        let status = fs::read_to_string("/proc/self/status").ok()?;
        field(
            &mut hash,
            status
                .lines()
                .find(|line| line.starts_with("Umask:"))?
                .as_bytes(),
        );
        let mut vars: Vec<_> = env::vars_os().collect();
        vars.sort_unstable();
        hash.update((vars.len() as u64).to_le_bytes());
        for (k, v) in vars {
            // User-selected backends, instrumentation and loader overrides can
            // have additional file inputs or observable compiler side effects.
            let name = k.as_bytes();
            if [
                b"LD_".as_slice(),
                b"LLD_",
                b"RUSTC_",
                b"LLVM_",
                b"LIBRARY_PATH",
                b"COMPILER_PATH",
                b"GCC_EXEC_PREFIX",
                b"GLIBC_TUNABLES",
            ]
            .iter()
            .any(|prefix| name.starts_with(prefix))
            {
                return None;
            }
            field(&mut hash, name);
            field(&mut hash, v.as_bytes());
        }
        hash.update((sources.len() as u64).to_le_bytes());
        for (path, source) in sources {
            field(&mut hash, path.as_os_str().as_bytes());
            field(&mut hash, source.as_bytes());
        }
        if !assets.is_empty() {
            field(&mut hash, b"RustV embedded files v1");
            for (file, data) in assets.inputs() {
                field(&mut hash, file.as_os_str().as_bytes());
                field(&mut hash, data);
            }
        }
        let sdk_hash = sdk_inputs(&sdk).ok()?;
        hash.update(sdk_hash);
        Some(Self {
            sdk,
            sdk_hash,
            key: hash.finalize().into(),
        })
    }

    fn receipt(&self, file: &mut File) -> io::Result<[u8; 64]> {
        let mut hash = Sha256::new();
        hash.update(file.metadata()?.mode().to_le_bytes());
        io::copy(file, &mut hash)?;
        let mut receipt = [0; 64];
        receipt[..32].copy_from_slice(&self.key);
        receipt[32..].copy_from_slice(&hash.finalize());
        Ok(receipt)
    }

    pub fn matches(&self, path: &Path) -> bool {
        let Ok(mut file) = OpenOptions::new()
            .read(true)
            .custom_flags((OFlags::NOFOLLOW | OFlags::NONBLOCK).bits() as i32)
            .open(path)
        else {
            return false;
        };
        let mut saved = [0; 64];
        if fgetxattr(&file, ATTRIBUTE, &mut saved[..]) != Ok(saved.len()) || saved[..32] != self.key
        {
            return false;
        }
        let Ok(start) = file.metadata() else {
            return false;
        };
        if !start.is_file() || self.receipt(&mut file).ok() != Some(saved) {
            return false;
        }
        path.symlink_metadata().is_ok_and(|end| {
            start.dev() == end.dev()
                && start.ino() == end.ino()
                && start.ctime() == end.ctime()
                && start.ctime_nsec() == end.ctime_nsec()
        })
    }

    pub fn record(&self, staged: &Path) -> io::Result<()> {
        if sdk_inputs(&self.sdk)? == self.sdk_hash {
            let mut file = File::open(staged)?;
            let value = self.receipt(&mut file)?;
            fsetxattr(&file, ATTRIBUTE, &value, XattrFlags::empty())?;
        }
        Ok(())
    }
}
