// SPDX-License-Identifier: GPL-3.0-only
//! A compiler can create application and game projects offline, even without
//! the manual or example sources installed beside it.
use super::super::json;
#[cfg(not(rv_scanner))]
use super::super::spelling;
#[cfg(rv_scanner)]
use super::super::scanner::{self, RvList};
use super::Result;
use std::ffi::OsStr;
use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

type File = (&'static str, &'static [u8]);

pub(super) struct Starter {
    name: &'static str,
    title: &'static str,
    description: &'static str,
    source: &'static [u8],
    demo: Option<&'static [u8]>,
    test: Option<File>,
    files: &'static [File],
}

const fn game(
    name: &'static str,
    title: &'static str,
    description: &'static str,
    source: &'static [u8],
) -> Starter {
    Starter {
        name,
        title,
        description,
        source,
        demo: None,
        test: None,
        files: &[],
    }
}

#[rustfmt::skip]
const STARTERS: &[Starter] = &[
    game("glow", "Paper Lantern (default)", "float a light with keys or a pointer", include_bytes!("../docs/tutorials/glow.rv")),
    game("sketch", "Star Spiral", "draw a spiral in one callback", include_bytes!("../docs/tutorials/stars.rv"))
        .test("stars_test.rv", include_bytes!("starter_tests/stars_test.rv")),
    game("sprite", "Butterfly", "animate two pixel art poses", include_bytes!("../docs/tutorials/flutter.rv"))
        .test("wings_test.rv", include_bytes!("starter_tests/wings_test.rv")),
    game("music", "Pocket Bells", "play a pocket instrument", include_bytes!("../docs/tutorials/bells.rv"))
        .test("chime_test.rv", include_bytes!("starter_tests/chime_test.rv")),
    game("garden", "Moon Garden", "compose an eight-beat loop", include_bytes!("../docs/tutorials/garden.rv"))
        .test("chords_test.rv", include_bytes!("starter_tests/chords_test.rv")),
    game("tea", "Tea Break", "brew three cups and pause on focus loss", include_bytes!("../docs/tutorials/tea.rv"))
        .test("brewing_test.rv", include_bytes!("starter_tests/brewing_test.rv"))
        .demo(include_bytes!("../docs/tutorials/tea.json")),
    game("loop", "Loop Lab", "trim, loop and save a sound", include_bytes!("../docs/tutorials/loop_lab.rv"))
        .test("beats_test.rv", include_bytes!("starter_tests/beats_test.rv"))
        .demo(include_bytes!("../docs/tutorials/loop_lab.json")),
    game("ferry", "Star Ferry", "load an image, sound and greeting", include_bytes!("../docs/tutorials/ferry.rv"))
        .test("boat_test.rv", include_bytes!("starter_tests/boat_test.rv"))
        .files(&[
            ("ferry/boat.png", include_bytes!("../docs/tutorials/ferry/boat.png")),
            ("ferry/horn.wav", include_bytes!("../docs/tutorials/ferry/horn.wav")),
            ("ferry/greeting.txt", include_bytes!("../docs/tutorials/ferry/greeting.txt")),
        ]),
    game("aurora", "Aurora Post", "restore a sunset postcard", include_bytes!("../docs/tutorials/aurora_post.rv"))
        .test("strips_test.rv", include_bytes!("starter_tests/strips_test.rv"))
        .files(&[("post/aurora.bmp", include_bytes!("../docs/tutorials/post/aurora.bmp"))])
        .demo(include_bytes!("../docs/tutorials/aurora_post.json")),
    game("stack", "Pancake Club", "stack pancakes with one button", include_bytes!("../examples/lantern/stack.rv"))
        .test("glide_test.rv", include_bytes!("starter_tests/glide_test.rv"))
        .demo(include_bytes!("../examples/lantern/stack.json")),
    game("honey", "Honey Trail", "guide a bee through three puzzles", include_bytes!("../examples/lantern/honey.rv"))
        .test("trail_test.rv", include_bytes!("starter_tests/trail_test.rv"))
        .demo(include_bytes!("../examples/lantern/honey.json")),
    game("jelly", "Jelly Jam", "tune a choir of jellyfish", include_bytes!("../examples/lantern/jelly.rv"))
        .test("choir_test.rv", include_bytes!("starter_tests/choir_test.rv"))
        .demo(include_bytes!("../examples/lantern/jelly.json")),
    game("terrarium", "Tiny Terrarium", "draw cells and watch them grow", include_bytes!("../examples/lantern/terrarium.rv"))
        .test("growth_test.rv", include_bytes!("starter_tests/growth_test.rv"))
        .demo(include_bytes!("../examples/lantern/terrarium.json")),
    game("peaks", "Pocket Peaks", "generate a mountain postcard", include_bytes!("../examples/lantern/peaks.rv"))
        .test("palette_test.rv", include_bytes!("starter_tests/palette_test.rv"))
        .demo(include_bytes!("../examples/lantern/peaks.json")),
    game("parade", "Sky Parade", "paint the sky with sparks", include_bytes!("../examples/lantern/parade.rv"))
        .test("postcard_test.rv", include_bytes!("starter_tests/postcard_test.rv"))
        .demo(include_bytes!("../examples/lantern/parade.json")),
    game("lily", "Lily Lights", "hop across lily pads", include_bytes!("../examples/lantern/lily.rv"))
        .test("landing_test.rv", include_bytes!("starter_tests/landing_test.rv"))
        .demo(include_bytes!("../examples/lantern/lily.json")),
    game("lens", "Moon Lens", "drag and zoom a telescope", include_bytes!("../examples/lantern/lens.rv"))
        .test("camera_test.rv", include_bytes!("starter_tests/camera_test.rv"))
        .demo(include_bytes!("../examples/lantern/lens.json")),
    game("cove", "Firefly Cove", "light a lighthouse with five sparks", include_bytes!("../examples/lantern/firefly_cove.rv"))
        .test("return_test.rv", include_bytes!("starter_tests/return_test.rv"))
        .demo(include_bytes!("../examples/lantern/cove.json")),
    game("sunskip", "Sunskip", "jump through five rings", include_bytes!("../examples/lantern/sunskip.rv"))
        .test("controls_test.rv", include_bytes!("starter_tests/controls_test.rv"))
        .demo(include_bytes!("../examples/lantern/sunskip.json")),
    game("pearlight", "Pearlight", "catch pears in three moonlit groves", include_bytes!("../examples/lantern/pearlight.rv"))
        .test("harvest_test.rv", include_bytes!("starter_tests/harvest_test.rv"))
        .demo(include_bytes!("../examples/lantern/pearlight.json")),
    game("mail", "Air Mail", "plot a flight across three islands", include_bytes!("../examples/lantern/air_mail.rv"))
        .test("delivery_test.rv", include_bytes!("starter_tests/delivery_test.rv"))
        .demo(include_bytes!("../examples/lantern/air_mail.json")),
    game("night", "Night Line", "hop between cables to collect stars", include_bytes!("../docs/tutorials/night_line.rv"))
        .test("cables_test.rv", include_bytes!("starter_tests/cables_test.rv"))
        .demo(include_bytes!("../docs/tutorials/night_line.json")),
    game("carp", "Sky Carp", "raise the wind on three flying carp", include_bytes!("../docs/tutorials/sky_carp.rv"))
        .test("mesh_test.rv", include_bytes!("starter_tests/mesh_test.rv"))
        .demo(include_bytes!("../docs/tutorials/sky_carp.json")),
    game("rose", "Rose Window", "turn a stained-glass flower", include_bytes!("../docs/tutorials/rose.rv"))
        .test("petals_test.rv", include_bytes!("starter_tests/petals_test.rv"))
        .demo(include_bytes!("../docs/tutorials/rose.json")),
    game("kingfisher", "Kingfisher Pond", "recolor a pixel bird", include_bytes!("../docs/tutorials/kingfisher.rv"))
        .test("bird_test.rv", include_bytes!("starter_tests/bird_test.rv")),
];

/// Editors query the same templates as the CLI, including optional files.
#[cfg(rv_scanner)]
pub(super) fn catalog(json: bool) -> Result<()> {
    let items = STARTERS.iter().map(|s| scanner::rv_ProjectStarter(
        s.name.into(), s.title.into(), s.description.into(), s.demo.is_some(),
        RvList::new(s.tests().map(|(name, _)| name.to_owned()).collect()),
    )).collect();
    super::super::write_info(scanner::rv_starter_catalog(
        RvList::new(items), json, |s| json::quote(&s),
    ))
}

#[cfg(not(rv_scanner))]
pub(super) fn catalog(json: bool) -> Result<()> {
    super::super::write_info(if json { list_json() } else { list() })
}

#[cfg(not(rv_scanner))]
fn list_json() -> String {
    let entries = STARTERS
        .iter()
        .map(|starter| {
            let tests = starter
                .tests()
                .map(|(name, _)| json::quote(name))
                .collect::<Vec<_>>();
            format!(
                r#"{{"name":{},"title":{},"description":{},"demo":{},"tests":[{}]}}"#,
                json::quote(starter.name),
                json::quote(starter.title),
                json::quote(starter.description),
                starter.demo.is_some(),
                tests.join(",")
            )
        })
        .collect::<Vec<_>>();
    format!("[{}]", entries.join(","))
}

#[cfg(not(rv_scanner))]
fn list() -> String {
    let mut lines = Vec::new();
    for starter in STARTERS {
        let tag = if starter.demo.is_some() {
            " [demo]"
        } else {
            ""
        };
        lines.push(format!(
            "  {:10} {} · {}{tag}",
            starter.name, starter.title, starter.description
        ));
    }
    lines.push("Start with rustv1 new --lantern --template sketch my-stars".into());
    lines.push("For projects marked [demo], add --with-demo to include demo.json.".into());
    lines.push("Add --with-tests for sample cases. Run rustv test or rustv play --tests in the project.".into());
    lines.join("\n")
}

#[cfg(not(rv_scanner))]
fn template_id(id: &str) -> &str {
    match id {
        "stars" => "sketch",
        "flutter" => "sprite",
        "bells" => "music",
        _ => id,
    }
}

// Use the same controls text as the manual. Match the bytes we compiled,
// never a filename or another file in the project. Edits opt out.
pub(crate) fn controls(source: &str) -> Option<String> {
    let starter = STARTERS.iter().find(|s| s.source == source.as_bytes())?;
    let lessons = json::parse(include_bytes!("../docs/tutorials/lessons.json")).ok()?;
    #[cfg(rv_scanner)]
    { scanner::rv_starter_controls(starter.name.into(), lessons) }
    #[cfg(not(rv_scanner))]
    {
        let lesson = lessons.list().ok()?.iter().find(|lesson| {
            lesson.field("id").and_then(|v| v.text()).map(template_id) == Ok(starter.name)
        })?;
        Some(lesson.field("controls").ok()?.text().ok()?.to_owned())
    }
}

#[cfg(rv_scanner)]
pub(super) fn find(name: &OsStr) -> Result<&'static Starter> {
    let names = RvList::new(STARTERS.iter().map(|s| s.name.to_owned()).collect());
    let slot = scanner::rv_starter_index(name.to_str().unwrap_or("").into(), format!("{name:?}"), names)?;
    Ok(&STARTERS[slot as usize])
}

#[cfg(not(rv_scanner))]
pub(super) fn find(name: &OsStr) -> Result<&'static Starter> {
    let id = template_id(name.to_str().unwrap_or(""));
    STARTERS.iter().find(|s| s.name == id).ok_or_else(|| {
        let mut message =
            format!("unknown Lantern template {name:?}. Run rustv1 new --lantern --list");
        if let Some(hint) = spelling::closest(id, STARTERS.iter().map(|s| s.name)) {
            message.push_str(&format!("\n  = did you mean `{hint}`?"));
        }
        message
    })
}

impl Starter {
    const fn demo(mut self, data: &'static [u8]) -> Self {
        self.demo = Some(data);
        self
    }

    const fn test(mut self, name: &'static str, source: &'static [u8]) -> Self {
        self.test = Some((name, source));
        self
    }

    const fn files(mut self, files: &'static [File]) -> Self {
        self.files = files;
        self
    }

    fn tests(&self) -> impl Iterator<Item = File> {
        std::iter::once(("flight_test.rv", super::FLIGHT_TEST)).chain(self.test)
    }

    #[cfg(rv_scanner)]
    pub(super) fn create(&self, root: &Path, with_demo: bool, with_tests: bool) -> Result<()> {
        let file = |(name, body): File| (name.to_owned(), body);
        let files = scanner::rv_starter_files(
            self.name.into(), self.source, RvList::new(self.files.iter().copied().map(file).collect()),
            self.demo, RvList::new(self.tests().map(file).collect()), with_demo, with_tests,
        )?;
        create(root, files.as_slice().iter().map(|(name, body)| (name.as_str(), *body)).collect())
    }

    #[cfg(not(rv_scanner))]
    pub(super) fn create(&self, root: &Path, with_demo: bool, with_tests: bool) -> Result<()> {
        let mut files = self.files.to_vec();
        if with_demo {
            let demo = self.demo.ok_or_else(|| {
                format!(
                    "{} has no example recording. Omit --with-demo or choose a [demo] project from --list",
                    self.name
                )
            })?;
            files.push(("demo.json", demo));
        }
        if with_tests {
            files.extend(self.tests());
        }
        files.push(("main.rv", self.source));
        create(root, files)
    }
}

/// The seed and self-hosted compiler install the same RustV examples.
pub(super) fn application(key: &str) -> Option<(&'static [u8], &'static [u8])> {
    Some(match key {
        "--web" => (include_bytes!("../examples/web/harbor.rv"), include_bytes!("../examples/starters/web.md")),
        "--ui" => (include_bytes!("../examples/lantern/night_pass.rv"), include_bytes!("../examples/starters/ui.md")),
        "--ai" => (include_bytes!("../examples/shape_classifier.rv"), include_bytes!("../examples/starters/ai.md")),
        "--sqlite" => (include_bytes!("../examples/database/lending.rv"), include_bytes!("../examples/starters/sqlite.md")),
        "--iot" => (include_bytes!("../examples/iot/panel_meter.rv"), include_bytes!("../examples/starters/iot.md")),
        "--os" => (include_bytes!("../examples/os/boot_card.rv"), include_bytes!("../examples/starters/os.md")),
        "--arduino" => (include_bytes!("../examples/arduino/blink.rv"), include_bytes!("../examples/starters/arduino.md")),
        _ => return None,
    })
}

/// Keep the editor in its own source directory. Both applications use the
/// same form definition and event callback, and publish main.rv last.
pub(super) fn create_form(root: &Path, web: bool) -> Result<()> {
    let entry: &[u8] = if web {
        include_bytes!("../tools/form_studio/web.rv")
    } else {
        include_bytes!("../tools/form_studio/desktop.rv")
    };
    create(root, vec![
        ("layout.form", include_bytes!("../tools/form_studio/layout.form")),
        ("events.rv", include_bytes!("../tools/form_studio/events.rv")),
        ("designer/model.rv", include_bytes!("../tools/form_studio/designer/model.rv")),
        ("designer/properties.rv", include_bytes!("../tools/form_studio/designer/properties.rv")),
        ("designer/controls.rv", include_bytes!("../tools/form_studio/designer/controls.rv")),
        ("designer/paint.rv", include_bytes!("../tools/form_studio/designer/paint.rv")),
        ("designer/main.rv", include_bytes!("../tools/form_studio/designer/main.rv")),
        ("main.rv", entry),
    ])
}

pub(super) fn create(root: &Path, files: Vec<(&str, &[u8])>) -> Result<()> {
    // Publish the entry point last. On a collision remove only files
    // and empty asset directories created during this attempt.
    fs::create_dir_all(root).map_err(|e| format!("cannot create {}: {e}", root.display()))?;
    let name = super::super::workspace::default_name(root);
    let manifest = format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\n");
    let mut created = Vec::new();
    let mut folders = Vec::new();
    let defaults = std::iter::once(("RustV.toml", manifest.as_bytes()));
    // Leave a pre-existing ignore file alone. The editor ensures the rules
    // are present on first save, including for projects made by older SDKs.
    let ignore = root.join(".gitignore").symlink_metadata().err()
        .filter(|e| e.kind() == ErrorKind::NotFound)
        .map(|_| (".gitignore", b"/.env\n/.env.*\n!/.env.example\n".as_slice()));
    for (name, bytes) in defaults.chain(ignore).chain(files) {
        if let Err(error) = write(root, name, bytes, &mut created, &mut folders) {
            for path in created {
                let _ = fs::remove_file(path);
            }
            for dir in folders {
                let _ = fs::remove_dir(dir);
            }
            return Err(error);
        }
    }
    for path in created {
        println!("Created {}", path.display());
    }
    Ok(())
}

fn write(
    root: &Path,
    name: &str,
    bytes: &[u8],
    created: &mut Vec<PathBuf>,
    folders: &mut Vec<PathBuf>,
) -> Result<()> {
    // Built-in assets are one level deep. Never follow a pre-existing
    // link in the project to create files in a different directory.
    if let Some((folder, _)) = name.split_once('/') {
        let dir = root.join(folder);
        match fs::create_dir(&dir) {
            Ok(()) => folders.push(dir),
            Err(e)
                if e.kind() == ErrorKind::AlreadyExists
                    && dir.symlink_metadata().is_ok_and(|m| m.is_dir()) => {}
            Err(e) => return Err(format!("cannot create {}: {e}", dir.display())),
        }
    }
    let dest = root.join(name);
    let mut file = fs::File::create_new(&dest)
        .map_err(|e| format!("cannot create {}: {e}", dest.display()))?;
    created.push(dest.clone());
    file.write_all(bytes)
        .map_err(|e| format!("cannot write {}: {e}", dest.display()))
}
