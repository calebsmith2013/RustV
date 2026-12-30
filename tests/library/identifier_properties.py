# SPDX-License-Identifier: GPL-3.0-only
"""Compare both identifier properties with the bootstrap importer on every scalar."""
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parents[2]
BUILD = ROOT / "build"
LOCK = ROOT / "tools/rust-import/Cargo.lock"


def reference(lock):
    packages = tomllib.loads(lock.read_text(encoding="utf-8"))["package"]
    pin, = (p for p in packages if p["name"] == "unicode-ident" and "source" in p)
    return pin


def check(work):
    # The importer keeps its separate, registry-pinned bootstrap dependency.
    # Do not let either SDK's workspace patches apply to the reference.
    pin = reference(LOCK)
    shutil.copyfile(LOCK, work / "Cargo.lock")
    (work / "Cargo.toml").write_text(f"""
[workspace]
[package]
name = "identifier_properties"
version = "0.0.0"
edition = "2021"
publish = false
[[bin]]
name = "compare"
path = "compare.rs"
[dependencies]
old = {{ package = "unicode-ident", version = "={pin['version']}" }}
new = {{ package = "unicode-ident", path = "{(ROOT / 'stdlib/identifier').as_posix()}" }}
""", encoding="utf-8")
    (work / "compare.rs").write_text("""
fn main() {
    assert_eq!(new::UNICODE_VERSION, old::UNICODE_VERSION);
    let mut count = 0;
    for ch in (0..=0x10ffff).filter_map(char::from_u32) {
        let actual = (new::is_xid_start(ch), new::is_xid_continue(ch));
        let expected = (old::is_xid_start(ch), old::is_xid_continue(ch));
        assert_eq!(actual, expected, "scalar U+{:04X}", ch as u32);
        count += 1;
    }
    assert_eq!(count, 1_112_064);
    println!("Matched both Unicode identifier properties on {count} scalars");
}
""", encoding="utf-8")
    env = dict(os.environ, RUSTV_CORE_DIR=str(BUILD))
    subprocess.run(["cargo", "run", "--quiet", "--offline", "--config", BUILD / "vendor.toml",
                    "--target-dir", work / "target"], cwd=work, env=env, check=True, timeout=240)
    assert reference(work / "Cargo.lock") == pin


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(dir=BUILD) as temporary:
        check(Path(temporary))
