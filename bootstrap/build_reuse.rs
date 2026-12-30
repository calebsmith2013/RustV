// Freshness for executables built with the bundled Linux backend. The receipt
// lives on the executable inode and is published with it in one rename.
use crate::sdk_digest::Sha256;
use super::scanner::{self, rv_ReceiptEntry as Entry, RvList};
use rustv_sys::attributes;
use std::env;
use std::ffi::OsStr;
use std::fs::{self, File, Metadata, OpenOptions};
use std::io::{self, ErrorKind};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[allow(unused, nonstandard_style)]
mod flags {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/unix_open.rs"));
}

const ATTRIBUTE: &std::ffi::CStr = c"user.rustv.build.v1";
type Hash = [u8; 32];

fn field(hash: &mut Sha256, data: &[u8]) {
    hash.update((data.len() as u64).to_le_bytes());
    hash.update(data);
}

fn entry(metadata: &Metadata, link: bool) -> Entry {
    Entry {
        p_regular: metadata.is_file(),
        p_directory: metadata.is_dir(),
        p_link: link,
        p_device: metadata.dev(),
        p_inode: metadata.ino(),
        p_size: metadata.size(),
        p_mode: metadata.mode() as u64,
        p_modified: metadata.mtime() as u64,
        p_modified_ns: metadata.mtime_nsec() as u64,
        p_changed: metadata.ctime() as u64,
        p_changed_ns: metadata.ctime_nsec() as u64,
    }
}

fn stamp(hash: &mut Sha256, path: &[u8], values: RvList<u64>) {
    field(hash, path);
    for value in values.into_vec() {
        hash.update(value.to_le_bytes());
    }
}

fn sdk_inputs(sdk: &Path) -> Option<Hash> {
    let mut hash = Sha256::new();
    let mut names = Vec::new();
    for item in fs::read_dir(sdk).ok()? {
        names.push(Arc::from(item.ok()?.file_name().as_bytes()));
    }
    let mut roots = Vec::new();
    for name in scanner::rv_receipt_libraries(RvList::new(names)).into_vec() {
        roots.push(Arc::from(sdk.join(OsStr::from_bytes(&name)).as_os_str().as_bytes()));
    }
    let visual = sdk.join("lantern-engine").try_exists().ok()?;
    for name in scanner::rv_receipt_sdk(visual).into_vec() {
        roots.push(Arc::from(sdk.join(name).as_os_str().as_bytes()));
    }
    scanner::rv_receipt_tree(
        RvList::new(roots),
        |name| {
            let path = Path::new(OsStr::from_bytes(&name));
            let link = path.symlink_metadata().ok()?.is_symlink();
            Some(entry(&path.metadata().ok()?, link))
        },
        |name| {
            let mut paths = Vec::new();
            for item in fs::read_dir(OsStr::from_bytes(&name)).ok()? {
                paths.push(Arc::from(item.ok()?.path().as_os_str().as_bytes()));
            }
            Some(RvList::new(paths))
        },
        |name, values| stamp(&mut hash, &name, values),
    )?;
    Some(hash.into_bytes())
}

pub struct BuildKey {
    sdk: PathBuf,
    sdk_hash: Hash,
    key: Hash,
}

// Output aliases and special files retain the underlying linker's semantics.
pub fn replaceable_output(path: &Path) -> bool {
    match path.symlink_metadata() {
        Ok(meta) => super::scanner::rv_reusable_output(Some((meta.is_file(), meta.nlink())), false),
        Err(err) => super::scanner::rv_reusable_output(None, err.kind() == ErrorKind::NotFound),
    }
}

impl BuildKey {
    pub fn capture(
        sources: &[(&Path, String)], output: &Path, optimize: bool, assets: &super::assets::Assets,
    ) -> Option<Self> {
        use super::scanner::rv_ReceiptPart as Part;
        let driver = super::driver_path().ok()?;
        let sdk = driver.parent()?.to_owned();
        if !sdk.join("backend").is_dir() {
            return None;
        }
        if !replaceable_output(output) {
            return None;
        }
        let mut hash = Sha256::new();
        let mut vars: Vec<_> = env::vars_os().collect();
        vars.sort_unstable();
        let inputs: Vec<_> = assets.inputs().collect();
        super::scanner::rv_receipt_fields(
            optimize, vars.len() as u64, sources.len() as u64, inputs.len() as u64,
            // Only the ASCII prefix check uses a lossy conversion. The receipt
            // still uses original environment, path and asset bytes.
            |i| vars[i as usize].0.to_string_lossy().into_owned(),
            |part| {
                match part {
                    Part::v_Label(value) => field(&mut hash, value.as_bytes()),
                    Part::v_Optimization(level) => field(&mut hash, &[u8::from(level)]),
                    Part::v_Executable => {
                        let file = entry(&fs::metadata("/proc/self/exe").ok()?, false);
                        stamp(&mut hash, driver.as_os_str().as_bytes(), scanner::rv_receipt_stamp(file));
                    }
                    Part::v_Working => field(&mut hash, env::current_dir().ok()?.as_os_str().as_bytes()),
                    Part::v_Output => field(&mut hash, output.as_os_str().as_bytes()),
                    Part::v_Jobs => field(&mut hash, &std::thread::available_parallelism().ok()?.get().to_le_bytes()),
                    Part::v_Mask => {
                        let status = fs::read_to_string("/proc/self/status").ok()?;
                        field(&mut hash, status.lines().find(|s| s.starts_with("Umask:"))?.as_bytes());
                    }
                    Part::v_Count(count) => hash.update(count.to_le_bytes()),
                    Part::v_Variable(i) => {
                        let (name, value) = &vars[i as usize];
                        field(&mut hash, name.as_bytes());
                        field(&mut hash, value.as_bytes());
                    }
                    Part::v_Source(i) => {
                        let (path, source) = &sources[i as usize];
                        field(&mut hash, path.as_os_str().as_bytes());
                        field(&mut hash, source.as_bytes());
                    }
                    Part::v_Asset(i) => {
                        let (path, data) = inputs[i as usize];
                        field(&mut hash, path.as_os_str().as_bytes());
                        field(&mut hash, data);
                    }
                }
                Some(())
            },
        )?;
        let sdk_hash = sdk_inputs(&sdk)?;
        hash.update(sdk_hash);
        Some(Self {
            sdk,
            sdk_hash,
            key: hash.into_bytes(),
        })
    }

    fn receipt(&self, file: &mut File) -> io::Result<[u8; 64]> {
        let mut hash = Sha256::new();
        hash.update(file.metadata()?.mode().to_le_bytes());
        io::copy(file, &mut hash)?;
        let mut receipt = [0; 64];
        receipt[..32].copy_from_slice(&self.key);
        receipt[32..].copy_from_slice(&hash.into_bytes());
        Ok(receipt)
    }

    pub fn matches(&self, path: &Path) -> bool {
        let Some(bits) = flags::rv__unix_sample_flags("linux".into(), env::consts::ARCH.into()) else {
            return false;
        };
        let Ok(mut file) = OpenOptions::new().read(true).custom_flags(bits as i32).open(path) else {
            return false;
        };
        let mut saved = [0; 64];
        let length = attributes::read(&file, ATTRIBUTE, &mut saved).unwrap_or(0);
        let Ok(start) = file.metadata() else {
            return false;
        };
        let identity = |m: &Metadata| (m.dev(), m.ino(), m.ctime() as u64, m.ctime_nsec() as u64);
        super::scanner::rv_reuse_executable(
            length as u64,
            saved[..32] == self.key,
            start.is_file(),
            identity(&start),
            || self.receipt(&mut file).ok() == Some(saved),
            || path.symlink_metadata().ok().map(|end| identity(&end)),
        )
    }

    pub fn record(&self, staged: &Path) -> io::Result<()> {
        if sdk_inputs(&self.sdk) == Some(self.sdk_hash) {
            let mut file = File::open(staged)?;
            let value = self.receipt(&mut file)?;
            attributes::write(&file, ATTRIBUTE, &value)?;
        }
        Ok(())
    }
}
