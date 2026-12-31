# SPDX-License-Identifier: GPL-3.0-only
"""Check a moved Studio SDK worker without a compiler toolchain."""
from pathlib import Path
import json
import os
import shutil
import subprocess
import sys
import tempfile


def enum_batches():
    """Look up every fieldless SDK enum in the same session as a normal request."""
    catalog = Path(__file__).resolve().parents[2] / "bootstrap" / "lsp" / "catalog.api"
    enums = {}
    for line in catalog.read_text().splitlines():
        if line.startswith("enum\t"):
            _, name, *variants = line.split("\t")
            enums[name] = variants
    assert "webapp.Status" in enums
    names = list(enums)
    calls = [dict(id=4+i, method="tools/call", params=dict(name="rustv_api", arguments=dict(names=names[n:n+8])))
             for i, n in enumerate(range(0, len(names), 8))]
    return enums, calls


def check_examples(enums, responses, moved, project, env):
    """Check the actual import and match code returned to an SDK client."""
    results = [hit for row in responses for hit in row["result"]["structuredContent"]["matches"]]
    assert [hit["name"] for hit in results] == list(enums)
    imports = sorted({hit["importLine"] for hit in results})
    functions = []
    for i, hit in enumerate(results):
        name, example = hit["name"], hit["example"]
        assert example.startswith(f"fn label({name} value)")
        for variant in enums[name]:
            assert f"{name}::{variant} {{" in example
        functions.append(example.replace("fn label(", f"fn label_{i}(", 1))
    source = project / "examples.rv"
    source.write_text("\n".join(imports + functions) + "\n")
    result = subprocess.run([moved / "rustv1", "check", "--fast", "--lib", source], env=env, cwd=project,
                            capture_output=True, text=True, timeout=30)
    assert not result.returncode, result.stderr


def verify_worker(kit):
    with tempfile.TemporaryDirectory() as directory:
        root = Path(directory)
        moved = root / "Moved SDK"
        moved.mkdir()
        for name in ("rustv1", "rustv-mcp", "rustv-mcp.sha256"):
            shutil.copy2(kit / name, moved / name)
        project = root / "Sample project"
        project.mkdir()
        (project / "RustV.toml").write_text('[package]\nname = "example"\n')
        (project / "main.rv").write_text("fn main() {}\n")
        (project / ".env").write_text("STUDIO_TEST=private-value\n")
        env = {"HOME": str(root), "TMPDIR": str(root), "PATH": str(moved)}
        calls = [
            dict(id=1, method="initialize", params=dict(protocolVersion="2025-11-25", capabilities={},
                                                       clientInfo=dict(name="probe", version="1"))),
            dict(method="notifications/initialized"),
            dict(id=2, method="tools/list"),
            dict(id=3, method="tools/call", params=dict(name="rustv_api", arguments=dict(
                names=["http.Request", "webapp.query", "http.listen_tls", "bigdecimal.Rounding"]))),
        ]
        enums, examples = enum_batches()
        calls.extend(examples)
        stdin = "".join(json.dumps(dict(jsonrpc="2.0", **call)) + "\n" for call in calls)

        def run(*args):
            return subprocess.run([moved / "rustv1", "mcp", "--stdio", *args], input=stdin, env=env,
                                  cwd=project, capture_output=True, text=True, timeout=30)

        for scoped in (False, True):
            response = run("--project", project) if scoped else run("--no-project")
            assert not response.returncode, response.stderr
            assert "private-value" not in response.stdout
            rows = [json.loads(line) for line in response.stdout.splitlines()]
            assert [row["id"] for row in rows] == [call["id"] for call in calls if "id" in call]
            tools = [tool["name"] for tool in rows[1]["result"]["tools"]]
            assert ("project_environment" in tools) == scoped
            entries = rows[2]["result"]["structuredContent"]["matches"]
            assert [hit["name"] for hit in entries] == calls[3]["params"]["arguments"]["names"]
            assert all("unavailable" not in hit for hit in entries)
            if not scoped:
                check_examples(enums, rows[3:], moved, project, env)
        # The same worker must reflect the current compiler's installed
        # profile for both a missing module and a blocked member.
        modules = moved / "standalone.modules"
        modules.write_text("http\nwebapp\n")
        response = run("--no-project")
        assert not response.returncode, response.stderr
        assert str(root) not in response.stdout
        entries = json.loads(response.stdout.splitlines()[2])["result"]["structuredContent"]["matches"]
        assert all("unavailable" not in hit for hit in entries[:2])
        assert "http.listen_tls is unavailable" in entries[2]["unavailable"]
        warning = entries[3]["unavailable"]
        assert "std bigdecimal is unavailable" in warning
        probe = project / "probe.rv"
        probe.write_text("use std bigdecimal;\nfn main() {}\n")
        result = subprocess.run([moved / "rustv1", "check", "--fast", "--for", "installed", probe],
                                cwd=project, env=env, capture_output=True, text=True, timeout=30)
        assert result.returncode and warning in result.stderr, result.stderr
        modules.unlink()
        # A broken output stream is a regular diagnostic, including for help.
        for command in ("env", "mcp"):
            read_fd, write_fd = os.pipe()
            os.close(read_fd)
            try:
                result = subprocess.run([moved / "rustv1", command, "--project", "--help"],
                                        env=env, cwd=project, stdout=write_fd, stderr=subprocess.PIPE,
                                        text=True, timeout=30)
            finally:
                os.close(write_fd)
            assert result.returncode == 1 and result.stderr and "panic" not in result.stderr
        for flags in [("--stdio",), ("--no-project", "--project", project), ("--project",)]:
            bad = run(*flags)
            assert bad.returncode and not bad.stdout and "panic" not in bad.stderr
        if sys.platform == "linux":
            # The worker must start in the actual directory, including paths
            # whose OS spelling cannot round-trip through a Unicode string.
            raw = root / os.fsdecode(b"sdk-\xff")
            shutil.copytree(project, raw)
            response = run("--project", raw)
            assert not response.returncode, response.stderr
            assert "private-value" not in response.stdout
            tools = json.loads(response.stdout.splitlines()[1])["result"]["tools"]
            assert "project_environment" in [tool["name"] for tool in tools]
        # There are no libraries or Rust compiler in the isolated copy.
        # Falling back to embedded sources must fail before serving data.
        receipt = moved / "rustv-mcp.sha256"
        original = receipt.read_bytes()
        receipt.write_bytes(b"0" * 64 + original[64:])
        stale = run("--no-project")
        assert stale.returncode and not stale.stdout
        receipt.write_bytes(original)
        with (moved / "rustv-mcp").open("ab") as out:
            out.write(b"x")
        changed = run("--no-project")
        assert changed.returncode and not changed.stdout
    print("Relocated SDK-only and project MCP sessions passed. Rejected stale and incomplete worker pairs.")


if __name__ == "__main__":
    verify_worker(Path(sys.argv[1]))
