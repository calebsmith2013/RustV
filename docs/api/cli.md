# Build and test a command-line interface

Declare a command once, then use it to parse native arguments, produce help and generate completions. Each builder returns an updated value, so keep its result. See [Building a command-line tool](../cli.md) for a complete program and [Docopt](docopt.md) for parsing a usage string.

## Parse arguments and report diagnostics

Run with no arguments for a greeting. Try `--quiet`, `--help` or an unknown flag. Help, version requests and invalid input all travel through the diagnostic branch. Returning the status from `main` lets the shell distinguish them.

```rustv playground
use std cli;

fn main() -> int {
    let quiet = cli.flag("quiet", "q", "Suppress the greeting");
    let spec = cli.command("hello", "1.0", "Greet the reader", [quiet]);
    match cli.parse_args(spec) {
        err(issue) { return cli.report(issue); }
        ok(flags) {
            if !cli.has(flags, "quiet") { print("Hello"); }
            return 0;
        }
    }
}
```

```text
Hello
```

### `cli.flag`

Declare a boolean switch with a long name and an optional short spelling. Omit leading dashes and use an empty short name to expose only the long form.

### `cli.command`

Combine a command name, version, description and argument list into a reusable specification. An empty version omits generated version handling. Invalid declarations produce diagnostics when the specification is built for parsing.

### `cli.parse_args`

Parse the current program’s arguments without printing or exiting. Success returns matches. Help and version diagnostics have status zero. Invalid syntax typically yields status 2.

### `cli.report`

Write the diagnostic message to its chosen stream, flush and return its status. Output failure returns 1. The caller decides whether to exit.

### `cli.has`

Test whether the caller explicitly supplied the named argument. An absent name or a value supplied only by a default returns false.

## Test positional input and defaults

Use an explicit argument list to test a command without changing your own program’s arguments. This prints `Hello Ada`. Pass `path("--word=Welcome")` before the name to override the default.

```rustv playground
use std cli;

fn main() -> int {
    let word = cli.value("word", "w", "TEXT", "Greeting");
    let name = cli.required(cli.positional("name", "NAME", "Reader"));
    let spec = cli.command("greet", "", "Write a greeting", [
        cli.default_value(word, "Hello"), name
    ]);
    match cli.parse(spec, [path("Ada")]) {
        err(issue) { return cli.report(issue); }
        ok(m) {
            let prefix = option_unwrap_or(cli.get(m, "word"), "");
            let who = option_unwrap_or(cli.get(m, "name"), "");
            print(text_join([prefix, who], " "));
            return 0;
        }
    }
}
```

```text
Hello Ada
```

### `cli.value`

Declare a named text option with a value label for help. For example, a short name of `w` accepts `-w Hello`.

### `cli.positional`

Declare text consumed by position without a switch. Put required positional arguments before optional ones and a repeated positional last.

### `cli.required`

Make an argument mandatory. Omitting it causes a parse diagnostic unless another declared rule satisfies the requirement.

### `cli.default_value`

Supply text to parse when the user omits a value. The argument’s parser and validation also apply to this default. `cli.has` remains false for a default alone.

### `cli.parse`

Parse an explicit list of native paths excluding the program name. The error branch carries `message`, `status` and `stderr`, allowing tests to inspect diagnostics without writing output.

### `cli.get`

Read a single text value, including a parsed default. An absent, unknown or non-text argument gives `none()`.

## Validate numbers and count switches

Use a numeric option to select a job count and a counting switch to control verbosity. The sample prints `4` and `2`. Replace `-j4` with `-j0` or `-j9` to test the bounds.

```rustv playground
use std cli;

fn main() -> int {
    let n = cli.nonzero(cli.number("jobs", "j", "N", "Worker count"));
    let spec = cli.command("build", "", "Build a project", [
        cli.range(n, 1, 8), cli.count("verbose", "v", "Increase verbosity")
    ]);
    match cli.parse(spec, [path("-j4"), path("-vv")]) {
        err(issue) { return cli.report(issue); }
        ok(m) {
            if let some(jobs) = cli.get_int(m, "jobs") { print(int_text(jobs)); }
            print(int_text(cli.occurrences(m, "verbose")));
            return 0;
        }
    }
}
```

```text
4
2
```

### `cli.number`

Declare an option that parses an unsigned integer. Invalid numeric input yields a diagnostic before the command runs.

### `cli.nonzero`

Reject zero for a numeric argument, including a default value of zero.

### `cli.range`

Restrict a numeric argument and its default to inclusive minimum and maximum bounds. An inverted range produces a diagnostic.

### `cli.count`

Declare a switch whose occurrences accumulate, including clustered short forms such as `-vv`. The counter saturates at 255.

### `cli.get_int`

Retrieve a parsed unsigned integer or `none()` when the name is missing or has a different type.

### `cli.occurrences`

Read the count for a counting switch. A missing or incompatible name returns zero.

## Preserve native paths

Parse an output file and a repeated list of input paths. The order of the inputs is preserved. Use `fs.display` only when converting the paths to labels for the user.

```rustv playground
use std cli;
use std fs;

fn main() -> int {
    let output = cli.file("output", "o", "OUT", "Destination");
    let inputs = cli.repeat(cli.operand("input", "FILE", "Source files"));
    let spec = cli.command("merge", "", "Combine files", [
        cli.path_hint(output), inputs
    ]);
    let argv = [path("-o"), path("all.txt"), path("part one"), path("part two")];
    match cli.parse(spec, argv) {
        err(issue) { return cli.report(issue); }
        ok(m) {
            for file in cli.paths(m, "input") { print(fs.display(file)); }
            if let some(dest) = cli.get_path(m, "output") { print(fs.display(dest)); }
            return 0;
        }
    }
}
```

```text
part one
part two
all.txt
```

### `cli.file`

Declare an option that takes a native file path, preserving non-Unicode names on supported hosts. Parsing does not open the file.

### `cli.operand`

Declare a native path supplied by position. Use `cli.get_path` for a single operand or `cli.paths` for a repeated one.

### `cli.path_hint`

Mark a text or path value as a filename for shell completions. This adds no existence check.

### `cli.get_path`

Read one native path, or `none()` for a missing or incompatible name.

### `cli.paths`

Collect native paths in input order. Missing names and names of another type return an empty list.

## Collect repeated values

Apply repetition to each option that can occur more than once. The first tag starts with a dash. Restrict hyphen handling to the option that needs it because it can also consume the following switch as data.

```rustv playground
use std cli;

fn main() -> int {
    let tag = cli.allow_hyphen(cli.value("tag", "t", "TAG", "Label"));
    let row = cli.number("row", "r", "N", "Row to select");
    let spec = cli.command("select", "", "Select rows", [
        cli.repeat(tag), cli.repeat(row)
    ]);
    let argv = [path("-t"), path("-old"), path("-t"), path("new"),
                path("-r2"), path("-r4")];
    match cli.parse(spec, argv) {
        err(issue) { return cli.report(issue); }
        ok(m) {
            for label in cli.values(m, "tag") { print(label); }
            for index in cli.numbers(m, "row") { print(int_text(index)); }
            return 0;
        }
    }
}
```

```text
-old
new
2
4
```

### `cli.repeat`

Collect multiple values for a value-taking argument. Named options may recur. A repeated positional consumes successive operands and belongs last.

### `cli.allow_hyphen`

Permit a value beginning with a dash. This can change how a following option-like token is interpreted.

### `cli.values`

Return all text values for a name in input order. Missing or incompatible names give an empty list.

### `cli.numbers`

Return all unsigned integer values for a name in input order. Missing or incompatible names give an empty list.

## Normalize named choices

Give each option value a description and map an alternative spelling to its canonical value. This case-insensitive example accepts `JS` and prints `json`.

```rustv playground
use std cli;

fn main() -> int {
    let kind = cli.value("format", "f", "FORMAT", "Output format");
    let values = cli.choices(kind, ["json", "csv"]);
    let labels = cli.describe_choices(values, ["Structured data", "Table"]);
    let format = cli.ignore_case(cli.choice_alias(labels, "json", "js"));
    let spec = cli.command("export", "", "Write a file", [format]);
    match cli.parse(spec, [path("--format=JS")]) {
        err(issue) { return cli.report(issue); }
        ok(m) {
            if let some(value) = cli.get(m, "format") { print(value); }
            return 0;
        }
    }
}
```

```text
json
```

### `cli.choices`

Restrict a text argument to the listed values. An unrecognized input is a parse diagnostic.

### `cli.describe_choices`

Supply help descriptions in the same order as the choices. Provide exactly one description per declared value.

### `cli.choice_alias`

Accept an alternate spelling for a declared value and return the canonical spelling. An unknown target or a duplicate spelling produces a diagnostic.

### `cli.ignore_case`

Compare text choices and their aliases without regard to case. Use distinct names even after folding case.

## Express relationships between options

Require either a file or standard input, and allow append mode only with a file. A later verbosity switch cancels quiet mode. The sample prints `Verbose`.

```rustv playground
use std cli;

fn main() -> int {
    let file = cli.file("file", "f", "PATH", "Read a file");
    let input = cli.flag("stdin", "", "Read standard input");
    let append = cli.flag("append", "a", "Append to the file");
    let verbose = cli.flag("verbose", "v", "Show details");
    let spec = cli.command("edit", "", "Edit input", [
        cli.required_unless(file, ["stdin"]), cli.conflicts(input, ["file"]),
        cli.requires(append, "file"), cli.flag("quiet", "q", "Be quiet"),
        cli.overrides(verbose, "quiet")
    ]);
    match cli.parse(spec, [path("--stdin"), path("-q"), path("-v")]) {
        err(issue) { return cli.report(issue); }
        ok(m) {
            if cli.has(m, "verbose") { print("Verbose"); }
            return 0;
        }
    }
}
```

```text
Verbose
```

### `cli.required_unless`

Require an argument unless at least one of the named alternatives is present. Refer to argument names without leading dashes.

### `cli.conflicts`

Reject simultaneous use of the argument and any named conflict. Both spellings of an option refer to the same argument.

### `cli.requires`

Require a second named argument whenever this one is supplied. Missing dependencies cause a diagnostic.

### `cli.overrides`

Make the last of two named arguments win. The earlier argument is removed from the effective matches.

## Keep compatibility spellings

Accept an older name without advertising it, show a current alternative and provide a short-only switch. Parsing `--colour` still sets the canonical `color` flag.

```rustv playground
use std cli;

fn main() -> int {
    let color = cli.flag("color", "c", "Color output");
    let current = cli.visible_alias(color, "colour", "");
    let old = cli.alias(current, "paint", "p");
    let short = cli.short_only(cli.flag("brief", "b", "Short output"));
    let legacy = cli.hidden(cli.flag("legacy", "", "Compatibility"));
    let spec = cli.command("show", "", "Show a report", [old, short, legacy]);
    match cli.parse(spec, [path("--colour"), path("-b")]) {
        err(issue) { return cli.report(issue); }
        ok(m) {
            if cli.has(m, "color") { print("Color enabled"); }
            return 0;
        }
    }
}
```

```text
Color enabled
```

### `cli.alias`

Accept additional long and short names without listing them in help. Pass an empty string for the unused spelling. Read the result by its original name.

### `cli.visible_alias`

Register extra long or short spellings and include them in help. Alias names must be unique in their command.

### `cli.short_only`

Remove the long form and retain the short switch. The argument needs a short name and cannot have long aliases.

### `cli.hidden`

Hide an argument from generated help while keeping it available to the parser.

## Dispatch a subcommand

The input invokes `list` using its alias `ls`. The parent reports the canonical name. Read `--all` from the child’s matches. A hidden command remains callable for compatibility.

```rustv playground
use std cli;

fn main() -> int {
    let root = cli.command("notes", "", "Manage notes", list<cli.Argument>());
    let list_cmd = cli.command("list", "", "List notes", [
        cli.flag("all", "a", "Include archived notes")
    ]);
    let old = cli.command("dump", "", "Old export", list<cli.Argument>());
    let with_list = cli.subcommand(root, cli.command_alias(list_cmd, "ls"));
    let spec = cli.require_command(cli.subcommand(with_list, cli.hidden_command(old)));
    match cli.parse(spec, [path("ls"), path("--all")]) {
        err(issue) { return cli.report(issue); }
        ok(m) {
            if let some(name) = cli.selected(m) { print(name); }
            if let some(child) = cli.child(m, "list") {
                if cli.has(child, "all") { print("All notes"); }
            }
            return 0;
        }
    }
}
```

```text
list
All notes
```

### `cli.subcommand`

Add a child specification to a parent command. Each child has its own arguments and can itself contain subcommands.

### `cli.command_alias`

Accept an unlisted alternative spelling for a command. A duplicate sibling name or alias is invalid.

### `cli.hidden_command`

Omit a command from generated help while continuing to accept it by name.

### `cli.require_command`

Require a subcommand and display usage for an empty invocation. Handle the resulting diagnostic as for other parse requests.

### `cli.selected`

Return the canonical name of the selected child, or `none()` if there was no subcommand.

### `cli.child`

Return the selected child’s matches when its canonical name equals `name`. Other names give `none()`. Query this result for the child’s own options.

## Tailor short and long help

This example explicitly requests `--help`. Try `-h` in its place to read the shorter description. Hidden details still participate in parsing.

```rustv playground
use std cli;

fn main() -> int {
    let mode = cli.value("mode", "m", "MODE", "Choose the output layout");
    let choices = cli.hide_choices(cli.choices(mode, ["wide", "plain"]));
    let fallback = cli.hide_default(cli.default_value(choices, "plain"));
    let spec = cli.command("view", "1", "View data", [cli.summary(fallback, "Layout")]);
    let credited = cli.author(spec, "Table project maintainers");
    let detailed = cli.long_about(credited, "View rows in either wide or plain form.");
    let named = cli.display_name(detailed, "Table viewer");
    let help = cli.after_help(named, "Example: view -m wide");
    match cli.parse(cli.help_width(help, 72), [path("--help")]) {
        err(issue) { return cli.report(issue); }
        ok(m) { return 0; }
    }
}
```

```text
View rows in either wide or plain form.

Usage: view [OPTIONS]

Options:
  -m, --mode <MODE>
          Choose the output layout

  -h, --help
          Print help (see a summary with '-h')

  -V, --version
          Print version

Example: view -m wide
```

### `cli.summary`

Override an argument’s short help description while keeping its longer text.

### `cli.author`

Attach author metadata to the command specification for use in generated output. The selected help template determines whether the credit appears. The native manual page renderer also uses this field.

### `cli.hide_choices`

Omit the list of allowed values from help. The parser still validates the choices.

### `cli.hide_default`

Omit the default from help while continuing to apply it during parsing.

### `cli.long_about`

Provide a separate command description for detailed help. The brief description remains available for short help.

### `cli.display_name`

Set a display label for help and version output. The command’s registered name remains available for invocation.

### `cli.after_help`

Append extra help text such as worked command lines after the argument list.

### `cli.help_width`

Limit help wrapping to a maximum column count from 1 through 4,096. A narrower terminal can still cause earlier wrapping.

## Give generated help a stable layout

Choose a fixed width for a reproducible help page, set the order of entries and select the fields to include. The example asks the parser for short help.

```rustv playground
use std cli;

fn main() -> int {
    let spec = cli.command("rows", "1", "List rows", [
        cli.flag("wide", "w", "Wide layout"), cli.flag("all", "a", "All rows")
    ]);
    let layout = cli.fixed_width(cli.alphabetical(spec), 60);
    let help = cli.help_template(layout, "{name} {version}\n{usage}\n{all-args}");
    match cli.parse(help, [path("-h")]) {
        err(issue) { return cli.report(issue); }
        ok(m) { return 0; }
    }
}
```

```text
rows 1
rows [OPTIONS]
Options:
  -a, --all      All rows
  -h, --help     Print help
  -V, --version  Print version
  -w, --wide     Wide layout
```

### `cli.alphabetical`

Request alphabetical display order for switches and subcommands in generated help.

### `cli.fixed_width`

Set an explicit wrapping width for the entire command tree. Zero preserves source formatting. Widths above 4,096 are invalid.

### `cli.help_template`

Customize the help layout with placeholders such as `{name}`, `{usage}` and `{all-args}`. Use newline escapes to separate sections.

## Generate a completion script

Generate Fish completions as text. The program reports the length, leaving installation to the caller. In a native tool, write the returned text to standard output for redirection.

```rustv playground
use std cli;
use std text;

fn main() -> result<unit> {
    let spec = cli.command("notes", "", "List notes", [
        cli.flag("all", "a", "Show all")
    ]);
    let script = cli.completion(spec, "fish")?;
    print(int_text(text.char_count(script)));
    return ok(());
}
```

```text
91
```

### `cli.completion`

Render a shell completion script for `bash`, `elvish`, `fish`, `powershell` or `zsh`. Invalid command declarations and unknown shells return errors. The script is returned in memory.

## Render a manual page

Run this native example to write roff source to standard output. Redirect the output to `notes.1` to inspect the generated page.

```rustv
use std cli;
use std io;

fn main() -> result<unit> {
    let spec = cli.command("notes", "1.0", "List notes", [
        cli.flag("all", "a", "Show all")
    ]);
    let named = cli.author(spec, "Notes maintainers");
    return io.write_text(cli.manpage(named)?);
}
```

### `cli.manpage`

Generate a native command’s manual page as roff source. The result contains the text of the page. Rendering and declaration errors propagate.
