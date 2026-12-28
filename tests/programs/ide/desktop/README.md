# Studio desktop workflow

[main.rv](main.rv) replaces only Studio’s entry point. It pumps the native
event loop, edits the console starter, checks diagnostics and formatting,
uses its own executable as an assistant fixture, checks model isolation,
live changes and edit recovery, previews a web form,
opens the visual designer and compares two frames of a Lantern game.
Each note is read back from a temporary project with its original PNG.

Run `make check-ide-desktop` from the repository root. Look for the four
success lines. The fixture does not use a connected AI provider.
