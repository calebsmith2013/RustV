"""Check engine source selection and notices without an engine build."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from unittest import TestCase

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
import lantern_package as package

checks = TestCase()
revision = "a" * 40


def exercise(base, license_id, use_rustv):
    tree = base / "tree"
    folder = base / "engine"
    folder.mkdir()
    (tree / "src").mkdir(parents=True)
    manifest = '[package]\nname = "lantern_engine"\n'
    if license_id:
        manifest += f'license = "{license_id}"\n'
    if use_rustv:
        manifest += "[features]\nrustv = []\n"
    (tree / "Cargo.toml").write_text(manifest)
    source = tree / "src/lib.rs"
    source.write_text("// example\n")
    before = package.source_manifest(tree)
    package.stamp(folder, tree, revision, before)
    licensed = license_id == package.GPL
    assert (folder / "LICENSE").exists() == licensed
    notice = (folder / "NOTICE").read_text()
    assert ("compiled with the rustv feature" in notice) == use_rustv
    assert ("Local development build." in notice) != licensed
    files = {}
    assert package.include_sources(files, folder, tree, "lantern") == licensed
    assert set(files) == ({"sources/lantern/Cargo.toml", "sources/lantern/src/lib.rs"} if licensed else set())
    (folder / "NOTICE").write_text("different terms\n")
    with checks.assertRaisesRegex(ValueError, "revision or license"):
        package.verify(folder, tree)
    (folder / "NOTICE").write_text(notice)
    source.write_text("// changed\n")
    with checks.assertRaisesRegex(ValueError, "changed during"):
        package.stamp(folder, tree, revision, before)
    with checks.assertRaisesRegex(ValueError, "differ"):
        package.include_sources({}, folder, tree, "lantern")
    source.unlink()
    source.symlink_to(tree / "Cargo.toml")
    with checks.assertRaisesRegex(ValueError, "unexpected"):
        package.source_manifest(tree)


if __name__ == "__main__":
    for terms in [None, "All rights reserved", "GPL-3.0-or-later", package.GPL]:
        for enabled in (False, True):
            with TemporaryDirectory() as directory:
                exercise(Path(directory), terms, enabled)
    print("Verified local and GPL engine notices, source selection and change detection")
