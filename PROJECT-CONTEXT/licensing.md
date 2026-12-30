# Runtime and contribution terms

The root [LICENSE](../LICENSE) is the unmodified GNU GPL version 3.
[RUNTIME-EXCEPTION.md](../RUNTIME-EXCEPTION.md) grants additional
permission under section 7 for original RustV code in independent
applications. The compiler, SDK distribution and third-party code have
separate obligations. A GPL-3.0-only source header states the base
license. Keep the exception with distributions of the covered runtime.
Never replace the upstream license files of engines, data or tools with
the exception.

[CONTRIBUTORS.md](../CONTRIBUTORS.md) records the inbound grant for new
submissions. Keep the [contribution guide](../CONTRIBUTING.md) and
[pull request template](../.github/pull_request_template.md) in sync.
Previous contributions need their own authority. Review provenance before
accepting adapted code. Add upstream credit in [CREDITS.md](../CREDITS.md)
and retain license texts, original notices, revisions and change notices
at the source and in applicable distribution paths.

Run `python3 tests/sdk/project_terms.py` to check the terms, entry points
and repository links. See [the toolchain guide](../docs/toolchain.md#licensing-your-application)
for the application and runtime distinction.

## Repository training preference

[AI-TRAINING.md](../AI-TRAINING.md) states the source repository opt-out.
The [robots rules](../robots.txt) apply only at a source mirror's origin
root. A repository file cannot configure github.com. Keep the Pages manual
open for crawling and retrieval. Do not copy these rules into `build/site`,
application templates or the offline manual. Test the two training agents
and the four independent search and user agents with the command above.
