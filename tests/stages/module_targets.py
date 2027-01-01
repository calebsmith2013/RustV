# SPDX-License-Identifier: GPL-3.0-only
"""Check inventories against actual imports, emitted modules and the reference."""
from collections import Counter
import json
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory

from module_examples import ROOT, STAGES

CORE = {path.stem: path for path in (ROOT / "core").rglob("*.rv")}


def command(driver, *args, success=True):
    result = subprocess.run([driver, *args], text=True, encoding="utf-8",
                            capture_output=True, timeout=90)
    assert result.returncode == (0 if success else 1), (driver, args, result)
    return result.stdout if success else result.stderr


# Keep module ownership independent of the emitted Rust. Extra source
# files may import modules the main file never names (e.g. tensor uses
# bytes only in its quantized operations).
PARTS = {
    "arduino": ("arduino_records", "arduino_blocks", "arduino_control", "arduino_avr", "arduino_pins"),
    "autodiff": ("autodiff_ops", "autodiff_recurrent", "autodiff_lora"),
    "bytes": ("byte_search", "byte_runs", "byte_segments", "utf8_decode", "utf8_text"),
    "disk": ("disk_tables",),
    "encoding": ("utf8_decode", "utf8_text", "encoding_sync"),
    "error": ("error_context",),
    "fat": ("fat_tables",),
    "http_stream": ("civil_calendar", "utc", "http_date", "http_content", "http_response", "http_tus"),
    "initrd": ("cpio",),
    "modbus": ("modbus_gateway",),
    "music": ("notes",),
    "physics": ("physics_contacts", "physics_solver"),
    "random": ("random_draw", "seeded"),
    "safetensors": ("json_literal",),
    "sensors": ("sensors_trace",),
    "stats": ("stats_series",),
    "tensor": ("tensor_quantized", "tensor_spatial", "tensor_views", "tensor_sparse", "tensor_attention", "tensor_vectors"),
    "transformer": ("transformer_lora", "transformer_batch"),
    "tracing": ("json_string",),
    "text": ("byte_search", "text_case", "text_views", "text_segments", "text_ranges", "text_storage",
             "decimal_parse", "decimal_shortest", "text_decimal"),
    "uefi": ("uefi_serial", "uefi_ata", "uefi_virtio", "uefi_io", "uefi_timer", "uefi_events", "uefi_fault", "uefi_link"),
    "forms": ("forms_review", "forms_design", "forms_pages", "forms_draft"),
    "datagrid": ("datagrid_edits",),
    "webapp": ("webapp_service", "webapp_coding", "webapp_json", "webapp_document", "webapp_room",
               "json_string", "json_literal"),
    "ui": ("ui_view", "ui_overlay", "ui_canvas", "ui_input", "ui_display"),
    "url": ("url_address",),
}
LEXER = ("scanner", "integers", "escapes", "names")


def sources(name):
    for stem in (name, *PARTS.get(name, ())):
        yield CORE[stem]
    if name == "source":
        for stem in LEXER:
            yield ROOT / "compiler" / (stem + ".rv")


# Check module ownership and order, including repeated inputs shared by
# two modules. A global set of files would miss swaps and duplicates.
registry = (ROOT / "bootstrap/synchronous.rs").read_text(encoding="utf-8")
table = registry.split("companion_sources! {", 1)[1].split("\n}", 1)[0]
entries = re.findall(r'"(\w+)"\s*=>\s*\[([^\]]*)\]', table)
assert Counter(name for name, _ in entries) == Counter([*PARTS, "source"])
for module, values in entries:
    actual = re.findall(r'"([^"]+)"', values)
    expected = [path.relative_to(ROOT).as_posix() for path in list(sources(module))[1:]]
    assert actual == expected, (module, actual, expected)
def dependencies(name):
    # Independent check from the RustV imports, including aliases and
    # the stats module's self-import for its host functions.
    needed = {name}
    visited = set()
    while needed - visited:
        item = min(needed - visited)
        visited.add(item)
        for path in sources(item):
            needed.update(re.findall(r"^use std (\w+)", path.read_text(encoding="utf-8"), re.M))
    return sorted(needed)


def emitted(output, expected):
    data = output.read_text(encoding="utf-8")
    names = re.findall(r"^pub mod (\w+) \{", data, re.M)
    assert Counter(names) == Counter(["rustv", *expected]), (names, expected)
    return data


guide = (ROOT / "docs/embedded.md").read_text(encoding="utf-8")
table = guide.split("| Task | Available imports |", 1)[1].split("\n\n", 1)[0]
documented = sorted(re.findall(r"\(api/(\w+)\.md", table))
capabilities = (ROOT / "bootstrap/capabilities.api").read_text(encoding="utf-8")
sync_labels = sorted(re.findall(r"^std\t(\w+)\t..S..\t", capabilities, re.M))
web = (ROOT / "web/runtime/lib.rv").read_text(encoding="utf-8")
shared = (ROOT / "stdlib/modules/shared_modules.rv").read_text(encoding="utf-8")
bindings = re.findall(r"^shared_module!\((\w+)\);$", shared, re.M)
assert bindings == sorted(set(bindings)) and bindings
for host in (web, (ROOT / "stdlib/modules/lib.rv").read_text(encoding="utf-8")):
    assert host.count('include!(concat!(env!("RUSTV_CORE_DIR"), "/native_core.rs"));') == 1
    assert host.count('include!(concat!(env!("RUSTV_CORE_DIR"), "/json_adapter.rs"));') == 1
    assert host.count('include!(concat!(env!("RUSTV_CORE_DIR"), "/shared_modules.rs"));') == 1
    assert not set(bindings).intersection(re.findall(r"^pub mod (\w+)", host, re.M))
# The runner routes console or Lantern entry points outside use std.
adapter = (ROOT / "stdlib/modules/json/adapter.rv").read_text(encoding="utf-8")
declared = re.findall(r"^pub mod (\w+)", web + "\n" + adapter, re.M)
exports = sorted((set(bindings) | set(declared)) - {"prelude", "lantern", "runner"})
with TemporaryDirectory(prefix="RustV module inventories ") as tmp:
    work = Path(tmp)
    path = work / "imports.rv"
    output = work / "library.rs"
    previous = None
    by_module = {}
    for stage in STAGES:
        profiles = json.loads(command(stage, "--modules", "--json"))
        assert set(profiles) == {"native", "synchronous", "compiledWeb"}
        for key, options in (("native", []), ("synchronous", ["--sync"]), ("compiledWeb", ["--web"])):
            actual = command(stage, "--modules", *options).splitlines()
            assert actual == profiles[key] == sorted(set(actual)), (stage, key)
        assert profiles["synchronous"] == sync_labels, (stage, "stale synchronous target labels")
        imports = Counter(profiles["synchronous"])
        links = Counter(documented)
        assert imports == links, (
            stage, "docs/embedded.md", "missing", sorted((imports - links).elements()),
            "extra", sorted((links - imports).elements()))
        assert profiles["compiledWeb"] == exports, profiles["compiledWeb"]
        assert set(exports) | set(documented) <= set(profiles["native"])
        for args in (["--web", "--sync"], ["--unknown"], ["--json", "--json"]):
            assert "usage: rustv --modules" in command(stage, "--modules", *args, success=False)

        def translate(names, valid=True):
            path.write_text("".join(f"use std {name};\n" for name in names) + "fn probe() {}\n", encoding="utf-8")
            return command(stage, "emit-sync", path, "-o", output, success=valid)

        for name in profiles["native"]:
            if name in documented:
                translate([name])
                if name == "text":
                    # The compiler drops a direct text import after its
                    # last reference disappears. Check both outcomes.
                    emitted(output, [])
                    path.write_text("use std text as t;\nfn probe(text s) -> t.View { t.view(s) }\n",
                                    encoding="utf-8")
                    command(stage, "emit-sync", path, "-o", output)
                single = emitted(output, dependencies(name))
                assert by_module.setdefault(name, single) == single, (stage, name, "embedded output differs")
            else:
                error = translate([name], False)
                assert f"use std {name};" in error and "--modules --sync" in error, (name, error)
        translate(documented)
        combined = emitted(output, documented)
        assert previous is None or combined == previous
        previous = combined
        translate(reversed(documented))
        assert emitted(output, documented) == combined

        path.write_text("use lantern;\nfn probe() {}\n", encoding="utf-8")
        command(stage, "emit-sync", path, "-o", output)
        lantern = emitted(output, ["lantern", "grid", "math", "random", "seq"])
        assert by_module.setdefault("lantern", lantern) == lantern, (stage, "Lantern output differs")

    output.write_text(previous, encoding="utf-8")
    subprocess.run(["rustc", "--edition=2021", "--crate-type=lib", "--emit=metadata",
                    "-Dwarnings", output], cwd=work, check=True, timeout=90)
print(f"Checked {len(profiles['native'])} standard imports, {len(documented)} embedded and {len(exports)} compiled web modules")
