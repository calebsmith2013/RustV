// SPDX-License-Identifier: GPL-3.0-only
//! Keep bundle inputs pinned from validation through their final copy.
use std::fs::{File, Metadata, Permissions};
use std::io::{self, Read, Write};
use std::path::Path;

pub(crate) struct RegularInput {
    pub file: File,
    pub size: u64,
    permissions: Permissions,
}

#[cfg(unix)]
fn sample_flags() -> io::Result<i32> {
    // Match core/fs/unix_open.rv. O_NOFOLLOW rejects a swapped final link;
    // O_NONBLOCK keeps a swapped FIFO from hanging the compiler in open.
    let bits = match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux" | "android" | "l4re", "arm" | "aarch64" | "m68k" | "powerpc" | "powerpc64") => (0x8000, 0x800),
        ("linux" | "android" | "l4re", "mips" | "mips64" | "mips32r6" | "mips64r6") => (0x20000, 0x80),
        ("linux" | "android" | "l4re", "sparc" | "sparc64") => (0x20000, 0x4000),
        ("linux" | "android" | "l4re", "x86" | "x86_64" | "riscv32" | "riscv64" | "loongarch64" | "s390x" | "csky" | "hexagon") => (0x20000, 0x800),
        ("macos" | "ios" | "watchos" | "tvos" | "visionos" | "freebsd" | "netbsd" | "openbsd" | "dragonfly", _) => (0x100, 4),
        ("solaris" | "illumos", _) => (0x20000, 0x80),
        ("aix", _) => (0x1000000, 4),
        ("haiku", _) => (0x80000, 0x80),
        ("hurd", _) => (0x100000, 8),
        ("nto", _) => (0x1000, 0x80),
        ("redox", _) => (0x80000000_u32 as i32, 0x40000),
        ("fuchsia", _) => (0x80, 0x10),
        ("emscripten", _) => (0x20000, 0x800),
        ("rtems" | "vita", _) => (0x100000, 0x40000),
        _ => return Err(io::ErrorKind::Unsupported.into()),
    };
    Ok(bits.0 | bits.1)
}

fn open_file(path: &Path) -> io::Result<File> {
    let mut options = File::options();
    options.read(true);
    #[cfg(unix)] {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(sample_flags()?);
    }
    #[cfg(windows)] {
        use std::os::windows::fs::OpenOptionsExt;
        // Open the final reparse point itself so metadata can reject it.
        options.custom_flags(0x0020_0000);
    }
    options.open(path)
}

fn regular(info: &Metadata) -> bool {
    if !info.is_file() || info.len() > 512 << 20 { return false; }
    #[cfg(windows)] {
        use std::os::windows::fs::MetadataExt;
        if info.file_attributes() & 0x400 != 0 { return false; }
    }
    true
}

impl RegularInput {
    pub fn open(path: &Path) -> io::Result<Self> {
        let file = open_file(path)?;
        Self::from_file(file)
    }

    pub fn from_file(file: File) -> io::Result<Self> {
        let info = file.metadata()?;
        if !regular(&info) {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "expected a regular file up to 512 MiB"));
        }
        Ok(Self { file, size: info.len(), permissions: info.permissions() })
    }

    // The private copy preserves executable bits and rejects a file that
    // grows or shrinks after its open handle was inspected.
    pub fn copy_to(mut self, destination: &Path) -> io::Result<u64> {
        let mut output = File::create_new(destination)?;
        let copied = io::copy(&mut (&mut self.file).take(self.size + 1), &mut output)?;
        if copied != self.size {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "input changed during packaging"));
        }
        output.flush()?;
        output.set_permissions(self.permissions)?;
        Ok(copied)
    }
}

#[cfg(test)]
mod tests {
    use super::RegularInput;
    use std::{fs, io, path::Path};

    #[cfg(unix)]
    #[test]
    fn a_replaced_name_cannot_redirect_an_open_input() -> io::Result<()> {
        use std::os::unix::fs::symlink;
        let folder = std::env::temp_dir().join(format!("rustv-bundle-input-{}", std::process::id()));
        fs::create_dir(&folder)?;
        let result = (|| {
            let input = folder.join("asset");
            let private = folder.join("private");
            let output = folder.join("copy");
            fs::write(&input, b"public")?;
            fs::write(&private, b"secret")?;
            let pinned = RegularInput::open(&input)?;
            fs::remove_file(&input)?;
            symlink(&private, &input)?;
            assert!(RegularInput::open(&input).is_err());
            pinned.copy_to(&output)?;
            assert_eq!(fs::read(&output)?, b"public");
            Ok::<(), io::Error>(())
        })();
        fs::remove_dir_all(&folder)?;
        result
    }

    #[cfg(unix)]
    #[test]
    fn fifo_open_does_not_wait_for_a_writer() -> io::Result<()> {
        let folder = std::env::temp_dir().join(format!("rustv-bundle-fifo-{}", std::process::id()));
        fs::create_dir(&folder)?;
        let pipe = folder.join("pipe");
        let status = std::process::Command::new("mkfifo").arg(&pipe).status()?;
        assert!(status.success());
        let result = RegularInput::open(&pipe);
        fs::remove_dir_all(&folder)?;
        assert!(result.is_err());
        Ok(())
    }

    #[test]
    fn rejects_directory() -> io::Result<()> {
        assert!(RegularInput::open(Path::new(".")).is_err());
        Ok(())
    }
}
