// SPDX-License-Identifier: GPL-3.0-only
//! Create practice projects from the same offline data as the playground.
use super::super::sdk;
#[cfg(not(rv_scanner))]
use super::super::spelling;
use super::{starters, Result};
use std::path::Path;

pub(super) const USAGE: &str = "usage: rustv new --exercise --list | rustv new --exercise NAME DIRECTORY";

#[cfg(rv_scanner)]
pub(super) fn create(selected: Option<(&str, &Path)>) -> Result<()> {
    use super::super::scanner::{rv_exercise_plan, rv_exercise_version};
    let manual = sdk::manual()?;
    rv_exercise_version(
        include_str!("../VERSION").trim().into(),
        manual.field("version")?.text()?.to_owned(),
    )?;
    let lessons = manual.field("lessons")?.list()?;
    let request = selected.map(|(name, root)| {
        (name.to_owned(), format!("{name:?}"), format!("{root:?}"))
    });
    let project = rv_exercise_plan(
        request, lessons.len() as u64,
        |i| {
            let item = &lessons[i as usize];
            let Some(checks) = item.optional("checks")? else { return Ok(None) };
            let id = item.field("id")?.text()?;
            let title = item.field("title")?.text()?;
            let count = checks.field("cases")?.list()?.len() as u64;
            Ok(Some((id.to_owned(), title.to_owned(), count)))
        },
        |i| match lessons[i as usize].optional("files")? {
            None => Ok(false),
            Some(files) => Ok(!files.list()?.is_empty()),
        },
        |i| {
            let item = &lessons[i as usize];
            let checks = item.field("checks")?;
            Ok((
                item.field("source")?.text()?.to_owned(),
                checks.field("tests")?.text()?.to_owned(),
                item.field("challenge")?.text()?.to_owned(),
                checks.field("hint")?.text()?.to_owned(),
            ))
        },
        |line| println!("{line}"),
    )?;
    if let Some(project) = project {
        let (_, root) = selected.ok_or(USAGE)?;
        // The installed manual supplies content, never output filenames.
        starters::create(root, vec![
            ("README.md", project.p_readme.as_bytes()),
            ("tests/exercise.rv", project.p_tests.as_bytes()),
            ("main.rv", project.p_source.as_bytes()),
        ])?;
        println!("{}", project.p_instructions);
    }
    Ok(())
}

#[cfg(not(rv_scanner))]
pub(super) fn create(selected: Option<(&str, &Path)>) -> Result<()> {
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
