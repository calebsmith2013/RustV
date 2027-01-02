# SPDX-License-Identifier: GPL-3.0-only
"""Exercise the real Make rules with a tiny compiler and SDK in isolation."""
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools"))
import build_portable_sdk
import package_native_sdk
import sdk_packages

ENV = {k: v for k, v in os.environ.items() if k not in ("MAKEFLAGS", "MFLAGS", "MAKELEVEL")}


def native_records(work):
    sdk = package_native_sdk
    assert sdk.record_profile("core") == "none"
    assert sdk.record_profile("gitbox") == "direct"
    assert sdk.record_profile("gitbox", serde=True) == "serde"
    assert sdk.record_profile("gitbox", work) == "serde"
    deps = work / "stdlib-deps"
    deps.mkdir()
    manifest = work / "packages/host-libraries.txt"
    manifest.parent.mkdir()
    for direct in (True, False):
        host = sdk.HostLibraries(direct)
        for name, features in host.features.items():
            file = deps / f"lib{name}-ab12.rlib"
            file.touch()
            target = {"name": name}
            host.collect(dict(target=target, features=[], filenames=[f"lib{name}-old.rlib"]))
            host.collect(dict(target=target, features=sorted(features), filenames=[file]))
        manifest.write_text(host.manifest())
        assert sdk.record_profile("gitbox", work) == ("direct" if direct else "serde")
    workspace = sdk.HostLibraries(True)
    url = work / "liburl.rlib"
    url.write_bytes(b"abc")
    workspace.collect(dict(target={"name": "url"}, features=["std"], filenames=[url]))
    installed = workspace.installed_name(url)
    assert installed == "liburl-ba7816bf8f01cfea.rlib"
    assert workspace.manifest().splitlines() == ["records direct", f"url {installed}"]
    assert workspace.installed_name(Path("libother.rlib")) == "libother.rlib"
    for macro in ("serde_derive-0a.dll", "libserde_derive-aB.dylib"):
        sdk.check_record_artifacts("serde", [Path(macro)])
    sdk.check_record_artifacts("direct", [Path("liburl-dead.rlib")])
    for action in [
        lambda: sdk.record_profile("core", serde=True),
        lambda: sdk.HostLibraries(True).manifest(),
        lambda: sdk.HostLibraries(True).collect({"target": {"name": "serde_core"}}),
        lambda: host.collect(dict(target={"name": "url"}, features=["std"], filenames=["liburl-0.rlib"])),
        lambda: sdk.check_record_artifacts("direct", [Path("libserde-123.rlib")]),
        lambda: sdk.check_record_artifacts("direct", [Path("serde_derive-02.dll")]),
        lambda: sdk.check_record_artifacts("serde", [Path("libserde_derive-12.rlib")]),
        lambda: sdk.check_record_artifacts("serde", [Path("libother_serde_derive-0a.so")]),
    ]:
        try:
            action()
        except (ValueError, RuntimeError):
            continue
        raise AssertionError("accepted invalid native record dependencies")
    row = "url liburl-ab12.rlib\n"
    for invalid in ["", row, "records direct\n", "records direct\n"+row*2,
                    "records direct\nurl liburl-0000.rlib\n", "records direct\nurl ../liburl-ab12.rlib\n"]:
        manifest.write_text(invalid)
        try:
            sdk.record_profile("gitbox", work)
        except ValueError:
            continue
        raise AssertionError(invalid)


def importer_switch(work):
    """Switch SDK roots in one Cargo target, including a move to older inputs."""
    # Exercise the actual seed and its OUT_DIR. Use an identity translator so
    # that this test only needs Cargo and rustc, with no crate downloads.
    first, second = work / "first", work / "second"
    first.mkdir()
    seed = ROOT / "bootstrap/importer"
    for filename in ("build.rs", "entry.rs"):
        shutil.copyfile(seed / filename, first / filename)
    # No registry crates are needed to build the translator itself.
    import tomllib
    manifest = ROOT / "tools/rust-import/Cargo.toml"
    assert not tomllib.loads(manifest.read_text()).get("build-dependencies")
    (first / "native_builder.rs").write_text(
        "pub fn rv_translate(raw: String) -> Result<String,String> { Ok(raw) }\n"
    )
    (first / "Cargo.toml").write_text(
        '[package]\nname="switch"\nversion="0.0.0"\nedition="2021"\n'
        '[[bin]]\nname="switch"\npath="entry.rs"\n[workspace]\n'
    )
    (first / "src").mkdir()
    for source in (ROOT / "tools/rust-import/src").glob("*.rv"):
        (first / "src" / source.name).touch()
    shutil.copytree(first, second)
    for root in (first, second):
        module = root / "src/main.rv"
        module.write_text('fn main() { print!("' + root.name + '"); }\n')
        os.utime(module, (1_600_000_000, 1_600_000_000))
    for root in (first, second, first):
        run = subprocess.run(
            ["cargo", "run", "--quiet", "--offline", "--target-dir", work / "target"],
            env=dict(ENV, RUSTV_CORE_DIR=str(root)), cwd=root, check=True,
            stdout=subprocess.PIPE, text=True,
        )
        assert run.stdout == root.name, (root.name, run.stdout)


def portable_seed(work):
    from unittest.mock import patch

    builder = build_portable_sdk
    host = "test-host"
    generated = work / "portable-generated" / host
    sdk = work / "kit"
    sdk.mkdir()
    seed = sdk / ("rustv0" + builder.SUFFIX)
    bootstrap = generated / ("bootstrap" + builder.SUFFIX)
    env = {}
    installed = sdk / ("rustv1" + builder.SUFFIX)
    env.update(CARGO_BUILD_TARGET="foreign-target", CARGO_TARGET_TEST_HOST_LINKER="host linker")
    with patch.object(builder.subprocess, "run") as run:
        builder.build_seed(seed, generated, env, host)
        builder.build_driver(installed, env, host, "stage1")
        assert env["RUSTV_CORE_DIR"] == str(generated)
        raw, translate, portable, driver = run.call_args_list
        assert translate.args[0] == [
            bootstrap, "emit-sync", *sdk_packages.SHA256_SOURCES, "-o", generated / "seed_digests.rs"]
        for call, output, flags in ((raw, bootstrap, []), (portable, seed, ["portable_sdk"]),
                                    (driver, installed, ["portable_sdk", "rv_scanner", "rv_prebuilt"])):
            args = call.args[0]
            assert args[0] == "rustc" and args[-3:] == ["bootstrap/compiler.rs", "-o", output]
            assert args[args.index("--target") + 1] == host and "linker=host linker" in args
            assert [args[i+1] for i, arg in enumerate(args) if arg == "--cfg"] == flags
            assert call.kwargs == dict(cwd=ROOT, env=env, check=True)
    assert all(source.is_file() for source in sdk_packages.SHA256_SOURCES)


def source_files(filename):
    # Follow both includes and out-of-line modules, including cfg-specific
    # sources. A host-only dep-info file would miss the other platforms.
    found = set()
    assets = set()
    entry = ROOT / "bootstrap" / filename
    queue = [entry]
    while queue:
        path = queue.pop()
        if path in found:
            continue
        found.add(path)
        code = path.read_text(encoding="utf-8")
        for name in re.findall(r'include_(?:str|bytes)!\("([^"]+\.rv)"\)', code):
            assets.add((path.parent / name).resolve())
        for name in re.findall(r'include!\("([^"]+\.rs)"\)', code):
            queue.append((path.parent / name).resolve())
        if path == entry and filename == "compiler.rs":
            # Portable-only modules are compiled by the SDK builder.
            code = re.sub(r'^#\[cfg\(portable_sdk\)\]\s*mod \w+;', '', code, flags=re.M)
        modules = re.findall(
            r'^(?:#\[path = "([^"]+)"\]\s*)?(?:pub(?:\(crate\))? )?mod (\w+);', code, re.M)
        for override, name in modules:
            if override:
                child = path.parent / override
            else:
                folder = path.parent if path == entry or path.stem in ("lib", "mod") else path.with_suffix("")
                child = folder / (name + ".rs")
                if not child.is_file():
                    child = folder / name / "mod.rs"
            queue.append(child.resolve())
    return {p.relative_to(ROOT).as_posix() for p in found | assets}


def compiler_inputs():
    # Read actual prerequisites without executing a compiler recipe. The
    # bundled driver includes the host-only and prebuilt-only modules.
    database = subprocess.check_output(
        ["make", "-npRr", "-f", "Makefile", "-f", "-", "compiler-inputs"],
        cwd=ROOT, env=ENV, text=True, input="compiler-inputs:\n\t@:\n").splitlines()

    def requires(name, expected, excluded=()):
        prefix = "build/" + name + ":"
        listed = {word for line in database if line.startswith(prefix + " ")
                  for word in line.split()[1:]}
        assert expected <= listed, (name, sorted(expected - listed))
        assert listed.isdisjoint(excluded), (name, sorted(listed.intersection(excluded)))

    requires("rustv-linux-driver", source_files("compiler.rs"))
    seed = {"bootstrap/package_scope.rs", "bootstrap/library.rs", "compiler/escapes.rv"}
    database_tool = {"bootstrap/database.rs"} | {
        p.relative_to(ROOT).as_posix() for p in (ROOT / "tools/project").glob("db_*.rv")}
    requires("rustv0", seed, excluded=database_tool)
    staged = {"bootstrap/closure_bindings.rs", "bootstrap/trace_binding.rs"} | database_tool
    for name in ("rustv1", "rustv2", "rustv-frontend.wasm"):
        requires(name, seed | staged)


def source_inputs():
    expected = {p for p in source_files("native_runtime.rs")
                if Path(p).parent == Path("bootstrap") and p.endswith(".rs")}
    runtime, core, adapters, outputs, support = subprocess.check_output(
        ["make", "-s", "-f", "Makefile", "-f", "-", "source-inputs"],
        cwd=ROOT, env=ENV, text=True, input=(
            "source-inputs:\n"
            "\t$(info $(RUNTIME_SOURCES))\n"
            "\t$(info $(CORE_FILES))\n"
            "\t$(info $(MODULE_INPUTS))\n"
            "\t$(info $(CORE_MODULES))\n"
            "\t$(info $(SDK_SUPPORT))\n")).splitlines()
    assert set(runtime.split()) == expected, set(runtime.split()) ^ expected
    native = {Path(output).stem for output in outputs.split()}
    portable = set(build_portable_sdk.CORE_MODULES)
    assert len(portable) == len(build_portable_sdk.CORE_MODULES)
    registry = (ROOT / "stdlib/modules/shared_modules.rv").read_text()
    shared = re.findall(r"^shared_module!\((\w+)\);$", registry, re.M)
    assert shared and shared == sorted(set(shared)) and set(shared) <= native & portable
    assert "build/shared_modules.rs" in support.split()
    assert native - portable == {"http", "mssql"} and not portable - native, native ^ portable

    with tempfile.TemporaryDirectory(prefix="RustV native SDK ") as temp:
        work = Path(temp)
        generated = set()

        def prepare_importer():
            assert {"compression", "library_archive", "import_manifest", "native_builder"} <= generated, generated
            assert "rustv-import" not in generated
            generated.add("rustv-import")

        stale = None
        callbacks = {"host_canvas", "host_engine"}

        def record(name, sources, *options):
            if name == "db":
                assert options == ("emit-module", "--sdk-module", "db")
                assert sources == [ROOT / f"core/database/{stem}.rv"
                                   for stem in ("db", "db_schema", "db_schema_order")]
            if name == "pki_names":
                assert options == ("emit-sync", "--inline")
                assert sources == [ROOT / "core/net/pki_names.rv", ROOT / "core/url/url_address.rv"]
            if name == "pki_pem":
                assert options == ("emit-sync", "--inline")
                assert sources == [ROOT / "core/net/pki_pem.rv"]
            if name in ("pki_server", "pki_bundle", "pki_alg_id", "pki_containers", "rustls-pki-types"):
                leaf = "lib" if name == "rustls-pki-types" else name.removeprefix("pki_")
                assert options == ("project", "lower")
                assert sources == [ROOT / ("stdlib/pki_types/" + leaf + ".rv")]
            if name == "integer_digits":
                assert options == ("emit-sync", "--inline")
                assert sources == [ROOT / "core/json/integer_digits.rv"]
            if name == "itoa":
                assert options == ("project", "lower")
                assert sources == [ROOT / "stdlib/integer_text/lib.rv"]
            if name == "matching_bytes":
                assert options == ("emit-sync", "--inline")
                assert sources == [ROOT / "core/bytes/byte_search.rv", ROOT / "core/bytes/matching_bytes.rv"]
            if name == "memchr":
                assert options == ("project", "lower")
                assert sources == [ROOT / "stdlib/byte_matches/lib.rv"]
            if name == "json_host_scan":
                assert options == ("emit-sync", "--inline")
                from contract_adapters import JSON_SCAN
                assert sources == [ROOT / f"core/{part}.rv" for part in JSON_SCAN]
            if name == "serde_json":
                assert options == ("project", "lower")
                assert sources == [ROOT / "stdlib/json_host/lib.rv"]
            if name == "float_digits":
                assert options == ("emit-sync", "--inline")
                assert sources == [ROOT / "core/text/decimal_parse.rv", ROOT / "core/text/decimal_shortest.rv",
                                   ROOT / "core/csv/csv_float.rv"]
            if name == "zmij":
                assert options == ("project", "lower")
                assert sources == [ROOT / "stdlib/float_text/lib.rv"]
            if name == "buffer_window":
                assert options == ("emit-sync", "--inline")
                assert sources == [ROOT / "core/bytes/buffer_window.rv"]
            if name == "pkg_bytes":
                assert options == ("project", "lower")
                assert sources == [ROOT / "stdlib/async_bytes/lib.rv"]
            if name == "async_entry":
                assert options == ("emit-sync", "--inline")
                assert sources == [ROOT / "core/runtime/async_entry.rv"]
            if name in ("shared_dispatch", "shared_signals", "shared_stream"):
                assert options == ("emit-sync", "--inline")
                assert sources == [ROOT / f"core/runtime/{name}.rv"]
            if name == "tokio" or name in ("shared_engine", "shared_runtime", "shared_task",
                                           "shared_budget", "shared_time", "shared_sync",
                                           "shared_io", "shared_fs", "shared_select"):
                assert options == ("project", "lower")
                stem = "lib" if name == "tokio" else name
                assert sources == [ROOT / f"stdlib/shared_runtime/{stem}.rv"]
            if name == "tokio-macros":
                assert options == ("project", "lower")
                assert sources == [ROOT / "stdlib/async_macros/lib.rv"]
            if name == "identifier_ranges":
                assert options == ("emit-sync", "--inline")
                assert sources == [ROOT / "core/unicode/identifier_ranges.rv"]
            if name == "unicode-ident":
                assert options == ("project", "lower")
                assert sources == [ROOT / "stdlib/identifier/lib.rv"]
            if name == "macro_tokens":
                assert options == ("emit-sync", "--inline")
                assert sources == [ROOT / "core/runtime/macro_tokens.rv"]
            if name == "pin_fields":
                assert options == ("emit-sync", "--inline")
                assert sources == [ROOT / "core/runtime/pin_fields.rv"]
            if name == "pin-project-lite":
                assert options == ("project", "lower")
                assert sources == [ROOT / "stdlib/pin_projections/lib.rv"]
            if name == "record_derive":
                assert options == ("emit-sync", "--inline")
                assert sources == [ROOT / "core/runtime/record_derive.rv"]
            if name in ("record_signatures", "record_limits"):
                assert options == ("emit-sync", "--inline")
                assert sources == [ROOT / f"core/runtime/{name}.rv"]
            if name == "serde":
                assert options == ("project", "lower")
                assert sources == [ROOT / "stdlib/record_api/lib.rv"]
            if name == "serde_derive":
                assert options == ("project", "lower")
                assert sources == [ROOT / "stdlib/record_macros/lib.rv"]
            if name == "input_cursor":
                assert options == ("emit-sync", "--inline")
                assert sources == [ROOT / "core/bytes/input_cursor.rv"]
            if name == "zeroize":
                assert options == ("project", "lower")
                assert sources == [ROOT / "stdlib/secret_memory/lib.rv"]
            if name == "subtle":
                assert options == ("project", "lower")
                assert sources == [ROOT / "stdlib/tls_compare/lib.rv"]
            if name == "once_cell":
                assert options == ("project", "lower")
                assert sources == [ROOT / "stdlib/once_value/lib.rv"]
            if name == "untrusted":
                assert options == ("project", "lower")
                assert sources == [ROOT / "stdlib/byte_input/lib.rv"]
            if name in ("aws_lc_build", "aws_lc_errors"):
                prefix = [ROOT / "core/system/native_tools.rv"] if name == "aws_lc_build" else []
                assert sources == [*prefix, ROOT / f"core/system/{name}.rv"]
                assert options == ("emit-sync", "--inline")
            if name == "tls_session":
                assert options == ("emit-sync", "--inline")
                assert sources == sorted((ROOT / "core/net").glob("session_*.rv"))
            if name == "rustv_tls" or name.startswith("session_"):
                assert options == ("project", "lower")
                stem = "lib" if name == "rustv_tls" else name
                assert sources == [ROOT / f"stdlib/tls_sessions/{stem}.rv"]
            if name == "cert_policy":
                assert options == ("emit-sync", "--inline")
                assert sources == [ROOT / "core/time/civil_calendar.rv", *sorted((ROOT / "core/net").glob("cert_*.rv"))]
            if name == "rustls-webpki" or name.startswith("certificate_"):
                assert options == ("project", "lower")
                stem = "lib" if name == "rustls-webpki" else name
                assert sources == [ROOT / f"stdlib/certificate_checks/{stem}.rv"]
            if name == "tls_material":
                assert options == ("emit-sync", "--inline")
                assert sources == [ROOT / "core/net/tls_material.rv", ROOT / "core/net/hpke_schedule.rv",
                                   ROOT / "core/net/tls_groups.rv", ROOT / "core/net/tls_frames.rv", ROOT / "core/net/tls_keys.rv"]
            if name == "aws-lc-rs" or name.startswith("provider_"):
                assert options == ("project", "lower")
                stem = "lib" if name == "aws-lc-rs" else name
                assert sources == [ROOT / f"stdlib/tls_provider/{stem}.rv"]
            if name in ("aws-lc-sys", "aws-lc-sys_build"):
                assert options == ("project", "lower")
                assert sources == [ROOT / ("tools/aws_lc_build.rv" if name.endswith("_build")
                                           else "stdlib/aws_lc_driver/lib.rv")]
            if name in ("git_stream", "git_vector", "git_lines", "git_filters", "git_oid", "git_buffers", "git_strings", "git_calendar", "git_signatures", "git_refspec", "git_mailmap", "git_pool", "git_allocation", "git_lifetime", "git_index_map", "git_options", "git_values", "git_backend", "git_divergence", "git_utility", "git_reflog", "git_refdb", "git_fetchhead"):
                assert sources == [ROOT / f"stdlib/git_driver/{name[4:]}.rv"]
                assert options == ("project", "lower")
            if name == "git_http":
                assert options == ("emit-sync", "--slices")
                assert sources == [ROOT / "core/git/git_http.rv"]
            if name == "git_zlib":
                assert options == ("emit-sync", "--slices")
                assert sources == [ROOT / f"core/compression/{part}.rv" for part in
                                   ("checksum", "deflate", "inflate", "zlib_read", "zlib_write")]
            if name == "git_build":
                assert sources == [ROOT / "core/system/native_tools.rv", ROOT / "core/git/git_build.rv"]
                assert options == ("emit-sync", "--inline")
            if name in ("rustv_git_build", "rustv_git"):
                assert options == ("project", "lower")
                assert sources == [ROOT / ("tools/git_build.rv" if name == "rustv_git_build" else "stdlib/git_driver/lib.rv")]
            if name == "sqlite_build":
                assert sources == [ROOT / "core/system/native_tools.rv", ROOT / "core/database/sqlite_build.rv"]
                assert options == ("emit-sync", "--inline")
            if name == "native_builder":
                assert sources == sorted((ROOT / "tools/native").glob("*.rv")) and sources
                assert options == ("emit-sync", "--inline")
            if name == "import_manifest":
                assert ROOT / "tools/rust-import/pack.rv" in sources
                assert ROOT / "tools/rust-import/workspace.rv" in sources
                assert ROOT / "compiler/project_manifest.rv" in sources
                assert ROOT / "tools/rust-import/schema.rv" in sources
            if options == ("project", "lower"):
                assert "rustv-import" in generated, name
            if name in sdk_packages.PACKAGE_SUPPORT:
                assert options == ("project", "lower")
                assert sources == [ROOT / sdk_packages.PACKAGE_SUPPORT[name]], name
            assert name not in generated, name
            for source in sources:
                assert source.is_file(), source
            generated.add(name)
            output = work / (name + ".rs")
            if name == "gitbox_storage" or name.startswith("gitbox_host_"):
                assert options == ("project", "lower")
                path = "lib" if name == "gitbox_storage" else "host/" + name.removeprefix("gitbox_host_")
                assert sources == [ROOT / "ports/gitbox/storage" / (path + ".rv")]
                output.touch()
            elif name in sdk_packages.RUNTIME_HOST:
                assert options == ("project", "lower")
                assert sources == [sdk_packages.RUNTIME_HOST[name]]
                output.touch()
            elif name in sdk_packages.MODULE_HOST:
                assert options == ("project", "lower")
                assert sources == [sdk_packages.MODULE_HOST[name]]
                output.touch()
            elif name in sdk_packages.VALUE_HOST:
                assert options == ("project", "lower")
                assert sources == [sdk_packages.VALUE_HOST[name]]
                if name in sdk_packages.VALUE_SEEDS:
                    shutil.copyfile(ROOT / "bootstrap/values" / output.name, output)
                    if stale == name:
                        output.write_bytes(b"stale")
                else:
                    output.touch()
            elif name in callbacks:
                assert options == ("project", "lower")
                base = name.removeprefix("host_")
                assert sources == [ROOT / "native/synchronous" / (base + ".rv")]
                shutil.copyfile(ROOT / "bootstrap/lantern" / (base + ".rs"), output)
                if stale == name:
                    output.write_bytes(b"stale")
            else:
                output.touch()

        package_native_sdk.generate_native(work, record, "core", prepare_importer)
        core_runtime = {"scanner", "manifest", "sdk_image", "mount_table", "unix_open", "publish_policy", "compression",
                        "library_archive", "import_manifest", "native_builder", "rustv-import", "blocking_jobs", "child_jobs", "clock_session",
                        "texture_pixels", "texture_png", "runtime_documents", "ready_tasks", "timer_queue", "task_blocking", "task_budget", "task_children",
                        "task_serial", "task_timers", "task_session", "task_replay"}
        assert generated == core_runtime | sdk_packages.RUNTIME_HOST.keys(), generated
        for name in sdk_packages.RUNTIME_HOST:
            assert f"build/{name}.rs" in support.split(), name
        generated.clear()
        package_native_sdk.generate_native(work, record, "gitbox", prepare_importer)
        assert (work / "sqlite3.c").is_file()
        assert {"serde_core", "serde_core_build", "record_signatures", "record_limits", "record_de",
                "record_ser", "record_inputs", "record_write_values", "record_read_values"} <= generated
        assert {"shared_dispatch", "shared_signals", "shared_stream", "tokio", "shared_engine",
                "shared_runtime", "shared_task", "shared_budget", "shared_time", "shared_sync",
                "shared_io", "shared_fs", "shared_select"} <= generated
        assert {"rustv_git", "git_build", "rustv_git_build", "git_zlib", "git_stream", "git_vector", "git_lines", "git_filters", "git_oid", "git_buffers", "git_strings", "git_calendar", "git_signatures", "git_refspec", "git_mailmap", "git_pool", "git_allocation", "git_lifetime", "git_index_map", "git_options", "git_values", "git_backend", "git_divergence", "git_utility", "git_reflog", "git_refdb", "git_fetchhead", "git_http"} <= generated
        assert {"tls_session", "rustv_tls", "session_responder", "session_initiator"} <= generated
        assert {p.stem for p in (ROOT / "stdlib/tls_sessions").glob("session_*.rv")} <= generated
        assert {"cert_policy", "rustls-webpki", "certificate_algorithms", "certificate_paths"} <= generated
        assert {p.stem for p in (ROOT / "stdlib/certificate_checks").glob("certificate_*.rv")} <= generated
        assert {"tls_material", "aws-lc-rs", "provider_digest", "provider_agreement", "provider_signature"} <= generated
        assert {p.stem for p in (ROOT / "stdlib/tls_provider").glob("provider_*.rv")} <= generated
        assert {"aws-lc-sys", "aws-lc-sys_build", "aws_lc_build", "aws_lc_errors"} <= generated
        required = native | {Path(output).stem for output in support.split()}
        storage = ROOT / "ports/gitbox/storage"
        assert not list(storage.rglob("*.rs"))
        storage_adapters = {"gitbox_host_" + src.stem for src in (storage / "host").glob("*.rv")}
        assert storage_adapters == {name for name in required if name.startswith("gitbox_host_")}
        assert "gitbox_storage" in required
        required |= callbacks
        required |= {"rustv_audio", "rustv_audio_device", "pcm_alsa", "pcm_audio_queue",
                     "pcm_wave_out", "pcm_unavailable"}
        required.update(sdk_packages.VALUE_HOST)
        required.update(sdk_packages.RUNTIME_HOST)
        required.update(sdk_packages.MODULE_HOST)
        required.update(("rustv_modules", "standalone", "host_socket_io", "host_tcp_stream",
                         "rustv_modules_test_portable", "http_component"))
        assert required <= generated, required - generated
        assert "rustv-import" in generated
        generated.clear()
        build_portable_sdk.generate_library(work, record, prepare_importer=prepare_importer,
                                           headless=True)
        assert {"net_host", "tls_client", "tls_identity", "hash_compare", "rustv-import"} | callbacks <= generated
        assert sdk_packages.VALUE_HOST.keys() <= generated
        assert sdk_packages.RUNTIME_HOST.keys() <= generated
        assert sdk_packages.MODULE_HOST.keys() <= generated
        assert sdk_packages.PACKAGE_SUPPORT.keys() <= generated
        assert "color_host" in generated
        assert not {"qr_host", "raster_host", "raster_filters"} & generated
        for stale in sorted(callbacks | sdk_packages.VALUE_SEEDS):
            generated.clear()
            try:
                build_portable_sdk.generate_library(work, record, prepare_importer=prepare_importer)
            except RuntimeError as error:
                kind = "engine" if stale in callbacks else "value"
                name = stale.removeprefix("host_") if stale in callbacks else stale
                assert f"stale {kind} seed {name}.rs" in str(error), error
            else:
                raise AssertionError(f"accepted stale {stale}")
        native_records(work)

    # A new subdirectory must still participate in incremental builds.
    files = {p.relative_to(ROOT).as_posix() for p in (ROOT / "core").rglob("*.rv")}
    assert set(core.split()) == files, set(core.split()) ^ files
    # Pinned engines have their own source checks. Local Cargo output may
    # include generated Rust files and is never part of the SDK sources.
    library = ROOT / "stdlib"
    rust_sources = []
    for directory, children, files in os.walk(library):
        root = Path(directory)
        children[:] = [name for name in children if name not in {"target", "build"} and
                       (root != library or name not in {"lantern", "rustv-sdl", "vendor"})]
        rust_sources.extend((root / name).relative_to(ROOT).as_posix()
                            for name in files if name.endswith(".rs"))
    assert not rust_sources, f"expected RustV library sources, found {sorted(rust_sources)}"
    system = ROOT / "native/system"
    assert set(system.glob("*.rv")) == set(sdk_packages.SYSTEM_HOST.values())
    assert not list(system.rglob("*.rs"))
    sources = {p.relative_to(ROOT).as_posix() for p in sdk_packages.MODULE_HOST.values()}
    assert sources == set(adapters.split()), sources ^ set(adapters.split())
    for name in ("rustv_modules", "rustv_modules_test_portable", "standalone"):
        assert f"build/{name}.rs" in support.split()


def copy_rules(root):
    shutil.copyfile(ROOT / "Makefile", root / "Makefile")
    shutil.copytree(ROOT / "mk", root / "mk")


def visual_interface(root):
    # The two outputs are hashed into sdk.version. A fresh temporary source
    # directory on each invocation must leave those hashes unchanged.
    build = root / "build"
    build.mkdir()
    (root / "tools").mkdir()
    copy_rules(root)
    (root / "tools/lantern_interface.py").write_text(
        """print('include!("lantern_api.rs"); pub const SOURCE: &str = file!();')\n""")
    (build / "lantern_api.rs").write_text("pub const API: &str = file!();\n")
    outputs = [build / f"librustv_visual_check.{ext}" for ext in ("rmeta", "rlib")]

    def compile_pair():
        subprocess.run(["make", "-s", "-o", "build/lantern_api.rs", "-o", "build/librustv_lantern.rlib",
                        "build/librustv_visual_check.rlib"], cwd=root, env=ENV, check=True, timeout=30)
        assert not list(build.glob(".rustv-interface.*"))
        return [path.read_bytes() for path in outputs]

    first = compile_pair()
    for path in outputs:
        path.unlink()
    assert compile_pair() == first
    assert all(b".rustv-interface." not in blob for blob in first)


def profile_outputs(root):
    """The direct SDK can reuse Cargo intermediates without sharing final outputs."""
    copy_rules(root)
    (root / "tools").mkdir()
    (root / "build/direct-sdk").mkdir(parents=True)
    (root / "build/serde-sdk").mkdir()
    (root / "tools/build_std.py").write_text("""from pathlib import Path
import os
import sys
base = Path("build/direct-sdk") if "--direct-records" in sys.argv else Path("build")
if "--serde-records" in sys.argv:
    base = Path("build/serde-sdk")
for name in ("libcore.rlib", "sdk-deps.list"):
    (base / name).write_text(os.environ.get("CARGO_BUILD_BUILD_DIR", "default"))
""")
    # Check that a prerequisite builds under its own environment even
    # when it is first reached through the direct SDK.
    shared = root / "probe.mk"
    shared.write_text('runtime.rs:\n\t@printf "%s" "$$CARGO_BUILD_BUILD_DIR" > $@\n')
    command = ["make", "-s", "-B", "-j2", "-f", "Makefile", "-f", "probe.mk",
               "build/direct-sdk/sdk-deps.list", "build/serde-sdk/sdk-deps.list", "build/libcore.rlib",
               "RUST_HOST=test", "COMPILER_SOURCES=", "SDK_INPUTS=runtime.rs", "CORE_MODULES=",
               "SDK_ARTIFACTS=build/libcore.rlib build/sdk-deps.list", "SDK_SUPPORT="]
    env = {k: v for k, v in ENV.items() if k != "CARGO_BUILD_BUILD_DIR"}
    for external in ("", str(root / "existing cache")):
        if external:
            env["CARGO_BUILD_BUILD_DIR"] = external
        subprocess.run(command, cwd=root, env=env, check=True, timeout=30)
        assert (root / "runtime.rs").read_text() == external
        for name in ("libcore.rlib", "sdk-deps.list"):
            assert (root / "build" / name).read_text() == (external or "default")
            expected = external or str(root.resolve() / "build/cargo")
            assert (root / "build/direct-sdk" / name).read_text() == expected
            assert (root / "build/serde-sdk" / name).read_text() == expected


def exercise(root):
    for folder in ("build", "core", "tools"):
        (root / folder).mkdir()
    copy_rules(root)
    source = root / "core/graph.rv"
    source.write_text("one")
    driver = root / "build/rustv0"
    driver.write_text("""#!/usr/bin/env python3
from pathlib import Path
import sys
source = Path(sys.argv[4])
assert sys.argv[1:4] == ["emit-module", "--sdk-module", "graph"] and sys.argv[5] == "-o"
with open("events", "a") as log:
    log.write("emit ")
value = source.read_text()
Path(sys.argv[6]).write_text(value)
if value == "fail":
    sys.exit(1)
if value == "edit":
    source.write_text("two")
""")
    driver.chmod(0o755)
    (root / "tools/build_std.py").write_text("""from pathlib import Path
import os
with open("events", "a") as log:
    log.write("build ")
for name in ("libcore.rlib", "sdk-deps.list"):
    dest = Path("build") / name
    dest.write_text(Path("build/graph.rs").read_text())
    os.utime(dest, (1, 1))  # Cargo can return an old library from its cache.
""")
    runtime = root / "runtime.rs"
    runtime.touch()
    output = root / "build/graph.rs"
    compiled = root / "build/libcore.rlib"

    def make(expected, fail=False):
        log = root / "events"
        log.write_text("")
        command = ["make", "-s", "-j2", "build/libcore.rlib", "build/sdk-deps.list",
                   "RUST_HOST=test", "COMPILER_SOURCES=", "SDK_INPUTS=runtime.rs", "CORE_MODULES=build/graph.rs",
                   "SDK_ARTIFACTS=build/libcore.rlib build/sdk-deps.list", "SDK_SUPPORT=",
                   "-o", "build/toolchain.id"]
        result = subprocess.run(command, cwd=root, env=ENV, text=True, capture_output=True, timeout=30)
        assert bool(result.returncode) == fail, result
        assert log.read_text().split() == expected.split(), (log.read_text(), expected, result)
        assert not list((root / "build").glob(".graph.rs.*"))
        return result.stderr

    make("emit build")
    before = output.stat()
    make("")
    (root / "mk/check/standard.mk").touch()
    make("")
    (root / "mk/library.mk").touch()
    make("emit")
    make("")
    driver.touch()
    make("emit")
    assert before.st_ino == output.stat().st_ino and before.st_mtime_ns == output.stat().st_mtime_ns
    make("")
    source.write_text("fail")
    make("emit", fail=True)
    make("emit", fail=True)
    assert output.read_text() == compiled.read_text() == "one"
    source.write_text("edit")
    make("emit build")
    assert compiled.read_text() == "edit"
    make("emit build")
    assert compiled.read_text() == "two"
    make("")
    runtime.touch()
    make("build")
    compiled.unlink()
    make("build")
    output.unlink()
    make("emit build")
    make("")

    # A primary source can move without changing the generated filename.
    # Duplicate basenames must fail before the compiler is invoked.
    nested = root / "core/family/codec/graph.rv"
    nested.parent.mkdir(parents=True)
    nested.write_text("three")
    error = make("", fail=True)
    assert "core/graph.rv" in error and "core/family/codec/graph.rv" in error, error
    source.unlink()
    make("emit build")
    assert compiled.read_text() == "three"
    make("")


compiler_inputs()
source_inputs()
with tempfile.TemporaryDirectory(prefix="RustV portable seed ") as work:
    portable_seed(Path(work))
with tempfile.TemporaryDirectory(prefix="RustV visual interface ") as work:
    visual_interface(Path(work))
with tempfile.TemporaryDirectory(prefix="RustV record profiles ") as work:
    profile_outputs(Path(work))
with tempfile.TemporaryDirectory(prefix="RustV importer seeds ") as work:
    importer_switch(Path(work))
with tempfile.TemporaryDirectory(prefix="RustV generated sources ") as work:
    exercise(Path(work))
print("Generated sources retain timestamps and recover from failures, concurrent edits and missing outputs")
