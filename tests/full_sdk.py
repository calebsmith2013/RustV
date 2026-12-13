"""Qualify the full Linux SDK exactly as distributed."""

import hashlib
from pathlib import Path
import os
import subprocess
import sys
import tarfile
import tempfile

archive = Path(sys.argv[1]).resolve()
tests = Path(__file__).resolve().parent

# Check the archive itself. An unprivileged extraction can silently ignore
# container file capabilities even when the package still carries them.
with tarfile.open(archive, "r|gz") as package:
    for member in package:
        if member.name.startswith("engines/"):
            assert not member.isdev() and not member.mode & 0o6000, member.name
            assert not any(key.startswith("SCHILY.xattr.") for key in member.pax_headers), member.name
            assert member.pax_headers.get("hdrcharset") != "BINARY", member.name

with tempfile.TemporaryDirectory(prefix="rustv-sdk-release-") as temp:
    sdk = Path(temp)
    subprocess.run(["tar", "-xzf", archive, "-C", sdk], check=True)
    # Long paths and non-ASCII names from the image must also stay under engines/.
    engine_roots = {entry.name for entry in (sdk / "engines").iterdir()}
    misplaced = {entry.name for entry in sdk.iterdir()} & engine_roots
    assert not misplaced, f"Engine paths extracted at the SDK root: {sorted(misplaced)}"
    assert (sdk / "LICENSE").read_bytes() == (tests.parent / "LICENSE").read_bytes()
    sources = tests.parent / "ports/gitbox"
    shipped = sdk / "ports/gitbox"
    expected = {p.relative_to(sources) for p in sources.rglob("*")
                if p.is_file() and not {"target", "__pycache__", ".rustv"}.intersection(p.relative_to(sources).parts)}
    installed = {p.relative_to(shipped) for p in shipped.rglob("*") if p.is_file()}
    assert installed == expected, (installed - expected, expected - installed)
    for name in sorted(expected):
        assert (shipped / name).read_bytes() == (sources / name).read_bytes(), name
    package_inputs = sorted([shipped / "training_text.rv", *shipped.glob("storage/*.rv"),
                             *shipped.glob("storage/*.rs")])
    checksums = "".join(f"{hashlib.sha256(path.read_bytes()).hexdigest()}  {path.relative_to(shipped)}\n"
                        for path in package_inputs)
    assert (sdk / "packages/gitbox_storage.sha256").read_text() == checksums
    version = (sdk / "VERSION").read_text().strip()
    assert version == (tests.parent / "VERSION").read_text().strip()
    assert subprocess.check_output([sdk / "rustv1", "--version"], text=True) == f"rustv {version}\n"
    subprocess.run([sys.executable, tests / "linux_sdk.py", sdk], check=True)
    subprocess.run([sys.executable, tests / "build_reuse.py", sdk], check=True)
    subprocess.run([sys.executable, tests / "assets.py", sdk / "rustv1"], check=True)
    binary = sdk / "gitbox"
    subprocess.run(
        [
            sdk / "rustv1",
            "build",
            *sorted((sdk / "ports/gitbox").glob("*.rv")),
            "-o",
            binary,
        ],
        check=True,
        env={"PATH": "", "HOME": temp},
    )
    export = sdk / "research-export"
    sources = sdk / "ports/gitbox"
    subprocess.run(
        [
            sdk / "rustv1",
            "build",
            sources / "examples/research_export.rv",
            *(
                sources / name
                for name in (
                    "archive.rv",
                    "archive_policy.rv",
                    "dataset.rv",
                    "document_failure.rv",
                    "imported_export.rv",
                    "research.rv",
                    "training_text.rv",
                    "filtered_receipt.rv",
                )
            ),
            "-o",
            export,
        ],
        check=True,
        env={"HOME": temp, "PATH": ""},
    )
    gui = sdk / "gitbox-gtk"
    subprocess.run(
        [sdk / "rustv1", "build", *sorted((sources / "gui").glob("*.rv")),
         sources / "desktop_shared.rv", "-o", gui],
        check=True, env={"PATH": "", "HOME": temp},
    )
    for name, args in [
        ("gitbox_gui.py", [gui, sdk]),
        ("git_fetch_update.py", [sdk / "rustv1", sdk]),
        ("rust_import.py", [sdk / "rustv-import", sdk / "rustv1"]),
        ("rust_import_paths.py", [sdk / "rustv-import", sdk / "rustv1"]),
        ("rust_import_control.py", [sdk / "rustv-import", sdk / "rustv1"]),
        ("rust_import_records.py", [sdk / "rustv-import", sdk / "rustv1"]),
        ("rust_import_bytes.py", [sdk / "rustv-import", sdk / "rustv1"]),
        ("gitbox_export_api.py", [export]),
        ("gitbox.py", [binary]),
        ("gitbox_dataset.py", [binary]),
        ("gitbox_binary.py", [binary]),
        ("gitbox_receipts.py", [binary]),
        ("gitbox_retirement.py", [binary]),
        ("gitbox_prune.py", [binary]),
        ("gitbox_cli.py", [binary]),
        *((suite.name, [binary]) for suite in sorted(tests.glob("gitbox_mcp_*.py"))),
        ("gitbox_pagination.py", [binary]),
        ("gitbox_discovery.py", [binary]),
        ("gitbox_metadata.py", [binary]),
        ("gitbox_shard_recovery.py", [binary]),
        ("gitbox_desktop.py", [binary, sdk, "--isolated"]),
        ("gitbox_admin.py", [binary]),
        ("gitbox_engines.py", [binary, sdk]),
        ("gitbox_head_probe.py", [binary]),
        ("gitbox_resume.py", [binary]),
        ("gitbox_sync.py", [binary, sdk]),
        ("gitbox_ssh_lfs.py", ["--candidate", binary, "--sdk", sdk]),
        ("gitbox_ssh_lfs.py", ["--candidate", binary, "--sdk", sdk, "--pure-ssh"]),
        ("gitbox_ssh_lfs.py", ["--candidate", binary, "--sdk", sdk, "--pure-ssh", "--identity-file"]),
        ("gitbox_public_transport.py", [binary, "--sdk", sdk]),
    ]:
        print(f"Checking {name}", flush=True)
        subprocess.run([sys.executable, tests / name, *args], check=True,
                       env={**os.environ, "RUSTV_SDK": str(sdk)})
