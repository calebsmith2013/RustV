# SPDX-License-Identifier: GPL-3.0-only
"""Measure entry into RustV bodies in a separate, test-only native SDK."""
from collections import Counter
from contextlib import contextmanager
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

import cargo_build
import contract_sites
import docs_api
import prepare_libgit2
import prepare_aws_lc
import sqlite_source

ROOT = Path(__file__).resolve().parents[1]
BUILD = ROOT / "build"
CACHE = BUILD / "contracts/probe"
FUNCTION = re.compile(r"^(?:export )?fn (\w+)\b", re.M)
NON_CODE = re.compile(r'//[^\n]*|"(?:\\.|[^"\\])*"')
# Trait requirements ending in a semicolon have no executable body. A
# default method belongs to the trait, an override to the implementing type.
DEFINITION = re.compile(
    r"^(?:pub )?trait (\w+)|^impl(?:<[^\n]*>)? [\w.]+ for (\w+)|^(\})|"
    r"^[ \t]*(?:(?:export|pub)[ \t]+)?fn[ \t]+(\w+)\b[^{;]*\{", re.M)
EMITTED = re.compile(r"\bpub(?:\(crate\))? (?:async )?fn (?:__scalar_)?rv_(\w+)\b[^{\n]*\{(?: async move \{)?")
METHOD = re.compile(
    r"^(?:#\[allow\(async_fn_in_trait\)\] )?pub trait rv_(\w+)|"
    r"^impl(?:<[^\n]*>)? rv_\w+ for rv_(\w+)|"
    r"^(?:async )?fn rv_(\w+)\b[^{;\n]*\{", re.M)
MARK = "RustV measured "

# The standalone codec crates have no rustv_std dependency. Emit their
# normal sources in the SDK and measure the same files in the slice tests.
CODEC_MODULES = {
    "git_zlib.rs": ("checksum", "deflate", "inflate", "zlib_read", "zlib_write"),
    "zstandard.rs": ("zstd_tables", "zstd_write", "zstd_bits", "zstd_literals",
                     "zstd_read", "zstd_checksum", "zstd_frame", "zstd_pages"),
    "snappy.rs": ("snappy",),
}

# The standalone fixture reaches helpers shared by compressed and ordinary files.
CODEC_ADAPTERS = {
    "git_stream.rs": "stdlib/git_driver/stream.rv",
    "snap.rs": "stdlib/snap/lib.rv", "snap_raw.rs": "stdlib/snap/raw.rv",
    "zstd.rs": "stdlib/zstd/lib.rv", "zstd_bulk.rs": "stdlib/zstd/bulk.rv",
    "zstd_stream.rs": "stdlib/zstd/stream.rv", "zstd_blocks.rs": "stdlib/zstd/block_io.rv",
    "io_input_blocks.rs": "stdlib/modules/io/input_blocks.rv",
    "io_output_blocks.rs": "stdlib/modules/io/output_blocks.rv",
}
# Even the adapters shared with regular file streams are included in
# the standalone codec. Record their entries in the direct fixture only.
# OS-specific PCM drivers link separately from the safe playback host.
# Rebuild them from the same snapshot even on hosts that cannot run them.
PCM_OUTPUTS = {"rustv_audio_device.rs", "pcm_alsa.rs", "pcm_audio_queue.rs", "pcm_wave_out.rs", "pcm_unavailable.rs"}
# Darwin and Windows providers also run against fixed in-process calls in
# the metrics fixture. Attribute each adapter there exactly once. Kernel
# code keeps its separate portable tests. Linux runs through the real SDK.
METRIC_ADAPTERS = {
    "host_metrics_observed.rs": "stdlib/packages/host_metrics/observed.rv",
    "host_metrics_unsupported.rs": "stdlib/packages/host_metrics/unsupported.rv",
    "host_metrics_windows.rs": "stdlib/packages/host_metrics/windows.rv",
    "host_metrics_macos.rs": "stdlib/packages/host_metrics/macos.rv",
    "volume_metrics_windows.rs": "stdlib/packages/volume_metrics/windows.rv",
    "volume_metrics_macos.rs": "stdlib/packages/volume_metrics/macos.rv",
    "windows_metrics_sample.rs": "stdlib/packages/windows_metrics/sample/counters.rv",
    "windows_metrics_windows.rs": "stdlib/packages/windows_metrics/windows.rv",
}
# The driver and the low-level system library cannot link a runtime
# recorder. The contract fixture measures the exact lowered functions.
SYSTEM_ADAPTERS = {stem + ".rs": path.relative_to(ROOT).as_posix()
                   for stem, path in docs_api.sdk_packages.SYSTEM_HOST.items()}
# The system crate has no recorder. Exercise the shared policy through
# file_identity.rs and the native publication calls through rustv_temp.
# Cargo runs the SQLite recipe on the build host before the instrumented
# runtime exists. Exercise its branches as direct stdlib.sqlite source tests.
# The Git startup check is shared by the engine rlib and developer
# kit. The system fixture reaches both startup errors and success.
STANDALONE_OUTPUTS = {"host_git_system.rs", "git_allocation.rs", "git_pool.rs", "git_mailmap.rs", "git_refspec.rs", "git_signatures.rs", "git_calendar.rs", "git_strings.rs", "git_buffers.rs", "git_oid.rs", "git_filters.rs", "git_lines.rs", "git_vector.rs", "rustv_git.rs", "git_build.rs", "rustv_git_build.rs",
                      "rustls-pki-types.rs", "pki_alg_id.rs", "pki_containers.rs", "pki_bundle.rs",
                      "pki_server.rs", "pki_names.rs", "pki_pem.rs",
                      "itoa.rs", "integer_digits.rs",
                      "memchr.rs", "matching_bytes.rs",
                      "json_host_scan.rs", "serde_json.rs", "json_host_error.rs", "json_host_index.rs",
                      "json_host_raw.rs", "json_host_value.rs", "json_host_number.rs", "json_host_de.rs",
                      "json_host_macros.rs",
                      "zmij.rs", "float_digits.rs",
                      "pkg_bytes.rs", "buffer_window.rs",
                      "tokio-macros.rs", "async_entry.rs",
                      "unicode-ident.rs", "identifier_ranges.rs",
                      "runtime_macro_input.rs", "macro_tokens.rs",
                      "pin-project-lite.rs", "pin_fields.rs",
                      "shared_dispatch.rs", "shared_signals.rs", "shared_stream.rs", "tokio.rs",
                      "shared_runtime.rs", "shared_engine.rs", "shared_task.rs", "shared_time.rs",
                      "shared_budget.rs", "shared_sync.rs", "shared_io.rs", "shared_fs.rs", "shared_select.rs",
                      "serde_core.rs", "serde_core_build.rs", "record_signatures.rs", "record_limits.rs",
                      "record_ser.rs", "record_de.rs", "record_inputs.rs", "record_read_values.rs",
                      "record_write_values.rs",
                      "serde.rs", "serde_derive.rs", "record_derive.rs",
                      "untrusted.rs", "input_cursor.rs", "zeroize.rs", "once_cell.rs", "subtle.rs",
                      "tls_session.rs", *(stem + ".rs" for stem, path in docs_api.sdk_packages.PACKAGE_SUPPORT.items()
                                          if path.startswith("stdlib/tls_sessions/")),
                      "cert_policy.rs", *(stem + ".rs" for stem, path in docs_api.sdk_packages.PACKAGE_SUPPORT.items()
                                          if path.startswith("stdlib/certificate_checks/")),
                      "tls_material.rs", *(stem + ".rs" for stem, path in docs_api.sdk_packages.PACKAGE_SUPPORT.items()
                                           if path.startswith("stdlib/tls_provider/")),
                      "aws_lc_build.rs", "aws_lc_errors.rs", "aws-lc-sys.rs", "aws-lc-sys_build.rs",
                       "sqlite_build.rs", "rustv_sqlite_build.rs", "native_archive.rs", *SYSTEM_ADAPTERS, "publish_policy.rs", "git_http.rs", "git_bytes.rs", *CODEC_MODULES, *CODEC_ADAPTERS, "block_io.rs", *PCM_OUTPUTS, *METRIC_ADAPTERS}


def worker_environment(parent, *, timed=False):
    """Copy the environment without jobserver settings the child cannot use."""
    # Python closes Make's pipe descriptors. An ordinary build can
    # reopen a named pipe, but a timed worker might die holding a slot.
    env = parent.copy()
    for name in ("CARGO_MAKEFLAGS", "MAKEFLAGS", "MFLAGS"):
        flags = env.get(name, "")
        for auth in re.findall(r"(?:^|\s)--jobserver-(?:auth|fds)=(\S+)", flags):
            if timed or re.fullmatch(r"-?\d+,-?\d+", auth):
                del env[name]
                break
    return env


def trial_environment(args):
    """Use the same explicit input window for native and slice tests."""
    env = dict(os.environ, RUSTV_SEED=str(args.seed), RUSTV_CASES=str(args.cases),
               RUSTV_TRIAL_TRACE="1")
    env.pop("RUSTV_REPLAY", None)
    env.pop("RUSTV_FROM_DRAW", None)
    env.pop("RUSTV_FROM_INPUT", None)
    if args.replay is not None:
        env["RUSTV_REPLAY"] = str(args.replay)
    elif getattr(args, "from_draw", None) is not None:
        env["RUSTV_FROM_DRAW"] = str(args.from_draw)
    elif getattr(args, "from_input", None) is not None:
        env["RUSTV_FROM_INPUT"] = str(args.from_input)
    return env


# Native SDK adapters keep their spelling when lowered. Both the RustV
# source and the lowered module must name the same methods, even when two
# implementations provide rv_invoke. Bodies use ordinary block syntax.
NATIVE_ADAPTER = ("native/system/", "stdlib/modules/", "stdlib/audio/", "stdlib/audio_device/", "stdlib/packages/",
                  "stdlib/parquet/", "stdlib/snap/", "stdlib/zstd/", "stdlib/sqlite_driver/", "stdlib/git_driver/",
                  "stdlib/runtime/", "stdlib/prelude/", "stdlib/lib.rv", "stdlib/sdk.rv",
                  "stdlib/http_component.rv", "tests/contracts/runtime_probes.rv",
                  "tools/sqlite_build.rv", "tools/native_archive.rv", "tools/git_build.rv",
                  "tools/aws_lc_build.rv", "stdlib/aws_lc_driver/", "stdlib/byte_input/", "stdlib/record_macros/", "stdlib/record_api/",
                  "stdlib/tls_sessions/",
                  "stdlib/certificate_checks/",
                  "stdlib/tls_provider/",
                  "stdlib/shared_runtime/",
                  "stdlib/record_traits/", "tools/record_build.rv", "stdlib/pin_projections/", "stdlib/identifier/", "stdlib/async_macros/", "stdlib/async_bytes/", "stdlib/float_text/", "stdlib/json_host/", "stdlib/byte_matches/", "stdlib/integer_text/", "stdlib/pki_types/", "stdlib/secret_memory/", "stdlib/once_value/", "stdlib/tls_compare/",
                  # The test targets live beside their library. Count only
                  # production inputs used by the portable SDK.
                  *(p.relative_to(ROOT).as_posix() for p in docs_api.sdk_packages.TEMPORARY_HOST.values()))
NATIVE_ITEM = re.compile(
    r"^[ \t]*(?:unsafe[ \t]+)?impl(?=[\s<])((?:[^{;\[]|\[[^\]]*\])*)\{|"
    r"^[ \t]*(?:(?:pub(?:\([^)]+\))?[ \t]+)?(?:unsafe[ \t]+)?trait[ \t]+|macro_rules![ \t]*)(\w+)[^{;]*\{|"
    r"^[ \t]*(?:pub(?:\([^)]+\))?[ \t]+)?(?:(?:async|unsafe|const|extern)[ \t]+)*"
    r"fn[ \t]+(\w+)\b(?:[^{;\[]|\[[^\]]*\])*\{|"
    r"^[ \t]*(?:pub(?:\([^)]+\))?[ \t]+)?mod[ \t]+(\w+)\s*\{", re.M)


WASM_ITEM = re.compile(
    r'^[ \t]*#\[cfg\(\s*target_family\s*=\s*"wasm"\s*\)\][ \t]*\n\s*'
    r'(?:pub(?:\([^)]+\))?\s+)?(?:mod(?=\s+\w+\s*\{)|impl|(?:async\s+)?fn)\b', re.M)


TEST_ITEM = re.compile(
    r'^[ \t]*#\[(?:test|cfg\(\s*(?:test|all\(\s*test\s*,[^]]*\))\s*\))\]\s*'
    r'(?:#\[[^\]]+\]\s*)*(?:pub(?:\([^)]+\))?\s+)?(?:mod(?=\s+\w+\s*\{)|impl|(?:async\s+)?fn)\b', re.M)
CONDITIONAL = re.compile(r'^[ \t]*#\[cfg\(([^\]\n]+)\)\]\s*\Z', re.M)


# Native source also has character and byte literals, lifetimes and raw
# strings. Keep the ordinary RustV scanner independent of those spellings.
NATIVE_NON_CODE = re.compile(
    r'//[^\n]*|/\*[\s\S]*?\*/|'
    r'\b(?:b|c)?r(?P<hash>#*)"[\s\S]*?"(?P=hash)|'
    r"'(?:\\.|[^'\\\n])'|" r'"(?:\\.|[^"\\])*"'
)
NATIVE_BRACE = re.compile(r"[{}]")


def native_block_end(masked, start):
    """Match the opening brace at start - 1 in already masked source."""
    depth = 1
    for brace in NATIVE_BRACE.finditer(masked, start):
        depth += 1 if brace[0] == "{" else -1
        if depth == 0:
            return brace.end()
    raise ValueError("Unclosed native adapter block")


def mask_native_items(code, masked, pattern):
    """Preserve the spans of production code without test or browser bodies."""
    for item in pattern.finditer(code):
        if not masked[item.start():item.end()].strip().startswith("#["):
            continue
        start = masked.find("{", item.end())
        if start < 0:
            raise ValueError("Missing conditional native adapter body")
        end = native_block_end(masked, start + 1)
        part = re.sub(r"[^\n]", " ", masked[item.start():end])
        masked = masked[:item.start()] + part + masked[end:]
    return masked


# A probe has to retain its identity across native lowering. These spellings
# occur as receivers and in From<T> parameters, independently of any field.
NATIVE_NAMES = {"Option": "option", "Result": "result", "String": "text", "Vec": "list", "u64": "int"}


def native_identity(name):
    """Make a report-safe type path shared by the source and lowered code."""
    if name == "()":
        return "unit"
    return ".".join(NATIVE_NAMES.get(word, word) for word in re.findall(r"\w+", name))


def native_functions(code, *, include_browser=False, include_tests=False):
    """Yield qualified method names and original byte-independent character spans."""
    # Keep offsets, including blank lines and multibyte characters, while
    # shielding braces and illustrative snippets in strings and comments.
    masked = NATIVE_NON_CODE.sub(lambda m: re.sub(r"[^\n]", " ", m[0]), code)
    # Platform reports also measure private layout and framing tests as
    # support code. Keep those probes out of the production SDK inventory.
    if not include_tests:
        masked = mask_native_items(code, masked, TEST_ITEM)
    native = mask_native_items(code, masked, WASM_ITEM)
    if not include_browser:
        masked = native
    owner = trait = ""
    modules = []
    locations = {}
    bodies = []
    owner_end = 0
    for item in NATIVE_ITEM.finditer(masked):
        header, definition, name, module = item.groups("")
        while modules and item.start() >= modules[-1][1]:
            modules.pop()
        if module:
            modules.append((module, native_block_end(masked, item.end())))
            continue
        if header and item.start() < owner_end:
            # An impl in a macro template belongs to the macro. Its
            # receiver can be a placeholder, e.g. Cell for $scalar.
            continue
        if definition or header:
            owner_end = native_block_end(masked, item.end())
        elif item.start() >= owner_end:
            owner = trait = ""
        if definition:
            owner, trait = definition, ""
        elif header:
            # A native implementation may put trait bounds after the owner.
            owner_header = re.split(r"\bwhere\b", header, maxsplit=1)[0]
            receiver = re.search(r"(?:^|\s)(?:&\s*)?([\w:]+|\(\)|\[[^\]]+\])(?:<[^<>{}]*>)?\s*$", owner_header)
            if not receiver:
                raise ValueError(f"Cannot identify native adapter implementation {header.strip()}")
            owner = native_identity(receiver[1])
            if receiver[1].startswith("["):
                owner = ("array." if ";" in receiver[1] else "slice.") + owner
            interface = re.match(r"\s*(?:<.*>\s+)?([\w:]+)(?:\s*<(.*)>)?\s+for\s+", owner_header, re.S)
            trait = interface[1].replace("::", ".") if interface else ""
            # Multiple conversions into the same receiver differ only by
            # the input type. Never identify a method by declaration order.
            if interface and interface[2] and trait.split(".")[-1] in {"From", "TryFrom"}:
                trait += "." + native_identity(interface[2])
        else:
            # The separate fixture compiles the browser side of cfg.
            # Its fallback must never stand in for the native body.
            scope = owner
            if include_browser and not native[item.start():item.end()].strip():
                scope = f"wasm.{owner}" if owner else "wasm"
            namespace = ".".join(part for part, _ in modules)
            locations.setdefault((scope, name), set()).add(namespace)
            bodies.append((namespace, scope, trait, name, item.start(), item.end()))

    # Sibling modules can define the same parser or receiver. Keep short
    # keys for unique bodies and qualify collisions before resolving traits
    # or platform variants within each module.
    spans = []
    counts = Counter()
    for namespace, scope, trait, name, start, end in bodies:
        if namespace and len(locations[scope, name]) > 1:
            scope = f"{namespace}.{scope}" if scope else namespace
        counts[scope, name] += 1
        spans.append((scope, trait, name, start, end))

    # Keep existing report keys for unambiguous methods. Use the trait path
    # when one receiver implements e.g. both Debug::fmt and Display::fmt.
    # Only qualify a group by cfg when every non-trait variant has its
    # own guard. An unguarded duplicate must still fail the inventory.
    guards = {}
    unguarded = set()
    for owner, trait, name, start, _ in spans:
        if not trait and counts[owner, name] > 1:
            guard = CONDITIONAL.search(code, 0, start)
            if guard and masked[guard.start():start].strip().startswith("#[cfg("):
                guards[start] = "cfg." + native_identity(guard[1])
            else:
                unguarded.add((owner, name))
    seen = set()
    for owner, trait, name, start, end in spans:
        if counts[owner, name] > 1:
            if trait:
                owner = f"{owner}.{trait}"
            elif (owner, name) not in unguarded:
                label = guards[start]
                owner = f"{label}.{owner}" if owner else label
        symbol = f"{owner}.{name}" if owner else name
        if symbol in seen:
            raise ValueError(f"Duplicate native adapter body {symbol}")
        seen.add(symbol)
        yield symbol, start, end


def declaration_lines(path, *, include_browser=False, include_tests=False):
    """Keep methods distinct and preserve line numbers through quoted text."""
    owner = ""
    raw = path.read_text(encoding="utf-8")
    if raw.startswith("use rust native;"):
        for name, start, _ in native_functions(raw, include_browser=include_browser, include_tests=include_tests):
            yield name, raw.count("\n", 0, start) + 1
        return
    code = NON_CODE.sub(lambda m: '""' + "\n" * m[0].count("\n"), raw)
    last, line = 0, 1
    for match in DEFINITION.finditer(code):
        trait, impl, end, name = match.groups("")
        if name:
            line += code.count("\n", last, match.start())
            last = match.start()
            yield (f"{owner}.{name}" if owner else name), line
        else:
            owner = trait or impl


def definitions(path, *, include_browser=False, include_tests=False):
    """List source bodies, including distinct read, write and flush methods."""
    for name, _ in declaration_lines(path, include_browser=include_browser, include_tests=include_tests):
        yield name


def sdk_symbols(path):
    """Keep source names for reports and use the emitted names for probes."""
    # See symbol in bootstrap/modules.rs. A local SDK module can define
    # the same function as another source compiled into this output.
    module = docs_api.source_module(path.read_text(encoding="utf-8"))
    prefix = f"__rv_local_{len(module.encode('utf-8'))}_{module}_" if module else ""
    for name in definitions(path):
        yield name, prefix + name


def inputs(root=ROOT):
    # Expand the actual build rules, including multi-file modules. The empty
    # goal prints Make's database without running a build or changing the SDK.
    database = subprocess.check_output(
        ["make", "--no-print-directory", "-pRrn", "-f", "Makefile", "-f", "-", "contract-sources"],
        cwd=root, env=worker_environment(os.environ), input="contract-sources: ; @:\n", text=True)
    targets = {name for row in re.findall(r"^(?:CORE_MODULES|SDK_SUPPORT) := (.+)", database, re.M)
               for name in row.split()}
    rules = dict(re.findall(r"^(build/[\w-]+\.rs): (.*)$", database, re.M))
    if not targets:
        raise ValueError("No generated SDK modules in Makefile")
    for target in sorted(targets):
        sources = [name for name in rules[target].split()
                   if name.startswith(("core/", *NATIVE_ADAPTER)) and name.endswith(".rv")]
        # The pinned SDL kernels have their own test build.
        if target == "build/sdl_api.rs":
            sources = [name for name in sources if name.startswith("core/sdl/")]
        yield root / target, sources


def emit_modules(root, targets, sites=None, *, native=False):
    """Generate SDK code from the frozen inputs, even after a body-only edit."""
    # A fresh directory prevents reuse of either the normal SDK files or
    # their Make timestamp sidecars. Only the SDK's adapter builder
    # bootstraps here. Its source and input files come from the snapshot.
    build = root / "build"
    build.mkdir()
    shutil.copy2(BUILD / "rustv0", build / "rustv0")
    if native:
        shutil.copy2(BUILD / "rustv-import", build / "rustv-import")
    env = worker_environment(os.environ)
    env.pop("RUSTV_CONTRACT_SDK", None)

    def emit(outputs):
        if outputs:
            # Keep build diagnostics out of --json and --progress-json.
            subprocess.run(["make", "--no-print-directory", "-o", "build/rustv0", "-o", "build/rustv-import",
                            *(target.relative_to(root) for target in outputs)], cwd=root, env=env,
                           stdout=sys.stderr, check=True)

    if sites is not None:
        # Even a codec with no requested sites embeds native helpers
        # such as cpio that also appear in measured SDK modules.
        emit([target for target in targets if target.name in STANDALONE_OUTPUTS])
        targets = [target for target in targets if target.name not in STANDALONE_OUTPUTS]
        env["RUSTV_CONTRACT_SDK"] = " ".join(sorted(sites.files))
    emit(targets)


def isolate_task_host(root, host):
    """Compile the host's queue helpers without a dependency on its caller."""
    # The same two kernels also run inside rustv_std, where both body and
    # branch probes are valid. Keep those outputs intact for measurement.
    env = worker_environment(os.environ)
    env.pop("RUSTV_CONTRACT_SDK", None)
    code = host.read_text(encoding="utf-8")
    for name in ("ready_tasks", "timer_queue"):
        original = f'"/{name}.rs"'
        if code.count(original) != 1:
            raise ValueError(f"expected one task host include for {name}")
        dest = host.with_name(f"standalone_{name}.rs")
        subprocess.run([root / "build/rustv0", "emit-sync", "--inline", f"core/runtime/{name}.rv",
                        "-o", dest], cwd=root, env=env, check=True)
        code = code.replace(original, f'"/{dest.name}"')
    host.write_text(code, encoding="utf-8")


def entry_probe(key):
    """Record execution in the same trial sink for native and translated methods."""
    return (
        ' { static SEEN: ::std::sync::atomic::AtomicU8 = ::std::sync::atomic::AtomicU8::new(0);'
        f' ::rustv_std::prelude::contract_probes::body(&SEEN, "{MARK}{key}"); }}\n')


# Command::pre_exec runs in a forked child. Logging or locking here can
# interfere with redirected streams and cannot be assumed safe after fork.
# These bodies are measured in an ordinary process by stdlib.unix_host.
PRE_EXEC = frozenset({
    "stdlib/modules/platform/unix_process.rv/new_session",
    "stdlib/modules/platform/unix_host.rv/inherit",
})


def sdk_native_probe(key):
    return "" if key in PRE_EXEC else entry_probe(key)


def instrument_native(generated, names, probe=entry_probe, *, include_browser=False, include_tests=False):
    """Fail closed if native lowering adds, removes or changes any body."""
    spans = list(native_functions(generated, include_browser=include_browser, include_tests=include_tests))
    if {name for name, _, _ in spans} != names.keys():
        raise ValueError("Native adapter declarations and lowered methods differ")
    parts = []
    pos = 0
    for name, start, end in spans:
        # A const constructor can run while rustc builds a static schema.
        # Keep it in the inventory. A runtime probe here would break
        # constant evaluation, and compiling a schema is not a trial hit.
        header = NATIVE_NON_CODE.sub(" ", generated[start:end])
        if re.search(r"\bconst\b", header.split("fn", 1)[0]):
            continue
        parts.extend((generated[pos:end], probe(names[name])))
        pos = end
    return "".join([*parts, generated[pos:]])


def instrument(generated, names, probe=entry_probe):
    """Insert at body entry, inside the async block for boxed callbacks."""
    # A synchronous SDK file can embed a prelude (including nested RustV
    # modules). Only instrument the definitions owned by this output.
    start = max(0, generated.rfind("pub use self::__rustv_prelude::*;"),
                generated.rfind("mod source_0 {"))
    found = set()

    def mark(match, name):
        if name not in names:
            return match[0]
        found.add(name)
        # The SDK and the standalone slice adapter each supply a sink.
        return match[0] + probe(names[name])

    body = EMITTED.sub(lambda m: mark(m, m[1]), generated[start:])
    if any("." in name for name in names):
        owner = ""

        def method(match):
            nonlocal owner
            if match[3]:
                return mark(match, f"{owner}.{match[3]}")
            owner = match[1] or match[2]
            return match[0]

        body = METHOD.sub(method, body)
    if missing := names.keys() - found:
        raise ValueError("Missing generated body: " + ", ".join(names[name] for name in sorted(missing)))
    return generated[:start] + body


def instrument_text(generated, names, count, adapters=()):
    """Check the text sources embedded by rustv0 before attributing their probes."""
    prefix, marker, text = generated.partition("pub mod text {")
    exports = []
    # Each embedded module starts numbering its files at zero. A later
    # module can export the very source number missing from an old build.
    for item in re.finditer(r"^pub mod |^pub use self::source_(\d+)::", text, re.M):
        if item[1] is None or (exports and item[1] == "0"):
            break
        exports.append(item)
    if not exports or [int(row[1]) for row in exports] != list(range(count)):
        raise ValueError("Embedded text module in unicode_text.rs does not match the source snapshot "
                         f"(expected {count} ordered source exports, found {len(exports)}). "
                         "Run make compiler build/rustv2 to rebuild the embedded sources, then retry.")
    end = exports[-1].start()
    owned = text[:end]
    # The SDK calls the bootstrap's inline copies of the view and storage
    # helpers. Only replace an exact, unique match in the owning module.
    # A name alone could credit an old implementation or a forwarding shim.
    for file, lowered, symbols in adapters:
        if not lowered or owned.count(lowered) != 1:
            raise ValueError(f"Embedded {file} in unicode_text.rs does not match the source snapshot. "
                             "Run make compiler build/rustv2 to rebuild the embedded sources, then retry.")
        owned = owned.replace(lowered, instrument_native(lowered, symbols, sdk_native_probe), 1)
    return prefix + marker + instrument(owned, names) + text[end:]


def standard_functions(root=ROOT, *, owners=None):
    """Use the registry's paths but read declarations from this run's copy."""
    functions = {}
    for module, path in docs_api.rustv_sources():
        relative = path.relative_to(ROOT)
        source = root / relative
        names = functions.setdefault(module, set())
        for name, *_ in docs_api.rustv_exports(source, module):
            if name[0].islower():
                entry = f"{module}.{name}"
                names.add(entry)
                if owners is not None:
                    owners[entry] = relative.as_posix()
    return functions


def package_sources(root=ROOT):
    """Only advertise packages compiled and instrumented by the contract SDK."""
    for name in docs_api.sdk_packages.NATIVE_PACKAGES:
        yield name, root / "stdlib/packages" / name / "lib.rv"


def package_functions(root=ROOT, *, owners=None):
    """Keep package imports independent of the standard module count."""
    functions = {}
    for name, path in package_sources(root):
        source = path.read_text(encoding="utf-8")
        entries = docs_api.rust_exports(source, prefix="", top_level=True, native=True)
        calls = functions[name] = {f"{name}.{item}" for item, *_ in entries}
        if owners is not None:
            owners.update(dict.fromkeys(calls, path.relative_to(root).as_posix()))
    return functions


def lantern_functions(root=ROOT, *, owners=None):
    """The headless core module is separate from the optional window bindings."""
    names = {}
    for source in docs_api.lantern_sources(root):
        relative = source.relative_to(root).as_posix()
        for name in FUNCTION.findall(source.read_text(encoding="utf-8")):
            if name in names:
                raise ValueError(f"Duplicate Lantern function {source}/{name}")
            names[name] = "lantern." + name
            if owners is not None:
                owners[names[name]] = relative
    return names


class Measurement:
    def __init__(self, sdk, root=ROOT, detailed=False):
        self.sdk = sdk
        self.root = root
        self.origins = {}
        self.public = set().union(*standard_functions(root).values(), *package_functions(root).values())
        self.lantern = lantern_functions(root)
        self.helpers = set()
        self.hits = set()
        self.source_hits = set()
        self.direct = {}
        self.trial_probes = False
        self.detailed = detailed
        self.sites = None

    def record_direct(self, rows):
        # A companion belongs to one test program. Summing repeated
        # builds of the same body would overstate both lines and hits.
        batch = {}
        for row in rows:
            name = row["name"]
            if name in self.direct or name in batch:
                raise ValueError(f"Repeated direct coverage for {name}")
            batch[name] = row
        self.direct.update(batch)

    def direct_report(self):
        """Keep LCOV from separately linked RustV sources out of the SDK totals."""
        if not self.direct:
            return None
        rows = [self.direct[name] for name in sorted(self.direct)]
        totals = {key: sum(row[key] for row in rows)
                  for key in ("lines", "hit", "branches", "taken")}
        # Older stage binaries lack trial details. Show only phases
        # measured for every batch instead of treating omissions as zero.
        for key, extra in (("trial_lines", "example_lines"), ("trial_taken", "example_outcomes")):
            if all(key in row for row in rows):
                totals[key] = sum(row[key] for row in rows)
            else:
                rows = [{k: v for k, v in row.items() if k not in (key, extra)} for row in rows]
        return dict(totals, functions=rows, missed=[row["name"] for row in rows if not row["hit"]])

    def generate(self):
        # A shared source can export the same function in several outputs.
        # Keep each public spelling, with one origin for source coverage.
        public_sources = {}
        for module, path in docs_api.rustv_sources():
            public_sources.setdefault(path.relative_to(ROOT).as_posix(), set()).add(module)
        for name, path in package_sources(self.root):
            public_sources.setdefault(path.relative_to(self.root).as_posix(), set()).add(name)
        entries = set()

        def symbols(sources, target):
            names = {}
            for source in sources:
                owners = public_sources.get(source, set())
                if len(owners) > 1 and target not in owners:
                    raise ValueError(f"Ambiguous SDK module for {source} in {target}")
                module = target if target in owners else next(iter(owners), "")
                for name, symbol in sdk_symbols(self.root / source):
                    # Report a re-export by its public spelling. Keep the
                    # source symbol for probe insertion and line coverage.
                    key = module + "." + docs_api.rustv_name(module, name)
                    if key not in self.public:
                        key = source + "/" + name
                    if symbol in names or not re.fullmatch(r"[\w./]+", key):
                        raise ValueError(f"Ambiguous SDK function {source}/{name}")
                    names[symbol] = key
                    origin = source + "/" + name
                    if self.origins.setdefault(key, origin) != origin:
                        raise ValueError(f"Ambiguous SDK origin for {key}")
                    entries.add(key)
            return names

        modules = list(inputs(self.root))
        lantern = self.root / "build/lantern.rs"
        # stdlib/modules/text/values.rv calls the text module embedded in
        # unicode_text.rs. It also includes the shared decimal helpers.
        inputs_text = [path for path, owners in public_sources.items() if "text" in owners]
        inputs_text.extend(["core/bytes/byte_search.rv", "core/text/decimal_parse.rv", "core/text/decimal_shortest.rv"])
        if self.detailed:
            files = {path for output, sources in modules if output.name not in STANDALONE_OUTPUTS
                     for path in sources if not path.startswith(NATIVE_ADAPTER)}
            files.update(inputs_text)
            files.update(path.relative_to(self.root).as_posix() for path in docs_api.lantern_sources(self.root))
            self.sites = contract_sites.SdkCoverage(files)
        native = any(source.startswith(NATIVE_ADAPTER) for _, sources in modules for source in sources)
        emit_modules(self.root, [output for output, sources in modules if sources] + [lantern],
                     self.sites, native=native)
        for output, sources in modules:
            # Generate the recorder from the same snapshot as its callers.
            # An entry mark inside the recorder itself would recurse.
            skip = output.name in STANDALONE_OUTPUTS or output.name == "runtime_contract_probes.rs"
            names = {} if skip else symbols(sources, output.stem)
            dest = self.sdk / output.name
            if names:
                raw = output.read_text(encoding="utf-8")
                code = (instrument_native(raw, names, sdk_native_probe) if sources[0].startswith(NATIVE_ADAPTER)
                        else instrument(raw, names))
                if output.name == "unicode_text.rs":
                    # wrap and _word have namesakes in the outer Unicode module.
                    adapters = [(path.name, path.read_text(encoding="utf-8"), symbols(parts, path.stem))
                                for path, parts in modules if path.name in ("text_storage.rs", "text_types.rs")]
                    code = instrument_text(code, symbols(inputs_text, "text"), len(inputs_text), adapters)
                if self.sites is not None:
                    self.sites.register(code)
                dest.write_text(code, encoding="utf-8")
            else:
                # Optional ports and slice modules have no SDK probes.
                # Only outputs without sources use the existing build.
                shutil.copyfile(output if sources else BUILD / output.name, dest)
                if output.name == "tokio.rs":
                    isolate_task_host(self.root, dest)
        if missing := self.public - entries:
            raise ValueError("No native probe for " + ", ".join(sorted(missing)))
        self.helpers = entries - self.public
        code = lantern.read_text(encoding="utf-8")
        if self.sites is not None:
            self.sites.register(code)
            # Native adapters have body probes. Only the ordinary RustV
            # translator supplies source line and decision markers.
            names = {key: source for key, source in self.origins.items()
                     if not source.startswith(NATIVE_ADAPTER)}
            for file in docs_api.lantern_sources(self.root):
                for name in definitions(file):
                    names["lantern." + name] = f"{file.relative_to(self.root).as_posix()}/{name}"
            self.sites.index(self.root, declaration_lines, names)
        (self.sdk / "lantern.rs").write_text(instrument(code, self.lantern), encoding="utf-8")

    def lantern_report(self):
        names = set(self.lantern.values())
        return dict(public=len(names), executed=len(names & self.hits), missing=sorted(names - self.hits))

    def report(self):
        source_only = (self.helpers & self.source_hits) - self.hits
        observed = (self.helpers & self.hits) | source_only
        return dict(public=len(self.public), executed=len(self.public & self.hits),
                    helpers=len(self.helpers), observed=len(observed), source_only=sorted(source_only),
                    missing=sorted(self.public - self.hits), untouched=sorted(self.helpers - observed))


def copy_dependencies(events, deps, direct):
    """Pin Cargo's exact artifacts for the whole lifetime of one test SDK."""
    host = docs_api.sdk_packages.HostLibraries(direct=True)
    deps.mkdir()
    for line in events.splitlines():
        event = json.loads(line)
        if event["reason"] != "compiler-artifact" or event["target"]["name"] in direct:
            continue
        host.collect(event)
        for lib in map(Path, event["filenames"]):
            if lib.suffix in {".rlib", ".so", ".dylib", ".dll"}:
                # Another probe build may replace or rewrite the same path
                # after Cargo exits. A symlink would change a running SDK.
                shutil.copy2(lib, deps / host.installed_name(lib))
    return host.manifest()


def install_driver(build, sdk, stage):
    # Manifest and lockfile reads locate the importer beside the running driver.
    for name in (f"rustv{stage}", "rustv-import"):
        shutil.copy2(build / name, sdk / name)


# The bundled Git library owns the regex implementation used by std
# regex. Its instrumented code writes to the same runtime as the tests.
PROBE_FEATURES = (
    "rustv_temp/contract-probes", "rustv_sqlite/contract-probes", "rustv_git/contract-probes",
    "clock_metrics/rustv_std", "host_metrics/rustv_std", "rustv_std/shared-runtime",
)


def compile_sdk(sdk, stage, root=ROOT):
    """Use locked, offline dependencies in a separate Cargo target directory."""
    target = CACHE / "cargo"
    # A stable, content-specific path lets Cargo reuse a matching build while
    # keeping concurrent runs with different sources independent.
    key = hashlib.sha256()
    key.update(bytes.fromhex(sqlite_source.SOURCE))
    key.update(bytes.fromhex(prepare_libgit2.TREE))
    for header in ("zlib.h", "rustv_git_http.h", "rustv_git_regex.h"):
        key.update(hashlib.sha256((root / "stdlib/git_driver" / header).read_bytes()).digest())
    key.update(bytes.fromhex(prepare_aws_lc.TREE))
    key.update(hashlib.sha256((root / "stdlib/aws_lc_driver/configuration.txt").read_bytes()).digest())
    for file in sorted(sdk.glob("*.rs")):
        key.update(file.name.encode())
        key.update(hashlib.sha256(file.read_bytes()).digest())
    source = CACHE / ("src-" + key.hexdigest())
    if not source.is_dir():
        with tempfile.TemporaryDirectory(dir=CACHE) as tmp:
            staging = Path(tmp) / "src"
            staging.mkdir()
            for file in sdk.glob("*.rs"):
                file.rename(staging / file.name)
            try:
                staging.rename(source)
            except OSError:
                if not source.is_dir():
                    raise
    sqlite_source.prepare(source, root / "stdlib/sqlite_driver/sqlite3.c.xz")
    prepare_libgit2.prepare(root, source, bundle=False)
    prepare_aws_lc.prepare(root, source, bundle=False)
    # Cargo reads the small include wrapper next to the workspace.
    # Refuse to mix a changed wrapper with frozen generation inputs.
    wrapper = Path("bootstrap/native_build.rs")
    if (root / wrapper).read_bytes() != (ROOT / wrapper).read_bytes():
        raise ValueError("SQLite build adapter changed during contract run")
    env = dict(os.environ, RUSTV_CORE_DIR=str(source),
               RUSTV_GLOB_RS=str(source / "glob.rs"),
               RUSTV_TIME_RS=str(source / "time.rs"))
    env.setdefault("CARGO_BUILD_JOBS", "4")
    crates = ["rustv_std", "rustv_modules", "rustv_audio", "rustv_parquet"]
    packages = list(docs_api.sdk_packages.NATIVE_PACKAGES)
    command = ["cargo", "build", "--offline", "--locked", "--config", BUILD / "vendor.toml",
               "--config", "profile.dev.opt-level=0",
               "--manifest-path", ROOT / "stdlib/Cargo.toml", "--target-dir", target,
               # Match the installed compiler's record visitors. Shared runtime
               # support remains available to the timer and worker fixtures.
               *docs_api.sdk_packages.DIRECT_FEATURES,
               "--message-format=json-render-diagnostics", "--features",
               ",".join(PROBE_FEATURES),
               # The host adapter is a workspace package named rustv_host_url.
               # Its library is named url and belongs in stdlib-deps.
               "-p", "rustv_host_url",
               *[arg for name in crates + packages for arg in ("-p", name)]]
    # Follow Cargo's artifact records. Some toolchains use per-crate output
    # directories and keeping old artifacts on the search path is unreliable.
    events = subprocess.check_output(command, cwd=ROOT, env=env, text=True)
    manifest = copy_dependencies(events, sdk / "stdlib-deps", crates + packages)
    (sdk / "packages").mkdir()
    (sdk / "packages/host-libraries.txt").write_text(manifest, encoding="utf-8")
    for name in crates + packages:
        library = f"lib{name}.rlib"
        directory = sdk / "packages" if name in packages else sdk
        shutil.copy2(target / "debug" / library, directory / library)
    # This RustV module links against the two measured libraries. An
    # ordinary SDK's copy would bring in a different set of dependencies.
    subprocess.run(["rustc", "--edition=2021", "-A", "unused", "-A", "nonstandard_style",
                    "--crate-type=rlib", "--crate-name", "rustv_lantern",
                    "--extern", f"rustv_std={sdk}/librustv_std.rlib",
                    "--extern", f"rustv_modules={sdk}/librustv_modules.rlib",
                    "-L", sdk, "-L", sdk / "stdlib-deps", source / "lantern.rs",
                    "-o", sdk / "librustv_lantern.rlib"], check=True, cwd=ROOT)
    install_driver(BUILD, sdk, stage)
    # Give the driver a separate identity to avoid sharing normal build cache entries.
    (sdk / "sdk.version").write_text("contract probes " + sdk.name + "\n", encoding="utf-8")


@contextmanager
def measure(stage, root, detailed=False):
    CACHE.mkdir(exist_ok=True, parents=True)
    with tempfile.TemporaryDirectory(dir=CACHE) as directory:
        result = Measurement(Path(directory), root, detailed)
        result.generate()
        # Cargo releases its own lock before we can copy its outputs. Keep
        # writers out until this SDK is independent, then run tests in parallel.
        with (CACHE / "build.lock").open("a+b") as guard:
            cargo_build.lock_build(guard)
            compile_sdk(result.sdk, stage, root)
            result.trial_probes = True
        yield result
