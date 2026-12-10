#!/usr/bin/python3 -I
"""Bridge Git's stdin/stdout to SSH for one selected repository inside the SDK."""
import contextlib
import os
import re
import shlex
import socket
import subprocess
import sys
from urllib.parse import urlsplit


def endpoint(address):
    if address.startswith("ssh://"):
        u = urlsplit(address)
        if u.query or u.fragment or u.password is not None:
            raise ValueError("unsupported SSH URL")
        host, port, user, path = u.hostname, u.port or 22, u.username or "git", u.path
    else:
        m = re.fullmatch(r"([\w.-]+)@(\[[^\]]+\]|[^/:]+):(.+)", address, re.ASCII)
        if not m:
            raise ValueError("expected an SSH clone URL")
        user, host, path = m.groups()
        host, port = host.strip("[]"), 22
    if not (host and re.fullmatch(r"[A-Za-z0-9:][A-Za-z0-9.:-]*", host)
            and re.fullmatch(r"[A-Za-z0-9_][A-Za-z0-9_.-]*", user)
            and 0 < port <= 65535 and re.fullmatch(r"/?[A-Za-z0-9_~.][A-Za-z0-9_./~+-]*", path)
            and not any(s in ("", ".", "..") for s in path.removeprefix("/").split("/"))):
        raise ValueError("unsupported SSH host, user, port or repository path")
    return host, port, user, path


def operation(target, args):
    """Accept only SDK Git / Git LFS download invocations for this origin."""
    host, port, user, path = target
    asked_port = 22
    while args:
        if args[:2] == ["-o", "SendEnv=GIT_PROTOCOL"]:
            args = args[2:]
        elif args[0] == "-p" and len(args) >= 2:
            asked_port = int(args[1])
            args = args[2:]
        elif args[0] == "--":
            args = args[1:]
            break
        else:
            break
    if len(args) != 2 or asked_port != port:
        raise ValueError("unexpected SSH command or port")
    username, separator, hostname = args[0].rpartition("@")
    if (username if separator else "git") != user or hostname.strip("[]").lower() != host.lower():
        raise ValueError("SSH identity differs from the selected origin")
    command = shlex.split(args[1])
    if command == ["git-upload-pack", path]:
        return b"G"
    if len(command) == 3 and command[1] == path and command[2] == "download":
        if command[0] == "git-lfs-authenticate":
            return b"A"
        if command[0] == "git-lfs-transfer":
            return b"T"
    raise ValueError("unsupported SSH repository command")


def request(target, args):
    op = operation(target, args)
    with socket.socket(socket.AF_UNIX) as conn:
        conn.connect("/tmp/rustv-ssh/transport")
        socket.send_fds(conn, [op], [0, 1])
        status = conn.recv(1)
        return status[0] if status else 1


def serve(target):
    host, port, user, path = target
    ssh = ["/usr/bin/ssh", "-F", "/dev/null", "-T", "-p", str(port),
           "-o", "BatchMode=yes", "-o", "StrictHostKeyChecking=yes",
           "-o", "UserKnownHostsFile=/tmp/known_hosts", "-o", "GlobalKnownHostsFile=/dev/null",
           "-o", "ForwardAgent=no", "-o", "ClearAllForwardings=yes",
           "-o", "PasswordAuthentication=no", "-o", "ConnectTimeout=20"]
    if os.environ.get("RUSTV_LFS_IDENTITY"):
        ssh.extend(["-o", "IdentitiesOnly=yes", "-i", "/tmp/identity"])
    ssh.extend(["-l", user, "--", host])
    # No argument from the checkout reaches SSH. Only these read operations on
    # the repository selected by the caller are available through the socket.
    ops = {b"G": "git-upload-pack " + shlex.quote(path),
           b"A": "git-lfs-authenticate " + shlex.quote(path) + " download",
           b"T": "git-lfs-transfer " + shlex.quote(path) + " download"}
    # Serve requests independently. SSH may stay active while git-lfs opens a
    # second channel. The enclosing PID namespace owns worker lifetimes.
    import socketserver

    class Bridge(socketserver.BaseRequestHandler):
        def handle(self):
            self.request.settimeout(10)
            msg, fds, flags, _ = socket.recv_fds(self.request, 1, 2)
            with contextlib.ExitStack() as close:
                for fd in fds:
                    close.callback(os.close, fd)
                if msg not in ops or len(fds) != 2 or flags & socket.MSG_CTRUNC:
                    return
                result = subprocess.run([*ssh, ops[msg]], stdin=fds[0], stdout=fds[1],
                                        stderr=subprocess.DEVNULL, timeout=900)
                self.request.sendall(bytes([result.returncode if 0 <= result.returncode <= 255 else 1]))

    class Server(socketserver.ForkingMixIn, socketserver.UnixStreamServer):
        max_children = 8

    with Server(None, Bridge, bind_and_activate=False) as server:
        server.socket.close()
        server.socket = socket.socket(fileno=0)
        server.serve_forever()


if __name__ == "__main__":
    try:
        if sys.argv[1:2] == ["--rustv-serve"]:
            serve(endpoint(sys.argv[2]))
        else:
            sys.exit(request(endpoint(os.environ["RUSTV_LFS_REMOTE"]), sys.argv[1:]))
    except (ValueError, OSError):
        sys.exit(1)
