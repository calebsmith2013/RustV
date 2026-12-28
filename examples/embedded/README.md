# Calling RustV from another language

[glide.rv](glide.rv) and [motion.rv](motion.rv) provide small library
programs. [glide.c](glide.c) calls a static library. [host.rv](host.rv)
supplies the time step and tests the motion module. [caller.rv](caller.rv)
starts the same example in an existing Rust application. Run
`make check-embedded-motion` from the repository root for the standalone check.

See [the embedded guide](../../docs/embedded.md)
for supported types and [the interop tests](../../tests/interop/README.md)
for compiling against a host.
