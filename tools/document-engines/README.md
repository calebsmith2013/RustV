# Full Linux SDK tools

The [Dockerfile](Dockerfile) installs the PDF, office document and ebook
conversion tools used to exercise [document extraction](../../docs/api/document.md).
The [RustV library](../../core/document/README.md) exposes the available
converters and conversion deadlines. The external tools belong to the
conversion environment.

The same image supplies Git and Git LFS. [checkout.rv](checkout.rv) is a
RustV program built by `make build/rustv-lfs`. It runs inside the SDK
sandbox with a single writable checkout. The [LFS adapter](../../stdlib/modules/git/lfs.rv)
passes a phase, an expected origin and a transport as separate arguments.
The helper prints one status. A pending update names the original and
fetched revisions so the caller can recheck both before advancing.

Run `make check-lfs-checkout` for offline checks against temporary local
repositories. `make check-sdk-linux-full` also tests the packaged tools.
