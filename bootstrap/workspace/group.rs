// SPDX-License-Identifier: GPL-3.0-only
//! Native package workspaces. Membership never implicitly imports another
//! package. Each member has its own local dependency graph and lockfile.
use super::super::{launch, lockfile, watch::take};
use super::{canonical, read_manifest, Project, Result, MANIFEST};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

const USAGE: &str = "expected --workspace [--package NAME] [DIRECTORY | RustV.toml]";

pub(crate) struct Group {
    pub root: PathBuf,
    pub projects: Vec<Project>,
    locked: bool,
}

fn discover(path: Option<&OsString>) -> Result<(PathBuf, Vec<PathBuf>)> {
    let start = match path {
        Some(value) => {
            let mut dir = Path::new(value);
            if dir.file_name().is_some_and(|name| name == MANIFEST) && !dir.is_dir() {
                dir = dir
                    .parent()
                    .filter(|p| !p.as_os_str().is_empty())
                    .unwrap_or(Path::new("."));
            }
            canonical(dir)?
        }
        // Normalize the root just like the members. On Windows canonical
        // paths may have a verbatim prefix missing from current_dir().
        None => canonical(Path::new("."))?,
    };
    for root in start.ancestors() {
        let manifest = root.join(MANIFEST);
        if manifest.try_exists().map_err(|e| e.to_string())? {
            let package = read_manifest(&manifest)?;
            if !package.members.is_empty() {
                return Ok((root.to_owned(), package.members));
            }
        }
        // An explicit path names the workspace itself. Implicit discovery
        // stays within the repository, including inside a Git worktree.
        if path.is_some() || root.join(".git").exists() {
            break;
        }
    }
    Err(format!(
        "no [workspace] with members in {MANIFEST} for {}",
        start.display()
    ))
}

fn member(root: &Path, relative: &Path) -> Result<PathBuf> {
    let mut path = root.to_owned();
    for part in relative.components() {
        if !matches!(part, std::path::Component::Normal(_)) {
            return Err(format!("invalid member {}", relative.display()));
        }
        path.push(part);
        if !path.symlink_metadata().is_ok_and(|info| info.is_dir()) {
            return Err(format!(
                "expected a workspace member directory at {}",
                path.display()
            ));
        }
    }
    let path = canonical(&path)?;
    if path == root
        || !path.starts_with(root)
        || path.ends_with(MANIFEST)
        || !path.join(MANIFEST).is_file()
    {
        return Err(format!(
            "workspace member {} needs its own {MANIFEST} inside the workspace",
            relative.display()
        ));
    }
    Ok(path)
}

impl Project {
    fn library_entry(&self) -> bool {
        self.entry.file_name().is_some_and(|name| name == "lib.rv")
    }

    pub fn source_check(
        &self,
        library: bool,
        report: Option<&super::super::source_diagnostics::Report>,
    ) -> Result<()> {
        let files: Vec<_> = self
            .files
            .iter()
            .map(|p| p.as_os_str().to_owned())
            .collect();
        super::super::frontend::source_check(&files, library || self.library_entry(), None, report)
    }
}

impl Group {
    pub fn requested(args: &[OsString]) -> bool {
        args.iter().any(|arg| arg == "--workspace")
    }

    pub fn load(args: &[OsString]) -> Result<Self> {
        let mut args = args.to_vec();
        let package = launch::option(&mut args, "--package")?
            .map(OsString::into_string)
            .transpose()
            .map_err(|_| "expected a UTF-8 member name")?;
        let locked = take(&mut args, "--locked");
        if !take(&mut args, "--workspace")
            || args.len() > 1
            || args.iter().any(|a| a.as_encoded_bytes().starts_with(b"-"))
        {
            return Err(USAGE.into());
        }
        let (root, members) = discover(args.first())?;
        let mut paths = BTreeSet::new();
        let mut names = BTreeMap::new();
        let mut projects = vec![];
        for relative in members {
            let path = member(&root, &relative)?;
            if !paths.insert(path.clone()) {
                return Err(format!("duplicate workspace member {}", relative.display()));
            }
            let project =
                Project::load(&path).map_err(|e| format!("{}: {e}", relative.display()))?;
            if let Some(first) = names.insert(project.name.clone(), relative.clone()) {
                return Err(format!(
                    "duplicate package name {} in {} and {}",
                    project.name,
                    first.display(),
                    relative.display()
                ));
            }
            if package.as_ref().is_none_or(|name| *name == project.name) {
                projects.push(project);
            }
        }
        if let Some(name) = package.filter(|_| projects.is_empty()) {
            return Err(format!(
                "unknown package {name:?}. Members include {}",
                names.keys().cloned().collect::<Vec<_>>().join(", ")
            ));
        }
        // Never execute a single package's tests if a selected lock is stale.
        if locked {
            for project in &projects {
                lockfile::verify(project)?;
            }
        }
        Ok(Self {
            root,
            projects,
            locked,
        })
    }

    pub fn each(&self, action: &str, mut visit: impl FnMut(&Project) -> Result<()>) -> Result<()> {
        let mut failed = vec![];
        for project in &self.projects {
            eprintln!("{action} {}", project.name);
            if let Err(error) = visit(project) {
                eprintln!("{}: {error}", project.name);
                failed.push(project.name.as_str());
            }
        }
        if failed.is_empty() {
            Ok(())
        } else {
            Err(format!(
                "{} of {} workspace packages failed: {}",
                failed.len(),
                self.projects.len(),
                failed.join(", ")
            ))
        }
    }

    // A previous suite may have written a dependency or added a source.
    // Check the actual graph again before starting the next locked suite.
    pub fn test_inputs(&self, project: &Project) -> Result<Option<Project>> {
        if !self.locked {
            return Ok(None);
        }
        let current = Project::load(&project.root)?;
        if current.name != project.name {
            return Err("workspace package changed while running tests".into());
        }
        lockfile::verify(&current)?;
        Ok(Some(current))
    }

    pub fn check(&self, fast: bool, library: bool, cache: Option<&Path>) -> Result<()> {
        if fast && cache.is_some() {
            return Err("--incremental-dir applies to full checks. Omit it for --fast".into());
        }
        self.each("Checking", |project| {
            if fast {
                return project.source_check(library, None);
            }
            let library = library || project.library_entry();
            let mut args = vec![OsString::from("check")];
            if library {
                args.push("--lib".into());
            }
            if self.locked {
                args.push("--locked".into());
            }
            if let Some(dir) = cache {
                args.extend(["--incremental-dir".into(), dir.as_os_str().to_owned()]);
            }
            args.push(project.root.clone().into_os_string());
            super::super::run_args(args, None)
        })
    }
}
