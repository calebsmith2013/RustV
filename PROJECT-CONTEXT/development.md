# Development status

## Version boundaries

Public `main` develops `0.0.3-dev`. [0.0.2](https://github.com/ktheindifferent/RustV/releases/tag/v0.0.2) is the stable baseline. Its tagged installers and [GitHub Pages manual](https://ktheindifferent.github.io/RustV/) cover Linux, macOS and Windows on x86-64 and ARM64. The Pages branch contains the generated stable manual. Preview changes locally with `make docs`.

The development installers select the checkout version for local archives supplied with `--from` or `-From`. The default online download stays pinned to the stable tag. Check both paths before changing the release version.

## Goals for 0.0.3

These are planned outcomes. Check the [unreleased changelog](../CHANGELOG.md) for implemented behavior.

- Make one project work with directory-based checks, native builds, tests, formatting, editor tools and offline HTML export. Preserve explicit source lists and the existing Cargo migration workflow.
- Give the SDK a single `rustv` entry point with project creation, environment checks, watching, documentation, updates and game packaging. Keep existing `rustv1` commands usable.
- Develop local modules, generics, pattern matching and diagnostics. Move more parsing into RustV, retaining a working seed and comparing generated stages.
- Extend the language server and VS Code integration with completions, hover, navigation, diagnostics and formatting.
- Expand the library for tasks, networking, file watching, audio, images, testing, cryptography, system integration, saved data and collections.
- Improve Lantern iteration, input, effects, scenes, physics, game saves and inspection. Validate with a complete original game. Provide editable multi-file projects, challenges, debugging, visual editing, downloads and target guidance in the browser.

## First regression to cover

In 0.0.2 a second file next to a Lantern starter works when passed explicitly to `rustv1 check main.rv helper.rv`. Selecting the directory only loads `main.rv`, and `web --playground` rejects two sources. See `bootstrap/launch.rs`, `bootstrap/web.rs` and `bootstrap/playground_export.rs`. Check exported HTML in a browser as well as with the native type checker.
