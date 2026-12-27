# SPDX-License-Identifier: GPL-3.0-only
"""Link the portable input runner with private native RustV adapters."""
import os
import re
import subprocess

import contract_coverage

BLOCKING = "stdlib.blocking_dispatch"
SERIAL = "stdlib.serial_dispatch"
CHANNEL = "stdlib.channel_errors"
SOCKET = "stdlib.socket_io"
WEB = "stdlib.web_adapters"
HOST = {
    BLOCKING: "tests/contracts/blocking_fixture.rv",
    SERIAL: "tests/contracts/serial_fixture.rv",
    CHANNEL: "tests/contracts/channel_fixture.rv",
    SOCKET: "tests/contracts/socket_fixture.rv",
    WEB: "tests/contracts/web_fixture.rv",
}
STREAM = "tests/contracts/web_stream.rv"
MEDIA = "tests/contracts/web_media.rv"
SOURCES = {
    BLOCKING: {"blocking.rs": "stdlib/modules/task/task_blocking.rv"},
    # Run the SDK entry point itself. There is no separately lowered copy.
    SERIAL: {},
    CHANNEL: {"errors.rs": "stdlib/modules/task/task_error.rv"},
    SOCKET: {"wire.rs": "stdlib/modules/net/socket_io.rv"},
    WEB: {
        "color_host.rs": "stdlib/modules/color/adapter.rv",
        "raster_host.rs": "stdlib/modules/raster/adapter.rv",
        "raster_filters.rs": "stdlib/modules/raster/filters.rv",
        **{f"sdl_host_{name}.rs": f"stdlib/modules/sdl/{name}.rv" for name in
           ("adapter", "audio_stream", "bitmap", "index", "mesh", "stamp", "stream", "wave")},
    },
}


def files(name):
    if name == BLOCKING:
        return {HOST[name], *SOURCES[name].values(), "core/runtime/blocking_jobs.rv"}
    return {HOST[name], *SOURCES[name].values()} | ({STREAM, MEDIA} if name == WEB else set())


def tokio(sdk):
    # Local builds can retain dependencies from older SDKs. A measured
    # SDK contains only the exact Cargo artifacts used for that build.
    manifest = sdk / "sdk-deps.list"
    if manifest.is_file():
        deps = manifest.read_text(encoding="utf-8").splitlines()
        library, = [sdk / name for name in deps if re.fullmatch(r"stdlib-deps/libtokio-[\da-f]+\.rlib", name)]
    else:
        library, = (sdk / "stdlib-deps").glob("libtokio-*.rlib")
    return library


def build(work, root, driver, suite, timeout, env, measured):
    sdk = driver.parent
    name = suite["name"]
    child = contract_coverage.worker_environment(env)

    def run(*command):
        return subprocess.run(command, cwd=work, env=child, capture_output=True,
                              check=True, timeout=timeout).stdout

    def lower(path):
        return run(driver, "project", "lower", root / path).decode("utf-8")

    run(driver, "emit-module", root / "tests/contracts/support.rv", root / suite["source"], "-o", "contract.rs")
    (work / "main.rs").write_text(lower(HOST[name]), encoding="utf-8")
    output = work
    flags = []
    if name == BLOCKING:
        run(driver, "emit-sync", "--inline", root / "core/runtime/blocking_jobs.rv",
            "-o", "blocking_policy.rs")
    if name == WEB:
        # Re-emit plain cores so this separately linked test never claims
        # SDK lines. Only select the browser conditions in the adapters.
        output = work / "build"
        contract_coverage.emit_modules(work, [output / f for f in ("color.rs", "raster.rs", "sdl_api.rs")])
        child["RUSTV_CORE_DIR"] = str(output)
        (work / "web_media.rs").write_text(lower(MEDIA), encoding="utf-8")
        flags = ["--cfg", "rustv_test_browser"]
    for file, source in SOURCES[name].items():
        code = lower(source)
        if measured:
            browser = name == WEB
            symbols = contract_coverage.definitions(root / source, include_browser=browser)
            keys = {key: source + "/" + key for key in symbols}
            code = contract_coverage.instrument_native(code, keys, include_browser=browser)
        if name == WEB:
            code = code.replace('target_family = "wasm"', "rustv_test_browser")
            code = code.replace('target_arch = "wasm32"', "rustv_test_browser")
        if file == "sdl_host_stream.rs":
            code += "\n" + lower(STREAM)
        (output / file).write_text(code, encoding="utf-8")
    app = work / ("adapters.exe" if os.name == "nt" else "adapters")
    run("rustc", *flags, "--edition=2021", "-Funsafe-code", "-Aunused", "-Anonstandard_style",
        "-C", "overflow-checks=yes", "--extern", f"tokio={tokio(sdk)}",
        "--extern", f"rustv_std={sdk}/librustv_std.rlib", "--extern", f"rustv_modules={sdk}/librustv_modules.rlib",
        "-L", sdk, "-L", sdk / "stdlib-deps", "main.rs", "-o", app)
    return app
