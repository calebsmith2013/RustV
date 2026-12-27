# Platform HTTP clients

Build native RustV applications with a bounded GET and JSON POST client.
The [Windows implementation](https://github.com/ktheindifferent/RustV/blob/main/stdlib/windows/README.md) uses WinHTTP and the
[Android implementation](https://github.com/ktheindifferent/RustV/blob/main/stdlib/android/README.md) uses the system Java runtime.
The full SDK also provides [`std http`](https://github.com/ktheindifferent/RustV/blob/main/docs/api/http.md).

| Source | Purpose |
| --- | --- |
| [lib.rv](lib.rv) | Parse service origins, validate fields, run the request queue and check reply bytes |
| [checks.rv](checks.rv) | Check deadlines, queue capacity and HTTP exchanges with local peers |
| [build.rv](build.rv) | Compile a selected target in a fresh directory from the installed SDK |
| [inputs.txt](inputs.txt) | List the Unicode tables and RustV sources in translation order |

Use `Client::new(user_agent, timeout_ms, limit)` once per worker. Each
request may supply one authorization field. The client sends it only to
the selected address and does not follow redirects. Accept a configured
HTTPS service or a loopback HTTP server. Never accept an arbitrary URL
from an untrusted request.

The [source SDK](https://github.com/ktheindifferent/RustV/blob/main/docs/portable-sdk.md#build-from-an-installed-lantern-sdk)
uses `sources/winhttp` for both targets to keep existing build scripts working.
Run `make check-winhttp-host` for the platform-independent policy tests.
On Linux with a JDK, use `make check-android-http-contracts` for JNI
coverage. A relocated kit can also build the host test binary with
`build-http COMPILER BACKEND SOURCES NEW_OUTPUT --test-jvm`. Set
`JAVA_HOME` for the builder and include `$JAVA_HOME/lib/server` in
`LD_LIBRARY_PATH` when running `NEW_OUTPUT/jvm-tests --test-threads=1`.
