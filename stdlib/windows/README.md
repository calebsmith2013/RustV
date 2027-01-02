# Native Windows libraries

Build from a source checkout with the GNU Win64 backend. Select the
library your application needs. All three have independent entry points.

| Library | Build | Start here |
| --- | --- | --- |
| `rustv_windows` | `make compiler-windows` | [Local application guide](../../docs/portable-sdk.md#build-a-native-windows-application) and [examples](../../examples/windows/README.md) |
| `rustv_winldap` | `make compiler-winldap` | [Active Directory contacts, draft review and exchange](directory/README.md) |
| `rustv_winhttp` | `make compiler-winhttp` | [JSON requests](#windows-json-client) |

## Local application modules

The [crate root](lib.rv) lists the public modules. Windows handles and
allocated SDK buffers stay inside the library. Each module documents its
limits and which Windows resources a call reads. A private environment
block or a local draft can be constructed without reading a user account.

| Task | Modules |
| --- | --- |
| Compare domain, device and account observations | [domain](domain.rv), [workplace](workplace.rv), [identity](identity.rv), [affiliation](affiliation.rv), [domain_profiles](domain_profiles.rv) |
| Convert explicitly supplied identifiers | [guid](guid.rv), [idn](idn.rv), [canonical](canonical.rv), [distinguished](distinguished.rv) |
| Compose an isolated environment | [environment](environment.rv), [env_file](env_file.rv), [env_schema](env_schema.rv), [env_session](env_session.rv), [overlays](overlays.rv), [scenarios](scenarios.rv), [path_list](path_list.rv) |
| Review application settings and changes | [settings](settings.rv), [policy](policy.rv), [configuration](configuration.rv), [changes](changes.rv) |
| Reload and edit caller-selected files | [documents](documents.rv), [ini](ini.rv), [tables](tables.rv), [text_index](text_index.rv), [encoding](encoding.rv), [files](files.rv) |
| Choose data locations and check path components | [folders](folders.rv), [locations](locations.rv), [profile](profile.rv), [paths](paths.rv), [storage](storage.rv), [volume](volume.rv), [dialogs](dialogs.rv) |
| Read application and process information | [package](package.rv), [version](version.rv), [resources](resources.rv), [system](system.rv), [process](process.rv), [memory](memory.rv), [console](console.rv) |
| Respond to desktop and energy changes | [desktop](desktop.rv), [monitors](monitors.rv), [dpi](dpi.rv), [appearance](appearance.rv), [accessibility](accessibility.rv), [input](input.rv), [power](power.rv), [power_events](power_events.rv), [energy](energy.rv) |
| Choose a language, format and sort text | [languages](languages.rv), [locale](locale.rv), [regional](regional.rv), [regions](regions.rv), [collation](collation.rv), [unicode](unicode.rv), [lists](lists.rv) |
| Measure and lay out text | [breaks](breaks.rv), [typography](typography.rv), [layout](layout.rv), [paper](paper.rv) |
| Convert times and schedule rechecks | [filetime](filetime.rv), [clock](clock.rv), [timers](timers.rv), [calendar](calendar.rv), [timezone](timezone.rv), [zone_ids](zone_ids.rv) |
| Plan meetings and share availability | [schedule](schedule.rv), [recurrence](recurrence.rv), [intervals](intervals.rv), [meetings](meetings.rv), [icalendar](icalendar.rv) |

Run `make check-windows` for [application tests](../../tests/windows/README.md).
The [build rules](../../mk/windows.mk) compile the library and link its
consumers separately. The LDAP dependency is only needed for the contact
label example and directory kit.

## Windows JSON client

The [Windows build](https://github.com/ktheindifferent/RustV/blob/main/docs/portable-sdk.md#call-a-json-service-from-win64) links this RustV native library directly with WinHTTP. It supports Win64 source builds that use the GNU Windows target. Use an application-selected service. This client allows local and private destinations.

| Source | Role |
| --- | --- |
| [lib.rv](../platform_http/lib.rv) | Shared URL and Unicode policies, queue capacity, caller deadline, UTF-8 and response size |
| [winhttp.rv](winhttp.rv) | Native declarations, request lifetimes and bounded reads through the Windows system library |
| [checks.rv](../platform_http/checks.rv) | Deterministic policy tests and local socket fixtures |
| [build.rv](../platform_http/build.rv), [inputs.txt](../platform_http/inputs.txt) | Rebuild the adapter from an installed Lantern SDK and its ordered URL, Unicode and data inputs |
| [example.rv](example.rv) | Send `GET /status` to a service selected on the command line |

## Using the library

- `origin(address)` checks a bare service origin and returns its canonical root URL and ASCII hostname. IPv6 names include brackets. A supplied path, user info, fragment, query or zero port is invalid.
- `Client::new(agent, timeout_ms, limit)` starts one worker. Set a whole-request timeout of 1 to 120,000 milliseconds and a reply cap of 0 to 16 MiB. Reuse a client while the application is running. Each exchange opens a fresh session.
- `client.get(address, authorization)` reads a UTF-8 reply. `client.post(address, authorization, body)` sends an already encoded UTF-8 JSON document up to 16 MiB. The authorization argument is optional. Supply just the value, including its scheme. The client rejects non-ASCII, control characters, leading or trailing spaces and values outside 1 to 4,096 bytes. Both verbs accept HTTPS and restrict cleartext HTTP to `localhost`, `127.0.0.1` and `[::1]` after URL normalization. Raw and serialized targets have an 8,192-byte limit.
- `Response` contains `status` and `body`. Redirects and HTTP errors retain their status for the caller. Validate the expected status and JSON schema before using the data. The byte budget applies before UTF-8 conversion. The transport rejects an incomplete declared length and excessive chunked or unframed data.
- `Error::Invalid` covers policy violations. `Limit` covers size budgets, `Malformed` covers malformed metadata or data, and `Transport` covers operating-system failures. A full waiting slot gives `Busy`. A worker that cannot start or has stopped gives `Unavailable`. Expired work gives `Timeout`. No error includes the supplied address, headers or payload.

## Request lifetime

A client has one active job and one waiting slot. The caller's deadline includes queuing, name resolution, connection, transmission and reads. A worker may still be unwinding a system call when the caller returns. Dropping the client closes the queue. Each job has a separate reply channel. Expired queued work is discarded. A timed out POST may have reached its destination. Use an application-level request ID and check state before retrying a write.

WinHTTP uses Windows certificate validation. The adapter requests direct connections and disables automatic authentication, redirects and cookies through [WinHTTP option flags](https://learn.microsoft.com/en-us/windows/win32/winhttp/option-flags). Keep the body buffer alive through the receive call and handle close, as required by [WinHttpSendRequest](https://learn.microsoft.com/en-us/windows/win32/api/winhttp/nf-winhttp-winhttpsendrequest). This small adapter has no proxy setup, session cookie jar, streaming upload or automatic JSON decoder.

Run `make check-winhttp-host` for the local policy checks and `make check-winhttp` for the Win64 library, example, host checks and Windows loopback tests. See [the build rules](../../mk/platform_http.mk).
