"""Exercise shared handles, atomic replacements and byte regexes."""
from contextlib import chdir
from pathlib import Path
import os
import socket
import stat
import subprocess
import tempfile


def private_prompt(app, master, slave, echo, invalid):
    """Wait for a flushed prompt, check the live flags, then complete the read."""
    import select
    import termios
    state = termios.tcgetattr(slave)
    state[0] &= ~(termios.ISTRIP | termios.PARMRK)
    if echo:
        state[3] |= termios.ECHO
    else:
        state[3] &= ~termios.ECHO
    termios.tcsetattr(slave, termios.TCSANOW, state)
    original = termios.tcgetattr(slave)
    with subprocess.Popen([app, "invalid" if invalid else "valid", "tty-prompt"],
                          stdin=slave, stdout=subprocess.PIPE, stderr=subprocess.PIPE) as child:
        try:
            assert select.select([child.stdout], [], [], 20)[0], "prompt timed out"
            assert child.stdout.readline() == b"quiet\n"
            hidden = termios.tcgetattr(slave)
            assert not hidden[3] & termios.ECHO
            hidden[3] |= original[3] & termios.ECHO
            assert hidden == original, "unrelated input modes changed"
            os.write(master, b"\xff\n" if invalid else b"sample\n")
            out, err = child.communicate(timeout=20)
            assert child.returncode == 0 and not out and not err, (out, err)
            assert termios.tcgetattr(slave) == original, "input modes not restored"
        finally:
            if child.poll() is None:
                child.kill()
                child.wait()


ROOT = Path(__file__).resolve().parents[2]
with tempfile.TemporaryDirectory() as tmp:
    work = Path(tmp)
    app = work / "swap"
    path = work / "input"
    link = work / "link"
    other = work / "discarded"
    expanded = work / "expanded"
    link.symlink_to(path)
    for stage in ("rustv0", "rustv1"):
        path.write_bytes(b"a.a.\0\0\xffA.\0")
        path.chmod(0o751)
        subprocess.run([ROOT / "build" / stage, "build", ROOT / "tests/programs/concurrency/streams.rv",
                        "-o", app], check=True)
        data = ("雪\r\r\nprivate\r\nend\r\r\n\n".encode() + b"a" * 65535 + b"\n"
                + (b"X" * 65536 + b"\n") * 2 + b"\xff\nxyz")
        if hasattr(os, "openpty"):
            # Exercise all eight combinations. No process reads the
            # terminal or writes a prompt during a descriptor check.
            master, slave = os.openpty()
            try:
                for echo in (True, False):
                    for invalid in (False, True):
                        private_prompt(app, master, slave, echo, invalid)
                for mask in range(8):
                    streams = [slave if mask & bit else subprocess.DEVNULL for bit in (1, 2, 4)]
                    expected = ["tty" if fd == slave else "null" for fd in streams]
                    subprocess.run([app, *expected], stdin=streams[0], stdout=streams[1],
                                   stderr=streams[2], check=True, timeout=15)
            finally:
                os.close(slave)
                os.close(master)
        redirected = subprocess.run([app], input=data, capture_output=True, check=True, timeout=15)
        assert redirected.stdout == b"name? secret\nemptyexactlargelimit\ninvalideofclosed\ndone\n", redirected
        assert not redirected.stderr, redirected
        # Split a scalar at the relay block boundary and retain embedded NULs.
        data = b"x" * 8191 + "雪\0".encode() * 18001 + b"\nsecond\n"
        (work / "relay").mkdir()
        relay = subprocess.run([app, "relay/stream"], cwd=work, input=data, capture_output=True,
                               check=True, timeout=15)
        assert relay.stdout == data and not relay.stderr, relay
        (work / "relay").rmdir()
        if os.name == "posix":
            # sun_path can be shorter than the full checkout path.
            with chdir(work):
                folder = Path("endpoints")
                folder.mkdir(exist_ok=True)
                address = folder / "stream"
                def status(expected):
                    result = subprocess.run([app, address, "bind"], capture_output=True,
                                            check=True, timeout=15)
                    assert result.stdout == expected + b"\n" and not result.stderr, result
                address.write_bytes(b"preserve")
                status(b"existing path is not a Unix socket")
                assert address.read_bytes() == b"preserve"
                address.unlink()
                with socket.socket(socket.AF_UNIX) as active:
                    active.bind(str(address))
                    active.listen()
                    before = address.stat()
                    status(b"busy")
                    assert address.stat().st_ino == before.st_ino
                status(b"bound")
                assert not address.exists()
                folder.rmdir()
        # Split the match across a buffer, follow the delimiter with an
        # empty record, and keep the final unterminated record intact.
        boundary = work / "boundary"
        prefix = b"x" * 8191
        boundary.write_bytes(prefix + b"abab\xff\xffab\x00\xffab")
        subprocess.run([app, boundary, "records"], check=True, timeout=20)
        assert boundary.read_bytes() == prefix + b"#ab\xff\xff#\x00\xff#"
        boundary.unlink()
        subprocess.run([app, path, link, other, expanded], check=True, timeout=15)
        assert path.read_bytes() == b"#a.\0\0\xff#\0!"
        assert stat.S_IMODE(path.stat().st_mode) == 0o751
        assert expanded.read_bytes() == b"$aa.\0\0\xff$A\0"
        assert link.is_symlink() and set(work.iterdir()) == {app, path, link, expanded}
