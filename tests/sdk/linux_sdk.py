"""Exercise an unpacked x86-64 SDK inside an empty Linux mount namespace."""
import filecmp
from pathlib import Path
import subprocess
import sys
import tempfile

sdk = Path(sys.argv[1]).resolve()
for name in ("LICENSE", "RUNTIME-EXCEPTION.md", "CREDITS.md"):
    assert (sdk / name).read_bytes() == (Path(__file__).resolve().parents[2] / name).read_bytes()
sources = sdk / "ports/gitbox"
with tempfile.TemporaryDirectory() as temp:
    work = Path(temp)
    def sandbox(sdk_mount):
        return ["bwrap", "--die-with-parent", "--unshare-all", "--clearenv",
                "--ro-bind", sdk, sdk_mount, "--bind", work, "/out",
                "--dev", "/dev", "--proc", "/proc", "--tmpfs", "/tmp", "--chdir", "/out",
                "--setenv", "HOME", "/out", "--setenv", "PATH", ""]

    def gitbox_sources(sdk_mount):
        return [f"{sdk_mount}/ports/gitbox/{path.name}" for path in sorted(sources.glob("*.rv"))]

    box = sandbox("/RustV SDK")
    source = work / "message.rs"
    source.write_text('fn main() { println!("imported"); }\n')
    build_rust = [*box, "/RustV SDK/rustv1", "build", "message.rs", "-o", "message"]
    subprocess.run(build_rust, check=True)
    assert subprocess.check_output([*box, "/out/message"]) == b"imported\n"
    source.write_text('fn main() { println!("edited"); }\n')
    subprocess.run(build_rust, check=True)
    assert subprocess.check_output([*box, "/out/message"]) == b"edited\n"
    # A rejected source edit leaves the last good native build intact.
    source.write_text("fn main() { unsafe {} }\n")
    bad = subprocess.run(build_rust, capture_output=True)
    assert bad.returncode and b"message.rs" in bad.stderr
    assert subprocess.check_output([*box, "/out/message"]) == b"edited\n"
    source.write_text('fn label() -> &\'static str { "mixed" }\n')
    (work / "entry.rv").write_text("fn main() { print(label()); }\n")
    subprocess.run([*box, "/RustV SDK/rustv1", "build", "entry.rv", "message.rs", "-o", "mixed"], check=True)
    assert subprocess.check_output([*box, "/out/mixed"]) == b"mixed\n"
    (work / "regex_time.rv").write_bytes((Path(__file__).resolve().parents[1] / "programs/text/regex_time.rv").read_bytes())
    subprocess.run([*box, "/RustV SDK/rustv1", "build", "regex_time.rv", "-o", "/out/regex-time"], check=True)
    assert subprocess.check_output([*box, "/out/regex-time"], text=True) == "ok\n"
    subprocess.run([*box, "/RustV SDK/rustv1", "build", *gitbox_sources("/RustV SDK"), "-o", "/out/gitbox"], check=True)
    # A packager can build anywhere for an independently mounted deployment SDK.
    staged_sdk = "/Build host/SDK"
    subprocess.run([*sandbox(staged_sdk), "--setenv", "RUSTV_RUNTIME_SDK", "/RustV SDK",
                    f"{staged_sdk}/rustv1", "build", "--sdk-only",
                    *reversed(gitbox_sources(staged_sdk)), "-o", "/out/gitbox-staged"], check=True)
    assert filecmp.cmp(work / "gitbox", work / "gitbox-staged", shallow=False)
    run = subprocess.run([*box, "/out/gitbox-staged", "donate"], capture_output=True, text=True)
    assert run.returncode == 0, run.stderr
    assert "GPL-3.0-only" in run.stdout
    # Exercise the deployed CLI with only its loader and libraries available.
    # Document conversion and other optional engines have their own tests below.
    runtime_files = [sdk / "backend/lib/librustv_sdk.so"]
    runtime_files.extend(p for p in (sdk / "backend/native").glob("*.so*") if not p.is_symlink())
    rustlib = sdk / "backend/lib/rustlib/x86_64-unknown-linux-gnu/lib"
    runtime_files.extend(rustlib.glob("libstd-*.so"))
    # libstd's private RUNPATH resolves native sonames next to itself.
    runtime_files.extend(p for p in rustlib.iterdir() if p.is_symlink() and ".so" in p.name)
    runtime_box = ["bwrap", "--die-with-parent", "--unshare-all", "--clearenv",
                   "--dev", "/dev", "--proc", "/proc", "--tmpfs", "/tmp", "--setenv", "PATH", ""]
    for library in runtime_files:
        runtime_box.extend(("--ro-bind", library.resolve(), "/RustV SDK/" + str(library.relative_to(sdk))))
    runtime_box.extend(("--ro-bind", work / "gitbox", "/gitbox"))
    assert subprocess.check_output([*runtime_box, "/gitbox", "donate"], text=True) == run.stdout
    unique_files = {p.resolve() for p in runtime_files}
    print(f"Gitbox donate ran with {len(unique_files)} runtime files "
          f"({sum(p.stat().st_size for p in unique_files):,} bytes) and the executable.", flush=True)
    subprocess.run([*box,"/out/gitbox","config","init"], check=True, capture_output=True)
    assert (work/".config/gitbox/config").is_file()
    if (sdk/"engines").is_dir():
        subprocess.run([*box,"/out/gitbox","desktop","--snapshot","/out/desktop.png"],check=True)
        png=(work/"desktop.png").read_bytes()
        assert png[:8]==bytes.fromhex("89504e470d0a1a0a") and int.from_bytes(png[16:20],"big")==1040
        subprocess.run([*box,"/out/gitbox","credential","store","fixture.name"],input=b"test value\n",capture_output=True,check=True)
        assert subprocess.check_output([*box,"/out/gitbox","credential","get","fixture.name"])==b"test value\n"
        # A configured shell builtin can run inside this empty installation.
        # Doctor should then reach the HTTP probe, which has no network here.
        doctor=subprocess.run([*box,"/out/gitbox","doctor","--no-default-config","--api-url","http://127.0.0.1:1",
                               "--token-command","printf fixture"],text=True,capture_output=True,timeout=10)
        assert doctor.returncode==1 and "ok token command" in doctor.stdout and "fail API" in doctor.stdout,doctor
        (work/"test.rtf").write_text(r"{\rtf1\ansi This document is being converted using only RustV SDK files.}")
        output = subprocess.check_output([*box, "/out/gitbox", "extract", "/RustV SDK", "/out/test.rtf"], text=True)
        assert "using only RustV SDK files" in output
