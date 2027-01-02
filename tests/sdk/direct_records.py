# SPDX-License-Identifier: GPL-3.0-only
"""Exercise the direct native SDK through its installed compiler and dependency list."""
from pathlib import Path
import os
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
SDK = Path(sys.argv[1]).resolve()
FILES = (SDK / "sdk-deps.list").read_text(encoding="utf-8").splitlines()
libraries = (SDK / "packages/host-libraries.txt").read_text(encoding="utf-8").splitlines()
assert libraries[0] == "records direct"
assert [line.split()[0] for line in libraries[1:]] == ["url"]
for entry in FILES:
    assert (SDK / entry).is_file(), entry
    # The standard SDK also ships source archives for optional Rust hosts.
    if entry.startswith(("stdlib-deps/", "packages/")):
        assert not Path(entry).name.startswith(("libserde", "serde")), entry
assert not list((SDK / "stdlib-deps").glob("*serde*"))
assert not list((SDK / "stdlib-deps").glob("libitoa*"))
assert not list((SDK / "stdlib-deps").glob("libmemchr*"))
assert not list((SDK / "stdlib-deps").glob("libzmij*"))
assert not any(entry.startswith("stdlib-deps/") and "tokio" in entry for entry in FILES)
assert any("libgitbox_storage.rlib" in entry for entry in FILES)
assert any(Path(entry).name == "librustv_git.rlib" for entry in FILES)
assert not any(Path(entry).name.startswith(("liblibgit2_sys", "liblibssh2_sys", "liblibz_sys", "libopenssl_sys"))
               for entry in FILES)
for file in ("libgit2.tar.xz", "libssh2.tar.xz", "zlib.h", "libgit2-worktree-mode.patch",
             "libgit2-rustv-index.patch", "libgit2-rustv-options.patch", "libgit2-rustv-zstream.patch", "libgit2-rustv-args.patch",
             "rustv_git_regex.h", "libgit2-rustv-regex.patch",
             "rustv_git_http.h", "libgit2-rustv-http.patch", "libgit2-known-hosts.patch",
             "libgit2-COPYING", "libssh2-COPYING", "NOTICE.txt", "SHA256SUMS"):
    assert (ROOT / "build/sources/git-engine" / file).is_file(), file
assert any(Path(entry).name == "librustls_pki_types.rlib" for entry in FILES)
assert not any("librustls_pki_types-" in entry for entry in FILES)
assert any(Path(entry).name == "libzeroize.rlib" for entry in FILES)
assert not any("libzeroize-" in entry for entry in FILES)
assert any(Path(entry).name == "libsubtle.rlib" for entry in FILES)
assert not any("libsubtle-" in entry for entry in FILES)
assert any(Path(entry).name == "libonce_cell.rlib" for entry in FILES)
assert not any("libonce_cell-" in entry for entry in FILES)
assert any(Path(entry).name == "libuntrusted.rlib" for entry in FILES)
assert not any("libuntrusted-" in entry for entry in FILES)
assert any(Path(entry).name == "librustv_tls.rlib" for entry in FILES)
assert not any("librustv_tls-" in entry or "librustls-" in entry for entry in FILES)
assert any(Path(entry).name == "libwebpki.rlib" for entry in FILES)
assert not any("libwebpki-" in entry for entry in FILES)
assert any(Path(entry).name == "libaws_lc_rs.rlib" for entry in FILES)
assert not any("libaws_lc_rs-" in entry for entry in FILES)
assert any(Path(entry).name == "libaws_lc_sys.rlib" for entry in FILES)
assert not any("libaws_lc_sys-" in entry for entry in FILES)
for file in ("aws-lc.tar.xz", "NOTICE.txt", "LICENSE", "LICENSE.aws-lc", "SHA256SUMS"):
    assert (ROOT / "build/sources/aws-lc" / file).is_file(), file
assert any(Path(entry).name == "librustv_sqlite.rlib" for entry in FILES)
assert not any("liblibsqlite3_sys-" in entry for entry in FILES)
assert not any("librusqlite-" in entry for entry in FILES)
driver = SDK / ("rustv.exe" if os.name == "nt" else "rustv")

with tempfile.TemporaryDirectory(dir=SDK) as temporary:
    work = Path(temporary)
    for case in ("types/typed_json", "formats/toml_records", "storage/schema_migration"):
        subprocess.run([driver, "run", ROOT / f"tests/programs/{case}.rv"],
                       cwd=work, check=True, timeout=300)
    contracts = ROOT / "tests/contracts"
    subprocess.run([driver, "test", contracts / "support.rv",
                    contracts / "stdlib/json.rv", contracts / "stdlib/json_roundtrip.rv"],
                   cwd=work, check=True, timeout=1800)
print("Native records and compressed snapshots passed without Serde")
