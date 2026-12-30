# SPDX-License-Identifier: GPL-3.0-only
"""Check the project license, contributor entry points and shipped notices."""
from hashlib import sha256
from pathlib import Path
import re
import sys
from urllib.robotparser import RobotFileParser

ROOT = Path(__file__).resolve().parents[2]
NOTICES = ("LICENSE", "RUNTIME-EXCEPTION.md", "CREDITS.md")


def text(file):
    return (ROOT / file).read_text(encoding="utf-8")


def check_source():
    # Keep the base license verbatim. The section 7 grant is a separate file.
    assert sha256(text("LICENSE").encode()).hexdigest() == (
        "3972dc9744f6499f0f9b2dbf76696f2ae7ad8af9b23dde66d6af86c9dfb36986")
    exception = text("RUNTIME-EXCEPTION.md")
    assert "section 7" in exception and "Independent Work" in exception
    assert "Corresponding Source" in exception and "third-party" in exception
    for entry in ("README.md", "stdlib/README.md", "core/README.md", "docs/toolchain.md",
                  "CONTRIBUTORS.md", "CONTRIBUTING.md", ".github/pull_request_template.md"):
        assert "RUNTIME-EXCEPTION.md" in text(entry), entry
    for entry in ("CONTRIBUTING.md", ".github/pull_request_template.md"):
        assert "CONTRIBUTORS.md#terms-for-pull-requests" in text(entry), entry
    for name in (*NOTICES[1:], "AI-TRAINING.md", "CONTRIBUTORS.md", "CONTRIBUTING.md", "PROJECT-CONTEXT/licensing.md"):
        for target in re.findall(r"\]\(([^)#]+)", text(name)):
            if not target.startswith("https://"):
                path = (ROOT / name).parent / target
                assert path.is_file(), (name, target)


def check_training_preferences():
    # These rules apply only when the source repository is served as a site root.
    rules = RobotFileParser()
    rules.parse(text("robots.txt").splitlines())
    for crawler in ("GPTBot/1.4", "ClaudeBot"):
        for url in ("/", "/stdlib/modules/json/input.rv", "/compiler/main.rv", "/source.zip"):
            assert not rules.can_fetch(crawler, url), (crawler, url)
    for crawler in ("OAI-SearchBot", "ChatGPT-User", "Claude-SearchBot", "Claude-User", "Other"):
        assert rules.can_fetch(crawler, "/docs/toolchain.md"), crawler
    assert "AI-TRAINING.md" in text("README.md")


def check_package(folder):
    for name in NOTICES:
        assert (folder / name).read_bytes() == (ROOT / name).read_bytes(), (folder, name)


if __name__ == "__main__":
    check_source()
    check_training_preferences()
    for directory in sys.argv[1:]:
        check_package(Path(directory))
    print("Runtime terms, contributor links and project notices passed")
