"""Extract public Lantern signatures for RustV checks and game logic tests.

Only use the RustV binding. A test can link a game's main without entering
it. A case that actually calls the engine must fail, even in a spawned task.
Never synthesize engine results or import private handle layouts.
"""
from pathlib import Path
import re


def bindings(root):
    """Follow the public modules re-exported by the native binding."""
    entry = root / "native/visual/lantern.rv"
    yield entry
    for module in re.findall(r"^pub use (\w+)::\*;", entry.read_text(), re.M):
        if module not in {"rustv_lantern", "helpers"}:
            yield entry.with_name(module + ".rv")


def declarations(path):
    source = path.read_text()
    # The binding uses named, one-per-line fields and opaque tuple handles.
    # Reject changes to that convention instead of silently losing fields.
    exported = set(re.findall(r"^pub (?:async fn|fn|struct|enum|type) (rv_\w+)", source, re.M))
    for match in re.finditer(r"^(#\[derive\([^\n]+\)\])\npub struct (rv_\w+)(?:\([^;]*\);| \{\n(.*?)^\})",
                             source, re.S | re.M):
        derive, name, body = match.groups()
        exported.remove(name)
        yield derive
        yield f"pub struct {name} {{"
        private = body is None
        for line in (body or "").splitlines():
            field = line.strip()
            if not field or field.startswith("//"):
                continue
            if re.fullmatch(r"pub p_\w+: .+,", field):
                yield line
            elif re.fullmatch(r"\w+: .+,", field):
                private = True
            else:
                raise ValueError(f"unrecognized field in {path}::{name}: {line}")
        if private:
            yield "    _opaque: (),"
        yield "}"
    for match in re.finditer(r"^pub async fn (rv_\w+)[^{;]*\{", source, re.M):
        exported.remove(match[1])
        yield match[0] + ' unavailable("lantern.' + match[1].removeprefix("rv_") + '") }'
    if exported:
        raise ValueError(f"missing Lantern declarations in {path}: {sorted(exported)}")


def interface(root, generated=None):
    yield """// RustV checks and isolated tests only. Generated from native/visual/*.rv.
#![forbid(unsafe_code)]
#![allow(non_camel_case_types, non_snake_case, unused)]
pub use rustv_lantern::*;
use rustv_std::{Image, RvList};
use rustv_modules::sdl;
use std::{future::Future, sync::Arc};

#[cold]
fn unavailable(call: &str) -> ! {
    eprintln!("rustv test: {call} requires the Lantern SDK. Try rustv play --tests for supported browser calls.");
    std::process::exit(1)
}
"""
    for path in bindings(root):
        lowered = (generated / f"visual_{path.stem}.rs" if generated is not None
                   else root / "build/visual" / (path.stem + ".rs"))
        yield from declarations(lowered)
    # Compile the real helpers so records, aliases and generic callback types
    # stay identical to those used by a game on the engine.
    yield """
mod helpers {
    use crate as lantern;
    use rustv_std::prelude::*;
    include!("lantern_api.rs");
}
pub use helpers::*;
"""


if __name__ == "__main__":
    print("\n".join(interface(Path(__file__).resolve().parents[1])))
