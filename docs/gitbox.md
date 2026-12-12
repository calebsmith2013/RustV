# Gitbox on RustV

The compatibility target is [Gitbox main at `ff387de`](https://github.com/ktheindifferent/gitbox/tree/ff387de951073b07bfa2bad1928157477d58687b). The [Gitbox pull request](https://github.com/ktheindifferent/gitbox/pull/1) and this tree use the unreleased **RustV 0.0.2-dev** toolchain. Build the matching SDK from source. The 0.0.1 download works with its bundled sources and lacks the new APIs.

The RustV application in `ports/gitbox/*.rv` owns CLI and desktop actions, forge selection, HTTP HEAD advertisement parsing, archive and Parquet policy, training text decoding, filtered receipts and the MCP server. It builds without an application Cargo manifest. When the SDK builds `gitbox_storage`, it precompiles [research classification](../ports/gitbox/storage/research.rv), [binary summaries](../ports/gitbox/storage/binary.rv) and [checkout discovery](../ports/gitbox/storage/checkouts.rv) from RustV. Rust still implements the verified shard transactions and checkout quarantine. The SDK also supplies Git, HTTP, Arrow/Parquet, tar and Zstandard. The port and storage package retain Gitbox’s GPL-3.0-only license.

## Compatibility with the pinned Rust CLI

The pinned Rust reference passes 250 unit tests and its external library API test. The two CLIs matched on all 71 shared help and command invocations. Across eight end-to-end sync scenarios, 20 exit-status and stdout pairs, 34 export artifact pairs and all 33 tracked checkout files per scenario matched. Twelve stderr pairs differed in indexing progress and elapsed time. Both ordinary and sharded migration reused all 24 previously indexed files with zero rebuilds. [Comparison harness](../tools/gitbox_parity.py) · [Cache migration tests](../tests/gitbox_mcp_migration.py)

### Earlier executable sizes with RustV 0.0.1

Two clean Linux SDK builds, one from the Gitbox conversion checkout and one from the sources in the distributed SDK, produced the same executable when both targeted `RUSTV_RUNTIME_SDK=/opt/rustv/0.0.1`. The Cargo dev build includes debugging information. The Linux RustV application loads libraries from the SDK separately. These are the SHA-256 values of the executables measured in that run.

| Gitbox executable | Bytes | SHA-256 |
| --- | ---: | --- |
| Rust, Cargo dev | 233,616,120 | `a90659281272396fc9381a79fa1d50e9b285530be0105367767b911d16318f8d` |
| RustV, installed Linux SDK | 25,996,352 | `e4dbdcbd32a8503be64d6a92e63db5c813713db2d259d90437e889204e3cf514` |

### MCP and Rust consumers

The full MCP profile exposes all 41 tools from Gitbox main. RustV implements incremental indexing, graph construction, lexical and semantic ranking, context packs and continuation, Git history, diagnostics, project memory, and the stdio and Unix-socket servers. The SDK supplies Git, compression, filesystem notifications, math and tree-sitter grammars for C, C++, Go, Java, JavaScript, Python, Rust, TypeScript and TSX. The RustV server can read and update the reference implementation’s project memory and context sidecars. On the pinned repository, both indexers reported 24 indexed files, 3,157 chunks, 2,861 symbols and 153 graph edges. The fixtures compare all tool schemas and profiles, ranked evidence, citations and continuations against the Rust implementation. [Indexer](../ports/gitbox/mcp_index.rv) · [Ranking](../ports/gitbox/mcp_ranking.rv) · [MCP surface comparison](../tests/gitbox_mcp_surface.py) · [Memory interoperability](../tests/gitbox_mcp_memory.py)

Gitbox reads the Rust implementation’s version 10 compressed file indexes, including repository shards. It verifies workspace identity, file size and change stamps before reusing token counts, ranking vectors, symbols, dependencies and other extracted facts. An unchanged index keeps its original bytes and modification time. Edits, deletions and forced rebuilds publish a RustV cache under `$XDG_CACHE_HOME/gitbox/mcp/rustv`. The original cache remains available to the Rust program. RustV builds its own hot index for interactive queries. [Migration implementation](../ports/gitbox/mcp_index_legacy.rv) · [Cross-compiler cache tests](../tests/gitbox_mcp_migration.py)

```sh
build/gitbox mcp index ./mirror
build/gitbox mcp status ./mirror --json
build/gitbox mcp serve ./mirror --profile full
```

The optional Rust consumer package retains the five public modules from Gitbox 0.1. Its adapters use a compiled RustV worker for archives and Parquet exports. Rust callers retain the original receipt API. The CLI independently reads, validates and writes the same canonical v1 receipt bytes in RustV. [Rust consumer bindings](../ports/gitbox/compat/) · [Receipt format and checks](../ports/gitbox/filtered_receipt.rv) · [RustV exporter](../ports/gitbox/examples/research_export.rv)

From a source build, set `RUSTV_SDK` to a full SDK installation when running commands that need packaged engines. To compare the MCP fixtures with upstream, supply its absolute executable path. The reference can be built in a separate Cargo target directory.

```sh
RUSTV_SDK=/absolute/path/to/full-sdk GITBOX_REFERENCE_CLI=/absolute/path/to/reference/gitbox make check-gitbox-mcp
```

## Build and use

```sh
make gitbox
build/gitbox --help
build/gitbox help
build/gitbox list --no-default-config --provider github --json
build/gitbox sync ./mirror --no-default-config --https --archive --parquet
```

The earlier packaged executable measured at `ac2fcf9` was 6.71 MiB. An isolated Linux test ran `gitbox donate` with that executable and 15 SDK runtime files totaling 63,932,536 bytes (60.97 MiB). Those files can be shared by multiple applications. Document conversion, desktop and Git LFS commands use additional SDK assets. [Runtime isolation test](../tests/linux_sdk.py)

The full SDK includes the compiler, backend, precompiled libraries, document engines and the Gitbox port sources. On x86-64 Linux, build directly from an unpacked installation:

```sh
make sdk-linux-full
mkdir -p "$PWD/RustV-SDK"
tar -xzf build/rustv-linux-full-sdk.tar.gz -C "$PWD/RustV-SDK"
sdk="$PWD/RustV-SDK"
"$sdk/rustv1" build "$sdk"/ports/gitbox/*.rv -o "$PWD/gitbox"
"$sdk/rustv1" build "$sdk"/ports/gitbox/gui/*.rv "$sdk/ports/gitbox/desktop_shared.rv" -o "$PWD/gitbox-gtk"
./gitbox --help
```

Keep the installation at that path while running the executable. The compiler embeds the installed loader and library paths. A developer rebuilding the SDK from source needs the host tools listed in the [toolchain guide](toolchain.md).

Account discovery reads the selected provider's token from the environment or an explicitly configured `--token-command`. The full Linux SDK includes a shell. A command that calls an external program also requires that program. Use `gitbox init` for interactive setup or `gitbox config init` for the starter file. Configured sources go in the OS config file or a file selected by `--config`. HTTP requests use the SDK client. Git clone uses the chosen Git URL and can authenticate through an SSH agent. HTTPS account listing and Git remote authentication are separate operations.

The port also exposes upstream library operations as local commands. The metadata file for `dataset` contains the provider's JSON for that repository. The writer removes sensitive metadata keys before storing the record.

```sh
build/gitbox snapshot ./mirror/owner/project project.tar.zst owner/project --compress
build/gitbox dataset ./mirror/owner/project project.parquet https://api.github.com github default owner/project metadata.json
build/gitbox identity project.parquet
```

`--compress` selects Gitbox's code-only file filter. Both archive modes use Zstandard. Both writers read committed objects, retain repository-relative paths and publish their completed output atomically.

### Use the exporter from RustV

The shipped research-export example builds independently of the CLI, desktop, forge and sync modules. It passes `DatasetMetadata` and `DatasetOptions` to `write_dataset_with_options`, receives a typed outcome, and reports a written or policy-filtered repository. Its upstream counterpart uses the same 4,096-byte minimum. [RustV example](../ports/gitbox/examples/research_export.rv)

The exporter runs translations of Gitbox’s document-error classifier and eight upstream export helpers. They validate commit IDs, research profile suffixes, path components and output parents, classify generated filenames and document types, and detect training text and Git LFS pointers. The CLI also uses the imported `Provider` enum, its three provider helpers and the native-path manifest helper. [Generated export code](../ports/gitbox/imported_export.rv) · [Manifest paths](../ports/gitbox/export_manifest.rv) · [Provider defaults](../ports/gitbox/provider.rv)

On pinned `src/parquet_export.rs`, 12 of the 70 top-level free-function declarations (68 distinct names) compiled when selected individually, up from two in the first importer survey. The survey builds each successful translation with a minimal entry point. The other 58 declarations hit an importer diagnostic. For example, `valid_snapshot_capability_profile` takes a slice of string slices (`&[&str]`), and `snapshot_string_value` calls Arrow’s `RecordBatch::column_by_name` and downcasts the result to a `StringArray`. These forms still require porting. Five distinct names first hit a missing selected callee. Selecting related functions together also compiles `binary_synopsis_language` with `binary_format_hint`. This count measures one module. The differential tests separately compare the behavior of translated functions with rustc. [Survey tool](../tools/survey_rust_import.py) · [Importer tests and examples](rust-import.md) · [Pinned module](https://github.com/ktheindifferent/gitbox/blob/ac2fcf9f41c2f60adf087f3b9fd7b3af67173faf/src/parquet_export.rs)

```sh
upstream=/path/to/pinned/gitbox
python3 tools/survey_rust_import.py "$sdk" "$upstream/src/parquet_export.rs" > survey.json
```

```sh
port="$sdk/ports/gitbox"
"$sdk/rustv1" build "$port/examples/research_export.rv" \
    "$port/archive.rv" "$port/archive_policy.rv" "$port/dataset.rv" \
    "$port/document_failure.rv" "$port/imported_export.rv" "$port/research.rv" \
    "$port/training_text.rv" "$port/filtered_receipt.rv" \
    -o research-export
./research-export ./checkout ./record.parquet
```

## Earlier Gitbox build times

The RustV 0.0.1 Linux SDK compiled the 75-file Gitbox application from the conversion checkout in **21.70 seconds**. A Cargo dev build of the pinned Rust revision took **180.53 seconds** on the same Intel Core i9-9880H. Both measurements started with empty application targets, a populated offline dependency cache for Cargo, and a prebuilt toolchain. The machine was shared during these runs. [Comparison harness](../tools/bench_gitbox_rust.py)

| Build | First build | Edited CLI, median of 3 | Unchanged, median of 3 |
| --- | ---: | ---: | ---: |
| RustV with installed SDK | 21.70 s | 20.91 s | 0.644 s |
| Rust with Cargo dev | 180.53 s | 13.21 s | 1.466 s |

RustV’s precompiled dependencies reduced the first build to about one eighth of the Cargo time in these runs. Cargo rebuilt a one-line donation-message edit more quickly. The edited executables printed their new messages. Restoring the original RustV source reproduced the original executable bytes. These measurements exclude SDK construction, downloads and indexing repositories.

### Earlier export-focused build

The December 9 build with imported provider, byte and path helpers contains 26 application source files. The following times include the driver, compilation and linking when needed. Each row used an installed SDK on the same x86-64 Linux host with an empty `PATH`, an isolated home directory and warm OS caches. For each edit and unchanged build we ran the executable and checked its output, outside the timed interval.

| Application and compiler | First build, empty application target | Source edit, median of 5 | Unchanged, median of 5 |
| --- | ---: | ---: | ---: |
| Gitbox port, RustV | 1.766 s | 6.941 s | 0.163 s |
| Gitbox provider helper program, RustV importing Rust source | 111.3 ms | 114.1 ms | 26.7 ms |
| Same provider helper program, SDK rustc directly | 46.6 ms | 47.0 ms | 46.2 ms |

The full-port edits changed the donation message. Those edits ranged from 2.171 to 8.327 seconds on the shared host during SDK qualification. The two helper rows used identical Rust source containing the pinned `Provider`, `parse_provider_name` and `default_token_env`, plus a small entry point. Direct rustc completed the median edit 2.43 times as fast on this workload. The full upstream Cargo comparison below measured an earlier port revision.

### Earlier importer measurement

In the earlier build with account SSH LFS and the imported document classifier, the 3,098-line RustV CLI built in **5.756 s** from an empty application target. Five changes to the donation message took a median **2.922 s** to rebuild. The five unchanged builds took a median **0.036 s**. A separate Rust source program containing the upstream classifier and a small printing entry point took **0.123 s** for its first direct `.rs` build, **0.122 s** for a median edit and **0.023 s** unchanged. Each timing includes the driver invocation and each edited executable printed the new value. Both used the installed default Linux SDK, an empty PATH and a warm OS file cache on the same shared host.

### Earlier comparison with Cargo

On December 9, 2026, the installed Linux SDK built the 3,030-line RustV CLI in 6.874 seconds from an empty application target. Pinned Rust Gitbox took 103.024 seconds with Cargo dev. The RustV SDK supplied its precompiled dependencies. Cargo used its locked dependencies from a populated offline source cache. Both builds used rustc 1.99.0-nightly (`8ab9fdff5`) on the same Intel Core i9-9880H. The times exclude toolchain installation and SDK construction. [Benchmark harness](../tools/bench_gitbox_rust.py)

| Build configuration | First build, empty target | After a source edit, median of 7 | Unchanged, median of 7 |
| --- | ---: | ---: | ---: |
| RustV SDK, default | 6.874 s | 3.384 s | 0.162 s |
| RustV SDK, explicit incremental cache | 8.285 s | 14.134 s | 2.139 s |
| Rust, Cargo dev | 103.024 s | 6.090 s | 0.490 s |
| Rust, Cargo dev without debug info | 95.952 s | 4.950 s | 0.489 s |

Each edit changed the donation message, and the harness ran the resulting executable to verify it. The default RustV driver completed a median edit in 3.384 s, with samples from 1.627 to 6.829 s. Cargo dev took 6.090 s, with samples from 6.017 to 6.555 s. On this shared host, the speed ratios for this pair were 15.0× on the first build, 1.8× after an edit and 3.0× for an unchanged build. In the single-file hello-world control, median edit times were 438 ms for RustV and 196 ms for direct rustc.

The previous 2,818-line port took 3.824 s for one unchanged default SDK build. The current default checks the existing executable and skips the backend when its receipt matches. A separate series of eleven unchanged builds preserved the output inode and change time throughout. Its median was 172 ms. The earlier run used a different port revision and host load.

### Earlier measurements

On the development host (Intel Core i9-9880H, x86-64 Linux), the SDK before the regex and RFC 3339 changes built the 2,138-line Gitbox application in **0.987 seconds median** after a source edit. The driver, compiler, native code generation and executable link are included. The SDK libraries were already built, filesystem caches were warm and the executable search path was empty. Each sample changed the application and checked the resulting executable's output.

| Build mode | First build | Median of seven subsequent edits | Range |
| --- | ---: | ---: | ---: |
| Full | 0.987 s | 0.987 s | 0.955–1.078 s |
| Rust incremental cache | 1.182 s | 2.067 s | 1.978–2.563 s |

Run `python3 tools/bench_gitbox.py /path/to/sdk` to repeat the measurement. The existing V comparison covers hello world. Gitbox has no measured equivalent V implementation.

After the regex, time and arithmetic changes, the same benchmark recorded a 2.338 s median for a default full build and 6.150 s with incremental compilation. A second run compared the prior and updated SDKs on identical sources with their order reversed on alternating edits. Across seven verified edits per SDK the prior median was 1.968 s (range 0.992–4.621 s) and the updated median was 3.154 s (1.041–4.793 s). The updated SDK was slower in that run. The samples varied substantially on this shared host.

### Earlier comparison with upstream Rust Gitbox

On the same Intel Core i9-9880H Linux host, an interleaved run measured the installed RustV port against upstream Gitbox at `ac2fcf9`. Both used rustc 1.99.0-nightly (`8ab9fdff5`). Each edit changed the first line of `gitbox donate`. The harness timed the build and link, then ran the executable to verify the new line. Each configuration had its own build directory.

| Gitbox build | First build, empty target | After an edit, median of 7 | Unchanged, one run |
| --- | ---: | ---: | ---: |
| RustV SDK, default | 1.013 s | 1.014 s | 1.466 s |
| RustV SDK, incremental enabled | 1.180 s | 2.118 s | 0.349 s |
| Rust, Cargo dev | 25.185 s | 1.318 s | 0.102 s |
| Rust, Cargo dev without debug info | 25.437 s | 1.088 s | 0.097 s |

The default RustV build saved 24.17 seconds on the first build and 0.30 seconds on the median edit compared with Cargo dev. The SDK already contained its compiled libraries. Cargo started with downloaded crate sources and built its dependencies offline. Both timings exclude toolchain installation. The compatibility table below describes the differences between the applications. For a single-file hello world, seven edits took a median of 66 ms with RustV and 43 ms with direct `rustc`.

To reproduce, use a local upstream checkout containing the pinned commit, a Cargo registry cache containing its locked dependencies, and a host rustc matching the SDK. [Benchmark harness](../tools/bench_gitbox_rust.py)

```sh
python3 tools/bench_gitbox_rust.py "$sdk" /path/to/upstream/gitbox --work-dir build
```

## Discovery and dataset selection

```sh
./gitbox sync github --external --owner example https://github.com ./mirror --dry-run --json
./gitbox list --no-default-config --provider github --language Rust --min-stars 10 --license MIT
./gitbox doctor --no-default-config --provider github
./gitbox sync ./mirror --no-default-config --https --parquet --parquet-shard --extract-binaries --skip-bytes-less-than 1024
```

External discovery supports a whole public site or a single owner. Each public clone uses anonymous HTTP(S). For Gitea public-site search, a numbered last-page link enables up to eight concurrent requests. Other numbered listings can use the same path when the first page supplies a last page and no next link. Cursor-based listings follow the forge's next URL one page at a time. Progress identifies the latest completed page. Repository processing follows numeric page and original row order and retains the first occurrence of each name. If the final public inventory falls short of the first page's advertised total, sync exits before touching a checkout. [Upstream discovery](https://github.com/ktheindifferent/gitbox/blob/ac2fcf9f41c2f60adf087f3b9fd7b3af67173faf/src/app.rs#L3506-L3630)

Repeated language or license values mean any listed value may match. Different filters must all match. Gitbox fetches missing details and language counts from the forge. GitHub and GitLab expose contributor counts through paginated contributor lists. Gitea reports an error when a positive contributor minimum requires data its API cannot supply.

GitLab accepts nested groups such as `--owner group/subgroup`. Gitbox encodes the namespace as one segment and follows keyset links on that endpoint. An organization lookup that returns HTTP 404 falls back to the user endpoint. Ordinary forge GETs allow four attempts with a 120-second timeout per attempt and a two-second minimum retry delay. For transient statuses, the client also honors numeric and HTTP-date `Retry-After` values, capped at six hours per server-directed wait. Organization probes make one attempt. [Forge request comparison](../tests/gitbox_discovery.py)

With `--parquet-shard`, Gitbox verifies existing shard checksums before reusing a row. It combines loose records into immutable parts under `.gitbox/parquet-shards`, verifies each published part, and then removes the corresponding loose inputs. Changed snapshots supersede older rows. `--skip-bytes-less-than` counts retained UTF-8 content bytes. `--filter-dangerous-repos` inspects retained text, file names, repository path and redacted metadata. An intentional rejection retires the applicable dataset row and writes a versioned receipt under `.gitbox/parquet-filtered`. Owner and repository patterns limit which rows a sync can retire.

For a shared shard, the CLI stages new receipts privately, batches the affected repositories into one copy-on-write operation and reloads the verified index. It finalizes each receipt only after the previous row has gone, then checks whether the checkout can be deleted. A retry can finish an interrupted retirement even if a matching receipt already exists. The same operation handles selection changes. `--dry-run` reports would-be exclusions without modifying the dataset. [Retirement logic](../ports/gitbox/retirement.rv) · [Shared-shard scenarios](../tests/gitbox_retirement.py)

A backup configured with `--backup-remote-template` mirrors all Git refs to the destination, including removal of refs that exist only at the destination. Templates accept `{full_name}`, `{owner}` and `{repo}`. The `--prune-local` flag reports local checkouts absent from the remote inventory. Adding `--confirm-prune` removes those checkouts. Use `--dry-run` to inspect the confirmed operation. The RustV port skips pruning when discovery returns an empty inventory or a repository operation fails.

Add `--delete-after-export` to keep verified exports and release the checkout. The port checks the requested outputs against the commit, validates the origin and working tree, and rechecks the checkout after moving it into quarantine. A local branch, stash, tag, linked worktree, ignored file or untracked file keeps the checkout in place. For a missing external checkout, the port compares the advertised remote HEAD with verified local exports. A change to provider metadata alone can reuse a verified loose record or immutable shard with the same source, repository, commit and export profile. The saved row keeps its export-time metadata. A damaged output, changed profile, invalid fingerprint or unavailable HEAD probe falls back to cloning. Gitbox probes up to eight eligible repositories concurrently. It checks loose-file identity and receipt profiles across each batch and revalidates shard rows before announcing reuse. Progress and fallback clones follow the pinned Gitbox ordering. When probes stall, plain-text mode reports a heartbeat after ten seconds. A dangerous-content policy reconsiders provider metadata on each new clone.

## Bundled engines

For public HTTPS repositories, RustV retries transient libgit2 failures and uses the SDK’s Git client when those attempts are exhausted. An untrusted certificate stops the request. RustV supports sync-only clones and updates of Git repositories that use SHA-256 object IDs. The archive and Parquet exporters require SHA-1 repositories. In the loopback comparison, both implementations cloned a SHA-256 repository and preserved a dirty checkout. RustV also fast-forwarded a clean checkout that pinned upstream Gitbox failed to reopen. [Public transport comparison](../tests/gitbox_public_transport.py)

Install the full x86-64 Linux SDK to use `--extract-documents` with `dataset` or `sync --parquet`. A packaged executable locates the SDK used to compile it. For a development build, set `RUSTV_SDK` to the full installation directory. To extract an individual document, run `gitbox extract /path/to/sdk document.pdf`. PDF uses Poppler, office formats use LibreOffice, and ebooks use Calibre. The port binds one input into a private sandbox and collects UTF-8 output. The package inventory identifies the engine versions in the Parquet filter profile.

The full SDK also provides Git and Git LFS for `sync --https --lfs`. The LFS client gets a writable mount of the selected checkout, private temporary storage and network access. Public LFS uses anonymous HTTP(S). Account sync can also authenticate to a specific HTTPS origin with the SDK vault. Archive and Parquet export still read the committed Git blobs, including LFS pointers. Gitbox rejects `--lfs` together with `--delete-after-export`.

For an account repository with an SSH clone URL, `sync --lfs` uses the full SDK’s OpenSSH client. The checkout requests Git reads and LFS downloads through a helper bound to the selected repository. The SDK runs SSH in a separate sandbox with the user’s trusted `~/.ssh/known_hosts` and selected `SSH_AUTH_SOCK`. The checkout receives neither the agent socket nor the user’s home directory. The engine includes `ssh-agent` and `ssh-add`. Set `RUSTV_SSH_KNOWN_HOSTS` to select a different OpenSSH trust file. To use a key file, set `RUSTV_SSH_IDENTITY_FILE` to an owner-only private key. An unencrypted key can authenticate without an agent. For a passphrase-protected key, unlock it in your agent and use `SSH_AUTH_SOCK`. The Git checkout and LFS client use the same trust selection. [SDK transport](../stdlib/modules/lfs.rs) · [SSH helper](../stdlib/modules/lfs_ssh.py)

The pinned Rust CLI and RustV both cloned and fast-forwarded over SSH, obtained a download ticket with `git-lfs-authenticate`, and hydrated two different SHA-256 objects. The RustV fixture uses bundled OpenSSH tools and an empty executable search path. It also checks the host key, origin and a repository-supplied LFS URL. The test host provides Python with Paramiko, Git, Git LFS and OpenSSH tools. A second fixture serves LFS protocol v1 exclusively over SSH. Both clients download the expected bytes via `git-lfs-transfer` on clone and fast-forward, including a binary object spanning multiple protocol packets. [SSH LFS comparison](../tests/gitbox_ssh_lfs.py)

```sh
python3 tests/gitbox_ssh_lfs.py --reference-only "$work/upstream/target/debug/gitbox"
python3 tests/gitbox_ssh_lfs.py --candidate "$work/gitbox-rustv" --sdk "$sdk"
python3 tests/gitbox_ssh_lfs.py --candidate "$work/gitbox-rustv" --sdk "$sdk" --pure-ssh --identity-file
```

## SDK-owned desktop, timer and credential store

Build both executables with `make gitbox`. The separate `gitbox-gtk` RustV application uses the SDK’s private Qt display, D-Bus service and StatusNotifierItem watcher. Place it beside `gitbox` so its Check, Refresh, Sync Now, vault and timer controls invoke the matching CLI. Run `gitbox-gtk --session ./gitbox-gui` and connect an RFB viewer to the printed socket. With no arguments the display lives under `$XDG_RUNTIME_DIR/gitbox-desktop/display`, with the user’s cache directory as fallback. Launching the program again shows the existing window. Closing the main window returns to the tray. Quit from the tray or run `gitbox-gtk --quit`. The vault groups stored credential names and refreshes after an explicit import. The GUI suppresses credential import output. [RustV desktop entry point](../ports/gitbox/gui/gitbox_gtk.rv)

Run `gitbox desktop --session ./gitbox-display` with a new directory name. Gitbox prints the path of an owner-only Unix socket. Connect a TigerVNC-compatible viewer to that socket to use the desktop from an existing workstation. RustV supplies the display server, Qt widgets, fonts and private filesystem. The desktop sends actions to the running RustV executable and displays repository events and command output. The folder picker requests directory names through RustV without mounting the user’s home inside the display server. The isolated server uses a local socket and has no network interface shared with the host. Closing the window ends the session.

For a dedicated Linux console, `gitbox desktop --framebuffer /dev/fb0 --keyboard /dev/input/eventN --pointer /dev/input/eventM` renders directly to the selected devices. Select actual device paths for the dedicated seat. The account running Gitbox needs access to those devices. The virtual desktop and PNG capture have automated coverage. Physical framebuffer and input compatibility still need testing on hardware. To render a PNG without opening a device, run `gitbox desktop --snapshot gitbox.png`.

`gitbox service install DIRECTORY [sync options]` validates the sync configuration and starts an SDK timer. It schedules the first run after one minute and subsequent runs at five-minute intervals. The worker runs one sync at a time. It stores the executable path, original working directory and argument vector under `$XDG_DATA_HOME/rustv/services/gitbox-sync` (default `~/.local/share/rustv/services/gitbox-sync`). The worker inherits the installer's environment. Environment token values stay out of the schedule file. An explicitly supplied token command is part of its argument vector. `service status` reports whether the worker is active. `service remove` unschedules future runs and lets an ongoing sync finish. Installation also registers a desktop login entry under `$XDG_CONFIG_HOME/autostart` (default `~/.config/autostart`). At the next graphical login, the desktop invokes `gitbox service start` to resume the SDK schedule. Removal unregisters that entry. A headless system needs a login or boot launcher to invoke `gitbox service start`. [Desktop Application Autostart specification](https://specifications.freedesktop.org/autostart/latest/)

`gitbox credential store NAME` accepts one secret from standard input and disables echo on an interactive terminal. `credential get NAME` prints that value, `credential list` prints sorted names, and `credential delete NAME` removes an entry. All four accept `--config FILE`. The authenticated AES-256-GCM vault lives in an owner-only `credentials.rustv` directory beside the selected config. Its generated master key lives under `$XDG_DATA_HOME/rustv/vault` or `~/.local/share/rustv/vault`. Back up both locations together. Processes able to read both can decrypt the entries. `gitbox credential import [--config FILE]` merges the nonempty `GITHUB_TOKEN`, `GITLAB_TOKEN` and `GITEA_TOKEN` supplied to that process. It reports the number of new names. Importing a changed value replaces the previous value for that name.

To migrate a selected SSH key, pass `--ssh-key FILE` for each private or public file you want to import. For example, `--ssh-key ./id_ed25519.pub` imports `github.ssh.id_ed25519.public`. GitHub CLI users can pipe their selected token into `gitbox credential import --github-token-stdin`. These selected-source operations also work with a redirected standard input and an empty executable search path.

To migrate an upstream encrypted store, run `gitbox credential import --legacy --config FILE` and supply the matching 64-hex-digit master key on standard input. Upstream Gitbox records this key under the OS keychain service `gitbox`, with account `credentials:<path to credentials.enc>`. RustV reads the adjacent `credentials.enc`, authenticates the full AES-256-GCM message, and decodes its escaped UTF-8 names and values before publishing the SDK vault. The original store remains available to the Rust CLI. A missing key, authentication failure or invalid entry aborts the transaction.

For private Git and Git LFS over HTTPS, explicitly grant one origin in account mode. Store that origin's Git username and password or personal access token in the selected vault. For example:

```sh
gitbox credential store https://git.example.org.username --config ./sources
gitbox credential store https://git.example.org.password --config ./sources
```

Set `git_credential_origin = https://git.example.org` in the relevant source. For a one-shot invocation use `--git-credential-origin https://git.example.org` and store the named entries in the default vault. This selects HTTPS checkout URLs. The Git client checks the scheme, host and port before supplying credentials. Existing checkouts must match the selected remote. Git LFS gets a read-only, temporary credential file within the private sandbox. The fixture checks clone, fast-forward and LFS hydration over certificate-verified TLS. Self-hosted installations may set `SSL_CERT_FILE` to a trusted CA bundle.

## Compatibility recorded at ac2fcf9

| Area | Implemented | Remaining |
| --- | --- | --- |
| CLI and config | Upstream help and argument routing, interactive init, donation text, config path and starter file, named sources, explicit token commands, filtering options, JSON repository/export/summary events, SDK-aware doctor | Remaining option combinations and runtime diagnostics |
| Inventory | Account, public-site and owner scopes for GitHub, GitLab and Gitea, bounded parallel numeric pagination, sequential cursor pagination, nested GitLab owners, ordered metadata enrichment, retry delays and total-count checks | Full live-provider and failure-message coverage |
| Checkouts | Staged clone, clean fast-forward, dirty/ahead/diverged protection, anonymous public transport, HTTP(S) LFS, SSH-authenticated HTTP and pure SSH LFS, selected keys and host trust, backup ref mirroring, prune, verified post-export cleanup and parallel external HEAD resume | Arbitrary host SSH configurations, additional local-ref cases and full failure parity |
| Archive | Ordered Git tree, executable modes, symlinks, code-only filtering, atomic publication, v2 checksum manifests and reuse | Full platform and failure parity |
| Loose Parquet | Nested Arrow schema, metadata redaction, metadata fingerprints, document text, UTF-16 and binary summaries, policy findings, filtered receipts and metadata-independent external resume | Comprehensive crash and resource-limit parity |
| Shards | Verified index, approximately 512 MiB parts, copy-on-write supersession, scoped retirement, verified loose-input removal and restart from preparing and ready rewrite journals | Power-loss testing and moving shard transactions into RustV |
| Desktop and administration | RustV desktop controls, private virtual display, PNG capture, framebuffer backend, SDK timer and named credential store | Physical display validation, headless boot activation and automatic OS keychain/SSH discovery |

The port reports checkout status before LFS and backup progress. The sync fixture compares fresh and existing dry-runs, fast-forwards, and dirty, detached, ahead, diverged and untracked branches with the Rust CLI. A separate fixture changes the worktree, branch or tracking ref between fetch and fast-forward to verify that local changes survive. [Sync checks](../tests/gitbox_sync.py) · [Fast-forward checks](../tests/git_fetch_update.py)

The pinned GTK4 application is C with a Meson build. The RustV desktop uses the same CLI commands through its first-party display API. [Upstream desktop frontend](https://github.com/ktheindifferent/gitbox/tree/ac2fcf9f41c2f60adf087f3b9fd7b3af67173faf/gui/linux)

## Verification

`make check-gitbox` creates local forge and Git fixtures, runs Gitbox with an empty executable search path, checks clean and dirty checkouts, and reads back archive and dataset output. It follows repositories through shard reuse, supersession, filtering and retirement. Git and Zstandard are fixture tools. `make check-sdk-linux-full` also tests the packaged compiler and application in an isolated Linux filesystem. [Toolchain guide](toolchain.md)

The Python tests accept optional independent binaries via `GITBOX_REFERENCE_CLI`, `GITBOX_REFERENCE_ARCHIVE`, `GITBOX_REFERENCE_DATASET` and `GITBOX_REFERENCE_RESEARCH`. The archive adapter calls upstream `archive::write_archive` with the arguments following `snapshot`. The dataset adapter calls upstream `parquet_export::write_parquet` with the arguments following `dataset`, reading the supplied metadata file and forwarding the binary extraction flag when present. Both adapters emit commit ID, included count, excluded count and retained bytes as one CSV row. Dataset comparison uses PyArrow to verify the complete schema and values. Run `python3 tests/gitbox_engines.py build/gitbox /path/to/full-sdk` for PDF, RTF and FB2 conversion and nested document export. Run `python3 tests/gitbox_sync.py build/gitbox /path/to/full-sdk` to include a local Git LFS batch endpoint, hydration, clean updates and dirty-file preservation.

Run `python3 tests/gitbox_admin.py /path/to/gitbox` to exercise the timer and vault in a disposable home. Run `python3 tests/gitbox_gui.py /path/to/gitbox-gtk /path/to/full-sdk` for the standalone application, tray bus and vault controls. Run `python3 tests/gitbox_desktop.py /path/to/gitbox /path/to/full-sdk` for the CLI’s virtual display and a local forge. With the executable inside that SDK, append `--isolated` to run the desktop in an empty host filesystem.

### Compare the two Gitbox executables

In the earlier measurement at `ac2fcf9`, fresh x86-64 Linux builds of the two CLIs had different executable bytes. The builds used rustc `1.99.0-nightly (8ab9fdff5)`, a clean checkout of the pinned Rust source, and the RustV port sources verified against the installed full SDK.

| Executable | Bytes | SHA-256 |
| --- | ---: | --- |
| Upstream Rust, Cargo dev | 168,350,560 | `c42ddfd2b6abc39bc0f26ef9de9818f3de404bc6662409d692a84833869f3b35` |
| RustV, default SDK build | 7,034,488 | `bd28aca6cebbe5492858566cbf9150b8d4b8ad9ace124733cb1601ac1febde2c` |

`cmp` reported the first difference at byte 8. Two independent builds of the RustV executable using the same installed SDK produced byte-identical files. These hashes identify the files measured here. Cargo's dev profile includes debug information, and the RustV executable links against libraries supplied by its installed SDK. The upstream ELF requests the host loader at `/lib64/ld-linux-x86-64.so.2`. The measured RustV ELF requests the loader in `build/RustV-SDK-types/backend/native/` via an absolute path. The loader string itself contributes to the checksum. Set `RUSTV_RUNTIME_SDK` to a common deployment path for builds made under different staging directories.

To build and check your own pair, start from the RustV repository root, set `sdk` to the absolute path of the unpacked full SDK, and use a fresh validation directory. Cargo's offline build requires the locked crate sources in its local cache.

```sh
work="$PWD/build/gitbox-validation"
mkdir -p "$work"
git clone --no-checkout https://github.com/ktheindifferent/gitbox.git "$work/upstream"
git -C "$work/upstream" checkout --detach ff387de951073b07bfa2bad1928157477d58687b
(cd "$work/upstream" && cargo build --locked --offline --bin gitbox)
diff -qr ports/gitbox "$sdk/ports/gitbox"
env PATH= "$sdk/rustv1" build ports/gitbox/*.rv -o "$work/gitbox-rustv"
ref="$work/upstream/target/debug/gitbox"
sha256sum "$ref" "$work/gitbox-rustv"
cmp "$ref" "$work/gitbox-rustv"   # exit 1 indicates different bytes
mkdir -p "$work/repeat"
env PATH= "$sdk/rustv1" build ports/gitbox/*.rv -o "$work/repeat/gitbox-rustv"
cmp "$work/gitbox-rustv" "$work/repeat/gitbox-rustv"
make check-gitbox-parity GITBOX_REFERENCE_CHECKOUT="$work/upstream" GITBOX_REFERENCE_CLI="$ref" GITBOX_PARITY_CLI="$work/gitbox-rustv" GITBOX_PARITY_REQUIRE=behavior
```

The target checks shared CLI invocations, public pagination, HTTPS probes, concurrent resume, pruning, canonical receipts, shared-shard retirement and interrupted shard recovery against the reference. It writes a JSON report for each sync scenario under `build/gitbox-validation/`. Its default also requires byte-identical executables. To run one sync case, use `tools/gitbox_parity.py` with `--scenario`. Use `--require behavior` to allow elapsed seconds and clock-triggered progress updates from automatic indexing. It still compares final index counters, other stderr bytes, stdout, exit status, files, modes and export bytes. Use `--require outputs` for strict streams or `--require all` to include the executable bytes.

The harness serves the pinned commit from a loopback forge. Each CLI gets the same destination path and input. Upstream can use its host tools. RustV runs with an empty executable search path. A fixed port keeps the URL in Parquet metadata consistent across runs. The report includes both executable SHA-256 digests and an independent byte comparison.

The output gate checks command exit codes, exact stdout and stderr, checkout HEAD, filenames, contents and modes, and the published files, sidecars and permissions. It also decodes Parquet for diagnostics. In the reuse scenarios, the harness records inode and modification time to detect unnecessary replacements. The migration scenario lets upstream create both starting mirrors, then compares another upstream sync with the first RustV sync. Checkout comparisons cover the working tree and HEAD. Each Git implementation manages its own internal `.git` files.

At upstream commit `ac2fcf9`, the output gate passed for fresh, repeat and compressed exports, fresh and repeated shard creation, migration from upstream loose exports and upstream shards, and research filtering after a previous export. Both programs produced identical JSON event streams, checkout contents and modes for all 28 tracked files, export bytes, permissions and checksum sidecars. Both migration runs reused the upstream exports in place. Both writers identify as Parquet 59.2.0.

The research-filtered scenario first exports a loose Parquet file, then switches to a minimum-size policy and a dangerous-content policy on the same checkout. It compares the two filtered events, receipt bytes and removal of the previously accepted row. [Research classifier](../ports/gitbox/storage/research.rv) · [Export parity harness](../tools/gitbox_parity.py)

Representative SHA-256 digests for both implementations at fixture port 41837 follow.

| Export | SHA-256 |
| --- | --- |
| Full tar.zst archive | `4dde9d65e931de58f21125b300a0f02445481d487bb2fab77dd10e054f9449c4` |
| Full loose Parquet record | `fbdebfb0c51db539c37f36fa4250aade18e4e4b6c5f89e954026faacbba86bbb` |
| First immutable Parquet part | `bd4eb3e285830c1e97eb521d606a7114176ff7566112d8137ee08aeeec60e5a6` |
| Minimum-size exclusion receipt | `3c41f12ec38fc40cd862e5707712514da614408657aee0307083fd1328a4f057` |
| Dangerous-content exclusion receipt | `2f34d19350fdd4e83aaadc137fb96695117a0410d85e049deab55300f0187084` |

RustV and upstream Gitbox at `ff387de951073b07bfa2bad1928157477d58687b` print the same 5,639 bytes for `gitbox --help` (SHA-256 `37a889171e695f4575bb9affcd27e29c28f1b0943bdfc13f808efb4e1cf7d1bf`). The pinned command reference includes upstream's automatic credential import. Run `gitbox help` for RustV's SDK commands and availability details. The CLI fixture compares stdout, stderr and exit status for 71 shared invocations. A separate loopback fixture holds page 2 open until after page 10 finishes and compares progress and repository order. It also exercises incomplete and repeated inventories. The strict sync comparisons use JSON mode because upstream's plain-text progress includes temporary clone names that vary across executions. [CLI checks](../tests/gitbox_cli.py) · [Pagination checks](../tests/gitbox_pagination.py)

The resume fixtures compare both executables on a controlled TLS remote and a ten-repository forge. They exercise retry and redirect handling, malformed advertisements, out-of-order replies, and a loose export modified after its HEAD reply arrives. [HTTPS probe checks](../tests/gitbox_head_probe.py) · [Concurrent resume checks](../tests/gitbox_resume.py)

The shard recovery fixture recreates two interruption points with real Parquet parts and manifests. It restarts each CLI during preparation and during retirement of the old part, then checks the active bytes and file modes against an uninterrupted sync. A second sync must preserve the recovered part and sidecar in place. These checks cover the persisted journal states. [Shard recovery checks](../tests/gitbox_shard_recovery.py)
