# Color values and palettes

Use [the color API](../../../docs/api/color.md) to convert between color spaces, compare swatches, choose contrast and build gradients.

[The native RustV adapter](adapter.rv) wraps the [portable color algorithms](../../../core/color/README.md) for desktop, WebAssembly and headless builds. It keeps unrounded values until display, supplies the platform entropy callback and schedules palette searches on a worker. Random palette search requires the native SDK.

Run `make compiler build/rustv2` followed by `python3 tests/stages/color_core.py` from the repository root. Run `build/rustv1 run tests/programs/media/color.rv` for palette examples.

[Standard library adapters](../README.md)
