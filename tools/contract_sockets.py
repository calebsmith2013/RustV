# SPDX-License-Identifier: GPL-3.0-only
"""Link the portable input runner with the private RustV socket adapter."""
import os
import re
import subprocess

import contract_coverage

SUITE = "stdlib.socket_io"
WIRE = "stdlib/modules/net/socket_io.rv"
HOST = "tests/contracts/socket_fixture.rv"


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


def build(work, root, driver, source, timeout, env, measured):
    sdk = driver.parent
    child = contract_coverage.worker_environment(env)

    def run(*command):
        return subprocess.run(command, cwd=work, env=child, capture_output=True,
                              check=True, timeout=timeout).stdout

    # Use the selected stage for both profiles. The generated test module
    # still runs support.rv's usual trial sequence, trace and replay path.
    run(driver, "emit-module", root / "tests/contracts/support.rv", root / source, "-o", "contract.rs")
    (work / "main.rs").write_bytes(run(driver, "project", "lower", root / HOST))
    wire = run(driver, "project", "lower", root / WIRE).decode("utf-8")
    if measured:
        names = {name: WIRE + "/" + name for name in contract_coverage.definitions(root / WIRE)}
        wire = contract_coverage.instrument_native(wire, names)
    (work / "wire.rs").write_text(wire, encoding="utf-8")
    app = work / ("sockets.exe" if os.name == "nt" else "sockets")
    run("rustc", "--edition=2021", "-Funsafe-code", "-Aunused", "-Anonstandard_style",
        "-C", "overflow-checks=yes", "--extern", f"tokio={tokio(sdk)}",
        "--extern", f"rustv_std={sdk}/librustv_std.rlib", "--extern", f"rustv_modules={sdk}/librustv_modules.rlib",
        "-L", sdk, "-L", sdk / "stdlib-deps", "main.rs", "-o", app)
    return app
