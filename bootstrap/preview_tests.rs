// SPDX-License-Identifier: GPL-3.0-only
//! Optional test inputs for the local Lantern preview. The player already
//! has the application's sources and assets. Keep tests out of the player.
use super::super::{assets, testing, web, workspace, Result};
#[cfg(rv_scanner)]
use super::super::scanner;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};

const SOURCE: usize = 32 * 1024;
const ASSET: usize = 128 * 1024;
#[cfg(not(rv_scanner))]
const TOTAL: usize = 1024 * 1024;

fn read(path: &Path, limit: usize) -> Result<Vec<u8>> {
    let problem = |e| format!("{}: {e}", path.display());
    let info = path.symlink_metadata().map_err(problem)?;
    if !info.is_file() {
        return Err(format!("expected a regular file: {}", path.display()));
    }
    let mut data = Vec::new();
    std::fs::File::open(path)
        .and_then(|file| file.take(limit as u64 + 1).read_to_end(&mut data))
        .map_err(problem)?;
    if data.len() > limit {
        return Err(format!(
            "{} exceeds the preview limit of {limit} bytes",
            path.display()
        ));
    }
    Ok(data)
}

fn relative(root: &Path, path: &Path) -> Result<String> {
    path.strip_prefix(root)
        .ok()
        .and_then(Path::to_str)
        .map(|name| name.replace(std::path::MAIN_SEPARATOR, "/"))
        .filter(|name| web::portable(name))
        .ok_or_else(|| format!("use a portable project filename for {}", path.display()))
}

#[cfg(rv_scanner)]
fn fixture_paths(words: &[String], paths: &mut BTreeSet<String>) {
    paths.extend(scanner::rv_preview_fixtures(
        words.len() as u64,
        |i| words[i as usize].as_bytes().first().map_or(256, |&c| u64::from(c)),
        |i| words[i as usize].clone(),
    ).as_slice().iter().cloned());
}

#[cfg(not(rv_scanner))]
fn fixture_paths(words: &[String], paths: &mut BTreeSet<String>) {
    let mut modules = BTreeSet::new();
    for (start, import) in words.windows(3).enumerate() {
        if import != ["use", "std", "test"] {
            continue;
        }
        modules.insert(match &words[start + 3..] {
            [keyword, alias, ..] if keyword == "as" => alias.as_str(),
            _ => "test",
        });
    }
    for call in words.windows(6) {
        if call[1] == "."
            && call[3] == "("
            && matches!(call[5].as_str(), ")" | ",")
            && matches!(call[2].as_str(), "fixture" | "fixture_bytes")
            && modules.contains(call[0].as_str())
        {
            if let Ok(name) = assets::relative(&call[4]) {
                paths.insert(format!("tests/fixtures/{name}"));
            }
        }
    }
}

// Only transfer files named by the project. A request URL can never choose
// an input. A missing fixture stays absent so a test can check that error.
pub(super) fn bundle(args: &[OsString]) -> Result<Vec<u8>> {
    let (root, owned, tests) = if let Some(project) = workspace::resolve(args)? {
        let tests = project.tests()?;
        (
            project.root,
            project.files.into_iter().take(project.owned).collect(),
            tests,
        )
    } else {
        (
            PathBuf::from("."),
            args.iter().map(PathBuf::from).collect::<Vec<_>>(),
            vec![],
        )
    };
    let root = root.canonicalize().map_err(|e| e.to_string())?;
    #[cfg(rv_scanner)]
    scanner::rv_preview_source_budget(tests.len() as u64, 0)?;
    #[cfg(not(rv_scanner))]
    if tests.len() > 32 {
        return Err("the preview supports up to 32 attached sources and assets".into());
    }
    let mut cases = BTreeMap::new();
    let mut attachments = BTreeMap::new();
    let mut assets = BTreeSet::new();
    let mut size = 0;
    for (path, extra) in owned
        .iter()
        .map(|p| (p, false))
        .chain(tests.iter().map(|p| (p, true)))
    {
        let file = path
            .canonicalize()
            .map_err(|e| format!("{}: {e}", path.display()))?;
        let data = read(&file, SOURCE)?;
        size += data.len();
        #[cfg(rv_scanner)]
        scanner::rv_preview_source_budget(0, size as u64)?;
        #[cfg(not(rv_scanner))]
        if size > ASSET {
            return Err("use at most 128 KiB of RustV source including tests".into());
        }
        let source =
            std::str::from_utf8(&data).map_err(|_| format!("{} needs UTF-8", path.display()))?;
        let words = testing::discover(path, source, "test_", &mut cases)?;
        fixture_paths(&words, &mut assets);
        if extra {
            let name = relative(&root, &file)?;
            for call in words.windows(3) {
                if let Some(asset) = assets::embedded_path(call) {
                    assets.insert(relative(&root, &file.with_file_name(asset))?);
                }
            }
            attachments.insert(name, data);
        }
    }
    #[cfg(rv_scanner)]
    scanner::rv_preview_case_budget(cases.len() as u64)?;
    #[cfg(not(rv_scanner))]
    if cases.len() > 64 {
        return Err("use rustv test for more than 64 cases".into());
    }
    for name in assets {
        if !web::portable(&name) || name.ends_with(".rv") {
            return Err(format!(
                "choose a portable asset name without the .rv extension for {name:?}"
            ));
        }
        // Reject redirects through a symlinked fixture directory or file.
        let path = root.join(&name);
        match path.canonicalize() {
            Err(e) if e.kind() == ErrorKind::NotFound => continue,
            Err(e) => return Err(format!("{name}: {e}")),
            Ok(resolved) if resolved != path => {
                return Err(format!("use an unlinked test asset: {name}"))
            }
            Ok(_) => {}
        }
        let data = read(&path, ASSET)?;
        size += data.len();
        #[cfg(rv_scanner)]
        scanner::rv_preview_asset_budget(attachments.len() as u64, size as u64)?;
        #[cfg(not(rv_scanner))]
        if size > TOTAL || attachments.len() >= 32 {
            return Err("preview tests exceed the playground file limits".into());
        }
        attachments.insert(name, data);
    }
    #[cfg(rv_scanner)]
    {
        let mut names = cases.into_keys();
        let mut files = attachments.into_iter();
        Ok(scanner::rv_preview_reply(
            || names.next(),
            || files.next().map(|(name, data)| (name.into_bytes().into(), data.into())),
            || super::super::launch::FLIGHT_TEST.into(),
        ).into_bytes())
    }
    #[cfg(not(rv_scanner))]
    {
        // Only validated ASCII function names and Base64 enter the JSON response.
        if cases.is_empty() {
            // Offer the same source that new --lantern --with-tests installs.
            let sample = web::encode(super::super::launch::FLIGHT_TEST);
            return Ok(format!(r#"{{"names":[],"files":[],"example":"{sample}"}}"#).into_bytes());
        }
        let names = cases
            .keys()
            .map(|name| format!("\"{name}\""))
            .collect::<Vec<_>>();
        let files = attachments
            .iter()
            .map(|(name, data)| {
                format!(
                    "[\"{}\",\"{}\"]",
                    web::encode(name.as_bytes()),
                    web::encode(data)
                )
            })
            .collect::<Vec<_>>();
        Ok(format!(
            "{{\"names\":[{}],\"files\":[{}]}}",
            names.join(","),
            files.join(",")
        )
        .into_bytes())
    }
}

pub(super) fn error(message: &str) -> Vec<u8> {
    #[cfg(rv_scanner)]
    { scanner::rv_preview_error(message.as_bytes().into()).into_bytes() }
    #[cfg(not(rv_scanner))]
    format!("{{\"error\":\"{}\"}}", web::encode(message.as_bytes())).into_bytes()
}
