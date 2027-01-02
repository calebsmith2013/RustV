# SPDX-License-Identifier: GPL-3.0-only
"""Read the SDK workspace package declarations once for builds and documentation."""

from pathlib import Path
import hashlib
import re
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parents[1]


def _core_paths():
    # The build names modules and private fragments by stem. Keep the
    # index relative so isolated source and coverage builds can reuse it.
    files = {}
    for path in sorted((ROOT / "core").rglob("*.rv")):
        relative = path.relative_to(ROOT).as_posix()
        if path.stem in files:
            raise ValueError(f"Ambiguous core sources {files[path.stem]} and {relative}")
        files[path.stem] = relative
    return files


CORE_PATHS = _core_paths()


def core_source(stem, root=ROOT):
    return root / CORE_PATHS[stem]


def lantern_sources(root=ROOT):
    core = root / "core"
    yield core_source("lantern", root)
    yield from sorted((core / "lantern").glob("lantern_*.rv"))
    yield core / "lantern/texture_pixel.rv"


# The native SDK emits these as two modules. The API inventory and Git
# contracts use the same ordered inputs to include private readers.
GIT_TREE = (
    "git_tree", "git_worktrees", "git_transport", "git_route", "git_smart", "git_update", "git_publish", "git_clone", "git_pack_write", "git_receive", "git_fetch", "git_backup", "git_push", "git_install", "git_status", "git_oid", "git_filters", "git_changes", "git_runs", "git_similarity", "git_submodules", "git_attributes", "git_ancestry", "git_commit",
    "git_varint", "git_index", "git_ignore", "git_tag", "git_wildmatch", "git_settings", "git_config", "git_locations", "git_refspec", "git_reference", "git_revision", "git_messages",
    "civil_calendar", "git_date_words", "git_dates", "git_storage", "git_delta", "git_pack",
)
GIT_HISTORY = ("git_records", "git_history")
FILE_TIME_SOURCES = [core_source(name) for name in ("civil_calendar", "utc", "entry_times")]
IDENTITY_SOURCES = [core_source(name) for name in ("file_identity", "temporary_unix", "unix_open")]
def module_hosts():
    """Return the exact source map shared with the native and command SDKs."""
    base = ROOT / "stdlib/modules"
    sources = (base / "bindings.list").read_text(encoding="utf-8").splitlines()
    hosts = {}
    for relative in sources:
        if not re.fullmatch(r"(?:[a-z_][a-z0-9_]*/)+[a-z_][a-z0-9_]*\.rv", relative):
            raise ValueError(f"invalid module adapter path {relative!r}")
        path = base / relative
        name = "host_" + path.stem
        if name in hosts:
            raise ValueError(f"duplicate module adapter {name}")
        hosts[name] = path
    return hosts


MODULE_HOST = module_hosts()

# The synchronous seed contains only the adapters needed before the importer exists.
VALUE_SEEDS = frozenset(("byte_storage", "byte_segments", "byte_pairs", "text_storage", "text_segments",
                         "iter_types", "seq_types", "stats_types", "text_types", "bounds_host", "error_host",
                         "host_sha256_stream", "zip_members"))
VALUE_HOST = {
    name: ROOT / "stdlib/modules" / (path + ".rv")
    for name, path in (
        ("host_sha256_stream", "hash/sha256_stream"),
        ("bounds_host", "math/bounds"),
        ("error_host", "error/error_host"),
        ("byte_host", "bytes/adapter"),
        ("byte_pairs", "bytes/byte_pairs"),
        ("byte_search_host", "bytes/byte_search"),
        ("byte_storage", "bytes/byte_storage"),
        ("byte_segments", "bytes/byte_segments"),
        ("text_values", "text/values"),
        ("text_storage", "text/text_storage"),
        ("text_segments", "text/text_segments"),
        ("iter_host", "types/iter"),
        ("seq_host", "types/seq"),
        ("streams_host", "types/streams"),
        ("iter_types", "types/iter_types"),
        ("seq_types", "types/seq_types"),
        ("streams_types", "types/streams_types"),
        ("text_types", "types/text_types"),
        ("stats_types", "types/stats_types"),
        ("random_adapter", "random/adapter"),
        ("seeded_host", "random/seeded"),
        ("random_stream_host", "random/random_stream"),
        ("regex_text", "regex/regex_text"),
        ("regex_replace", "regex/replace"),
    )
}
VALUE_HOST["zip_members"] = ROOT / "stdlib/packages/zip_writer/member.rv"

# Keep generated names independent of the target directory. Both native
# registries and the web runtime include these files by name.
SYSTEM_HOST = {
    "rustv_sys": ROOT / "native/system/sys.rv",
    **{f"rustv_sys_{name}": ROOT / f"native/system/{name}.rv"
       for name in ("attributes", "linux", "open", "publish", "space")},
}
RUNTIME_HOST = {
    **SYSTEM_HOST,
    "rustv_std": ROOT / "stdlib/lib.rv",
    "rustv_sdk": ROOT / "stdlib/sdk.rv",
    "runtime_contract_probes": ROOT / "tests/contracts/runtime_probes.rv",
    **{f"runtime_{source.stem}": source
       for folder in ("runtime", "prelude")
       for source in sorted((ROOT / "stdlib" / folder).glob("*.rv"))},
    **{f"runtime_test_{source.stem}": source
       for source in sorted((ROOT / "tests/programs/runtime/executor").glob("*.rv"))},
}
TEMPORARY_HOST = {
    "rustv_temp": ROOT / "stdlib/temporary/lib.rv",
    "rustv_temp_publish": SYSTEM_HOST["rustv_sys_publish"],
    **{f"rustv_temp_{name}": ROOT / f"stdlib/temporary/{name}.rv"
       for name in ("anonymous", "identity", "named", "unix")},
    **{f"rustv_temp_{name}": ROOT / f"stdlib/modules/random/{name}.rv"
       for name in ("entropy", "getentropy")},
}
DIRECTORY_SOURCES = [core_source(name) for name in ("directory_batch", "entry_times", "io_prefix", "unix_open")]
METRIC_SOURCES = [core_source(name) for name in ("metric_text", "io_prefix", "unix_open")]
COMPRESSION_SOURCES = [core_source(name)
                       for name in ("checksum", "deflate", "inflate", "gzip_write", "gzip_read", "lzma2", "xz", "xz_write")]
ZIP_SOURCES = [core_source("zip_" + part) for part in ("layout", "writer", "reader")]
SHA256_SOURCES = [core_source(name) for name in ("digest_blocks", "sha256", "sha256_api")]
LIBRARY_ARCHIVE_SOURCES = ZIP_SOURCES + SHA256_SOURCES + [core_source("library_archive")]


def declarations(directory):
    for path in sorted(directory.glob("*/Cargo.toml")):
        with path.open("rb") as source:
            manifest = tomllib.load(source)
        package = manifest["package"]
        name = package["name"]
        if (not re.fullmatch("[a-z][a-z0-9_]*", name) or path.parent.name != name
                or manifest.get("lib", {}).get("name", name) != name):
            raise ValueError(f"{path}: expected matching directory, package and library identifiers")
        info = package.get("metadata", {}).get("rustv", {})
        for key in ("portable", "release"):
            if not isinstance(info.get(key, False), bool):
                raise ValueError(f"{path}: {key} must be a boolean")
        if info.get("release") and not info.get("portable"):
            raise ValueError(f"{path}: a portable release package needs portable = true")
        if "guide" in info and (not isinstance(info["guide"], str) or not info["guide"].strip()):
            raise ValueError(f"{path}: expected an API guide category")
        yield name, info


WORKSPACE = dict(declarations(ROOT / "stdlib/packages"))
NATIVE_PACKAGES = tuple(name for name in WORKSPACE
                        if (ROOT / "stdlib/packages" / name / "lib.rv").is_file())
PACKAGE_SUPPORT = {
    "host_metrics_linux": "stdlib/packages/host_metrics/linux.rv",
    "host_metrics_macos": "stdlib/packages/host_metrics/macos.rv",
    "host_metrics_observed": "stdlib/packages/host_metrics/observed.rv",
    "host_metrics_unsupported": "stdlib/packages/host_metrics/unsupported.rv",
    "host_metrics_windows": "stdlib/packages/host_metrics/windows.rv",
    "pressure_metrics_linux": "stdlib/packages/pressure_metrics/linux.rv",
    "pressure_metrics_scope": "stdlib/packages/pressure_metrics/scope/directory.rv",
    "sample_text": "stdlib/modules/io/sample_text.rv",
    "volume_metrics_linux": "stdlib/packages/volume_metrics/linux.rv",
    "volume_metrics_macos": "stdlib/packages/volume_metrics/macos.rv",
    "volume_metrics_windows": "stdlib/packages/volume_metrics/windows.rv",
    "windows_metrics_sample": "stdlib/packages/windows_metrics/sample/counters.rv",
    "windows_metrics_windows": "stdlib/packages/windows_metrics/windows.rv",
    "entry_stamp": "stdlib/packages/file_metadata/stamp.rv",
    "read_prefix": "stdlib/modules/io/read_prefix.rv",
    "sqlite_binding": "stdlib/packages/sqlite/binding.rv",
    "rustv_sqlite": "stdlib/sqlite_driver/lib.rv",
    "sqlite_system": "stdlib/sqlite_driver/system.rv",
    "rustv_sqlite_build": "tools/sqlite_build.rv",
    "native_archive": "tools/native_archive.rv",
    "rustls-pki-types": "stdlib/pki_types/lib.rv",
    "pki_server": "stdlib/pki_types/server.rv",
    "pki_bundle": "stdlib/pki_types/bundle.rv",
    "pki_alg_id": "stdlib/pki_types/alg_id.rv",
    "pki_containers": "stdlib/pki_types/containers.rv",
    "zeroize": "stdlib/secret_memory/lib.rv",
    "subtle": "stdlib/tls_compare/lib.rv",
    "once_cell": "stdlib/once_value/lib.rv",
    "itoa": "stdlib/integer_text/lib.rv",
    "memchr": "stdlib/byte_matches/lib.rv",
    "zmij": "stdlib/float_text/lib.rv",
    "serde_json": "stdlib/json_host/lib.rv",
    **{f"json_host_{name}": f"stdlib/json_host/json_host_{name}.rv"
       for name in ("error", "raw", "number", "value", "index", "macros", "de")},
    "pkg_bytes": "stdlib/async_bytes/lib.rv",
    "tokio": "stdlib/shared_runtime/lib.rv",
    **{f"shared_{name}": f"stdlib/shared_runtime/shared_{name}.rv"
       for name in ("engine", "runtime", "task", "budget", "time", "sync", "io", "fs", "select")},
    "tokio-macros": "stdlib/async_macros/lib.rv",
    "unicode-ident": "stdlib/identifier/lib.rv",
    "pin-project-lite": "stdlib/pin_projections/lib.rv",
    "serde_core": "stdlib/record_traits/lib.rv",
    "serde_core_build": "tools/record_build.rv",
    **{f"record_{name}": f"stdlib/record_traits/record_{name}.rv"
       for name in ("ser", "de", "inputs", "read_values", "write_values")},
    "serde": "stdlib/record_api/lib.rv",
    "serde_derive": "stdlib/record_macros/lib.rv",
    "untrusted": "stdlib/byte_input/lib.rv",
    "rustv_tls": "stdlib/tls_sessions/lib.rv",
    **{path.stem: path.relative_to(ROOT).as_posix()
       for path in sorted((ROOT / "stdlib/tls_sessions").glob("session_*.rv"))},
    "rustls-webpki": "stdlib/certificate_checks/lib.rv",
    **{path.stem: path.relative_to(ROOT).as_posix()
       for path in sorted((ROOT / "stdlib/certificate_checks").glob("certificate_*.rv"))},
    "aws-lc-rs": "stdlib/tls_provider/lib.rv",
    **{path.stem: path.relative_to(ROOT).as_posix()
       for path in sorted((ROOT / "stdlib/tls_provider").glob("provider_*.rv"))},
    "aws-lc-sys": "stdlib/aws_lc_driver/lib.rv",
    "aws-lc-sys_build": "tools/aws_lc_build.rv",
    "rustv_host_url": "stdlib/host_url/lib.rv",
}
PORTABLE = {name for name, info in WORKSPACE.items() if info.get("portable")}
RELEASE = {name for name, info in WORKSPACE.items() if info.get("release")}
GUIDES = {name: info["guide"] for name, info in WORKSPACE.items() if "guide" in info}

# Both native SDK builders must select the same Cargo features and exact
# artifacts. Different builds of one dependency can coexist in a target.
DIRECT_FEATURES = (
    "--no-default-features", "--features",
    "rustv_std/standalone-runtime,rustv_modules/full,rustv_host_url/std",
)
SERDE_CRATES = frozenset(("serde", "serde_core", "serde_derive", "serde_json", "itoa", "memchr", "zmij"))


class HostLibraries:
    def __init__(self, direct):
        self.direct = direct
        self.features = {"url": {"std"}}
        if not direct:
            self.features.update(serde={"derive", "rc"}, serde_json={"raw_value"})
        self.artifacts = {}
        self.renamed = {}

    def installed_name(self, file):
        return self.renamed.get(file, file.name)

    def collect(self, event):
        """Select only libraries carrying the host features, skipping build tools."""
        name = event["target"]["name"]
        if self.direct and name in SERDE_CRATES:
            raise RuntimeError(f"unexpected Serde artifact in direct SDK: {name}")
        if name not in self.features or not self.features[name].issubset(event["features"]):
            return
        for file in map(Path, event["filenames"]):
            if file.suffix != ".rlib":
                continue
            # Cargo reports a workspace target without a disambiguating suffix.
            # Keep the host manifest and SDK cleanup rules used by older drivers.
            if file.name == "liburl.rlib":
                with file.open("rb") as source:
                    digest = hashlib.file_digest(source, "sha256").hexdigest()[:16]
                self.renamed[file] = f"liburl-{digest}.rlib"
            installed = self.installed_name(file)
            if self.artifacts.setdefault(name, installed) != installed:
                raise RuntimeError(f"ambiguous native host library {name}")

    def manifest(self):
        if missing := self.features.keys() - self.artifacts.keys():
            raise RuntimeError(f"missing native host libraries: {sorted(missing)}")
        header = "records direct\n" if self.direct else ""
        return header + "".join(f"{name} {library}\n" for name, library in sorted(self.artifacts.items()))


def publish_dependencies(sdk, artifacts):
    """Publish this SDK's manifest, then retire its obsolete Cargo libraries."""
    manifest = sdk / "sdk-deps.list"
    previous = set()
    if manifest.is_file() and not manifest.is_symlink():
        previous.update(manifest.read_text(encoding="utf-8").splitlines())
    current = set(artifacts)
    with tempfile.NamedTemporaryFile(mode="w", dir=sdk, delete=False, encoding="utf-8") as out:
        out.write("\n".join(sorted(current)) + "\n")
    Path(out.name).replace(manifest)

    # Keep both SDKs independent. A previous list can include registry
    # sources and notices. Only retire versioned libraries directly in
    # this SDK's dependency directory, never user files or linked trees.
    deps = sdk / "stdlib-deps"
    if not deps.is_dir() or deps.resolve() != sdk.resolve() / "stdlib-deps":
        return
    for path in set(map(Path, previous)) - set(map(Path, current)):
        if (path.parent == Path("stdlib-deps")
                and re.fullmatch(r"[a-zA-Z_]\w*-[0-9a-f]{16}\.(?:rlib|so|dylib|dll)", path.name)):
            library = deps / path.name
            if library.is_file() and not library.is_symlink():
                # Windows may keep a loaded proc macro open in another build.
                try:
                    library.unlink(missing_ok=True)
                except PermissionError:
                    pass
