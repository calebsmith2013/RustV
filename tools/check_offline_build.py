"""Rebuild the Linux SDK from a Git tree without a network, home directory or Cargo cache."""
import argparse
import os
from pathlib import Path
import subprocess
import tomllib

from rustv_sdl import DIRECT_PATHS

ROOT = Path(__file__).resolve().parents[1]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path, help="new directory for the source tree and build outputs")
    parser.add_argument("--revision", default="HEAD", help="commit or tree to test")
    parser.add_argument("--lantern-dir", type=Path,
                        help="also build the Lantern SDK from an engine Git checkout")
    parser.add_argument("--sdl-dir", type=Path, default=ROOT / "stdlib/rustv-sdl",
                        help="Git checkout with the matching RustV-SDL commit")
    parser.add_argument("--docs", action="store_true",
                        help="also build the site with an already installed wasm32 target")
    parser.add_argument("-j", "--jobs", default=4, type=int)
    args = parser.parse_args()
    if args.jobs < 1:
        parser.error("jobs must be positive")
    tree = subprocess.check_output(["git", "rev-parse", "--verify", "--end-of-options",
                                    args.revision + "^{tree}"], cwd=ROOT, text=True).strip()
    sysroot = Path(subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip())
    source = args.output.resolve()
    source.mkdir(mode=0o700, parents=True)
    print(f"Exporting tree {tree} into {source}", flush=True)
    with subprocess.Popen(["git", "archive", tree], cwd=ROOT, stdout=subprocess.PIPE) as export:
        subprocess.run(["tar", "-xf", "-", "-C", source], stdin=export.stdout, check=True)
        if export.wait():
            raise RuntimeError("git archive failed")
    if (source / "build").exists():
        raise RuntimeError("unexpected build directory in source tree")
    cmd = [
        "bwrap", "--die-with-parent", "--unshare-all", "--clearenv",
        "--ro-bind", "/usr", "/usr", "--ro-bind", sysroot, "/toolchain",
        "--ro-bind", "/var/lib/dpkg", "/var/lib/dpkg",
        "--ro-bind", "/etc/alternatives", "/etc/alternatives",
        "--ro-bind", "/etc/ld.so.cache", "/etc/ld.so.cache",
        "--symlink", "usr/lib", "/lib", "--symlink", "usr/lib64", "/lib64",
        "--symlink", "usr/bin", "/bin", "--symlink", "usr/sbin", "/sbin",
        "--proc", "/proc", "--dev", "/dev", "--tmpfs", "/tmp",
        "--bind", source, "/src", "--chdir", "/src",
        "--setenv", "PATH", "/toolchain/bin:/usr/bin:/usr/sbin",
        "--setenv", "LC_ALL", "C.UTF-8", "--setenv", "HOME", "/tmp",
        "--setenv", "CARGO_HOME", "/tmp/cargo", "--setenv", "CARGO_NET_OFFLINE", "true",
        "--setenv", "CARGO_BUILD_JOBS", str(args.jobs),
    ]
    make = ["make", "-j2", "compiler", "sdk-linux"]
    products = ["rustv-linux-sdk.tar.gz"]
    if args.lantern_dir:
        # Only expose Git data, never local edits or unrelated files.
        git = Path(subprocess.check_output(["git", "-C", args.lantern_dir, "rev-parse",
                                            "--path-format=absolute", "--git-common-dir"], text=True).strip())
        # A submodule's core.worktree is relative to the parent checkout.
        # Give Git a separate bare config and only mount the object store.
        bare = source / "build/offline-engine.git"
        subprocess.run(["git", "init", "--quiet", "--bare", "--template=", bare], check=True)
        cmd.extend(["--ro-bind", git / "objects", "/src/build/offline-engine.git/objects",
                    "--setenv", "LANTERN_ENGINE_DIR", "/src/build/offline-engine.git"])
        # git archive does not recurse into gitlinks. Include only the
        # locked implementation, declarations and drivers before entering bwrap.
        pin = tomllib.loads((source / "stdlib/sdl.lock").read_text())
        if "direct_sha256" in pin:
            sdl = source / "stdlib/rustv-sdl"
            sdl.mkdir(exist_ok=True)
            with subprocess.Popen(["git", "-C", args.sdl_dir, "archive", pin["revision"],
                                   *DIRECT_PATHS], stdout=subprocess.PIPE) as archive:
                subprocess.run(["tar", "-xf", "-", "-C", sdl], stdin=archive.stdout, check=True)
                if archive.wait():
                    raise RuntimeError("could not export the pinned RustV-SDL sources")
        make.append("sdk-linux-lantern")
        products.append("rustv-linux-lantern-sdk.tar.gz")
    if args.docs:
        target = ROOT / "build/wasm-sysroot"
        if target.is_dir():
            (source / "build/wasm-sysroot").mkdir(parents=True)
            cmd.extend(["--ro-bind", target, "/src/build/wasm-sysroot"])
        make.append("docs")
        products.append("rustv-docs.zip")
    subprocess.run([*cmd, *make], check=True)
    for filename in products:
        package = source / "build" / filename
        print(f"Offline build passed. {package} ({os.stat(package).st_size:,} bytes)")


if __name__ == "__main__":
    main()
