# SPDX-License-Identifier: GPL-3.0-only
"""Check a moved Studio SDK worker without a compiler toolchain."""
from pathlib import Path
import json
import shutil
import subprocess
import sys
import tempfile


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
                names=["http.Request", "webapp.query"]))),
        ]
        stdin = "".join(json.dumps(dict(jsonrpc="2.0", **call)) + "\n" for call in calls)

        def run(*args):
            return subprocess.run([moved / "rustv1", "mcp", "--stdio", *args], input=stdin, env=env,
                                  cwd=project, capture_output=True, text=True, timeout=30)

        for scoped in (False, True):
            response = run("--project", project) if scoped else run("--no-project")
            assert not response.returncode, response.stderr
            assert "private-value" not in response.stdout
            rows = [json.loads(line) for line in response.stdout.splitlines()]
            assert [row["id"] for row in rows] == [1, 2, 3]
            tools = [tool["name"] for tool in rows[1]["result"]["tools"]]
            assert ("project_environment" in tools) == scoped
            entries = rows[2]["result"]["structuredContent"]["matches"]
            assert [hit["name"] for hit in entries] == ["http.Request", "webapp.query"]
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
