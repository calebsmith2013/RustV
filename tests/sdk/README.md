# Distribution and documentation tests

[Standalone commands](standalone.py) build and run in a separate directory.
Run `make check-standalone-sdk` to check the four base libraries and the
local audio and Parquet extensions. Use [standalone-libraries](../../docs/toolchain.md#build-a-standalone-command-sdk)
for a cross-target build of those libraries without a host compiler.
[Native SDK checks](native_sdk.py), [portable SDK checks](portable_sdk.py)
and [full SDK checks](full_sdk.py) exercise assembled distributions.
[Lantern](lantern.py) uses a built game SDK. [SDL sources](sdl_sources.py)
checks the pinned implementations and archive members. After building the
web SDK, [the worker check](worker_build.py) verifies the target libraries
and rejects altered registry files and inconsistent comparison-library pins.

[Android application checks](android_app.py) exercise source kit relocation
and the JNI event bridge on a host JVM. Run `python3 tests/sdk/android_app.py --apk`
with the [Android build tools](../../stdlib/android/app/README.md) to check
both supported ABIs and 16 KB alignment.

Run `python3 tests/sdk/docs_read.py` after the manual build to check local
navigation. [docs_api.py](docs_api.py) validates the API examples.
See [the verification guide](../../PROJECT-CONTEXT/verification.md)
for required binaries, profiles and target options.
