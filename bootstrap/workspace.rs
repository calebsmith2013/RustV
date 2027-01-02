// SPDX-License-Identifier: GPL-3.0-only
//! One deterministic source list for compiler commands, tools and the editor.
//! Explicit file arguments stay explicit. Only directories opt into discovery.
use super::{check_output, package_scope::Packages, Result};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
#[cfg(not(rv_prebuilt))]
use super::driver_path;
#[cfg(not(rv_prebuilt))]
use std::process::Command;

mod group;
pub(super) use group::Group;
pub(super) mod tree;

const MANIFEST: &str = "RustV.toml";
#[cfg(not(rv_scanner))]
const LIMIT: usize = 1024;

#[derive(Default)]
pub(crate) struct Resources {
    pub version: Option<String>,
    pub assets: Vec<PathBuf>,
    pub licenses: Vec<PathBuf>,
}

// Distribution follows the same selection as the compiler. Keep each
// package's entry first and keep canonical identity separate from spelling.
pub(crate) struct Unit {
    pub name: String,
    pub root: PathBuf,
    root_handle: Arc<fs::File>,
    pub files: Vec<PathBuf>,
    pub resources: Resources,
}

impl Unit {
    #[cfg(test)]
    pub(crate) fn for_resource_test(root: &Path) -> Result<Self> {
        let root = root.canonicalize().map_err(|e| e.to_string())?;
        let root_handle = Arc::new(super::bundle_scope::open_root(&root).map_err(|e| e.to_string())?);
        Ok(Self { name: "test".into(), root, root_handle,
            files: vec![], resources: Resources::default() })
    }

    pub fn open_resource(&self, relative: &Path) -> Result<fs::File> {
        super::bundle_scope::open_under(&self.root_handle, relative)
            .map_err(|e| format!("{}: {e}", self.root.join(relative).display()))
    }

    pub fn resource(&self, relative: &Path) -> Result<PathBuf> {
        let mut path = self.root.clone();
        for part in relative.components() {
            let std::path::Component::Normal(name) = part else {
                return Err(format!("use a file inside {}", self.root.display()));
            };
            path.push(name);
            let meta = path
                .symlink_metadata()
                .map_err(|e| format!("{}: {e}", path.display()))?;
            if !meta.is_file() && !meta.is_dir() {
                return Err(format!("package files cannot be links: {}", path.display()));
            }
        }
        if !path.is_file() {
            return Err(format!("expected a regular file {}", path.display()));
        }
        Ok(path)
    }
}

#[derive(Default)]
struct Package {
    resources: Resources,
    members: Vec<PathBuf>,
    name: Option<String>,
    entry: Option<String>,
    explicit: bool,
    extra: Vec<PathBuf>,
    dependencies: BTreeMap<String, PathBuf>,
}

// The compiler and importer accept the same maximum input. Read at most
// one extra byte even if the file changes after the regular-file check.
#[cfg(rv_prebuilt)]
pub(super) fn read_toml(path: &Path, group: bool) -> Result<String> {
    use std::io::Read;
    const LIMIT: u64 = 64 * 1024;
    let error = |e: std::io::Error| format!("{}: {e}", path.display());
    let mut data = String::new();
    fs::File::open(path).map_err(error)?.take(LIMIT + 1)
        .read_to_string(&mut data).map_err(error)?;
    if data.len() as u64 > LIMIT {
        return Err(format!("{} exceeds 64 KiB", path.display()));
    }
    super::scanner::manifest_fields(data, group).map_err(|msg| format!("{}: {msg}", path.display()))
}

fn read_manifest(path: &Path) -> Result<Package> {
    if !path.symlink_metadata().is_ok_and(|meta| meta.is_file()) {
        return Err(format!("{} must be a regular file", path.display()));
    }
    #[cfg(rv_prebuilt)]
    { decode_manifest(&read_toml(path, false)?) }
    #[cfg(not(rv_prebuilt))]
    { imported_manifest(path) }
}

#[cfg(not(rv_prebuilt))]
fn imported_manifest(path: &Path) -> Result<Package> {
    let tool =
        driver_path()?.with_file_name(format!("rustv-import{}", std::env::consts::EXE_SUFFIX));
    let out = Command::new(&tool)
        .arg("--manifest")
        .arg(path)
        .output()
        .map_err(|e| {
            format!(
                "cannot read {} with {}: {e}",
                path.display(),
                tool.display()
            )
        })?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_owned());
    }
    let data = std::str::from_utf8(&out.stdout).map_err(|_| "invalid manifest data")?;
    decode_manifest(data)
}

#[cfg(rv_scanner)]
fn decode_manifest(data: &str) -> Result<Package> {
    let fields = super::scanner::rv_project_fields(data.into())?;
    Ok(Package {
        resources: Resources {
            version: fields.p_version,
            assets: fields.p_assets.into_vec().into_iter().map(PathBuf::from).collect(),
            licenses: fields.p_licenses.into_vec().into_iter().map(PathBuf::from).collect(),
        },
        members: fields.p_members.into_vec().into_iter().map(PathBuf::from).collect(),
        name: fields.p_name,
        entry: fields.p_entry,
        explicit: fields.p_explicit,
        extra: fields.p_sources.into_vec().into_iter().map(PathBuf::from).collect(),
        dependencies: fields.p_dependencies.into_vec().into_iter()
            .map(|(name, path)| (name, PathBuf::from(path))).collect(),
    })
}

#[cfg(not(rv_scanner))]
fn decode_manifest(data: &str) -> Result<Package> {
    let mut package = Package::default();
    let mut values = data.split_terminator('\0');
    while let Some(key) = values.next() {
        let value = values.next().ok_or("incomplete manifest data")?;
        match key {
            "member" => package.members.push(value.into()),
            "name" => package.name = Some(value.to_owned()),
            "entry" => package.entry = Some(value.into()),
            "version" => package.resources.version = Some(value.to_owned()),
            "asset" => package.resources.assets.push(value.into()),
            "license" => package.resources.licenses.push(value.into()),
            "source" => package.extra.push(value.into()),
            "explicit" => package.explicit = true,
            "dependency" if values.next() == Some("path") => {
                let path = values.next().ok_or("missing dependency path")?;
                package
                    .dependencies
                    .insert(value.to_owned(), PathBuf::from(path));
            }
            _ => return Err("incompatible rustv-import manifest protocol".into()),
        }
    }
    Ok(package)
}

pub(super) fn default_name(root: &Path) -> String {
    let absolute = root.canonicalize().ok();
    let raw = absolute
        .as_deref()
        .unwrap_or(root)
        .file_name()
        .and_then(OsStr::to_str)
        .unwrap_or_default();
    #[cfg(rv_scanner)]
    { super::scanner::rv_project_default_name(raw.into()) }
    #[cfg(not(rv_scanner))]
    { seed_name(raw) }
}

#[cfg(not(rv_scanner))]
fn seed_name(raw: &str) -> String {
    let mut name: String = raw
        .chars()
        .take(96)
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if name.starts_with('-') {
        name.replace_range(..1, "_");
    }
    if name.is_empty() {
        "app".into()
    } else {
        name
    }
}

#[cfg(rv_scanner)]
fn default_entry(dir: &Path) -> Option<PathBuf> {
    super::scanner::rv_project_entry(|name| dir.join(name).is_file()).map(|name| dir.join(name))
}

#[cfg(not(rv_scanner))]
fn default_entry(dir: &Path) -> Option<PathBuf> {
    ["main.rv", "src/main.rv", "lib.rv", "src/lib.rv"]
        .iter()
        .map(|p| dir.join(p))
        .find(|p| p.is_file())
}

// Only directory indices cross the compiler boundary. Ancestors and
// selected files can have non-Unicode names on the host.
#[cfg(rv_scanner)]
fn discover(start: &Path, current: bool) -> Option<&Path> {
    let paths: Vec<_> = start.ancestors().collect();
    let selected = super::scanner::rv_project_root(
        paths.len() as u64, start.ends_with("src"), start.ends_with("tests"), current,
        |i| paths[i as usize].join(MANIFEST).is_file(),
        |i| paths[i as usize].join(".git").exists(),
        |i| default_entry(paths[i as usize]).map(|path| path.parent() == Some(start)),
    )?;
    paths.get(selected as usize).copied()
}

#[cfg(rv_scanner)]
pub(super) fn root(start: &Path) -> Option<&Path> {
    discover(start, false)
}

#[cfg(not(rv_scanner))]
// Source files, tests and fixtures share a package root. Stop looking for
// manifests at the repository boundary, including a worktree's .git file.
pub(super) fn root(start: &Path) -> Option<&Path> {
    for dir in start.ancestors() {
        if dir.join(MANIFEST).is_file() {
            return Some(dir);
        }
        if dir.join(".git").exists() {
            break;
        }
    }
    if let Some(parent) = start.parent().filter(|_| !start.join(".git").exists()) {
        if start.ends_with("tests") && default_entry(parent).is_some()
            || start.ends_with("src")
                && default_entry(parent).is_some_and(|p| p.parent() == Some(start))
        {
            return Some(parent);
        }
    }
    default_entry(start).map(|_| start)
}

pub(super) fn current() -> Result<PathBuf> {
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    // A nested standalone project still works from its own directory.
    #[cfg(not(rv_scanner))]
    if !cwd.ends_with("src") && !cwd.ends_with("tests") && default_entry(&cwd).is_some() {
        return Ok(".".into());
    }
    #[cfg(not(rv_scanner))]
    let selected = root(&cwd);
    #[cfg(rv_scanner)]
    let selected = discover(&cwd, true);
    if let Some(dir) = selected {
        return Ok(if dir == cwd {
            ".".into()
        } else {
            dir.to_owned()
        });
    }
    Err(
        "usage: select a .rv file or project directory, or start a project with rustv new NAME"
            .into(),
    )
}

fn canonical(path: &Path) -> Result<PathBuf> {
    path.canonicalize()
        .map_err(|e| format!("{}: {e}", path.display()))
}

pub(super) fn test_file(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(OsStr::to_str) else { return false };
    #[cfg(rv_scanner)]
    { super::scanner::rv_project_test_file(name.into()) }
    #[cfg(not(rv_scanner))]
    { name.ends_with("_test.rv") || name.ends_with(".test.rv") }
}

pub(super) fn siblings(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut names = Vec::new();
    for entry in fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        if path.extension().is_some_and(|ext| ext == "rv")
            && !entry.file_name().as_encoded_bytes().starts_with(b".")
            && entry.file_type().map_err(|e| e.to_string())?.is_file()
        {
            names.push(path);
        }
    }
    names.sort();
    Ok(names)
}

pub(super) struct Project {
    pub root: PathBuf,
    pub name: String,
    pub entry: PathBuf,
    pub files: Vec<PathBuf>,
    // Original spelling to canonical identity, captured during discovery.
    source_ids: BTreeMap<PathBuf, PathBuf>,
    // Format and edit only this package. Dependencies are read-only inputs.
    pub owned: usize,
    pub manifests: Vec<PathBuf>,
    pub bindings: BTreeMap<String, PathBuf>,
    pub dependencies: BTreeSet<PathBuf>,
    pub packages: Packages,
    pub units: BTreeMap<PathBuf, Unit>,
    pub edges: BTreeMap<PathBuf, BTreeMap<String, PathBuf>>,
}

#[derive(Default)]
struct Graph {
    units: BTreeMap<PathBuf, Unit>,
    edges: BTreeMap<PathBuf, BTreeMap<String, PathBuf>>,
    #[cfg(not(rv_scanner))]
    active: Vec<PathBuf>,
    #[cfg(not(rv_scanner))]
    seen: BTreeSet<PathBuf>,
    routes: BTreeMap<PathBuf, String>,
    packages: Packages,
    sources: BTreeSet<PathBuf>,
    dependencies: BTreeSet<PathBuf>,
    manifests: Vec<PathBuf>,
    files: Vec<PathBuf>,
    source_ids: BTreeMap<PathBuf, PathBuf>,
}

impl Graph {
    // Keep paths in the driver. RustV sees the canonical target's first
    // route and returns one label per edge in the original traversal order.
    #[cfg(rv_scanner)]
    fn bindings(&self) -> BTreeMap<String, PathBuf> {
        let mut paths = Vec::new();
        let mut edges = Vec::new();
        for (from, entries) in &self.edges {
            for (name, path) in entries {
                paths.push(path);
                edges.push((self.routes[from].clone(), name.clone(), self.routes[path].clone()));
            }
        }
        let names = super::scanner::rv_project_bindings(super::scanner::RvList::new(edges));
        names.into_vec().into_iter().zip(paths.into_iter().cloned()).collect()
    }

    #[cfg(not(rv_scanner))]
    fn bindings(&self) -> BTreeMap<String, PathBuf> {
        let mut by_name = BTreeMap::<&str, BTreeSet<&PathBuf>>::new();
        for edges in self.edges.values() {
            for (name, path) in edges {
                by_name.entry(name).or_default().insert(path);
            }
        }
        let mut bindings = BTreeMap::new();
        for (from, edges) in &self.edges {
            for (name, path) in edges {
                // Preserve legacy lockfiles when aliases agree across the graph.
                let key = if by_name[name.as_str()].len() == 1 || self.routes[from].is_empty() {
                    name.clone()
                } else {
                    format!("{}.{name}", self.routes[from])
                };
                bindings.insert(key, path.clone());
            }
        }
        bindings
    }

    fn add(&mut self, path: PathBuf, base: &Path, owner: &Path) -> Result<()> {
        let id = canonical(&path)?;
        let route = &self.routes[owner];
        let regular = id.starts_with(base) && path.symlink_metadata().is_ok_and(|m| m.is_file());
        let previous = self.sources.contains(&id).then(|| self.packages.owner(&id));
        #[cfg(rv_scanner)]
        if !super::scanner::rv_project_source(
            regular, previous.map(str::to_owned), route.clone(), self.files.len() as u64,
            || path.display().to_string(),
        )? {
            return Ok(());
        }
        #[cfg(not(rv_scanner))]
        {
            if !regular {
                return Err(format!(
                    "expected a regular source inside the package: {}",
                    path.display()
                ));
            }
            if let Some(old) = previous {
                if old != route {
                    return Err(format!("source belongs to two packages: {}", path.display()));
                }
                return Ok(());
            }
            if self.files.len() >= LIMIT {
                return Err(format!("a project supports up to {LIMIT} sources"));
            }
        }
        if !route.is_empty() {
            self.dependencies.insert(id.clone());
            self.packages.owners.insert(id.clone(), route.clone());
        }
        self.sources.insert(id.clone());
        self.source_ids.insert(path.clone(), id);
        self.files.push(path);
        Ok(())
    }

    // File identities and original spellings stay on the host. The
    // package boundary follows its final owned file, before dependencies.
    fn collect(&mut self, root: &Path, id: &Path, candidate: Option<&Path>)
        -> Result<((String, PathBuf, usize), BTreeMap<String, PathBuf>)>
    {
        let path = root.join(MANIFEST);
        let package = if candidate.is_some() || path.try_exists().map_err(|e| e.to_string())? {
            let info = read_manifest(candidate.unwrap_or(&path))?;
            self.manifests.push(path.clone());
            info
        } else {
            Package::default()
        };
        #[cfg(rv_scanner)]
        let (name, entry) = {
            let (name, relative) = super::scanner::rv_project_package(
                !package.members.is_empty(), package.name, package.entry, || default_name(root),
                |file| root.join(file).is_file(),
                |manifest| if manifest { path.display().to_string() } else { root.display().to_string() },
            )?;
            (name, root.join(relative))
        };
        #[cfg(not(rv_scanner))]
        let (name, entry) = {
            if !package.members.is_empty() {
                return Err(format!(
                    "{} is a workspace. Use --workspace or select a member directory",
                    path.display()
                ));
            }
            let name = package.name.unwrap_or_else(|| default_name(root));
            let entry = if let Some(entry) = package.entry {
                root.join(entry)
            } else {
                default_entry(root).ok_or_else(|| {
                    format!(
                        "{} needs main.rv, lib.rv or a [package] entry in RustV.toml",
                        root.display()
                    )
                })?
            };
            (name, entry)
        };
        let start = self.files.len();
        self.add(entry.clone(), id, id)?;
        // Keep every native spelling, including non-Unicode sibling names.
        let mut direct = BTreeSet::new();
        let paths = if package.explicit {
            package.extra.into_iter().map(|file| root.join(file)).collect::<Vec<_>>()
        } else {
            direct = package.dependencies.values().filter_map(|file| {
                let path = root.join(file);
                path.is_file().then(|| path.canonicalize().ok()).flatten()
            }).collect();
            siblings(entry.parent().unwrap_or(root))?
        };
        let dependency = |file: &Path| -> Result<bool> {
            Ok(!direct.is_empty() && direct.contains(&canonical(file)?))
        };
        #[cfg(rv_scanner)]
        super::scanner::rv_project_members(
            package.explicit, paths.len() as u64,
            |i| paths[i as usize].file_name()?.to_str().map(str::to_owned),
            |i| dependency(&paths[i as usize]),
            |i| self.add(paths[i as usize].clone(), id, id),
        )?;
        #[cfg(not(rv_scanner))]
        for file in paths {
            if package.explicit || (!test_file(&file) && !dependency(&file)?) {
                self.add(file, id, id)?;
            }
        }
        let owned = self.files.len();
        self.units.insert(
            id.to_owned(),
            Unit {
                root: id.to_owned(),
                root_handle: Arc::new(super::bundle_scope::open_root(id).map_err(|e| format!("{}: {e}", id.display()))?),
                name: name.clone(),
                files: self.files[start..].to_vec(),
                resources: package.resources,
            },
        );
        Ok(((name, entry, owned), package.dependencies))
    }

    fn add_dependency(&mut self, path: PathBuf, target: &Path, name: String) -> Result<()> {
        let parent = target.parent().ok_or("missing dependency directory")?;
        if !self.units.contains_key(target) {
            let root_handle = Arc::new(super::bundle_scope::open_root(parent)
                .map_err(|e| format!("{}: {e}", parent.display()))?);
            self.units.insert(target.to_owned(), Unit {
                root: parent.to_owned(), root_handle, name,
                files: vec![target.to_owned()],
                resources: Resources::default(),
            });
        }
        self.add(path, parent, target)
    }

    // The first route of a canonical target remains stable across aliases.
    // Keep directory spellings separate so relative dependencies in linked
    // projects are still resolved against the path the user selected.
    #[cfg(rv_scanner)]
    fn visit(&mut self, root: &Path, candidate: Option<&Path>) -> Result<(String, PathBuf, usize)> {
        use super::scanner::{rv_project_traverse, rv_ProjectReply::*, rv_ProjectStep::*, RvList};

        let id = canonical(root)?;
        self.routes.insert(id.clone(), String::new());
        let (main, deps) = self.collect(root, &id, candidate)?;
        let keys = RvList::new(deps.keys().cloned().collect());
        let mut directories = BTreeMap::from([(String::new(), (root.to_owned(), id, deps))]);
        rv_project_traverse(keys, |step| match step {
            v_Resolve(origin, key, first) => {
                let (root, from, paths) = &directories[&origin];
                let path = root.join(&paths[&key]);
                let target = canonical(&path).map_err(|e| format!("local dependency {key}: {e}"))?;
                let route = self.routes.entry(target.clone()).or_insert(first).clone();
                let directory = target.is_dir();
                let source = path.extension().is_some_and(|s| s == "rv");
                self.edges.entry(from.clone()).or_default().insert(key.clone(), target);
                self.packages.edges.entry(origin).or_default().insert(key, route.clone());
                Ok(v_Target(route, directory, source))
            }
            v_Read(origin, key, route, directory) => {
                let (root, from, paths) = &directories[&origin];
                let path = root.join(&paths[&key]);
                let target = self.edges[from][&key].clone();
                if directory {
                    let (_, deps) = self.collect(&path, &target, None)?;
                    let names = RvList::new(deps.keys().cloned().collect());
                    directories.insert(route, (path, target, deps));
                    Ok(v_Names(names))
                } else {
                    self.add_dependency(path, &target, key)?;
                    Ok(v_Names(RvList::new(Vec::new())))
                }
            }
            v_Describe(routes) => Ok(v_Names(RvList::new(routes.into_vec().into_iter()
                .map(|route| directories[&route].1.display().to_string()).collect()))),
        })?;
        Ok(main)
    }

    #[cfg(not(rv_scanner))]
    fn visit(&mut self, root: &Path, candidate: Option<&Path>) -> Result<(String, PathBuf, usize)> {
        let id = canonical(root)?;
        let active = self.active.contains(&id);
        let cycle = || self.active.iter().chain(std::iter::once(&id))
            .map(|p| p.display().to_string()).collect::<Vec<_>>();
        {
            if active {
                return Err(format!("local dependency cycle: {}", cycle().join(" -> ")));
            }
            if self.active.len() >= 64 || self.seen.len() >= 256 {
                return Err("too many nested local dependencies".into());
            }
        }
        self.active.push(id.clone());
        self.routes.entry(id.clone()).or_default();
        self.seen.insert(id.clone());
        let (main, deps) = self.collect(root, &id, candidate)?;
        for (dep, relative) in deps {
            let path = root.join(&relative);
            let target = canonical(&path).map_err(|e| format!("local dependency {dep}: {e}"))?;
            self.edges
                .entry(id.clone())
                .or_default()
                .insert(dep.clone(), target.clone());
            let origin = self.routes[&id].clone();
            let route = self.routes.entry(target.clone()).or_insert_with(|| {
                if origin.is_empty() {
                    dep.clone()
                } else {
                    format!("{origin}.{dep}")
                }
            });
            self.packages
                .edges
                .entry(origin)
                .or_default()
                .insert(dep.clone(), route.clone());
            if target.is_dir() {
                if !self.seen.contains(&target) || self.active.contains(&target) {
                    self.visit(&path, None)?;
                }
            } else if path.extension().is_some_and(|s| s == "rv") {
                self.add_dependency(path, &target, dep)?;
            } else {
                return Err(format!(
                    "dependency {dep} must point to a .rv file or project directory"
                ));
            }
        }
        self.active.pop();
        Ok(main)
    }
}

impl Project {
    /// Bind a discovered source to the same package directory used for its assets.
    pub(super) fn source_scope(&self, source: &Path) -> Result<super::assets::SourceScope> {
        let id = self.source_ids.get(source)
            .ok_or_else(|| format!("source was not selected by the project: {}", source.display()))?;
        let unit = self.units.values().find(|unit| unit.files.iter().any(|file| file == source || file == id))
            .ok_or_else(|| format!("missing package for source {}", source.display()))?;
        let relative = id.strip_prefix(&unit.root)
            .map_err(|_| format!("source escaped package: {}", source.display()))?;
        super::assets::SourceScope::from_unit(unit.root_handle.clone(), id.clone(), relative.to_owned())
    }

    /// Include tests belonging to the top-level package, never those in a
    /// dependency. Test discovery is deliberately separate from building.
    pub(super) fn tests(&self) -> Result<Vec<PathBuf>> {
        let mut paths = siblings(self.entry.parent().unwrap_or(&self.root))?;
        paths.retain(|file| test_file(file));
        let tests = self.root.join("tests");
        match tests.symlink_metadata() {
            Ok(meta) if meta.is_dir() => paths.extend(siblings(&tests)?),
            Ok(_) => (),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Err(e) => return Err(format!("{}: {e}", tests.display())),
        }
        let mut seen = self
            .files
            .iter()
            .map(|p| canonical(p))
            .collect::<Result<BTreeSet<_>>>()?;
        #[cfg(rv_scanner)]
        {
            let indices = super::scanner::rv_project_tests(
                seen.len() as u64, paths.len() as u64,
                |i| Ok(seen.insert(canonical(&paths[i as usize])?)),
            )?;
            Ok(indices.into_vec().into_iter().map(|i| paths[i as usize].clone()).collect())
        }
        #[cfg(not(rv_scanner))]
        {
            let mut result = Vec::new();
            for path in paths {
                if seen.insert(canonical(&path)?) {
                    if seen.len() > LIMIT {
                        return Err(format!(
                            "a project supports up to {LIMIT} sources including tests"
                        ));
                    }
                    result.push(path);
                }
            }
            Ok(result)
        }
    }

    pub(super) fn load(path: &Path) -> Result<Self> {
        Self::with_manifest(path, None)
    }

    pub(super) fn with_manifest(path: &Path, candidate: Option<&Path>) -> Result<Self> {
        let root = if path.file_name().is_some_and(|p| p == MANIFEST) {
            path.parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new("."))
        } else {
            path
        };
        let mut graph = Graph::default();
        let (name, entry, owned) = graph.visit(root, candidate)?;
        Ok(Self {
            bindings: graph.bindings(),
            packages: graph.packages,
            units: graph.units,
            edges: graph.edges,
            root: root.to_owned(),
            name,
            entry,
            owned,
            files: graph.files,
            source_ids: graph.source_ids,
            manifests: graph.manifests,
            dependencies: graph.dependencies,
        })
    }

    pub(super) fn out(&self, ext: &str) -> Result<PathBuf> {
        self.artifact("build", ext)
    }

    pub(super) fn artifact(&self, folder: &str, ext: &str) -> Result<PathBuf> {
        let dir = artifact_dir(&self.root, folder, true)?;
        let file = dir.join(format!("{}{}", self.name, ext));
        if file.symlink_metadata().is_ok_and(|m| !m.is_file()) {
            return Err(format!(
                "expected a regular output file: {}",
                file.display()
            ));
        }
        Ok(file)
    }

    pub(super) fn protect(&self, output: &Path) -> Result<()> {
        let lock = self.root.join(super::lockfile::NAME);
        if lock.exists() {
            check_output(&lock, output)?;
        }
        for path in &self.manifests {
            check_output(path, output)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod source_scope_tests {
    use super::*;

    #[test]
    fn single_file_dependency_uses_canonical_unit_identity() {
        let base = std::env::temp_dir().join(format!("rustv-source-unit-{}", std::process::id()));
        fs::create_dir(&base).unwrap();
        let result = (|| {
            let selected = base.join("project");
            fs::create_dir(&selected)?;
            let original = selected.join("../leaf.rv");
            let file = base.join("leaf.rv");
            fs::write(&file, "fn label() -> text { return embed_text(\"label.txt\"); }")?;
            fs::write(base.join("label.txt"), "safe")?;
            let identity = file.canonicalize()?;
            let root = base.canonicalize()?;
            let unit = Unit {
                name: "leaf".into(), root: root.clone(),
                root_handle: Arc::new(super::super::bundle_scope::open_root(&root)?),
                files: vec![identity.clone()], resources: Resources::default(),
            };
            let project = Project {
                root: selected, name: "project".into(), entry: original.clone(),
                files: vec![original.clone()], source_ids: BTreeMap::from([(original.clone(), identity.clone())]),
                owned: 0, manifests: vec![], bindings: BTreeMap::new(), dependencies: BTreeSet::new(),
                packages: Packages::default(), units: BTreeMap::from([(identity, unit)]),
                edges: BTreeMap::new(),
            };
            let mut assets = super::super::assets::Assets::default();
            let text = assets.read_source(&original, Some(&project)).map_err(std::io::Error::other)?;
            assert!(text.contains("embed_text"));
            assets.expression(&original, "\"label.txt\"", true).map_err(std::io::Error::other)?;
            Ok::<(), std::io::Error>(())
        })();
        fs::remove_dir_all(base).unwrap();
        result.unwrap();
    }
}

// Read-only commands can inspect project outputs without creating a directory.
pub(super) fn artifact_dir(root: &Path, folder: &str, create: bool) -> Result<PathBuf> {
    let mut dir = root.to_owned();
    for part in [".rustv", folder] {
        dir.push(part);
        if create {
            if let Err(e) = fs::create_dir(&dir) {
                if !dir.symlink_metadata().is_ok_and(|m| m.is_dir()) {
                    return Err(format!("cannot use {}: {e}", dir.display()));
                }
            }
        } else {
            match dir.symlink_metadata() {
                Ok(meta) if meta.is_dir() => (),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
                _ => return Err(format!("expected a directory at {}", dir.display())),
            }
        }
    }
    Ok(dir)
}

pub(super) fn describe(args: &[OsString]) -> Result<()> {
    if Group::requested(args) {
        for project in Group::load(args)?.projects {
            describe_project(&project);
        }
    } else {
        describe_project(&resolve(args)?.ok_or("usage: rustv sources [PROJECT]")?);
    }
    Ok(())
}

#[cfg(rv_scanner)]
fn describe_project(project: &Project) {
    super::scanner::rv_project_listing(
        project.name.clone(), project.files.len() as u64, project.owned as u64,
        |i| project.files[i as usize] == project.entry,
        |i| project.files[i as usize].display().to_string(),
        |line| println!("{line}"),
    );
}

#[cfg(not(rv_scanner))]
fn describe_project(project: &Project) {
    println!("{}", project.name);
    for (index, file) in project.files.iter().enumerate() {
        let kind = if *file == project.entry {
            "entry"
        } else if index < project.owned {
            "source"
        } else {
            "dependency"
        };
        println!("{kind} {}", file.display());
    }
}

#[cfg(rv_scanner)]
fn select(args: &[OsString], building: bool) -> Result<Option<(Project, usize)>> {
    let flags = super::launch::option_words(args);
    let Some(plan) = super::scanner::rv_project_inputs(flags, building, |i| {
        let path = Path::new(&args[i as usize]);
        path.is_dir() || path.file_name().is_some_and(|s| s == MANIFEST)
    })? else {
        return Ok(None);
    };
    let project = match plan.p_location {
        Some(i) => Project::load(Path::new(&args[i as usize]))?,
        None => Project::load(&current()?)?,
    };
    if plan.p_locked {
        super::lockfile::verify(&project)?;
    }
    Ok(Some((project, plan.p_end as usize)))
}

#[cfg(rv_scanner)]
pub(super) fn resolve(args: &[OsString]) -> Result<Option<Project>> {
    Ok(select(args, false)?.map(|(project, _)| project))
}

#[cfg(not(rv_scanner))]
pub(super) fn resolve(args: &[OsString]) -> Result<Option<Project>> {
    if let Some(i) = args.iter().position(|a| a == "--locked") {
        let mut rest = args.to_vec();
        rest.remove(i);
        if rest.iter().any(|a| a == "--locked") {
            return Err("duplicate --locked".into());
        }
        let project =
            resolve(&rest)?.ok_or("--locked requires a project directory or RustV.toml")?;
        super::lockfile::verify(&project)?;
        return Ok(Some(project));
    }
    match args {
        [] => Project::load(&current()?).map(Some),
        [file]
            if Path::new(file).is_dir()
                || Path::new(file).file_name().is_some_and(|s| s == MANIFEST) =>
        {
            Project::load(Path::new(file)).map(Some)
        }
        _ => Ok(None),
    }
}

pub(super) fn expand(args: &mut Vec<OsString>, output: Option<&Path>) -> Result<Option<Project>> {
    if let Some(project) = resolve(args)? {
        if let Some(path) = output {
            project.protect(path)?;
        }
        *args = project
            .files
            .iter()
            .map(|file| file.as_os_str().to_owned())
            .collect();
        return Ok(Some(project));
    }
    Ok(None)
}

// Called after consuming build flags (including the portable target options).
pub(super) fn build(args: &mut Vec<OsString>) -> Result<Option<Project>> {
    #[cfg(rv_scanner)]
    let selected = select(&args[1..], true)?.map(|(p, end)| (p, end + 1));
    #[cfg(not(rv_scanner))]
    let selected = {
        let end = if args.len() >= 3 && args[args.len() - 2] == "-o" {
            args.len() - 2
        } else {
            args.len()
        };
        resolve(&args[1..end])?.map(|p| (p, end))
    };
    if let Some((project, end)) = selected {
        if end == args.len() {
            let output = project.out(std::env::consts::EXE_SUFFIX)?;
            println!("Building {}", output.display());
            args.extend(["-o".into(), output.into_os_string()]);
        }
        project.protect(Path::new(args.last().unwrap()))?;
        args.splice(
            1..end,
            project.files.iter().map(|file| file.as_os_str().to_owned()),
        );
        return Ok(Some(project));
    }
    Ok(None)
}
