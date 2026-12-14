// SPDX-License-Identifier: GPL-3.0-only
//! Create practice projects from the same offline data as the playground.
use super::super::{sdk, spelling};
use super::{starters, Result};
use std::ffi::OsString;
use std::path::Path;

const USAGE: &str = "usage: rustv new --exercise --list | rustv new --exercise NAME DIRECTORY";

pub(super) fn create(args: &[OsString]) -> Result<()> {
    let selected = match args {
        [option] if option == "--list" => None,
        [name, dir]
            if !name.is_empty()
                && !name.as_encoded_bytes().starts_with(b"-")
                && !dir.is_empty()
                && !dir.as_encoded_bytes().starts_with(b"-") =>
        {
            Some((name.to_str().ok_or(USAGE)?, Path::new(dir)))
        }
        _ => return Err(USAGE.into()),
    };
    let manual = sdk::manual()?;
    let version = include_str!("../VERSION").trim();
    if manual.field("version")?.text()? != version {
        return Err(format!(
            "exercises need the RustV {version} manual. Run make docs or set RUSTV_DOCS."
        ));
    }
    let mut choices = Vec::new();
    for lesson in manual.field("lessons")?.list()? {
        let Some(checks) = lesson.optional("checks")? else {
            continue;
        };
        let id = lesson.field("id")?.text()?;
        let title = lesson.field("title")?.text()?;
        let count = checks.field("cases")?.list()?.len();
        if id.is_empty()
            || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            || title.chars().any(char::is_control)
            || count == 0
        {
            return Err("invalid exercise in the offline manual".into());
        }
        choices.push(id);
        let Some((name, root)) = selected else {
            println!("{id:16} {title} ({count} tests)");
            continue;
        };
        if name != id {
            continue;
        }
        // Exercise projects have fixed filenames. Never take a path or
        // command from an installed or user-selected manual.
        if let Some(files) = lesson.optional("files")? {
            if !files.list()?.is_empty() {
                return Err(
                    "this exercise needs attachments. Use Project with tests in the playground."
                        .into(),
                );
            }
        }
        let source = lesson.field("source")?.text()?;
        let tests = checks.field("tests")?.text()?;
        let challenge = lesson.field("challenge")?.text()?;
        let hint = checks.field("hint")?.text()?;
        let readme = format!(
            "# {title}\n\n{challenge}\n\n\
             Run `rustv test` to see the starting results. Edit `main.rv` until all {count} tests pass.\n\
             Use `rustv run` to see the sample output or `rustv docs --play {id}` to trace a case in the playground.\n\n\
             ## Hint\n\n{hint}\n"
        );
        starters::create(
            root,
            vec![
                ("README.md", readme.as_bytes()),
                ("tests/exercise.rv", tests.as_bytes()),
                ("main.rv", source.as_bytes()),
            ],
        )?;
        println!("{title}\nRead README.md and edit main.rv. Run rustv test {root:?} to check your answers.");
        return Ok(());
    }
    if choices.is_empty() {
        return Err(
            "this manual has no function exercises. Run make docs or set RUSTV_DOCS.".into(),
        );
    }
    if let Some((name, _)) = selected {
        let mut message = format!("unknown exercise {name:?}. Run rustv new --exercise --list");
        if let Some(hint) = spelling::closest(name, choices.into_iter()) {
            message.push_str(&format!("\n  = did you mean `{hint}`?"));
        }
        return Err(message);
    }
    Ok(())
}
