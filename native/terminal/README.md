# Terminal input and restoration

[`terminal.with_screen`](../../docs/api/terminal.md#read-individual-keys-in-the-alternate-screen) checks
for redirected streams and `TERM=dumb` before calling the native host.
[session.rv](session.rv) reserves terminal input, switches to the alternate
screen and enables bracketed paste. A nested screen or private prompt returns
an error. A callback may suspend, so it must be free to acquire a stream lock.

[unix.rv](unix.rv) saves the terminal record, applies input settings from
[Linux](https://man7.org/linux/man-pages/man3/termios.3.html) or
[macOS](https://developer.apple.com/library/archive/documentation/System/Conceptual/ManPages_iPhoneOS/man3/cfmakeraw.3.html)
and preserves the original output and control flags. It also implements
window measurements and hidden line input.
[windows.rv](windows.rv) uses
[console modes](https://learn.microsoft.com/en-us/windows/console/setconsolemode)
to enable virtual terminal input and output on the standard handles.

The display, mode guard and reservation unwind in that order. Normal returns
report restoration errors. Destructors retry failed restoration, including
during cancellation. Forced process termination can bypass destructors.

Run `make check-project-tools` for the editor, `python3 tests/library/streams.py`
for hidden prompts and `python3 tools/contracts.py stdlib.terminal --stage 2`
for capability checks.
