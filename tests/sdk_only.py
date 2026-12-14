"""Keep an entire application on the direct SDK path, including mixed inputs."""

from pathlib import Path
import subprocess
import sys
import tempfile


def exercise(compiler, work):
    output = work / "program"

    def build(*inputs):
        return subprocess.run(
            [compiler, "build", "--sdk-only", *inputs, "-o", output],
            cwd=work, capture_output=True, text=True, timeout=60,
        )

    # No input selects the current project. An empty directory still
    # reports usage and must not create an artifact.
    result = build()
    assert result.returncode != 0 and "usage:" in result.stderr, result.stderr
    assert not output.exists()

    (work / "main.rv").write_text(
        'use std text;\n// use rust url;\nfn main() { print(text.trim(label())); }\n'
    )
    (work / "label.rs").write_text(
        'fn label() -> &\'static str { " use rust url; " }\n'
    )
    result = build("main.rv", "label.rs")
    assert result.returncode == 0, result.stderr
    assert subprocess.check_output([output], text=True) == "use rust url;\n"

    (work / "label.rv").write_text('fn label() -> text { return " project "; }\n')
    (work / "ignored_test.rv").write_text("use rust ignored;\n")
    result = build()
    assert result.returncode == 0, result.stderr
    assert subprocess.check_output([output], text=True) == "project\n"
    previous = output.read_bytes()

    # Even an unused import in a different translation unit selects Cargo.
    (work / "other.rv").write_text("// detail\nuse rust url;\nfn extra() {}\n")
    for files in ([], ["."], ["other.rv"], ["main.rv", "other.rv"], ["other.rv", "main.rv"]):
        result = build(*files)
        assert result.returncode != 0
        assert "other.rv:2:10: use rust url requires Cargo" in result.stderr, result.stderr
        assert "--sdk-only" in result.stderr
        assert output.read_bytes() == previous
        assert not (work / ".rustv").exists()

    (work / "missing.rv").write_text("use sdk uninstalled;\nfn main() {}\n")
    result = build("missing.rv")
    assert result.returncode != 0
    assert "package uninstalled is missing from the installed SDK" in result.stderr
    result = build("--sdk-only", "main.rv")
    assert result.returncode != 0 and "usage:" in result.stderr, result.stderr
    assert output.read_bytes() == previous


if __name__ == "__main__":
    for driver in sys.argv[1:]:
        with tempfile.TemporaryDirectory(prefix="rustv-sdk-only-") as directory:
            exercise(Path(driver).resolve(), Path(directory))
