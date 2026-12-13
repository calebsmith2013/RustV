// SPDX-License-Identifier: GPL-3.0-only
//! Typed, non-exiting command line parser. Keep native paths until a caller
//! explicitly requests text. Only report() performs output.
use clap::{
    builder::{PossibleValue, PossibleValuesParser, TypedValueParser},
    parser::ValueSource,
    Arg, ArgAction, ColorChoice,
};
use rustv_std::{prelude::TaskFuture, worker, RvList};
use std::{collections::HashSet, io::Write, path::PathBuf, sync::Arc};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Flag,
    Count,
    Text,
    Number,
    Path,
}

/// Values are built independently of clap so invalid declarations are
/// recoverable at parse time, even in SDKs built with debug assertions.
#[derive(Clone)]
pub struct Argument {
    name: String,
    short: String,
    label: String,
    help: String,
    summary: Option<String>,
    kind: Kind,
    positional: bool,
    required: bool,
    repeat: bool,
    hyphen: bool,
    default: Option<String>,
    choices: Vec<String>,
    choice_aliases: Vec<(String, String)>,
    descriptions: Vec<String>,
    insensitive: bool,
    path_hint: bool,
    unless: Vec<String>,
    requires: Vec<String>,
    conflicts: Vec<String>,
    overrides: Vec<String>,
    aliases: Vec<String>,
    short_aliases: Vec<String>,
    visible_aliases: Vec<String>,
    visible_shorts: Vec<String>,
    short_only: bool,
    hidden: bool,
    hide_default: bool,
    hide_choices: bool,
    nonzero: bool,
    range: Option<(u64, u64)>,
}

fn argument(kind: Kind, name: String, short: String, label: String, help: String) -> Argument {
    Argument {
        name,
        short,
        label,
        help,
        summary: None,
        kind,
        positional: false,
        required: false,
        repeat: false,
        hyphen: false,
        default: None,
        choices: Vec::new(),
        choice_aliases: Vec::new(),
        descriptions: Vec::new(),
        insensitive: false,
        path_hint: false,
        unless: Vec::new(),
        requires: Vec::new(),
        conflicts: Vec::new(),
        overrides: Vec::new(),
        aliases: Vec::new(),
        short_aliases: Vec::new(),
        visible_aliases: Vec::new(),
        visible_shorts: Vec::new(),
        short_only: false,
        hidden: false,
        hide_default: false,
        hide_choices: false,
        nonzero: false,
        range: None,
    }
}

pub async fn rv_flag(name: String, short: String, help: String) -> Argument {
    argument(Kind::Flag, name, short, String::new(), help)
}

pub async fn rv_count(name: String, short: String, help: String) -> Argument {
    argument(Kind::Count, name, short, String::new(), help)
}

pub async fn rv_value(name: String, short: String, label: String, help: String) -> Argument {
    argument(Kind::Text, name, short, label, help)
}

pub async fn rv_number(name: String, short: String, label: String, help: String) -> Argument {
    argument(Kind::Number, name, short, label, help)
}

pub async fn rv_file(name: String, short: String, label: String, help: String) -> Argument {
    argument(Kind::Path, name, short, label, help)
}

pub async fn rv_positional(name: String, label: String, help: String) -> Argument {
    Argument {
        positional: true,
        ..argument(Kind::Text, name, String::new(), label, help)
    }
}

pub async fn rv_operand(name: String, label: String, help: String) -> Argument {
    Argument {
        positional: true,
        ..argument(Kind::Path, name, String::new(), label, help)
    }
}

pub async fn rv_required(arg: Argument) -> Argument {
    Argument {
        required: true,
        ..arg
    }
}

pub async fn rv_repeat(arg: Argument) -> Argument {
    Argument {
        repeat: true,
        ..arg
    }
}

pub async fn rv_allow_hyphen(arg: Argument) -> Argument {
    Argument {
        hyphen: true,
        ..arg
    }
}

pub async fn rv_default_value(arg: Argument, value: String) -> Argument {
    Argument {
        default: Some(value),
        ..arg
    }
}

pub async fn rv_choices(arg: Argument, allowed: RvList<String>) -> Argument {
    Argument {
        choices: allowed.elements().collect(),
        ..arg
    }
}

pub async fn rv_requires(mut arg: Argument, name: String) -> Argument {
    arg.requires.push(name);
    arg
}

pub async fn rv_conflicts(mut arg: Argument, names: RvList<String>) -> Argument {
    arg.conflicts.extend(names.elements());
    arg
}

pub async fn rv_alias(mut arg: Argument, long: String, short: String) -> Argument {
    if !long.is_empty() {
        arg.aliases.push(long);
    }
    if !short.is_empty() {
        arg.short_aliases.push(short);
    }
    arg
}

pub async fn rv_summary(mut arg: Argument, text: String) -> Argument {
    arg.summary = Some(text);
    arg
}

pub async fn rv_visible_alias(mut arg: Argument, long: String, short: String) -> Argument {
    if !long.is_empty() {
        arg.visible_aliases.push(long);
    }
    if !short.is_empty() {
        arg.visible_shorts.push(short);
    }
    arg
}

pub async fn rv_short_only(arg: Argument) -> Argument {
    Argument {
        short_only: true,
        ..arg
    }
}

pub async fn rv_hidden(arg: Argument) -> Argument {
    Argument {
        hidden: true,
        ..arg
    }
}

pub async fn rv_hide_default(mut arg: Argument) -> Argument {
    arg.hide_default = true;
    arg
}

pub async fn rv_hide_choices(mut arg: Argument) -> Argument {
    arg.hide_choices = true;
    arg
}

pub async fn rv_nonzero(arg: Argument) -> Argument {
    Argument {
        nonzero: true,
        ..arg
    }
}

/// Accept integers between the two inclusive bounds, including defaults.
pub async fn rv_range(mut arg: Argument, minimum: u64, maximum: u64) -> Argument {
    arg.range = Some((minimum, maximum));
    arg
}

pub async fn rv_choice_alias(mut arg: Argument, value: String, alias: String) -> Argument {
    arg.choice_aliases.push((value, alias));
    arg
}

pub async fn rv_describe_choices(arg: Argument, descriptions: RvList<String>) -> Argument {
    Argument {
        descriptions: descriptions.elements().collect(),
        ..arg
    }
}

pub async fn rv_overrides(mut arg: Argument, other: String) -> Argument {
    arg.overrides.push(other);
    arg
}

pub async fn rv_required_unless(mut arg: Argument, names: RvList<String>) -> Argument {
    arg.unless.extend(names.elements());
    arg
}

pub async fn rv_ignore_case(mut arg: Argument) -> Argument {
    arg.insensitive = true;
    arg
}

pub async fn rv_path_hint(mut arg: Argument) -> Argument {
    arg.path_hint = true;
    arg
}

#[derive(Clone)]
pub struct Command {
    name: String,
    version: String,
    about: String,
    author: Option<String>,
    long_about: Option<String>,
    aliases: Vec<String>,
    alphabetical: bool,
    hidden: bool,
    args: RvList<Argument>,
    children: Vec<Command>,
    template: Option<String>,
    after_help: Option<String>,
    display_name: Option<String>,
    needs_command: bool,
    width: u64,
    fixed_width: Option<u64>,
}

pub async fn rv_command(
    name: String,
    version: String,
    about: String,
    args: RvList<Argument>,
) -> Command {
    Command {
        name,
        version,
        about,
        author: None,
        long_about: None,
        aliases: Vec::new(),
        alphabetical: false,
        hidden: false,
        args,
        children: Vec::new(),
        template: None,
        after_help: None,
        display_name: None,
        needs_command: false,
        width: 100,
        fixed_width: None,
    }
}

pub async fn rv_subcommand(mut parent: Command, child: Command) -> Command {
    parent.children.push(child);
    parent
}

pub async fn rv_long_about(mut spec: Command, description: String) -> Command {
    spec.long_about = Some(description);
    spec
}

pub async fn rv_command_alias(mut spec: Command, alias: String) -> Command {
    spec.aliases.push(alias);
    spec
}

pub async fn rv_alphabetical(mut spec: Command) -> Command {
    spec.alphabetical = true;
    spec
}

pub async fn rv_author(mut spec: Command, name: String) -> Command {
    spec.author = Some(name);
    spec
}

pub async fn rv_hidden_command(mut spec: Command) -> Command {
    spec.hidden = true;
    spec
}

#[cfg(not(target_family = "wasm"))]
pub async fn rv_manpage(spec: Command) -> Result<String, String> {
    let command = spec.build()?;
    let mut bytes = Vec::new();
    clap_mangen::Man::new(command)
        .render(&mut bytes)
        .map_err(|error| error.to_string())?;
    String::from_utf8(bytes).map_err(|error| error.to_string())
}

pub async fn rv_help_template(mut spec: Command, template: String) -> Command {
    spec.template = Some(template);
    spec
}

pub async fn rv_after_help(mut spec: Command, text: String) -> Command {
    spec.after_help = Some(text);
    spec
}

pub async fn rv_display_name(mut spec: Command, name: String) -> Command {
    spec.display_name = Some(name);
    spec
}

pub async fn rv_require_command(mut spec: Command) -> Command {
    spec.needs_command = true;
    spec
}

pub async fn rv_help_width(spec: Command, columns: u64) -> Command {
    Command {
        width: columns,
        ..spec
    }
}

/// Set a stable wrap column for the entire command tree. Zero preserves
/// source formatting independently of the terminal and pipe settings.
pub async fn rv_fixed_width(mut spec: Command, columns: u64) -> Command {
    spec.fixed_width = Some(columns);
    spec
}

pub async fn rv_completion(spec: Command, shell: String) -> Result<String, String> {
    let target = shell
        .parse::<clap_complete::Shell>()
        .map_err(|_| "expected bash, elvish, fish, powershell or zsh")?;
    let name = spec.name.clone();
    let mut command = spec.build()?;
    let mut bytes = Vec::new();
    clap_complete::generate(target, &mut command, name, &mut bytes);
    String::from_utf8(bytes).map_err(|e| e.to_string())
}

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('-')
        && !name.contains(|c: char| c.is_whitespace() || c.is_control() || c == '=')
}

impl Argument {
    fn build(self) -> Result<Arg, String> {
        let takes_value = !matches!(self.kind, Kind::Flag | Kind::Count);
        let mut arg = Arg::new(self.name.clone())
            .required(self.required)
            .hide(self.hidden);
        if self.short_only
            && (self.positional
                || self.short.is_empty()
                || !self.aliases.is_empty()
                || !self.visible_aliases.is_empty())
        {
            return Err(format!(
                "short-only option {} needs a short name and no long aliases",
                self.name
            ));
        }
        if !self.positional {
            if !self.short_only {
                arg = arg.long(self.name.clone());
            }
            arg = arg
                .aliases(self.aliases)
                .visible_aliases(self.visible_aliases);
            for alias in self.short_aliases {
                arg = arg.short_alias(alias.chars().next().ok_or("empty short alias")?);
            }
            for alias in self.visible_shorts {
                arg = arg.visible_short_alias(alias.chars().next().ok_or("empty short alias")?);
            }
            if let Some(short) = self.short.chars().next() {
                arg = arg.short(short);
            }
        }
        if !takes_value && (self.default.is_some() || self.repeat || self.hyphen) {
            return Err(format!("flag {} cannot take a value", self.name));
        }
        if !self.unless.is_empty() {
            if self.required {
                return Err(format!(
                    "{} is both required and conditionally required",
                    self.name
                ));
            }
            arg = arg.required_unless_present_any(self.unless);
        }
        if self.path_hint {
            if !matches!(self.kind, Kind::Path | Kind::Text) {
                return Err(format!(
                    "path hint requires a path or text for {}",
                    self.name
                ));
            }
            arg = arg.value_hint(clap::ValueHint::AnyPath);
        }
        if self.insensitive {
            if self.choices.is_empty() {
                return Err(format!("ignore_case requires choices for {}", self.name));
            }
            arg = arg.ignore_case(true);
        }
        if !self.choices.is_empty() && self.kind != Kind::Text {
            return Err(format!("choices require a text value for {}", self.name));
        }
        if self.nonzero && self.kind != Kind::Number {
            return Err(format!("nonzero requires a number for {}", self.name));
        }
        let bounds = self
            .range
            .map(|(low, high)| low.max(u64::from(self.nonzero))..=high);
        if let Some(range) = &bounds {
            if self.kind != Kind::Number || range.is_empty() {
                return Err(format!("invalid number range for {}", self.name));
            }
        }
        if !self.descriptions.is_empty() && self.descriptions.len() != self.choices.len() {
            return Err(format!(
                "each choice for {} needs one description",
                self.name
            ));
        }
        let insensitive = self.insensitive;
        let key = move |name: &str| {
            if insensitive {
                name.to_ascii_lowercase()
            } else {
                name.to_owned()
            }
        };
        let mut canonical = std::collections::HashMap::new();
        if !self.choice_aliases.is_empty() {
            for choice in &self.choices {
                if canonical.insert(key(choice), choice.clone()).is_some() {
                    return Err(format!("duplicate choice for {}", self.name));
                }
            }
            for (value, alias) in &self.choice_aliases {
                if alias.is_empty()
                    || !self.choices.contains(value)
                    || canonical.insert(key(alias), value.clone()).is_some()
                {
                    return Err(format!("invalid choice alias for {}", self.name));
                }
            }
        }
        let action = match self.kind {
            Kind::Flag => ArgAction::SetTrue,
            Kind::Count => ArgAction::Count,
            _ if self.repeat => ArgAction::Append,
            _ => ArgAction::Set,
        };
        arg = arg
            .action(action)
            .hide_default_value(self.hide_default)
            .hide_possible_values(self.hide_choices);
        if self.repeat && self.positional {
            arg = arg.num_args(1..);
        }
        if takes_value {
            arg = arg.allow_hyphen_values(self.hyphen);
            if !self.label.is_empty() {
                arg = arg.value_name(self.label);
            }
        }
        if let Some(value) = self.default {
            if self.kind == Kind::Number && value.parse::<u64>().is_err()
                || self.nonzero && value.parse::<u64>() == Ok(0)
                || bounds
                    .as_ref()
                    .is_some_and(|r| value.parse::<u64>().is_ok_and(|n| !r.contains(&n)))
                || !self.choices.is_empty()
                    && !canonical.contains_key(&key(&value))
                    && !self.choices.iter().any(|choice| {
                        *choice == value || self.insensitive && choice.eq_ignore_ascii_case(&value)
                    })
                || self.kind == Kind::Path && value.is_empty()
            {
                return Err(format!("invalid default for {}", self.name));
            }
            arg = arg.default_value(value);
        }
        arg =
            match self.kind {
                Kind::Number => {
                    if let Some(range) = bounds {
                        arg.value_parser(clap::value_parser!(u64).range(range))
                    } else if self.nonzero {
                        arg.value_parser(|raw: &str| {
                            raw.parse::<std::num::NonZeroU64>()
                                .map(std::num::NonZeroU64::get)
                        })
                    } else {
                        arg.value_parser(clap::value_parser!(u64))
                    }
                }
                Kind::Path => arg.value_parser(clap::value_parser!(PathBuf)),
                Kind::Text if !self.choices.is_empty() => {
                    let values = self
                        .choices
                        .into_iter()
                        .enumerate()
                        .map(|(idx, choice)| {
                            let mut item = PossibleValue::new(choice.clone());
                            for (value, alias) in &self.choice_aliases {
                                if *value == choice {
                                    item = item.alias(alias.clone());
                                }
                            }
                            match self.descriptions.get(idx) {
                                Some(description) if !description.is_empty() => {
                                    item.help(description.clone())
                                }
                                _ => item,
                            }
                        })
                        .collect::<Vec<_>>();
                    let parser = PossibleValuesParser::new(values);
                    if canonical.is_empty() {
                        arg.value_parser(parser)
                    } else {
                        arg.value_parser(parser.map(move |value| {
                            canonical.get(&key(&value)).cloned().unwrap_or(value)
                        }))
                    }
                }
                _ => arg,
            };
        let summary = self
            .summary
            .as_deref()
            .unwrap_or_else(|| self.help.split("\n\n").next().unwrap_or_default());
        arg = arg.help(summary.to_owned());
        if summary != self.help {
            arg = arg.long_help(self.help);
        }
        for name in self.requires {
            arg = arg.requires(name);
        }
        Ok(arg
            .conflicts_with_all(self.conflicts)
            .overrides_with_all(self.overrides))
    }
}

impl Command {
    fn build(self) -> Result<clap::Command, String> {
        if !valid_name(&self.name) {
            return Err(format!("invalid command name {:?}", self.name));
        }
        if !(1..=4096).contains(&self.width) {
            return Err("expected a help width between 1 and 4096".into());
        }
        let mut cmd = clap::Command::new(self.name)
            .color(ColorChoice::Never)
            .hide(self.hidden)
            .max_term_width(self.width as usize);
        if self.alphabetical {
            cmd = cmd.next_display_order(None);
        }
        if let Some(text) = self.long_about {
            cmd = cmd.long_about(text);
        }
        if self.aliases.iter().any(|name| !valid_name(name)) {
            return Err("invalid command alias".into());
        }
        cmd = cmd.aliases(self.aliases);
        if let Some(name) = self.author {
            cmd = cmd.author(name);
        }
        if let Some(width) = self.fixed_width {
            if width > 4096 {
                return Err("expected a fixed help width between 0 and 4096".into());
            }
            cmd = cmd.term_width(width as usize);
        }
        let mut names = HashSet::new();
        let mut shorts = HashSet::from(['h']);
        if !self.version.is_empty() {
            shorts.insert('V');
            cmd = cmd.version(self.version);
        }
        if !self.about.is_empty() {
            cmd = cmd.about(self.about);
        }
        if let Some(template) = self.template {
            cmd = cmd.help_template(template);
        }
        if let Some(text) = self.after_help {
            cmd = cmd.after_help(text);
        }
        if let Some(name) = self.display_name {
            cmd = cmd.display_name(name);
        }
        if self.needs_command {
            if self.children.is_empty() {
                return Err("require_command needs at least one subcommand".into());
            }
            cmd = cmd.subcommand_required(true).arg_required_else_help(true);
        }
        let mut optional = false;
        let mut variadic = false;
        let mut long_names = HashSet::new();
        let args: Vec<_> = self.args.elements().collect();
        for arg in &args {
            names.insert(arg.name.clone());
            for name in std::iter::once(&arg.name)
                .chain(&arg.aliases)
                .chain(&arg.visible_aliases)
            {
                if !valid_name(name)
                    || name == "help"
                    || name == "version" && cmd.get_version().is_some()
                    || !long_names.insert(name.clone())
                {
                    return Err(format!("invalid or duplicate argument {name:?}"));
                }
            }
            for name in std::iter::once(&arg.short)
                .chain(&arg.short_aliases)
                .chain(&arg.visible_shorts)
            {
                if let Some(short) = name.chars().next() {
                    if name.chars().count() != 1
                        || !short.is_alphanumeric()
                        || !shorts.insert(short)
                    {
                        return Err(format!("invalid or duplicate short option {name:?}"));
                    }
                }
            }
            if arg.positional {
                if !arg.aliases.is_empty()
                    || !arg.short_aliases.is_empty()
                    || !arg.visible_aliases.is_empty()
                    || !arg.visible_shorts.is_empty()
                {
                    return Err("positional arguments cannot have aliases".into());
                }
                if variadic || optional && arg.required {
                    return Err("put required operands first and repeated operands last".into());
                }
                optional |= !arg.required;
                variadic |= arg.repeat;
            }
        }
        for arg in args {
            for other in arg
                .requires
                .iter()
                .chain(&arg.conflicts)
                .chain(&arg.overrides)
                .chain(&arg.unless)
            {
                if !names.contains(other) || *other == arg.name {
                    return Err(format!("invalid relation from {} to {other}", arg.name));
                }
            }
            cmd = cmd.arg(arg.build()?);
        }
        let mut children = HashSet::from(["help".to_owned()]);
        for child in self.children {
            for name in std::iter::once(&child.name).chain(&child.aliases) {
                if !children.insert(name.clone()) {
                    return Err(format!("duplicate subcommand {name:?}"));
                }
            }
            cmd = cmd.subcommand(child.build()?);
        }
        Ok(cmd)
    }
}

pub type Matches = Arc<clap::ArgMatches>;

#[derive(Clone)]
pub struct Diagnostic {
    pub p_message: String,
    pub p_status: u64,
    pub p_stderr: bool,
}

fn parse(spec: Command, argv: impl IntoIterator<Item = PathBuf>) -> Result<Matches, Diagnostic> {
    let name = spec.name.clone();
    let command = spec.build().map_err(|e| Diagnostic {
        p_status: 2,
        p_stderr: true,
        p_message: format!("error: invalid command specification: {e}\n"),
    })?;
    command
        .try_get_matches_from(std::iter::once(PathBuf::from(name)).chain(argv))
        .map(Arc::new)
        .map_err(|err| Diagnostic {
            p_status: err.exit_code() as u64,
            p_stderr: err.use_stderr(),
            p_message: err.to_string(),
        })
}

pub async fn rv_parse(spec: Command, args: RvList<PathBuf>) -> Result<Matches, Diagnostic> {
    parse(spec, args.elements())
}

pub async fn rv_parse_args(spec: Command) -> Result<Matches, Diagnostic> {
    parse(spec, wild::args_os().skip(1).map(PathBuf::from))
}

pub fn rv_report(diagnostic: Diagnostic) -> TaskFuture<u64> {
    Box::pin(worker(move || {
        fn write(mut out: impl Write, data: &[u8]) -> std::io::Result<()> {
            out.write_all(data)?;
            out.flush()
        }
        let bytes = diagnostic.p_message.as_bytes();
        let result = if diagnostic.p_stderr {
            write(std::io::stderr().lock(), bytes)
        } else {
            write(std::io::stdout().lock(), bytes)
        };
        if result.is_ok() {
            diagnostic.p_status
        } else {
            1
        }
    }))
}

pub async fn rv_has(matches: Matches, name: String) -> bool {
    matches.try_contains_id(&name).unwrap_or(false)
        && matches.value_source(&name) == Some(ValueSource::CommandLine)
}

pub async fn rv_get(matches: Matches, name: String) -> Option<String> {
    matches.try_get_one::<String>(&name).ok().flatten().cloned()
}

pub async fn rv_get_int(matches: Matches, name: String) -> Option<u64> {
    matches.try_get_one::<u64>(&name).ok().flatten().copied()
}

pub async fn rv_get_path(matches: Matches, name: String) -> Option<PathBuf> {
    matches
        .try_get_one::<PathBuf>(&name)
        .ok()
        .flatten()
        .cloned()
}

pub async fn rv_occurrences(matches: Matches, name: String) -> u64 {
    matches
        .try_get_one::<u8>(&name)
        .ok()
        .flatten()
        .copied()
        .unwrap_or(0)
        .into()
}

fn many<T: Clone + Send + Sync + 'static>(matches: &Matches, name: &str) -> RvList<T> {
    let values = matches
        .try_get_many::<T>(name)
        .ok()
        .flatten()
        .into_iter()
        .flatten()
        .cloned();
    RvList::new(values.collect())
}

pub async fn rv_values(matches: Matches, name: String) -> RvList<String> {
    many(&matches, &name)
}

pub async fn rv_numbers(matches: Matches, name: String) -> RvList<u64> {
    many(&matches, &name)
}

pub async fn rv_paths(matches: Matches, name: String) -> RvList<PathBuf> {
    many(&matches, &name)
}

pub async fn rv_selected(matches: Matches) -> Option<String> {
    matches.subcommand_name().map(str::to_owned)
}

pub async fn rv_child(matches: Matches, name: String) -> Option<Matches> {
    matches
        .subcommand()
        .filter(|(id, _)| *id == name)
        .map(|(_, child)| Arc::new(child.clone()))
}
