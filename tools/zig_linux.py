#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Installed as TARGET-cc or TARGET-ar in an opt-in Linux cross SDK."""

import os
from pathlib import Path
import sys


def main():
    target, tool = Path(sys.argv[0]).name.rsplit("-", 1)
    zig = os.environ.get("ZIG", "zig")
    if tool == "ar":
        os.execvp(zig, [zig, "ar", *sys.argv[1:]])
    if tool != "cc" or target not in ("x86_64-unknown-linux-gnu", "aarch64-unknown-linux-gnu"):
        sys.exit("use the compiler wrapper from a portable Linux SDK")
    # cc-rs can add the Rust triple after detecting Clang. Zig has its own
    # spelling and must receive just one target, including during C compilation.
    arch = target.split("-")[0]
    args = [arg for arg in sys.argv[1:] if arg != f"--target={target}"]
    os.execvp(zig, [zig, "cc", "-target", f"{arch}-linux-gnu", *args])


if __name__ == "__main__":
    main()
