# Git LFS transport

The [LFS adapter](../../../stdlib/modules/git/lfs.rv) runs this RustV
program in two separate Linux sandboxes. [The client](main.rv) accepts
the invocation from Git. [Origin checks](origin.rv) compare its host,
port, user and repository to the configured remote. Only the three
[download operations](command.rv) have a wire code.

The [private pipe](pipes.rv) passes the code and the two Git data streams.
The separate server reconstructs a command for the preselected origin.
Only its namespace receives the configured trust file and the selected
authentication mechanism. OpenSSH checks the remote host. The client
receives a single exit status. The server has eight workers because a
Git channel can remain open while an LFS transfer starts.

Run `make check-lfs-transport` on Linux to check the parser, descriptor
ownership and child status locally. The [installed tests](../../../tests/gitbox/gitbox_ssh_lfs.py)
in `make check-sdk-linux-full` use disposable repositories, trust files
and keys on loopback. See the [public API](../../../docs/api/lfs.md).
