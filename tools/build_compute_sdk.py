# SPDX-License-Identifier: GPL-3.0-only
"""Assemble a separate, precompiled Linux compute SDK. No device is needed."""
import argparse
import ctypes
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

from project_notices import copy_project_notices

ROOT = Path(__file__).resolve().parents[1]
BUILD = ROOT / "build"
SOURCE = ROOT / "stdlib/compute"
SDK = BUILD / "compute-sdk"
DRIVER = BUILD / "rustv1"
KERNEL = SOURCE / "kernels/compute.comp"


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def compiler_for_vulkan(source, output):
    """Use packaged glslc or its shared-library implementation."""
    if glslc := shutil.which("glslc"):
        subprocess.run([glslc, "-O", "-fshader-stage=compute", "-o", output, source], check=True)
        return
    lib = ctypes.CDLL("libshaderc.so.1")
    ptr, size, string, integer = ctypes.c_void_p, ctypes.c_size_t, ctypes.c_char_p, ctypes.c_int

    def api(name, result, *args):
        fn = getattr(lib, "shaderc_" + name)
        fn.argtypes, fn.restype = args, result
        return fn

    code = source.read_bytes()
    compiler = api("compiler_initialize", ptr)()
    options = api("compile_options_initialize", ptr)()
    result = None
    try:
        if not compiler or not options:
            raise RuntimeError("could not initialize shaderc")
        api("compile_options_set_optimization_level", None, ptr, integer)(options, 2)
        result = api("compile_into_spv", ptr, ptr, string, size, integer, string, string, ptr)(
            compiler, code, len(code), 2, b"compute.comp", b"main", options)
        if not result:
            raise RuntimeError("shaderc returned no result")
        if api("result_get_compilation_status", integer, ptr)(result) != 0:
            raise RuntimeError(api("result_get_error_message", string, ptr)(result).decode())
        start = api("result_get_bytes", ptr, ptr)(result)
        length = api("result_get_length", size, ptr)(result)
        if not start or not length:
            raise RuntimeError("shaderc returned an empty kernel")
        output.write_bytes(ctypes.string_at(start, length))
    finally:
        if result:
            api("result_release", None, ptr)(result)
        if options:
            api("compile_options_release", None, ptr)(options)
        if compiler:
            api("compiler_release", None, ptr)(compiler)


def kernels(providers, folder):
    generated = {}
    if "vulkan" in providers:
        source = folder / "compute.comp"
        source.write_bytes(b"#version 450\n" + KERNEL.read_bytes())
        generated["vulkan"] = folder / "vulkan.spv"
        compiler_for_vulkan(source, generated["vulkan"])
    if "opencl" in providers:
        bitcode = folder / "compute.bc"
        generated["opencl"] = folder / "opencl.spv"
        subprocess.run([os.environ.get("CLANG", "clang-18"), "-x", "cl", "-target",
                        "spir64-unknown-unknown", "-cl-std=CL2.0", "-O2", "-emit-llvm",
                        "-c", KERNEL, "-o", bitcode], check=True)
        subprocess.run([os.environ.get("LLVM_SPIRV", "llvm-spirv-18"),
                        "--spirv-max-version=1.2", bitcode, "-o", generated["opencl"]], check=True)
    for backend, file in generated.items():
        data = file.read_bytes()
        if len(data) < 20 or len(data) % 4 or data[:4] != bytes.fromhex("03022307"):
            raise RuntimeError(f"invalid {backend} SPIR-V module")
    return {name: digest(path) for name, path in generated.items()}


def build_sdl(version):
    # Use the pinned engine profile. Its standalone binding bundles the
    # native objects and works with the ordinary application linker.
    import rustv_sdl
    rustv_sdl.direct_files()
    lock = rustv_sdl.verify()
    triple = next(line[6:] for line in version.splitlines() if line.startswith("host: "))
    if triple not in rustv_sdl.HOSTS:
        raise RuntimeError(f"RustV-SDL does not support this host ({triple})")
    identity = digest(DRIVER) + digest(BUILD / "rustv-import") + version + lock["direct_sha256"]
    build = BUILD / "compute-sdl" / hashlib.sha256(identity.encode()).hexdigest()[:24]
    env = os.environ.copy()
    env.pop("CMAKE_TOOLCHAIN_FILE", None)
    subprocess.run([
        "cmake", "-S", rustv_sdl.DIRECT / "port/cmake", "-B", build, "-G", "Ninja",
        f"-DRUSTV_SDL_TARGET={rustv_sdl.HOSTS[triple]}", "-DRUSTV_SDL_PROFILE=engine",
        f"-DRUSTV_COMPILER={DRIVER}", f"-DRUSTV_NATIVE_RUSTC={shutil.which('rustc')}",
        "-DRUSTV_SDL_BINDINGS=ON", "-DRUSTV_SDL_CARGO_BUILD=OFF",
    ], env=env, check=True)
    subprocess.run(["cmake", "--build", build, "--parallel",
                    env.get("CMAKE_BUILD_PARALLEL_LEVEL") or "2", "--target", "SDL3-rustv"],
                   env=env, check=True)
    members = (build / "rustv-sdl.objects").read_text().splitlines()
    if not {"rustv_gpu.o", "rustv_vulkan.o"} <= set(members):
        raise RuntimeError("RustV-SDL build lacks Vulkan compute support")
    binding = build / "libsdl3_sys.rlib"
    if rustv_sdl.member_digests(binding, members, binding=True) != rustv_sdl.member_digests(
            build / "libSDL3.a", members):
        raise RuntimeError("RustV-SDL binding differs from its native archive")
    return binding, rustv_sdl.DIRECT / "bindings/License.sdl3-sys.md"


def package(base, folder, providers, *, transform=None):
    version = subprocess.check_output(["rustc", "-vV"], text=True)
    if not (base / "sdk.version").read_text().startswith(version.rstrip()):
        raise RuntimeError("rebuild the base SDK with the current rustc")
    shaders = kernels(providers, folder)
    args = ["rustc", "--edition=2024", "--crate-name=compute", "--crate-type=rlib",
            "-Copt-level=3", "-Coverflow-checks=yes", "-Dwarnings",
            f"--remap-path-prefix={folder}=rustv/compute",
            "--extern", f"rustv_std={base / 'librustv_std.rlib'}",
            "--extern", f"rustv_modules={base / 'librustv_modules.rlib'}",
            "-L", f"dependency={base}", "-L", f"dependency={base / 'stdlib-deps'}"]
    if "vulkan" in providers:
        binding, notice = build_sdl(version)
        args.extend(["--extern", f"sdl3_sys={binding}"])
    subprocess.run([DRIVER, "emit-sync", SOURCE / "geometry.rv", SOURCE / "cpu_rows.rv",
                    SOURCE / "execution.rv", SOURCE / "graph.rv",
                    "-o", folder / "geometry.rs"], check=True)
    for provider in sorted(providers - {"cpu"}):
        args.extend(["--cfg", "compute_" + provider])
    for name in ["lib", "replay", *sorted(providers)]:
        with (folder / f"{name}.rs").open("wb") as output:
            subprocess.run([DRIVER, "project", "lower", SOURCE / f"{name}.rv"],
                           stdout=output, check=True)
    if transform is not None:
        transform(folder, providers)
    library = folder / "libcompute.rlib"
    subprocess.run([*args, folder / "lib.rs", "-o", library], check=True,
                   env={**os.environ, "RUSTV_COMPUTE_DIR": str(folder)})
    stage = folder / "sdk"
    stage.mkdir()
    if (base / "standalone.modules").is_file():
        for name in ("rustv", "standalone.modules", "sdk.version"):
            shutil.copy2(base / name, stage / name)
        for archive in base.glob("librustv_*.rlib"):
            shutil.copy2(archive, stage / archive.name)
        for directory in ("packages", "stdlib-deps", "licenses"):
            if (base / directory).is_dir():
                shutil.copytree(base / directory, stage / directory, ignore=shutil.ignore_patterns(".*"))
    else:
        # A full clients SDK uses a host dependency index and a different driver.
        subprocess.run([DRIVER, "run", "--sdk-only", ROOT / "tools/compute_clients.rv", "--",
                        base, stage, "yes" if "vulkan" in providers else "no"], cwd=ROOT, check=True)
    (stage / "packages").mkdir(exist_ok=True)
    copy_project_notices(stage)
    artifacts = [Path("packages/libcompute.rlib")]
    shutil.copy2(library, stage / artifacts[0])
    if "vulkan" in providers:
        artifacts.append(Path("stdlib-deps/libsdl3_sys.rlib"))
        shutil.copy2(binding, stage / artifacts[-1])
        licenses = stage / "licenses/rustv-sdl"
        licenses.mkdir(parents=True, exist_ok=True)
        for path in [notice, *sorted((ROOT / "stdlib/sdl").glob("LICENSE*.txt"))]:
            shutil.copy2(path, licenses / path.name)
    manifest = {"providers": sorted(providers), "spirv_sha256": shaders,
                "archives": {str(name): digest(stage / name) for name in artifacts}}
    (stage / "compute.json").write_text(json.dumps(manifest, indent=2, sort_keys=True) + "\n")
    with (stage / "sdk.version").open("a") as index:
        for name, value in manifest["archives"].items():
            index.write(f"{value}  {name}\n")
    return stage


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--base", type=Path, default=BUILD / "standalone-sdk")
    parser.add_argument("providers", nargs="*", metavar="vulkan|opencl")
    args = parser.parse_args()
    providers = {"cpu", *args.providers}
    if providers - {"cpu", "vulkan", "opencl"}:
        parser.error("supported backends are cpu, vulkan and opencl")
    if sys.platform != "linux":
        parser.error("the compute SDK currently targets Linux hosts")
    base = args.base.resolve()
    profile = "standalone.modules" if (base / "standalone.modules").is_file() else "sdk-deps.list"
    required = ("rustv", profile, "sdk.version", "librustv_std.rlib", "librustv_modules.rlib")
    if (SDK.is_relative_to(base) or base.is_relative_to(SDK) or (base / "compute.json").exists() or
            any(not (base / name).is_file() for name in required) or not (base / "stdlib-deps").is_dir()):
        parser.error("build a clean command or service clients SDK first")
    if SDK.is_symlink() or (SDK.exists() and not (SDK / "compute.json").is_file()):
        parser.error(f"refusing to replace a directory not owned by this builder ({SDK})")
    # Publish a complete kit. Switching profiles must never leave an old
    # provider library behind, even when an offline shader tool fails.
    with tempfile.TemporaryDirectory(dir=BUILD, prefix=".compute-") as temp:
        folder = Path(temp)
        stage = package(base, folder, providers)
        old = folder / "previous"
        if SDK.exists():
            SDK.rename(old)
        try:
            stage.rename(SDK)
        except OSError:
            if old.exists():
                old.rename(SDK)
            raise
    print(f"Built {SDK.relative_to(ROOT)} with {', '.join(sorted(providers))}")


if __name__ == "__main__":
    main()
