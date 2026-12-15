# Design principles

RustV gives application authors a small set of language rules and a first-party SDK. These principles guide changes to the compiler, the standard modules and the examples.

## Start from a working program

Pick a real application. Record its upstream revision and inspect normal, target-specific, build and test dependencies. Write down what each dependency does in that application. A crate used only by an upstream test suite belongs in the verification environment.

Seek a reusable operation when an API is missing. The [command-line recipes](ports.md) combine typed option parsing, buffered input, byte regular expressions, incremental hashing and staged file output. The application decides which arguments to expose and which files to edit.

## Make dependencies explicit

Use `use std name;` for an SDK module, `use lantern;` for visual programming and `use sdk name;` for an installed package. An explicit `use rust name;` selects Cargo interoperability. Keep a module's meaning consistent within a program.

The SDK build pins and precompiles support libraries. Releasing a new SDK can change how a module is implemented. Before 1.0 the language and library can change between versions. Document changes to spellings, types, errors and results with tests and migration notes. Backward compatibility is a goal for 1.0 and later.

## Preserve ordinary values

A binding starts immutable. Write `let mut` at the point where change is intended. Assigning a record, list, set or map to a new local preserves its previous value when one copy is edited. An iteration visits the snapshot taken at the start of the loop.

A handle represents a shared resource. Copies of an input reader share one cursor. Copies of a staged writer share its commit state. Copies of a Lantern frame paint on the same surface. The module guide should say when copying a value shares a resource.

## Keep failure visible

Use `option<T>` for absence and `result<T>` for a recoverable failure. A function can use `?` to propagate failure. Use `match` to report it, choose another operation or recover. Use `let … else` to keep the successful path unindented. Check a range with an optional getter when the index comes from user input.

Preserve native paths and arbitrary bytes until a text conversion is needed. Separate normal output from diagnostics. Check the exit status in tests. Publish a completed output file with one commit so an interrupted write leaves the original available.

## Let calls suspend

The caller waits for a plain function call. `spawn` starts a child task. The enclosing function joins its children on normal return. Use the task module for ordered parallel work and bounded coordination. Blocking SDK operations use workers so other tasks can make progress.

## Build visual applications around Lantern

Use the same vectors, textures and frame concepts for offline rendering and windowed programs. Render a deterministic scene without a display first. Exercise presentation and input in a window test. The [Lantern guide](lantern.md) describes what the portable and engine-enabled builds provide.

## Verify the delivered artifact

Rebuild the language components through later compiler stages and compare their output. Test ordinary programs with both the seed and self-hosted components. Extract the SDK and compile from a clean environment. For a port, compare executable behavior and run the upstream suite where available. Document deliberate differences alongside the tests.
