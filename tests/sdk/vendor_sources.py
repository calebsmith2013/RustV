"""Validate archives, cached sources and Cargo resolution with no user cache."""
from contextlib import contextmanager
import hashlib
from io import BytesIO
import json
import os
from pathlib import Path
import subprocess
import sys
import tarfile
import tempfile
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools"))
import vendor_sdk
import build_portable_sdk
import contract_coverage
from package_portable_release import HOSTS
import sdk_packages
import sqlite_source
import prepare_libgit2
import prepare_aws_lc
import stdlib_progress
import syntax_tables


class ShortReads(BytesIO):
    def read(self, size):
        return super().read(min(size, 73))


for length in (0, 1, 65535, 65536, 65537, 3 * 65536):
    payload = b"v" * length
    for stream in (BytesIO, ShortReads):
        assert vendor_sdk.stream_hash(stream(payload)) == hashlib.sha256(payload).hexdigest()


@contextmanager
def rejected(message):
    try:
        yield
    except ValueError as error:
        assert message in str(error), error
    else:
        raise AssertionError("accepted invalid source: " + message)


with tempfile.TemporaryDirectory() as td:
    # vendor.toml uses a resolved path. On macOS the temporary directory
    # may be reached through /var while Cargo reports /private/var.
    build = Path(td).resolve()
    listed = list(vendor_sdk.inventory())
    assert not listed, listed
    # The in-memory browser targets have no external packages. The
    # compatibility engine retains its own lock for older overrides.
    for folder in ("playground", "web/console"):
        assert not list(vendor_sdk.packages(ROOT / folder))
    assert "constant_time_eq" not in {p["name"] for p in vendor_sdk.packages(ROOT / "web")}
    assert vendor_sdk.graphics_pins(vendor_sdk.GRAPHICS) == vendor_sdk.GRAPHICS.read_bytes()
    # The engine is an independent, pinned input to native builds.
    git, bundled = prepare_libgit2.prepare(ROOT, build)
    assert prepare_libgit2.fingerprint(git) == prepare_libgit2.TREE
    assert b"unsigned char *storage;" in (git / "libgit2/src/util/zstream.h").read_bytes()
    assert b"rustv_git_str_format(" in (git / "libgit2/src/util/rustv_git_args.c").read_bytes()
    assert b"rustv_git_index_field(" in (git / "libgit2/src/libgit2/index.c").read_bytes()
    assert (build / "git_engine.id").read_text().strip() == git.name
    assert set(prepare_libgit2.SOURCES) == {"libgit2.tar.xz", "libssh2.tar.xz"}
    assert not (git / "zlib").exists()
    assert (build / "git_zlib.h").read_bytes() == (ROOT / "stdlib/git_driver/zlib.h").read_bytes()
    assert (build / "rustv_git_http.h").read_bytes() == (ROOT / "stdlib/git_driver/rustv_git_http.h").read_bytes()
    assert (build / "rustv_git_regex.h").read_bytes() == (ROOT / "stdlib/git_driver/rustv_git_regex.h").read_bytes()
    assert b"#include <rustv_git_regex.h>" in (git / "libgit2/src/util/regexp.c").read_bytes()
    assert b"#include <rustv_git_http.h>" in (git / "libgit2/src/libgit2/transports/httpclient.c").read_bytes()
    assert not list(git.rglob("*.rs"))
    assert {p.name for p in bundled} == {*prepare_libgit2.SOURCES, *prepare_libgit2.PATCHES,
                                         "NOTICE.txt", "libgit2-COPYING", "libssh2-COPYING", "zlib.h",
                                         "rustv_git_http.h", "rustv_git_regex.h", "SHA256SUMS"}
    for line in (build / "sources/git-engine/SHA256SUMS").read_text().splitlines():
        expected, name = line.split("  ")
        assert vendor_sdk.sha256(build / "sources/git-engine" / name) == expected
    stamp = (git / "libgit2/include/git2.h").stat().st_mtime_ns
    assert prepare_libgit2.prepare(ROOT, build, bundle=False) == (git, [])
    assert (git / "libgit2/include/git2.h").stat().st_mtime_ns == stamp
    for file in ("libgit2/src/libgit2/checkout.c", "libgit2/src/libgit2/transports/ssh_libssh2.c",
                 "libgit2/src/util/rustv_git_args.c",
                 "libgit2/src/util/regexp.c", "libssh2/src/agent.c"):
        old = (git / file).read_bytes()
        (git / file).write_bytes(old + b"changed")
        with rejected("modified Git engine"):
            prepare_libgit2.prepare(ROOT, build)
        (git / file).write_bytes(old)
    with tempfile.TemporaryDirectory(dir=build) as temp:
        tree = Path(temp)
        for file in prepare_libgit2.inputs(ROOT):
            original = file.relative_to(ROOT)
            target = tree / original
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(file.read_bytes())
        for name in prepare_libgit2.SOURCES:
            archive = tree / "stdlib/git_driver" / name
            data = archive.read_bytes()
            archive.write_bytes(data[:-1] + bytes([data[-1] ^ 1]))
            with rejected("modified Git engine archive"):
                prepare_libgit2.prepare(tree, build)
            archive.write_bytes(data)

    # The provider only imports C, assembly, its build system and the universal declarations.
    lc, bundled = prepare_aws_lc.prepare(ROOT, build)
    assert prepare_libgit2.fingerprint(lc) == prepare_aws_lc.TREE
    assert (build / "aws_lc.id").read_text().strip() == lc.name
    config = (ROOT / "stdlib/aws_lc_driver/configuration.txt").read_text().strip()
    assert (build / "aws_lc.conf").read_text().strip() == config
    assert list(lc.rglob("*.rs")) == [lc / "provider/src/universal_crypto.rs"]
    assert not list(lc.rglob("Cargo.toml"))
    assert {p.name for p in bundled} == {prepare_aws_lc.ARCHIVE, "NOTICE.txt", "LICENSE", "LICENSE.aws-lc", "SHA256SUMS"}
    for line in (build / "sources/aws-lc/SHA256SUMS").read_text().splitlines():
        expected, name = line.split("  ")
        assert vendor_sdk.sha256(build / "sources/aws-lc" / name) == expected
    stamp = (lc / "provider/CMakeLists.txt").stat().st_mtime_ns
    assert prepare_aws_lc.prepare(ROOT, build, bundle=False) == (lc, [])
    assert (lc / "provider/CMakeLists.txt").stat().st_mtime_ns == stamp
    for file in ("provider/CMakeLists.txt", "provider/src/universal_crypto.rs",
                 "provider/aws-lc/crypto/CMakeLists.txt", "headers/openssl/boringssl_prefix_symbols.h"):
        data = (lc / file).read_bytes()
        (lc / file).write_bytes(data + b"changed")
        with rejected("modified AWS-LC build inputs"):
            prepare_aws_lc.prepare(ROOT, build)
        (lc / file).write_bytes(data)
    with tempfile.TemporaryDirectory(dir=build) as temp:
        relative = Path("stdlib/aws_lc_driver") / prepare_aws_lc.ARCHIVE
        path = Path(temp) / relative
        path.parent.mkdir(parents=True)
        data = (ROOT / relative).read_bytes()
        path.write_bytes(data[:-1] + bytes([data[-1] ^ 1]))
        with rejected("modified AWS-LC source archive"):
            prepare_aws_lc.prepare(Path(temp), build)

    engine = build / "sqlite3.c"
    sqlite_source.prepare(build)
    assert vendor_sdk.sha256(engine) == sqlite_source.SOURCE
    stamp = engine.stat().st_mtime_ns
    notice = sqlite_source.ARCHIVE.with_name("NOTICE.txt").read_text(encoding="utf-8")
    assert sqlite_source.SOURCE in notice
    assert notice.splitlines()[0].split()[1].encode("ascii") in engine.read_bytes()[:256]
    sqlite_source.prepare(build)
    assert engine.stat().st_mtime_ns == stamp
    bad = build / "modified.xz"
    raw = sqlite_source.ARCHIVE.read_bytes()
    bad.write_bytes(raw[:-1] + bytes([raw[-1] ^ 1]))
    with rejected("modified SQLite"):
        sqlite_source.prepare(build, bad)
    assert engine.stat().st_mtime_ns == stamp
    engine.write_bytes(b"short")
    sqlite_source.prepare(build)
    assert vendor_sdk.sha256(engine) == sqlite_source.SOURCE
    # Detached checkout builds accept only an immutable commit identity.
    for value in ("HEAD", "0" * 39, "A" * 40, "0" * 40 + ":src", "--all"):
        result = subprocess.run([sys.executable, ROOT / "tools/build_lantern.py", build],
                                env={"LANTERN_ENGINE_REVISION": value},
                                capture_output=True)
        assert result.returncode and b"full lowercase Git commit" in result.stderr, result
    temp_lock = build / "Cargo.lock"
    temp_lock.write_text('[[package]]\nname = "private-application"\nversion = "1.0.0"\n\n' +
                         vendor_sdk.GRAPHICS.read_text())
    assert vendor_sdk.graphics_pins(temp_lock) == vendor_sdk.GRAPHICS.read_bytes()
    first = next(vendor_sdk.packages(vendor_sdk.GRAPHICS))["name"]
    temp_lock.write_text(temp_lock.read_text().replace(f'name = "{first}"', f'name = "../{first}"', 1))
    with rejected("invalid archive record"):
        vendor_sdk.graphics_pins(temp_lock)
    # Every platform uses the RustV watcher, including the fallback.
    assert "notify" not in {p["name"] for p in vendor_sdk.packages(ROOT / "stdlib")}
    resolved = {p["name"] for p in vendor_sdk.packages(ROOT / "stdlib")}
    assert resolved.isdisjoint({"snap", "zstd", "zstd-safe", "zstd-sys"})
    assert resolved.isdisjoint({"gif", "color_quant"})
    assert resolved.isdisjoint({"zune-core", "zune-jpeg"})
    assert resolved.isdisjoint({"arrow-json", "arrow-cast", "arrow-ord", "lexical-core"})
    assert not any(name == "parquet" or name.startswith("arrow-") for name in resolved)
    compat = vendor_sdk.ROOT / "ports/gitbox/compat"
    assert {p["name"] for p in vendor_sdk.packages(compat)}.isdisjoint(
        {"tempfile", "rustix", "linux-raw-sys", "getrandom", "once_cell", "libc"})
    assert not list(vendor_sdk.VENDOR.glob("tempfile-*.crate"))
    assert not list(vendor_sdk.VENDOR.glob("libc-*.crate"))
    assert {p["name"] for p in vendor_sdk.packages(compat)}.isdisjoint({"sha1", "sha2", "digest"})
    assert not any(p["name"] == "parquet" or p["name"].startswith("arrow-")
                   for p in vendor_sdk.packages(compat))
    assert not any(name == "tree-sitter" or name.startswith("tree-sitter-") for name in resolved)
    assert "streaming-iterator" not in resolved
    assert resolved.isdisjoint({"chrono", "chrono-tz", "iana-time-zone"})
    assert "ipnet" not in resolved
    assert resolved.isdisjoint({"zip", "flate2"})
    assert resolved.isdisjoint({"tracing", "tracing-core"})
    assert resolved.isdisjoint({"foreign-types", "foreign-types-shared", "openssl", "openssl-macros"})
    importer = {p["name"] for p in vendor_sdk.packages(ROOT / "tools/rust-import")}
    assert importer.isdisjoint({"zip", "flate2", "sha2"})
    assert all(workspace.is_dir() and (workspace / "Cargo.lock").is_file()
               for workspace in vendor_sdk.MANIFESTS)
    for language, digest in syntax_tables.TABLES.items():
        assert vendor_sdk.sha256(ROOT / f"core/syntax/syntax_{language}.bin") == digest
    assert resolved.isdisjoint({"httpdate", "reqwest", "http", "hyper", "hyper-util", "hyper-rustls",
                                "http-body", "http-body-util", "httparse", "tower", "tower-http",
                                "quinn", "quinn-proto", "quinn-udp"})
    assert "image-webp" not in resolved
    assert resolved.isdisjoint({"tokio-tungstenite", "tungstenite", "data-encoding", "rand_chacha", "ppv-lite86"})
    assert "tokio-rustls" not in resolved
    assert resolved.isdisjoint({"mio", "socket2", "git2", "url", "idna", "icu_normalizer"}), resolved
    verifier = {"rustls-platform-verifier", "rustls-platform-verifier-android",
                "rustls-native-certs", "openssl-probe", "security-framework", "schannel",
                "webpki-root-certs", "webpki-roots"}
    assert "rustls-pki-types" not in resolved
    assert not list((ROOT / "stdlib/vendor").glob("rustls-pki-types-*.crate"))
    assert "zeroize" not in resolved
    assert not list((ROOT / "stdlib/vendor").glob("zeroize-*.crate"))
    assert "subtle" not in resolved
    assert not list((ROOT / "stdlib/vendor").glob("subtle-*.crate"))
    assert "once_cell" not in resolved
    assert not any(p["name"] == "once_cell" for p in vendor_sdk.packages(ROOT / "web/Cargo.lock"))
    assert "itoa" not in resolved
    assert not (ROOT / "stdlib/vendor/itoa-1.0.19.crate").exists()
    assert "memchr" not in resolved
    assert not any(p["name"] == "memchr" for p in vendor_sdk.packages(ROOT / "web/Cargo.lock"))
    assert not (ROOT / "stdlib/vendor/memchr-2.8.4.crate").exists()
    assert "zmij" not in resolved
    assert "serde_core" not in resolved
    assert any(p["name"] == "serde_core" for p in vendor_sdk.packages(ROOT / "ports/gitbox/compat/Cargo.lock"))
    assert "serde" not in resolved
    assert any(p["name"] == "serde" for p in vendor_sdk.packages(ROOT / "ports/gitbox/compat/Cargo.lock"))
    assert "serde_json" not in resolved
    # The separate Gitbox compatibility workspace keeps its own reference.
    assert any(p["name"] == "serde_json" for p in vendor_sdk.packages(ROOT / "ports/gitbox/compat/Cargo.lock"))
    assert "bytes" not in resolved
    assert not any(p["name"] == "bytes" for p in vendor_sdk.packages(ROOT / "web/Cargo.lock"))
    assert not (ROOT / "stdlib/vendor/bytes-1.12.2.crate").exists()
    assert "tokio" not in resolved
    assert not (ROOT / "stdlib/vendor/tokio-1.54.1.crate").exists()
    assert "tokio-macros" not in resolved
    assert not (ROOT / "stdlib/vendor/tokio-macros-2.7.2.crate").exists()
    assert "unicode-ident" not in resolved
    assert not any(p["name"] == "unicode-ident" for p in vendor_sdk.packages(ROOT / "web/Cargo.lock"))
    assert any(p["name"] == "unicode-ident" for p in vendor_sdk.packages(ROOT / "tools/rust-import/Cargo.lock"))
    assert "pin-project-lite" not in resolved
    assert not any(p["name"] == "pin-project-lite" for p in vendor_sdk.packages(ROOT / "web/Cargo.lock"))
    assert any(p["name"] == "pin-project-lite" for p in vendor_sdk.packages(vendor_sdk.GRAPHICS))
    assert resolved.isdisjoint({"serde_derive", "proc-macro2", "quote", "syn"})
    assert not (vendor_sdk.VENDOR / "syn-3.0.10.crate").exists()
    assert any(p["name"] == "serde_derive" for p in vendor_sdk.packages(ROOT / "ports/gitbox/compat/Cargo.lock"))
    assert "untrusted" not in resolved
    assert not list((ROOT / "stdlib/vendor").glob("untrusted-*.crate"))
    assert not resolved, resolved
    assert not list((ROOT / "stdlib/vendor").glob("rustls-[0-9]*.crate"))
    assert not list((ROOT / "stdlib/vendor").glob("rustls-webpki-*.crate"))
    assert not list((ROOT / "stdlib/vendor").glob("ring-*.crate"))
    assert hashlib.sha256((ROOT / "core/net/distrusted_spki.bin").read_bytes()).hexdigest() == (
        "01a77d8ee9870014e3ff2403f808c85870ce2cb1daf7c5daa37fac6ccd04f1c3")
    license_text = (ROOT / "CREDITS.md").read_bytes().split(b"~~~text\n", 1)[1].split(b"~~~", 1)[0]
    assert hashlib.sha256(license_text).hexdigest() == (
        "5b698ca13897be3afdb7174256fa1574f8c6892b8bea1a66dd6469d3fe27885a")
    assert "aws-lc-rs" not in resolved
    assert not (ROOT / "stdlib/vendor/aws-lc-rs-1.20.0.crate").exists()
    assert resolved.isdisjoint({"aws-lc-sys", "dunce", "cmake", "jobserver", "pkg-config", "r-efi"})
    assert resolved.isdisjoint({"rustix", "errno", "linux-raw-sys"})
    # Check the exact root data shared by the bundled TLS clients.
    assert hashlib.sha256((ROOT / "core/net/web_roots.bin").read_bytes()).hexdigest() == (
        "ed59e79290114e040b74a29fa92a1888405739f26ec57ee6a3d701f75e8ddf1a")
    assert hashlib.sha256((ROOT / "core/net/LICENSE.roots.txt").read_bytes()).hexdigest() == (
        "e271993808fec50ab29350b39539cdec611a9103f827e0aa26d61da70e2d33f8")
    assert resolved.isdisjoint({"blake3", "memmap2", "rayon-core", "crossbeam-deque", "crossbeam-epoch"})
    assert resolved.isdisjoint({"resvg", "usvg", "svgtypes", "tiny-skia", "tiny-skia-path", "png"})
    assert resolved.isdisjoint({"image", "ravif", "rav1e", "avif-serialize", "av1-grain"})
    assert resolved.isdisjoint({"exr", "bit_field", "lebe", "multiversion", "multiversion-macros", "target-features", "zune-inflate"})
    assert resolved.isdisjoint({"tiff", "weezl", "jpeg-decoder"})
    assert resolved.isdisjoint({"windows", "windows-core", "windows-result"})
    assert resolved.isdisjoint({"cpal", "alsa", "alsa-sys", "coreaudio-rs", "coreaudio-sys", "dasp_sample"})
    assert resolved.isdisjoint({"bindgen", "regex", "regex-automata", "regex-syntax", "aho-corasick"})
    assert resolved.isdisjoint({"futures-util", "glob", "clang-sys", "wasm-bindgen", "web-sys"})
    assert "regex" not in {name for name, _, _ in listed}
    assert not {"regex", "regex-automata", "regex-syntax", "aho-corasick"} & {
        p["name"] for p in vendor_sdk.packages(ROOT / "playground")}
    # All SDK readers and editors now use RustV, including the seed helper.
    toml = {"toml", "toml_edit", "toml_parser", "toml_writer", "toml_datetime", "serde_spanned", "winnow"}
    assert toml.isdisjoint(p["name"] for p in vendor_sdk.packages(ROOT / "tools/rust-import"))
    assert {"toml", "toml_edit", "nom"}.isdisjoint(name for name, _, _ in listed)
    assert resolved.isdisjoint({"toml", "toml_edit", "nom", "cexpr"})
    assert {"toml", "toml_edit", "toml_parser", "toml_writer"}.isdisjoint(
        p["name"] for p in vendor_sdk.packages(ROOT / "playground"))
    archives = set(vendor_sdk.registry())
    assert {"libgit2-sys", "libssh2-sys", "libz-sys", "openssl-sys", "vcpkg"}.isdisjoint(resolved)
    assert {"libsqlite3-sys", "rusqlite", "fallible-iterator", "fallible-streaming-iterator", "hashlink"}.isdisjoint(
        item["name"] for item in vendor_sdk.packages(ROOT / "stdlib"))
    assert not any(p.name.startswith(tuple(name + "-" for name in toml)) for p in archives)
    # Desktop imports and the compiled browser engine share the RustV
    # decoders. A transitive dependency in either lock would undo that.
    for lock in (ROOT / "web/Cargo.lock", vendor_sdk.VENDOR / "graphics.lock"):
        assert {"png", "jpeg-decoder", "image-webp", "noto-sans-mono-bitmap", "fontdue", "ttf-parser",
                "gltf", "gltf-derive", "gltf-json", "glow", "slotmap"}.isdisjoint(
            p["name"] for p in vendor_sdk.packages(lock)), lock
    # A clean core checkout has no staged LanternEngine for Cargo metadata.
    # Its web lock can still be checked against the mirror independently.
    mirrored = vendor_sdk.registry()
    for package in vendor_sdk.packages(ROOT / "web/Cargo.lock"):
        name = f"{package['name']}-{package['version']}.crate"
        assert mirrored[vendor_sdk.VENDOR / name] == package["checksum"], name
    assert archives == set(vendor_sdk.VENDOR.glob("*.crate")), "stale or missing crate archives"
    bindings, files = vendor_sdk.prepare(build)
    assert len(bindings) == len(listed)
    assert len(archives) == len(files) - 1

    # Service packages must add no Cargo graph, even with an empty cache.
    with patch.dict(os.environ, CARGO_HOME=str(build / "client-home")):
        clients = stdlib_progress.service_inventory()
    assert clients["direct"].keys() <= clients["resolved"].keys()
    functions = clients["functions"]
    assert functions["jwt_hs256"] == {"rustv": ["jwt_hs256.sign", "jwt_hs256.verify"], "other": []}
    assert functions["password_bcrypt"] == {
        "rustv": ["password_bcrypt.hash", "password_bcrypt.verify"], "other": []}
    assert functions["mail_smtp"] == {"rustv": ["mail_smtp.send", "mail_smtp.verify"], "other": []}
    assert functions["directory_auth"] == {
        "rustv": ["directory_auth.bind", "directory_auth.verify"], "other": []}
    assert functions["saml_sp"] == {
        "rustv": ["saml_sp.finish", "saml_sp.login", "saml_sp.logout", "saml_sp.metadata"], "other": []}
    assert clients["native_adapters"] == []
    assert clients["resolved"] == clients["direct"] == {}
    assert not list((ROOT / "stdlib/service_clients").rglob("Cargo.*"))
    first = {"direct": {"a": ["lib"]}, "resolved": {"a": ["1"], "b": ["1"]}}
    other = {"direct": {"a": ["client"]}, "resolved": {"a": ["1", "2"], "c": ["1"]}}
    assert stdlib_progress.combined_inventory(first, other) == {
        "direct": {"a": ["client", "lib"]}, "resolved": {"a": ["1", "2"], "b": ["1"], "c": ["1"]},
    }

    def metadata(workspace, *options):
        return json.loads(subprocess.check_output([
            "cargo", "metadata", "--locked", "--offline", "--format-version", "1",
            "--config", build / "vendor.toml", "--manifest-path", workspace / "Cargo.toml", *options,
        ], env={**os.environ, "CARGO_HOME": str(build / "empty-home")}))

    for workspace in vendor_sdk.MANIFESTS:
        for package in metadata(workspace)["packages"]:
            if package["source"]:
                assert Path(package["manifest_path"]).parent == (
                    build / "registry" / f"{package['name']}-{package['version']}")
    # Coverage probes in the shared regex engine use the runtime sink.
    # Normal Git builds still have no dependency on the standard runtime.
    for measured in (False, True):
        features = ["--features", ",".join(contract_coverage.PROBE_FEATURES)] if measured else []
        graph = metadata(ROOT / "stdlib", *features)
        nodes = {node["id"]: node for node in graph["resolve"]["nodes"]}
        packages = {package["name"]: package["id"] for package in graph["packages"]}
        git = nodes[packages["rustv_git"]]
        assert ("contract-probes" in git["features"]) == measured
        assert (packages["rustv_std"] in git["dependencies"]) == measured
        if measured:
            assert "contract-probes" in nodes[packages["rustv_std"]]["features"]

    # Compare the host macros as well as target dependencies. The kit,
    # HTTP component and application must use one runtime identity.
    def runtime_graph(target, data_libs, *, http=False, tests=False):
        base = build_portable_sdk.library_options(sdk_packages.RELEASE, target=target, data_libs=data_libs)
        if http:
            # Older HTTP component builders select this compatibility feature.
            base.extend(["--features", "rustv_modules/portable-http"])
        rows = subprocess.check_output([
            "cargo", "tree", "--locked", "--offline", "--config", build / "vendor.toml",
            "--manifest-path", ROOT / "stdlib/Cargo.toml", "--target", target,
            "-p", "rustv_modules", *base, "--no-default-features",
            "--no-dedupe", "--prefix", "depth", "--edges", "normal,build,dev" if tests else "normal,build",
            "--format", "{p} {f}",
        ], env={**os.environ, "CARGO_HOME": str(build / "empty-home")}, text=True)
        libraries = {row.lstrip("0123456789").split(" ", 1)[0] for row in rows.splitlines()}
        assert "rustv_sqlite" in libraries and "libsqlite3-sys" not in libraries, (target, libraries)
        assert "rusqlite" not in libraries, (target, data_libs, http, tests)
        assert libraries.isdisjoint(verifier), target
        start = None
        graph = []
        for row in rows.splitlines():
            package = row.lstrip("0123456789")
            if package == row:
                continue
            depth = int(row[:len(row) - len(package)])
            if start is None:
                if not package.startswith("tokio v"):
                    continue
                start = depth
            elif depth <= start:
                break
            graph.append((depth - start, package))
        assert bool(graph) == data_libs, (target, data_libs, http, tests, graph)
        return graph

    for target in HOSTS:
        for data_libs in (False, True):
            kit = runtime_graph(target, data_libs)
            http = runtime_graph(target, data_libs, http=True)
            assert kit == http, (target, kit, http)
            tested = runtime_graph(target, data_libs, tests=True)
            assert kit == tested, (target, kit, tested)
            if not data_libs:
                continue
            features = kit[0][1].split()[-1].split(",")
            assert "net" not in features, kit
            assert "test-util" not in features, kit
            assert "io-util" in features, kit
            assert any(name.startswith("bytes v") for _, name in kit), kit

    # The mirror covers all targets, including BSD.
    # Every binding in crates.txt must also resolve on each native target.
    for target in ("x86_64-unknown-linux-gnu", "aarch64-linux-android",
                   "aarch64-apple-darwin", "x86_64-pc-windows-msvc",
                   "x86_64-unknown-freebsd"):
        graph = metadata(ROOT / "stdlib", "--filter-platform", target)
        dependencies = stdlib_progress.inventory(graph)
        assert "tokio" not in dependencies["direct"]
        assert "tokio" not in dependencies["resolved"]
        assert not dependencies["direct"], dependencies
        tls, = (p for p in graph["packages"] if p["name"] == "rustv_tls")
        assert Path(tls["manifest_path"]) == ROOT / "stdlib/tls_sessions/Cargo.toml"
        hosted, = (p for p in graph["packages"] if p["name"] == "tokio")
        assert Path(hosted["manifest_path"]) == ROOT / "stdlib/shared_runtime/Cargo.toml"
        assert "aws-lc-rs" not in dependencies["direct"]
        assert {"itoa", "serde", "serde_json"}.isdisjoint(dependencies["direct"])
        assert not dependencies["resolved"], dependencies
        verifier_package, = (p for p in graph["packages"] if p["name"] == "rustls-webpki")
        assert Path(verifier_package["manifest_path"]) == ROOT / "stdlib/certificate_checks/Cargo.toml"
        assert "aws-lc-rs" not in dependencies["resolved"]
        provider, = (p for p in graph["packages"] if p["name"] == "aws-lc-rs")
        assert Path(provider["manifest_path"]) == ROOT / "stdlib/tls_provider/Cargo.toml"
        packages = {p["name"] for p in graph["packages"]}
        assert packages.isdisjoint(verifier), target
        sources = {Path(p["manifest_path"]).parent for p in graph["packages"] if p["source"]}
        missing = sorted(name for name, path in bindings.items() if path not in sources)
        assert not missing, (target, "missing SDK bindings", missing)
    checksums = files[-1].read_text().splitlines()
    assert checksums == [f"{hashlib.sha256(p.read_bytes()).hexdigest()}  {p.name}" for p in files[:-1]]
    # The SDK has no registry bindings. Exercise the remaining offline
    # mirror with an actual archive from a separately locked target.
    archive, digest = next(iter(vendor_sdk.registry().items()))
    stage = build / "registry" / archive.stem
    target = stage / "Cargo.toml"
    pristine = target.read_bytes()
    mtime = target.stat().st_mtime_ns
    vendor_sdk.unpack_verified(archive, stage, digest)
    assert target.stat().st_mtime_ns == mtime
    receipt = stage / ".cargo-checksum.json"
    original = receipt.read_bytes()
    assert json.loads(original)["package"] == digest
    # The second run checks every digest without decompressing the
    # archives again. A different list of locked crates invalidates the pin.
    root = build / "registry"
    ordered = vendor_sdk.registry()
    receipts = vendor_sdk.cached_receipts(ordered, root)
    assert set(receipts) == archives, "regenerate stdlib/vendor/receipts.sha256 with --receipts"
    with patch.object(vendor_sdk, "RECEIPTS", build / "stale.sha256"):
        assert not vendor_sdk.cached_receipts(ordered, root)
        vendor_sdk.RECEIPTS.write_bytes(b"0" * 64)
        assert not vendor_sdk.cached_receipts(ordered, root)
        vendor_sdk.RECEIPTS.write_bytes(b"0" * 64 + b"\n")
        assert not vendor_sdk.cached_receipts(ordered, root)
    assert not vendor_sdk.cached_receipts(dict(list(ordered.items())[1:]), root)
    changed = dict(ordered)
    changed[archive] = "0" * 64
    assert not vendor_sdk.cached_receipts(changed, root)
    with patch.object(vendor_sdk, "unpack_verified", side_effect=AssertionError("unpacked cached crate")):
        vendor_sdk.prepare(build)
    assert target.stat().st_mtime_ns == mtime

    # Retire only generated outputs pinned by the old lock and file list.
    # Simulate dropping the first archive from the dependency graph.
    with patch.object(vendor_sdk, "RETIRED", build / "retired.sha256"):
        pin = hashlib.sha256(original).hexdigest()
        vendor_sdk.RETIRED.write_text(f"{digest}  {pin}  {archive.stem}\n")
        vendor_sdk.retire_sources(build, ordered)
        assert stage.is_dir() and not list(build.glob("retired-*"))
        prior = build / "sources/crates" / archive.name
        receipt.write_text("{}")
        with rejected("modified retired receipt"):
            vendor_sdk.retire_sources(build, {})
        receipt.write_bytes(original)
        target.write_text("edited")
        with rejected("modified SDK source file"):
            vendor_sdk.retire_sources(build, {})
        target.write_bytes(pristine)
        prior.unlink()
        prior.symlink_to(archive)
        with rejected("unexpected source link"):
            vendor_sdk.retire_sources(build, {})
        prior.unlink()
        prior.write_bytes(archive.read_bytes())
        assert stage.is_dir()
        vendor_sdk.retire_sources(build, {})
        saved, = build.glob("retired-*")
        assert not stage.exists() and not prior.exists()
        (saved / stage.name).rename(stage)
        (saved / prior.name).rename(prior)
        assert target.read_bytes() == pristine and prior.read_bytes() == archive.read_bytes()
        vendor_sdk.RETIRED.write_text(f"{digest}  {pin}  ../{archive.stem}\n")
        with rejected("invalid retirement record"):
            vendor_sdk.retire_sources(build, {})
    unknown = root / "other-0.1.0"
    unknown.mkdir()
    with rejected("unexpected archives"):
        vendor_sdk.prepare(build)
    unknown.rmdir()

    def check_cached():
        vendor_sdk.verify_files(stage, json.loads(original)["files"], original)

    target.write_bytes(pristine.replace(b"[package]", b"[altered]"))
    os.utime(target, ns=(mtime, mtime))
    with rejected("modified"):
        check_cached()
    # Even a receipt adjusted to match a changed file must be rejected.
    forged = json.loads(original)
    forged["files"]["Cargo.toml"] = vendor_sdk.sha256(target)
    receipt.write_text(json.dumps(forged, sort_keys=True, separators=(",", ":")))
    assert not vendor_sdk.cached_receipts(ordered, root)
    with rejected("modified"):
        vendor_sdk.unpack_verified(archive, stage, digest)
    target.write_bytes(pristine)
    receipt.unlink()
    receipt.symlink_to(archive)
    assert not vendor_sdk.cached_receipts(ordered, root)
    with rejected("source link"):
        check_cached()
    receipt.unlink()
    receipt.write_bytes(original)
    check_cached()
    # A fresh pin must come from the archive, never from a generated file.
    assert vendor_sdk.unpack_verified(archive, stage, digest) == hashlib.sha256(original).hexdigest()
    receipt.write_text("{}")
    with rejected("modified"):
        vendor_sdk.unpack_verified(archive, stage)
    receipt.write_bytes(original)
    target.write_bytes(pristine.replace(b"[package]", b"[altered]"))
    with rejected("modified"):
        vendor_sdk.unpack_verified(archive, stage)
    target.unlink()
    with rejected("missing"):
        vendor_sdk.unpack_verified(archive, stage)
    target.symlink_to(archive)
    with rejected("source link"):
        vendor_sdk.unpack_verified(archive, stage)
    target.unlink()
    target.write_bytes(pristine)
    (stage / "extra.rs").touch()
    with rejected("unexpected"):
        vendor_sdk.unpack_verified(archive, stage)
    damaged = build / "damaged.crate"
    damaged.write_bytes(archive.read_bytes()[:-1])
    with rejected("differs"):
        vendor_sdk.verified(damaged, digest)
    for path, kind in [("damaged/../../outside", tarfile.REGTYPE), ("damaged/file", tarfile.SYMTYPE),
                       ("/damaged/root", tarfile.REGTYPE), ("elsewhere/Cargo.toml", tarfile.REGTYPE),
                       ("damaged/.cargo-checksum.json", tarfile.REGTYPE)]:
        with tarfile.open(damaged, "w:gz") as tar:
            member = tarfile.TarInfo(path)
            member.type = kind
            tar.addfile(member, BytesIO())
        with rejected("invalid archive entry"):
            vendor_sdk.unpack_verified(damaged, build / "invalid")
    assert not (build / "outside").exists()
print(f"Verified {len(archives)} locked crates, offline resolution, cached files and rejected invalid entries")
