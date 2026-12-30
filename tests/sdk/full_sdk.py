"""Qualify the full Linux SDK exactly as distributed."""

import hashlib
from pathlib import Path
import os
import subprocess
import sys
import tarfile
import tempfile

archive = Path(sys.argv[1]).resolve()
tests = Path(__file__).resolve().parents[1]
mcp_suites = sorted(tests.glob("gitbox/mcp/gitbox_mcp_*.py"))
if not mcp_suites:
    raise SystemExit("No Gitbox MCP suites under tests/gitbox/mcp/")

# Check the archive itself. An unprivileged extraction can silently ignore
# container file capabilities even when the package still carries them.
with tarfile.open(archive, "r|gz") as package:
    for member in package:
        if member.name.startswith("engines/"):
            assert member.name.rstrip("/") not in {"engines/usr/bin/pdfdetach", "engines/bin/pdfdetach"}, member.name
            assert not member.isdev() and not member.mode & 0o6000, member.name
            assert not any(key.startswith("SCHILY.xattr.") for key in member.pax_headers), member.name
            assert member.pax_headers.get("hdrcharset") != "BINARY", member.name

with tempfile.TemporaryDirectory(prefix="rustv-sdk-release-") as temp:
    sdk = Path(temp)
    subprocess.run(["tar", "-xzf", archive, "-C", sdk], check=True)
    assert (sdk / "engines/usr/bin/pdftotext").is_file()
    for name in ("rustv-lfs", "rustv-lfs-ssh", "rustv-desktop"):
        helper = sdk / "engines/usr/bin" / name
        assert helper.is_file() and os.access(helper, os.X_OK)
        assert helper.read_bytes() == (tests.parent / "build" / name).read_bytes()
    assert not (sdk / "engines/usr/bin/pdfdetach").exists()
    assert not (sdk / "engines/bin/pdfdetach").exists()
    # Long paths and non-ASCII names from the image must also stay under engines/.
    engine_roots = {entry.name for entry in (sdk / "engines").iterdir()}
    misplaced = {entry.name for entry in sdk.iterdir()} & engine_roots
    assert not misplaced, f"Engine paths extracted at the SDK root: {sorted(misplaced)}"
    for name in ("LICENSE", "RUNTIME-EXCEPTION.md", "CREDITS.md"):
        assert (sdk / name).read_bytes() == (tests.parent / name).read_bytes()
    sources = tests.parent / "ports/gitbox"
    shipped = sdk / "ports/gitbox"
    expected = {p.relative_to(sources) for p in sources.rglob("*")
                if p.is_file() and not {"target", "__pycache__", ".rustv"}.intersection(p.relative_to(sources).parts)}
    installed = {p.relative_to(shipped) for p in shipped.rglob("*") if p.is_file()}
    assert installed == expected, (installed - expected, expected - installed)
    for name in sorted(expected):
        assert (shipped / name).read_bytes() == (sources / name).read_bytes(), name
    package_inputs = sorted([shipped / "training_text.rv", *(shipped / "storage").rglob("*.rv")])
    checksums = "".join(f"{hashlib.sha256(path.read_bytes()).hexdigest()}  {path.relative_to(shipped)}\n"
                        for path in package_inputs)
    assert (sdk / "packages/gitbox_storage.sha256").read_text() == checksums
    version = (sdk / "VERSION").read_text().strip()
    assert version == (tests.parent / "VERSION").read_text().strip()
    assert subprocess.check_output([sdk / "rustv1", "--version"], text=True) == f"rustv {version}\n"
    subprocess.run([sys.executable, tests / "sdk/linux_sdk.py", sdk], check=True)
    subprocess.run([sys.executable, tests / "compiler/build_reuse.py", sdk], check=True)
    subprocess.run([sys.executable, tests / "compiler/assets.py", sdk / "rustv1"], check=True)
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
        ("gitbox/gitbox_gui.py", [gui, sdk]),
        ("sdk/git_fetch_update.py", [sdk / "rustv1", sdk]),
        ("interop/rust_import.py", [sdk / "rustv-import", sdk / "rustv1"]),
        ("interop/rust_import_paths.py", [sdk / "rustv-import", sdk / "rustv1"]),
        ("interop/rust_import_control.py", [sdk / "rustv-import", sdk / "rustv1"]),
        ("interop/rust_import_records.py", [sdk / "rustv-import", sdk / "rustv1"]),
        ("interop/rust_import_bytes.py", [sdk / "rustv-import", sdk / "rustv1"]),
        ("gitbox/gitbox_export_api.py", [export]),
        ("gitbox/gitbox.py", [binary]),
        ("gitbox/gitbox_dataset.py", [binary]),
        ("gitbox/gitbox_binary.py", [binary]),
        ("gitbox/gitbox_receipts.py", [binary]),
        ("gitbox/gitbox_retirement.py", [binary]),
        ("gitbox/gitbox_prune.py", [binary]),
        ("gitbox/gitbox_cli.py", [binary]),
        *((suite.relative_to(tests), [binary]) for suite in mcp_suites),
        ("gitbox/gitbox_pagination.py", [binary]),
        ("gitbox/gitbox_discovery.py", [binary]),
        ("gitbox/gitbox_metadata.py", [binary]),
        ("gitbox/gitbox_shard_recovery.py", [binary]),
        ("gitbox/gitbox_desktop.py", [binary, sdk, "--isolated"]),
        ("gitbox/gitbox_admin.py", [binary]),
        ("gitbox/gitbox_engines.py", [binary, sdk]),
        ("gitbox/gitbox_head_probe.py", [binary]),
        ("gitbox/gitbox_resume.py", [binary]),
        ("gitbox/gitbox_sync.py", [binary, sdk]),
        ("gitbox/gitbox_ssh_lfs.py", ["--candidate", binary, "--sdk", sdk]),
        ("gitbox/gitbox_ssh_lfs.py", ["--candidate", binary, "--sdk", sdk, "--pure-ssh"]),
        ("gitbox/gitbox_ssh_lfs.py", ["--candidate", binary, "--sdk", sdk, "--pure-ssh", "--identity-file"]),
        ("gitbox/gitbox_public_transport.py", [binary, "--sdk", sdk]),
    ]:
        print(f"Checking {name}", flush=True)
        subprocess.run([sys.executable, tests / name, *args], check=True,
                       env={**os.environ, "RUSTV_SDK": str(sdk)})
