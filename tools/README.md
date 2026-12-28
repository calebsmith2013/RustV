# SDK and development tools

| Goal | Entry points |
| --- | --- |
| Build the native or portable SDK | [Native adapter builder](native/README.md), [game module translator](native_project.rv), [Package native SDK](package_native_sdk.py), [portable SDK](build_portable_sdk.py), [compiler bootstrap](../bootstrap/README.md) |
| Inspect the standard library | [Source and package inventory](sdk_packages.py), [signature generator](standard_signatures.py), [target matrix](target_matrix.py), [dependency report](stdlib_progress.py) |
| Test a change | [Contract runner](contracts.py), [Test Lab](test_lab/README.md), [benchmark programs](kernels/README.md) |
| Work on projects | [RustV Studio](ide/README.md), [Settings and MCP](project/README.md), [Form Studio](form_studio/README.md), [native imports](rust-import/README.md) |
| Build games | [Engine builder](build_lantern.py), [standalone game installer](lantern_commands.rv), [command profile](command_profile.rv), [developer kit installer](kit/README.md), [command package inventory](command-packages.txt), [pinned sources](game_sources.py), [SDL verification](rustv_sdl.py) |
| Publish local documentation | [Site builder](build_docs.py), [API index](docs_api.py), [guide checks](docs_guides.py) |

Run these tools from the repository root. See [the build recipes](../mk/README.md)
for inputs and [the verification notes](../PROJECT-CONTEXT/verification.md)
for independent checks.
