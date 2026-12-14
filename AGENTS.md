# Working on RustV

RustV is developed in this public repository. Check `VERSION` and the changelog for the current release or development line on `main`. Keep the latest tagged release usable while development proceeds.

## Retrieve the context you need

1. Read [the project context index](PROJECT-CONTEXT/README.md) and the relevant part of [the changelog](CHANGELOG.md). Follow the index to the topic files that affect the task. Search `PROJECT-CONTEXT/*.md` for a symbol or decision if the index is insufficient.
2. Check the working tree and recent commits before editing. Compare the relevant context with source, tests and the current user request. When the checkout and a note disagree, investigate and correct the outdated note.
3. Preserve concurrent work. Coordinate changes to shared files, especially the compiler driver, module registry, build recipes, changelog and context index. Stage only files you intend to change.

## Leave project context for the next contributor

- Store durable project knowledge in Markdown files under `PROJECT-CONTEXT/`. Update an existing topic when possible. For a new topic, add a short descriptive file and link it from the index.
- Update the relevant notes as decisions, interfaces, build steps, constraints or remaining work change. Include the reason for important decisions, relevant source and test paths, and a command to reproduce significant findings. Label proposed or unverified behavior clearly.
- Remove superseded material and resolve completed follow-ups. Keep notes short enough to retrieve by topic. Put user instructions and tutorials in `docs/`.
- Keep all tracked material suitable for public distribution. Exclude credentials, private repository references, machine-specific paths, conversation transcripts and raw build logs.

## Maintain the development changelog

- Maintain [CHANGELOG.md](CHANGELOG.md) for every version in development. Use an **Unreleased** heading with the version from `VERSION`. When starting a new development version, add its heading above previous releases.
- With each meaningful change, update the current section in the same commit. Group related entries under Added, Changed, Fixed, Deprecated, Removed or Security as appropriate. Describe the observable behavior and include migration steps for incompatible changes.
- Consolidate repeated changes to the same feature. Put plans and outstanding work in project context. Keep released sections historical. At release time, replace the unreleased heading with the actual version, date and tag link, then open the next development section when work begins.

## Build, test and share changes

Run focused tests during development. Use the [build and verification guide](PROJECT-CONTEXT/verification.md) for wider coverage. Check examples, documentation and SDK packaging when changing a public API. Keep generated builds in `build/`.

Commit tested milestones directly on `main` with the current development version at the start of the subject, for example `0.0.4-dev Add project discovery to the compiler`. Review the staged diff, fetch current changes, integrate compatible upstream work and push normally. Preserve public history and existing tags. Development commits and release publication are separate operations.
