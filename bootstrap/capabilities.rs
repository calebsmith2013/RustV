// SPDX-License-Identifier: GPL-3.0-only
//! One inventory for source diagnostics, SDK queries and editor help.
//! Plain source checks need neither this index nor an installed SDK.
use super::{json::quote, Result};
use std::collections::BTreeSet;
#[cfg(not(rv_scanner))]
use std::collections::BTreeMap;
#[cfg(rv_scanner)]
use super::scanner;
use std::ffi::OsString;
use std::sync::OnceLock;

const TARGETS: [&str; 5] = ["full", "portable", "sync", "web", "playground"];
#[cfg(not(rv_scanner))]
const LABELS: [&str; 5] = [
    "the full SDK",
    "the portable SDK",
    "a synchronous host",
    "compiled WebAssembly",
    "the playground",
];
pub(super) const USAGE: &str = "usage: rustv capabilities [--json] [NAME]\n       rustv check --fast --for installed|full|portable|sync|web|playground [PROJECT | SOURCE...]";

#[cfg(not(rv_scanner))]
#[derive(Clone, Copy)]
struct Rule {
    modes: &'static str,
    requirement: &'static str,
}

#[cfg(not(rv_scanner))]
type Inventory = BTreeMap<&'static str, BTreeMap<&'static str, Rule>>;

#[cfg(rv_scanner)]
fn inventory() -> scanner::rv_CapabilityIndex {
    static RULES: OnceLock<scanner::rv_CapabilityIndex> = OnceLock::new();
    RULES.get_or_init(|| scanner::rv_capability_index(
        include_str!("capabilities.api").into(), include_str!("standalone.api").into(),
    ).expect("invalid built-in capability table")).clone()
}

#[cfg(not(rv_scanner))]
fn inventory() -> &'static Inventory {
    static RULES: OnceLock<Inventory> = OnceLock::new();
    RULES.get_or_init(|| {
        let mut rules = Inventory::new();
        for line in include_str!("capabilities.api")
            .lines()
            .filter(|s| !s.starts_with('#'))
        {
            let mut row = line.split('\t');
            let kind = row.next().unwrap();
            let name = row.next().unwrap();
            let modes = row.next().unwrap();
            let requirement = row.next().unwrap();
            rules
                .entry(kind)
                .or_default()
                .insert(name, Rule { modes, requirement });
        }
        rules
    })
}

// Pack contents vary by target. Query the same standard module entries
// used by check --for portable with the chosen pack's optional components.
#[cfg(all(portable_sdk, rv_scanner))]
pub(super) fn portable_standard(name: &str, graphics: bool, http: bool) -> bool {
    scanner::rv_capability_lookup(inventory(), false, "std".into(), name.into())
        .is_some_and(|rule| scanner::rv_target_access(
            rule.p_modes, 1, rule.p_requirement.clone(), graphics, true,
            rule.p_requirement != "http" || http,
        ).is_empty())
}

#[cfg(not(rv_scanner))]
fn access(rule: Rule, target: Target, installed: bool) -> String {
    let modes = rule.modes.as_bytes();
    if modes.len() != TARGETS.len() || target.column >= TARGETS.len() {
        return "host".into();
    }
    if modes[target.column] == b'-' {
        return (if modes[1] != b'-' {
            "portable"
        } else if modes[0] != b'-' {
            "full"
        } else {
            "host"
        })
        .into();
    }
    if target.column < 2 {
        match rule.requirement {
            "lantern" if !target.lantern => return "lantern".into(),
            "lantern" | "graphics" if !target.graphics => return "graphics".into(),
            "package" | "http" if !installed => return rule.requirement.into(),
            _ => {}
        }
    }
    String::new()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Target {
    column: usize,
    graphics: bool,
    lantern: bool,
    http: bool,
    installed: bool,
    command: Option<&'static BTreeSet<String>>,
    bundle: bool,
}

// Keep one manifest per compiler process. A missing kit marker is the
// normal full installation. Propagate other read failures to the caller.
pub(super) fn command_modules() -> Result<Option<&'static BTreeSet<String>>> {
    static MODULES: OnceLock<Result<Option<BTreeSet<String>>>> = OnceLock::new();
    MODULES.get_or_init(|| {
        let file = super::driver_path()?.with_file_name("standalone.modules");
        match std::fs::read_to_string(file) {
            Ok(list) => Ok(Some(list.lines().map(str::to_owned).collect())),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(format!("cannot read standalone.modules: {error}")),
        }
    }).as_ref().map(Option::as_ref).map_err(Clone::clone)
}

impl Target {
    #[cfg(not(portable_sdk))]
    pub(super) fn command_build() -> Result<Option<Self>> {
        if command_modules()?.is_none() { return Ok(None); }
        Self::named("installed").map(Some)
    }

    pub(super) fn named(name: &str) -> Result<Self> {
        if name == "installed" {
            let exe = super::driver_path()?;
            let kit = exe.parent().ok_or("missing compiler directory")?;
            #[cfg(portable_sdk)]
            let graphics = !super::targets::headless()?;
            #[cfg(not(portable_sdk))]
            let graphics = true;
            let command = command_modules()?;
            let lantern = super::lantern_target(kit, "lantern-engine")
                .join("librustv_visual.rlib").is_file()
                && (command.is_none() || kit.join("librustv_lantern.rlib").is_file());
            return Ok(Self {
                column: usize::from(cfg!(portable_sdk)),
                graphics,
                installed: true,
                command,
                bundle: false,
                http: !cfg!(portable_sdk) || kit.join("components/http/librustv_http.rlib").is_file(),
                lantern,
            });
        }
        let column = TARGETS
            .iter()
            .position(|&s| s == name)
            .ok_or_else(|| format!("unknown check target {name:?}\n{USAGE}"))?;
        Ok(Self {
            column,
            graphics: true,
            lantern: column == 0,
            http: column == 0,
            installed: false,
            command: None,
            bundle: false,
        })
    }

    #[cfg(portable_sdk)]
    pub(super) fn portable_build() -> Self {
        Self {
            column: 1,
            graphics: true,
            lantern: true,
            http: super::targets::http_installed(),
            installed: false,
            command: None,
            bundle: false,
        }
    }

    // The language server accepts the same target pair without applying
    // the other check flags to its transport arguments.
    #[cfg(all(rv_scanner, not(target_arch = "wasm32")))]
    pub(super) fn take(args: &mut Vec<OsString>) -> Result<Option<Self>> {
        use super::{launch, scanner};
        let indices = scanner::RvList::from_vec((0..args.len() as u64).collect());
        let mut target = None;
        let (keep, _) = scanner::rv__check_for(
            launch::option_words(args), indices, USAGE.into(), |i| {
                target = Some(Self::named(args[i as usize].to_str().ok_or(USAGE)?)?);
                Ok(())
            },
        )?;
        *args = keep.as_slice().iter().map(|&i| std::mem::take(&mut args[i as usize])).collect();
        Ok(target)
    }

    #[cfg(not(rv_scanner))]
    pub(super) fn take(args: &mut Vec<OsString>) -> Result<Option<Self>> {
        let Some(i) = args.iter().position(|s| s == "--for") else {
            return Ok(None);
        };
        args.remove(i);
        let value = args.get(i).and_then(|s| s.to_str()).ok_or(USAGE)?;
        let selected = Self::named(value)?;
        args.remove(i);
        if args.iter().any(|s| s == "--for") {
            return Err(USAGE.into());
        }
        Ok(Some(selected))
    }

    pub(super) fn name(self) -> &'static str {
        if self.installed { "installed" } else { TARGETS[self.column] }
    }

    pub(super) fn for_bundle(self) -> Self {
        Self { bundle: true, ..self }
    }

    pub(super) fn sync(self) -> bool {
        self.column == 2
    }

    // Service kits ship the TLS and credential providers together.
    pub(super) fn services(self) -> bool {
        self.command.is_some_and(|modules| modules.contains("crypto"))
    }

    // The developer build installs Git and Git LFS as one pair.
    pub(super) fn repositories(self) -> bool {
        self.command.is_some_and(|modules| modules.contains("git") && modules.contains("lfs"))
    }

    #[cfg(rv_scanner)]
    fn profile(self) -> scanner::rv_CapabilityHost {
        scanner::rv_CapabilityHost(
            self.column as u64, self.graphics, self.lantern, self.http,
            self.installed, self.command.is_some(), self.services(), self.bundle,
        )
    }

    #[cfg(not(rv_scanner))]
    fn issue(self, rule: Rule, kind: &str, name: &str) -> String {
        if let Some(modules) = self.command {
            let module = name.split('.').next().unwrap_or_default();
            let standard = inventory()["std"].contains_key(module);
            let package = rule.requirement == "package";
            let present = if package {
                inventory()["sdk"].contains_key(module) && has_package(module)
            } else if kind == "feature" && name == "sdk-packages" {
                inventory()["sdk"].keys().any(|item| has_package(item))
            } else {
                !standard || modules.contains(module)
            };
            // The Linux service kit provides all protected operations as one unit.
            let excluded = !self.services()
                && include_str!("standalone.api").lines().any(|item| item == name);
            let allowed = match kind {
                "feature" if name == "sdk-packages" => present,
                "feature" => !matches!(name, "cargo" | "host-functions"),
                "sdk" | "call" if package => !standard && present && !excluded && !name.starts_with("lantern."),
                "sdk" => false,
                "module" if name == "lantern" => !package && self.lantern,
                "std" | "call" => !package && !excluded && present && (self.lantern || module != "lantern"),
                _ => !package,
            };
            if !allowed { return "command".into(); }
            if package { return access(rule, self, true); }
        }
        let installed = match rule.requirement {
            "http" => self.http,
            "package" if self.installed => has_package(name.split('.').next().unwrap_or_default()),
            _ => true,
        };
        access(rule, self, installed)
    }

    #[cfg(rv_scanner)]
    pub(super) fn check(self, kind: &str, name: &str) -> Option<String> {
        scanner::rv_capability_check(
            inventory(), self.profile(), kind.into(), name.into(),
            |module| self.command.is_some_and(|set| set.contains(&module)), has_package,
        )
    }

    #[cfg(not(rv_scanner))]
    pub(super) fn check(self, kind: &str, name: &str) -> Option<String> {
        if self.bundle && kind == "call" && name == "sdk_path" {
            return Some("sdk_path() requires an installed SDK. Use fs.application_dir() for bundled assets.".into());
        }
        // A local SDK can include packages outside the public catalog.
        // Their imports still require a native host and an installed file.
        let rule = match inventory().get(kind)?.get(name) {
            Some(&rule) => rule,
            // Opaque provider types need the same source diagnostic as calls.
            None if self.command.is_some() && kind == "call"
                && include_str!("standalone.api").lines().any(|item| item == name) =>
                    Rule { modes: "F----", requirement: "-" },
            None if kind == "sdk" => Rule { requirement: "package", ..inventory()["feature"]["sdk-packages"] },
            None => return None,
        };
        let reason = self.issue(rule, kind, name);
        {
            if reason.is_empty() {
                return None;
            }
            let target = if reason == "command" { "the standalone SDK" } else { LABELS[self.column] };
            let label = if matches!(kind, "std" | "sdk") {
                format!("{kind} {name}")
            } else {
                name.to_owned()
            };
            let hint = match reason.as_str() {
                "command" => "Use the full RustV SDK. Run make compiler and use build/rustv.",
                "portable" => "Build a native application with `rustv build` in a portable or full SDK.",
                "full" => "Use `rustv build` with the full SDK.",
                "http" => "Run `rustv sdk add http` in a matching portable kit or use the full SDK.",
                "graphics" => "Use a graphics-enabled SDK. This is a headless SDK.",
                "lantern" => "Install the Lantern SDK with `rustv sdk add lantern` in a matching portable kit, or use the HTML playground.",
                "package" => "Choose an SDK that includes this package. Check `rustv doctor`.",
                _ => "Use `rustv emit-sync` with a matching host.",
            };
            let modules = if self.column == 3 && (matches!(kind, "std" | "sdk") || name == "cargo") {
                " List web standard modules with `rustv --modules --web`."
            } else {
                ""
            };
            Some(format!("{label} is unavailable in {target}\n  = {hint}{modules}"))
        }
    }
}

#[cfg(rv_scanner)]
fn has_package(name: String) -> bool {
    let Ok(driver) = super::driver_path() else { return false };
    let Some(root) = driver.parent() else { return false };
    scanner::rv_capability_package(name, |path| root.join(path).is_file(), |file| {
        #[cfg(portable_sdk)]
        if let Ok(packs) = super::targets::installed(root) {
            return !packs.is_empty() && packs.iter().all(|(_, folder)| folder.join(&file).is_file());
        }
        let _ = file;
        false
    })
}

#[cfg(not(rv_scanner))]
fn has_package(name: &str) -> bool {
    let Ok(driver) = super::driver_path() else {
        return false;
    };
    let Some(root) = driver.parent() else {
        return false;
    };
    let file = format!("packages/lib{name}.rlib");
    if root.join(&file).is_file() {
        // Standalone packages share one unversioned SQLite adapter. A
        // partial move cannot link either package without this archive.
        if matches!(name, "sqlite" | "sqlite_store") && root.join("standalone.modules").is_file() {
            return root.join("stdlib-deps/librustv_sqlite.rlib").is_file();
        }
        return true;
    }
    #[cfg(portable_sdk)]
    if let Ok(packs) = super::targets::installed(root) {
        return !packs.is_empty() && packs.iter().all(|(_, folder)| folder.join(&file).is_file());
    }
    false
}

#[cfg(not(rv_scanner))]
fn supports(rule: Rule) -> impl Iterator<Item = &'static str> {
    TARGETS
        .into_iter()
        .zip(rule.modes.bytes())
        .filter_map(|(name, byte)| (byte != b'-').then_some(name))
}

pub(super) fn describe(name: &str) -> Option<String> {
    #[cfg(rv_scanner)]
    {
        let rule = scanner::rv_capability_lookup(inventory(), false, "call".into(), name.into())?;
        Some(scanner::rv_capability_description(rule.p_modes, rule.p_requirement))
    }
    #[cfg(not(rv_scanner))]
    {
        let rule = *inventory().get("call")?.get(name)?;
        let mut text = format!("Targets include {}", supports(rule).collect::<Vec<_>>().join(", "));
        if rule.requirement != "-" {
            text.push_str(&format!("\nRequires {} support", rule.requirement));
        }
        Some(text)
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn run(args: &[OsString]) -> Result<()> {
    let mut args = args.to_vec();
    let json = super::watch::take(&mut args, "--json");
    let query = match args.as_slice() {
        [] => None,
        [one] => Some(one.to_str().filter(|s| !s.starts_with('-')).ok_or(USAGE)?),
        _ => return Err(USAGE.into()),
    };
    let selected = Target::named("installed")?;
    #[cfg(rv_scanner)]
    let body = scanner::rv_capability_report(
        inventory(), selected.profile(), json, query.map(str::to_owned), TARGETS[selected.column].into(),
        |module| selected.command.is_some_and(|set| set.contains(&module)), has_package,
        |value| quote(&value),
    )?;
    #[cfg(not(rv_scanner))]
    let body = seed_report(selected, query, json)?;
    super::write_info(body)
}

#[cfg(all(not(rv_scanner), not(target_arch = "wasm32")))]
fn seed_report(selected: Target, query: Option<&str>, json: bool) -> Result<String> {
    let mut rows = Vec::new();
    for (kind, table) in inventory() {
        for (&name, &rule) in table {
            if query.is_some_and(|q| q != name) {
                continue;
            }
            {
                let ok = selected.issue(rule, kind, name).is_empty();
                if json {
                    let modes = supports(rule).map(quote).collect::<Vec<_>>().join(",");
                    let condition = if rule.requirement == "-" {
                        "null".into()
                    } else {
                        quote(rule.requirement)
                    };
                    rows.push(format!(
                        r#"{{"kind":{},"name":{},"targets":[{}],"requires":{},"installed":{}}}"#,
                        quote(kind),
                        quote(name),
                        modes,
                        condition,
                        ok
                    ));
                } else {
                    let available = supports(rule).collect::<Vec<_>>().join(", ");
                    let note = selected
                        .check(kind, name)
                        .map(|s| format!("\n  {s}"))
                        .unwrap_or_default();
                    rows.push(format!("{kind} {name}  {available}{note}"));
                }
            }
        }
    }
    if rows.is_empty() {
        return Err(format!("unknown capability {}", query.unwrap_or_default()));
    }
    let body = if json {
        format!(
            r#"{{"profile":{},"entries":[{}]}}"#,
            quote(if selected.command.is_some() { "standalone" } else { TARGETS[selected.column] }),
            rows.join(",")
        )
    } else {
        rows.join("\n")
    };
    Ok(body)
}
