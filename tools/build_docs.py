"""Build a self-contained static RustV manual, tutorials and playground."""
from collections import Counter
from pathlib import Path
import base64
import json
import re
import shlex
import shutil
import subprocess
import tempfile
from urllib.parse import unquote, urlsplit

from markdown_it import MarkdownIt
from markdown_it.token import Token

from docs_api import ROOT, collect, modules, target_profiles
import lesson_checks
from docs_guides import GROUPS, check_fields, guides, index_examples, type_links
from docs_licenses import write_notices
from docs_read import api_routes, example_output, write_reading_view
from sdk_packages import core_source
from web_player import template as player_template

DOCS = ROOT / "docs"
BUILD = ROOT / "build"
SECTIONS = {
    "Learn": [
        ("getting-started", "Getting started"),
        ("capabilities", "RustV, Rust and C"),
        ("principles", "Design principles"),
        ("language", "Language guide"),
        ("collections", "Working with collections"),
        ("sequences", "Read a station log"),
        ("playground", "Interactive tutorials"),
    ],
    "Build": [
        ("api", "API guides"),
        ("api-types", "API types and fields"),
        ("standard", "Standard SDK"),
        ("cli", "Command-line tools"),
        ("studio", "RustV Studio"),
        ("data", "Data processing"),
        ("learning", "Train an image classifier"),
        ("text-models", "Build text models"),
        ("databases", "Connect to databases"),
        ("sqlite", "SQLite snapshots"),
        ("local-http", "Loopback HTTP"),
        ("web-forms", "Build a local CSV dashboard"),
        ("toml", "TOML configuration"),
        ("identifiers", "Identifiers"),
        ("color", "Color and palettes"),
        ("qr", "QR codes and images"),
        ("lantern", "LanternEngine"),
        ("lantern-sketch", "Your first Lantern sketch"),
        ("lantern-assets", "Art and project files"),
        ("lantern-music", "Music with Lantern"),
        ("lantern-web", "Lantern for the web"),
        ("sdl", "RustV-SDL"),
        ("embedded", "Embedding RustV"),
        ("boards", "Arduino and firmware"),
        ("kernels", "Boot a RustV kernel"),
        ("native", "C and C++ libraries"),
        ("system", "System interfaces"),
        ("host-metrics", "Memory and CPU counters"),
        ("toolchain", "Native toolchain"),
        ("contract-tests", "Run contract tests"),
        ("portable-sdk", "Portable SDKs"),
        ("application-bundles", "Distribute a native application"),
        ("station-project", "Build and upgrade a station report"),
        ("rust-import", "Rust interoperability"),
        ("native-projects", "Porting a Cargo project"),
    ],
    "Explore": [
        ("ports", "Command-line recipes"),
        ("README", "Documentation build"),
    ],
}
PARTS = ["parser", "values", "trace", "runtime", "standard", "segments", "seq", "grid", "lantern", "font", "game", "replay", "json", "sdk", "worker"]
IDS = {key for entries in SECTIONS.values() for key, _ in entries}


def slug(text):
    return re.sub(r"[^\w\- ]", "", text.lower().strip()).replace(" ", "-")


def starter_commands(lesson):
    """One copyable example for the interactive and script-free editions."""
    name = lesson["id"]
    if not re.fullmatch(r"[a-z][a-z0-9_-]*", name):
        raise ValueError(f"invalid starter name {name!r}")
    folder = f"my-{name}"
    demo = " --with-demo" if "replay" in lesson else ""
    tape = f" --replay {folder}/demo.json" if demo else ""
    return (f"rustv1 new --lantern --template {name}{demo} {folder} &&\n"
            f"rustv1 web --playground{tape} {folder} -o {folder}/game.html")


def starter_tests(name):
    """Use the seed's own samples. Building the manual needs no native SDK."""
    with tempfile.TemporaryDirectory(prefix="rustv-guide-") as temporary:
        project = Path(temporary) / "game"
        subprocess.run([BUILD / "rustv0", "new", "--lantern", "--template", name,
                        "--with-tests", project], stdout=subprocess.DEVNULL, check=True)
        files = sorted(project.glob("*_test.rv"))
        if not files:
            raise ValueError(f"missing starter tests for {name}")
        return [[base64.b64encode(part).decode("ascii")
                 for part in (path.name.encode(), path.read_bytes())] for path in files]


class Manual:
    def __init__(self):
        self.sources = {}
        self.source_sections = {}
        self.links = []
        self.api_links = []
        self.play_links = []
        self.pages = {}
        self.chapters = {}
        self.guide_examples = {}
        self.renderer = MarkdownIt("commonmark", {"html": False}).enable("table")
        self.lessons = json.loads((DOCS / "tutorials/lessons.json").read_text())
        for lesson in self.lessons:
            path = self.local(ROOT / lesson["path"])
            lesson["source"] = path.read_text()
            if "checks" in lesson:
                lesson_checks.prepare(lesson)
            if "assets" in lesson:
                attached = []
                for name in lesson["assets"]:
                    asset = self.local(path.parent / name)
                    if (not asset.is_relative_to(path.parent) or asset.relative_to(path.parent).as_posix() != name
                            or name == "main.rv" or "\\" in name or ":" in name or asset.stat().st_size > 131072):
                        raise ValueError(f"invalid lesson file {name}")
                    attached.append([base64.b64encode(part).decode("ascii")
                                     for part in (name.encode(), asset.read_bytes())])
                lesson["files"] = attached
            if "replay" in lesson:
                replay = self.local(ROOT / lesson["replay"])
                lesson["exampleReplay"] = replay.read_text()
                json.loads(lesson["exampleReplay"])
                self.sources[lesson["replay"]] = lesson["exampleReplay"]
            if "gallery" in lesson:
                lesson["starterCommands"] = starter_commands(lesson)
                lesson["starterTests"] = starter_tests(lesson["id"])
            if len(lesson["source"].encode()) > 32768:
                raise ValueError("lesson exceeds playground limit")
        ids = [entry["id"] for entry in self.lessons]
        if len(ids) != len(set(ids)):
            raise ValueError("duplicate lesson ID")
        self.lesson_sources = {}
        for lesson in self.lessons:
            self.lesson_sources.setdefault(lesson["source"].strip(), lesson["id"])
        listed = set(re.findall(r"\(index.html#play/([a-z0-9-]+)\)", (DOCS / "playground.md").read_text()))
        missing = set(ids) - listed
        if missing:
            raise ValueError(f"add the following lessons to the playground guide: {sorted(missing)}")

    @staticmethod
    def local(path):
        path = path.resolve(strict=True)
        name = path.relative_to(ROOT)
        if name.as_posix() in {"RUNTIME-EXCEPTION.md", "CREDITS.md"}:
            return path
        if name.parts[0] not in {"bootstrap", "tools", "native", "stdlib", "compiler", "docs",
                                 "examples", "core", "tests", "playground", "web"}:
            raise ValueError(f"unexpected source link {path}")
        if "private" in name.parts or any(part.startswith(".") for part in name.parts):
            raise ValueError(f"private source link {path}")
        return path

    def destination(self, url, current):
        parts = urlsplit(url)
        if parts.scheme in {"http", "https", "mailto"}:
            return url
        if parts.scheme or parts.netloc or parts.path.startswith("/"):
            raise ValueError(f"unexpected link {url}")
        path = self.local(DOCS / Path(current).parent / unquote(parts.path)) if parts.path else DOCS / (current + ".md")
        if path == DOCS / "index.html" and parts.fragment == "gallery":
            return "#gallery"
        if path == DOCS / "index.html" and parts.fragment.startswith("play/"):
            key, query, tool = parts.fragment[5:].partition("?")
            if query and tool not in {"tool=tiles", "tool=sprites", "tool=tune", "tool=melody"}:
                raise ValueError(f"unknown playground tool in {url}")
            self.play_links.append((key, current))
            return "#" + parts.fragment
        if path == DOCS / "index.html" and (parts.fragment == "api" or parts.fragment.startswith("api/")):
            self.api_links.append((parts.fragment, current))
            return "#" + parts.fragment
        if path.parent == DOCS / "api" and path.suffix == ".md":
            route = "api/" + path.stem + ("/" + parts.fragment if parts.fragment else "")
            self.api_links.append((route, current))
            return "#" + route
        if path.parent == DOCS and path.suffix == ".md":
            anchor = unquote(parts.fragment)
            self.links.append((path.stem, anchor, current))
            return "#guide/" + path.stem + ("/" + anchor if anchor else "")
        if path.parent == DOCS / "assets":
            return path.relative_to(DOCS).as_posix()
        if path.is_dir():
            path = self.local(path / ("README.md" if (path / "README.md").exists() else "Cargo.toml"))
        # Keep exceptions for plain text and tabular files specific to
        # the public documents linked by the guides.
        public_files = {ROOT / "tools/test_lab/checks.tsv", ROOT / "stdlib/aws_lc_driver/NOTICE.txt"}
        if path not in public_files and path.suffix not in {
                ".md", ".toml", ".lock", ".rs", ".rv", ".rvp", ".py", ".patch",
                ".sh", ".js", ".json", ".c", ".cmake"}:
            raise ValueError(f"unexpected source file {path}")
        key = path.relative_to(ROOT).as_posix()
        self.sources[key] = path.read_text()
        return "#source/" + key

    def guide_example(self, token, key, section):
        # A stable ID keeps playground bookmarks valid when sections move.
        match = re.fullmatch(r"rustv playground id=([a-z0-9-]+)(?: assets=([a-z0-9-]+))?(?: args=(.+))?", token.info)
        if not match or not section:
            raise ValueError(f"invalid example header in {key}: {token.info}")
        ident = "guide-" + match[1]
        if ident in self.guide_examples or any(item["id"] == ident for item in self.lessons):
            raise ValueError(f"duplicate example ID {ident}")
        if len(token.content.encode()) > 32768:
            raise ValueError(f"example exceeds playground limit: {ident}")
        args = shlex.split(match[3] or "")
        if len(args) > 256 or len(" ".join(args).encode("utf-16-le")) > 2 * 32768:
            raise ValueError(f"arguments exceed playground limit: {ident}")
        files = []
        if match[2]:
            files = next((item.get("files") for item in self.lessons if item["id"] == match[2]), None)
            if not files:
                raise ValueError(f"unknown project files for {ident}")
        token.attrSet("data-example", ident)
        self.guide_examples[ident] = {
            "id": ident, "title": section["title"], "source": token.content, "files": files,
            "chapter": key, "back": f'#guide/{key}/{section["anchor"]}',
            "args": args,
        }

    def page(self, key, label, group):
        source = (DOCS / (key + ".md")).read_text()
        tokens = self.renderer.parse(source)
        # A matching code block supplies the Run link beside each introduction.
        lesson_id = {"getting-started": "hello", "language": "sign"}.get(key)
        if lesson_id:
            expected = next(item["source"] for item in self.lessons if item["id"] == lesson_id)
            if not any(t.type == "fence" and t.info == "rustv"
                       and t.content.strip() == expected.strip() for t in tokens):
                raise ValueError(f"Keep the {lesson_id} example in {key}.md in sync with its lesson")
        sections, seen, headings = [], Counter(), []
        notes = []
        for i, token in enumerate(tokens):
            if token.type == "heading_open":
                title = tokens[i + 1].content.replace("`", "")
                base = slug(title)
                anchor = base if not seen[base] else f"{base}-{seen[base]}"
                seen[base] += 1
                token.attrSet("id", anchor)
                headings.append({"title": title, "anchor": anchor, "depth": int(token.tag[1])})
                sections.append({"anchor": anchor, "title": title, "text": ""})
            if token.type == "fence" and token.info.startswith("rustv playground"):
                self.guide_example(token, key, sections[-1] if sections else None)
                example = self.guide_examples[token.attrGet("data-example")]
                following = i + 1
                # Use the API guide convention for printed stdout. Keep the
                # plain text in the manual so tests can check it verbatim.
                if i + 1 < len(tokens) and tokens[i + 1].type == "fence" and tokens[i + 1].info == "text":
                    output = tokens[i + 1].content
                    example["output"] = output
                    tokens[i + 1] = Token("html_block", "", 0, content=example_output(output))
                    following += 1
                notes.append((example, i, following))
            elif token.type == "fence" and token.info == "rustv":
                # Link exact lesson copies in both editions. Partial snippets
                # must never offer to run a different, longer program.
                if lesson := self.lesson_sources.get(token.content.strip()):
                    token.attrSet("data-example", lesson)
            if token.type != "inline":
                continue
            if sections and tokens[i - 1].type != "heading_open":
                # Index visible prose, keeping code names without Markdown
                # punctuation or the destinations hidden behind links.
                sections[-1]["text"] += "".join(
                    " " if child.type in ("softbreak", "hardbreak") else child.content
                    for child in token.children or []
                ) + " "
            for child in token.children or []:
                if child.type in ("link_open", "image"):
                    attr = "href" if child.type == "link_open" else "src"
                    url = child.attrGet(attr)
                    target = self.destination(url, key)
                    child.attrSet(attr, target)
                    if target.startswith("#source/") and sections:
                        self.source_sections.setdefault(target[8:], {"key": key, "anchor": sections[-1]["anchor"]})
                    if url.startswith("https://"):
                        child.attrSet("rel", "noreferrer")
        if not headings or headings[0]["depth"] != 1:
            raise ValueError(f"missing page title in {key}")
        # Keep the setup and follow-up with the editable program. Render
        # only adjacent paragraphs after both sets of links are resolved.
        for example, start, end in notes:
            for field, position in (("intro", start - 3), ("after", end)):
                paragraph = tokens[position:position + 3]
                if (position >= 0 and paragraph and paragraph[0].level == 0 and
                        [t.type for t in paragraph] == ["paragraph_open", "inline", "paragraph_close"]):
                    example[field] = self.renderer.renderer.render(paragraph, self.renderer.options, {})
        content = self.renderer.renderer.render(tokens, self.renderer.options, {})
        self.chapters[key] = tokens
        self.pages[key] = {"label": label, "group": group, "html": content, "headings": headings, "sections": sections}

    def build(self):
        loose = {file.stem for file in DOCS.glob("*.md")} - IDS
        if loose:
            raise ValueError(f"add guides to SECTIONS: {sorted(loose)}")
        records = {}
        api = collect(records=records)
        self.api_guides = guides(api, self)
        self.api_routes = api_routes(self.api_guides)
        assets = {lesson["id"] for lesson in self.lessons if lesson.get("files")}
        for module, guide in self.api_guides.items():
            for topic in guide["topics"]:
                if topic.get("assets") and topic["assets"] not in assets:
                    raise ValueError(f"unknown project files for {module}/{topic['id']}")
                if topic["play"] and len(topic["source"].encode()) > 32768:
                    raise ValueError(f"example exceeds playground limit: {module}/{topic['id']}")
        for group, entries in SECTIONS.items():
            for key, label in entries:
                self.page(key, label, group)
        playable = {item["id"] for item in self.lessons} | set(self.guide_examples)
        playable.update(f'api-{module}-{topic["id"]}' for module, guide in self.api_guides.items()
                        for topic in guide["topics"] if topic["play"])
        for key, origin in self.play_links:
            if key not in playable:
                raise ValueError(f"unknown playground example {origin} -> {key}")
        check_fields(self.chapters["api-types"], records)
        index_examples(api, self.api_guides, self.lessons, self.guide_examples.values())
        for route, origin in self.api_links:
            if route not in self.api_routes:
                raise ValueError(f"broken API link {origin} -> {route}")
        for module in self.api_guides:
            if ("api/" + module, "api") not in self.api_links:
                raise ValueError(f"add {module} to the API guide directory in api.md")
        for key, anchor, origin in self.links:
            if anchor and anchor not in {h["anchor"] for h in self.pages[key]["headings"]}:
                raise ValueError(f"broken heading {origin} -> {key}#{anchor}")
        return {
            "version": (ROOT / "VERSION").read_text().strip(),
            "pages": self.pages, "lessons": self.lessons, "sources": self.sources,
            "sourceSections": self.source_sections,
            "guideExamples": list(self.guide_examples.values()),
            "modules": modules(), "api": api, "apiGuides": self.api_guides, "apiGroups": GROUPS,
            "targetProfiles": target_profiles(api),
            "apiTypes": type_links(self.pages["api-types"], api),
            # Field suggestions come from the same checked declarations as
            # the reference, including types without public constructors.
            "apiFields": {
                name: {field: typ for typ, field in (pair.rsplit(" ", 1) for pair in members)}
                for name, members in records.items()
            },
        }


def javascript(path, name, value):
    data = json.dumps(value, separators=(",", ":"), ensure_ascii=False)
    path.write_text(f"const {name} = {data};\n")


def helper_tokens(libraries, wasm):
    """Check the trusted helper sources with the exact compiler shipped in the site.

    Keep source locations and precedence in compact rows. Each worker can now
    read its helpers without compiling the entire SDK on a game's first frame.
    """
    parser = (ROOT / "playground/parser.js").read_text()
    prepare = """
const fs = require("node:fs");
const binary = new WebAssembly.Module(fs.readFileSync(process.argv[1]));
const libraries = JSON.parse(fs.readFileSync(0, "utf8"));
for (const [name, files] of Object.entries(libraries)) {
    libraries[name] = files.map(source => {
        // Validate the original declarations first. The manual's helper
        // metadata only needs copy (which already supplies equality).
        // Leave user sources and their token positions untouched.
        const tokens = frontend(binary, source, [], true).tokens;
        return tokens.filter(({word}, i) => !(word === "ord" && tokens[i - 1]?.word === "copy"
            && ["struct", "enum"].includes(tokens[i + 1]?.word)))
            .map(({word, level, line, column}) => [word, level, line, column]);
    });
}
process.stdout.write(JSON.stringify(libraries));
"""
    return subprocess.check_output(["node", "-e", parser + "\n" + prepare, wasm],
                                   input=json.dumps(libraries).encode()).decode()


def worker_source(wasm=BUILD / "rustv-frontend.wasm", *, entries=None):
    # Use the recording format's ordering for simultaneous keys and buttons.
    # A change to the native input vocabulary must reach the editor as well.
    bindings = (ROOT / "native/visual/replay_keys.rv").read_text()

    def controls(table):
        body = re.search(rf"pub const {table}: [^=\n]+ = &?\[(.*?)\];", bindings, re.S)
        if not body:
            raise ValueError(f"missing Lantern input table {table}")
        values = re.findall(r'"(\w+)"', body[1])
        if not values or len(set(values)) != len(values):
            raise ValueError(f"invalid Lantern input table {table}")
        return values

    # The proportional field helper needs the engine's font parser and metrics.
    # Keep it out of the worker and the portable export's capability list.
    api = [path.read_text() for path in sorted((ROOT / "native/lantern").glob("*.rv"))
           if path.name != "field.rv"]
    if not api:
        raise ValueError("missing Lantern helper library")
    for helper in ("lantern_pattern.rv", "lantern_grid.rv", "lantern_clock.rv", "lantern_rhythm.rv",
                   "lantern_scene.rv", "lantern_animation.rv"):
        api.append((ROOT / "core/lantern" / helper).read_text())
    # Native builds put the vector and collision helpers in one module.
    # The browser supplies the vector primitives as qualified SDK calls.
    collision = (ROOT / "core/lantern/lantern_collision.rv").read_text()
    api.append("use lantern;\n" + re.sub(r"(?<![.\w])(Vec3|add3)\b", r"lantern.\1", collision))
    for helper in ("lantern_rect.rv", "lantern_camera.rv", "lantern_mesh.rv", "lantern_movement.rv", "lantern_terrain.rv",
                   "lantern_burst.rv", "lantern_motion.rv"):
        source = (ROOT / "core/lantern" / helper).read_text()
        api.append("use lantern;\n" + re.sub(r"(?<![.\w])(Vec2|Vec3)\b", r"lantern.\1", source))
    data = {
        "FONTS": json.loads((ROOT / "playground/fonts.json").read_text()),
        "KEYS": controls("KEY_NAMES"), "BUTTONS": controls("BUTTONS"),
    }
    header = ['"use strict";']
    # A misspelled function and a valid desktop-only call need different
    # advice. Include only names, so exported games need no manual or network.
    calls = {}
    for entry in collect() if entries is None else entries:
        module, _, member = entry["name"].rpartition(".")
        calls.setdefault(module, []).append(member)
    header.append("const RUSTV_CALLS = " + json.dumps(calls, separators=(",", ":")) + ";")
    for key, value in data.items():
        header.append(f"const LANTERN_{key} = " + json.dumps(value, separators=(",", ":")) + ";")
    # Keep the full source for the API index. The manual runner consumes
    # only the shared part of the library. Compiled targets use both parts.
    disk, marker, _ = (ROOT / "core/disk/disk.rv").read_text().partition("// @compiled-only")
    if not marker:
        raise ValueError("missing disk target boundary")
    collections, marker, _ = (ROOT / "core/collections/collections.rv").read_text().partition("// @compiled-only")
    if not marker:
        raise ValueError("missing collections target boundary")
    libraries = {"lantern": api, "editing": [(ROOT / "core/editing/editing.rv").read_text()],
                 "geo": [(ROOT / "core/geo/geo.rv").read_text()],
                 "fat": [(ROOT / "core/fat/fat.rv").read_text(), (ROOT / "core/uefi/fat_tables.rv").read_text()],
                 "initrd": [(ROOT / "core/initrd/initrd.rv").read_text(), (ROOT / "core/initrd/cpio.rv").read_text()],
                 "disk": [disk, (ROOT / "core/uefi/disk_tables.rv").read_text(), (ROOT / "core/uefi/disk_playground.rv").read_text()],
                 "unicode": [(ROOT / "core/unicode/unicode.rv").read_text()],
                 "buffer": [(ROOT / "core/buffer/buffer.rv").read_text()],
                 "packed": [(ROOT / "core/packed/packed.rv").read_text()],
                 "elf": [(ROOT / "core/elf/elf.rv").read_text()],
                 "pe": [(ROOT / "core/pe/pe.rv").read_text()],
                 "uefi": [(ROOT / "core/uefi/uefi.rv").read_text(), (ROOT / "core/uefi/uefi_serial.rv").read_text(),
                          (ROOT / "core/uefi/uefi_ata.rv").read_text(),
                          (ROOT / "core/uefi/uefi_virtio.rv").read_text(),
                          (ROOT / "core/uefi/uefi_io.rv").read_text(),
                          (ROOT / "core/uefi/uefi_timer.rv").read_text(),
                          (ROOT / "core/uefi/uefi_events.rv").read_text(),
                          (ROOT / "core/uefi/uefi_fault.rv").read_text(),
                          (ROOT / "core/uefi/uefi_link.rv").read_text()],
                 "arduino": [core_source(name).read_text()
                             for name in ("arduino", "arduino_records", "arduino_blocks", "arduino_control", "arduino_avr", "arduino_pins")],
                 "firmware": [(ROOT / "core/firmware/firmware.rv").read_text()],
                 # Check the caller and scanner together. The signature of
                 # stream_tokens tells the frontend its callback can mutate
                 # the cursor, positions, token list and diagnostic.
                 "source": ["\n".join((ROOT / path).read_text() for path in (
                     "core/source/source.rv", "compiler/scanner.rv"))] +
                     [(ROOT / path).read_text() for path in (
                         "compiler/integers.rv", "compiler/escapes.rv", "compiler/names.rv",
                         "core/runtime/source_playground.rv")],
                 "modbus": [(ROOT / "core/modbus/modbus.rv").read_text(), (ROOT / "core/modbus/modbus_gateway.rv").read_text()],
                 "mqtt": [(ROOT / "core/mqtt/mqtt.rv").read_text()],
                 "wire": [(ROOT / "core/wire/wire.rv").read_text()],
                 "devices": [(ROOT / "core/devices/devices.rv").read_text()],
                 "strokes": [(ROOT / "core/strokes/strokes.rv").read_text()],
                 "atlas": [(ROOT / "core/atlas/atlas.rv").read_text()],
                 "vision": [(ROOT / "core/vision/vision.rv").read_text()],
                 "plot": [(ROOT / "core/plot/plot.rv").read_text()],
                 "dsp": [(ROOT / "core/dsp/dsp.rv").read_text()],
                 "html": [(ROOT / "core/html/html.rv").read_text()],
                 "webapp": [(ROOT / "core/webapp/webapp.rv").read_text(), (ROOT / "core/webapp/webapp_service.rv").read_text(), (ROOT / "core/webapp/webapp_coding.rv").read_text(),
                            (ROOT / "core/webapp/webapp_json.rv").read_text(), (ROOT / "core/webapp/webapp_document.rv").read_text(),
                            (ROOT / "core/webapp/webapp_room.rv").read_text(),
                            (ROOT / "core/json/json_string.rv").read_text(),
                            (ROOT / "core/json/json_literal.rv").read_text()],
                 "ui": [(ROOT / "core/ui/ui.rv").read_text(), (ROOT / "core/ui/ui_view.rv").read_text(), (ROOT / "core/ui/ui_overlay.rv").read_text(), (ROOT / "core/ui/ui_canvas.rv").read_text(), (ROOT / "core/ui/ui_input.rv").read_text(), (ROOT / "core/ui/ui_display.rv").read_text()],
                 "decimal": [(ROOT / "core/decimal/decimal.rv").read_text()],
                 "datagrid": [(ROOT / "core/datagrid/datagrid.rv").read_text(), (ROOT / "core/datagrid/datagrid_edits.rv").read_text()],
                 "layout": [(ROOT / "core/layout/layout.rv").read_text()],
                 "forms": [(ROOT / "core/forms/forms.rv").read_text(), (ROOT / "core/forms/forms_review.rv").read_text(), (ROOT / "core/forms/forms_design.rv").read_text(), (ROOT / "core/forms/forms_pages.rv").read_text(), (ROOT / "core/forms/forms_draft.rv").read_text()],
                 "navigation": [(ROOT / "core/navigation/navigation.rv").read_text()],
                 "avi": [(ROOT / "core/avi/avi.rv").read_text()],
                 "autodiff": [core_source(part).read_text()
                              for part in ("autodiff", "autodiff_ops", "autodiff_recurrent", "autodiff_lora")],
                 "safetensors": [(ROOT / "core/safetensors/safetensors.rv").read_text(), (ROOT / "core/json/json_literal.rv").read_text()],
                 "sensors": [core_source(part).read_text()
                             for part in ("sensors", "sensors_trace")],
                 "http_stream": [core_source(part).read_text()
                                 for part in ("http_stream", "civil_calendar", "utc", "http_date", "http_content", "http_response", "http_tus")],
                 "multipart": [(ROOT / "core/multipart/multipart.rv").read_text()],
                 "sse": [core_source("sse").read_text(),
                         (ROOT / "core/runtime/source_playground.rv").read_text()],
                 "neural": [(ROOT / "core/neural/neural.rv").read_text()],
                 "tensor": [core_source(part).read_text()
                            for part in ("tensor", "tensor_quantized", "tensor_spatial", "tensor_views", "tensor_sparse", "tensor_attention", "tensor_vectors")],
                 "tokenizer": [(ROOT / "core/tokenizer/tokenizer.rv").read_text()],
                 "tracing": [(ROOT / "core/tracing/tracing.rv").read_text(), (ROOT / "core/json/json_string.rv").read_text()],
                 "transformer": [core_source(part).read_text() for part in ("transformer", "transformer_lora", "transformer_batch")],
                 "grid": [(ROOT / "core/grid/grid.rv").read_text()],
                 "collections": [collections],
                 "hdf5": [(ROOT / "core/hdf5/hdf5.rv").read_text()],
                 "history": [(ROOT / "core/history/history.rv").read_text()],
                 "music": [(ROOT / "core/music/music.rv").read_text(), (ROOT / "core/music/notes.rv").read_text()],
                 "option": [(ROOT / "core/option/option.rv").read_text()],
                 "pcm": [(ROOT / "core/pcm/pcm.rv").read_text()],
                 "physics": [core_source(name).read_text() for name in
                             ("physics", "physics_contacts", "physics_solver")],
                 "resample": [(ROOT / "core/resample/resample.rv").read_text()],
                 "result": [(ROOT / "core/result/result.rv").read_text()],
                 "seq": [(ROOT / "core/seq/seq.rv").read_text()],
                 "tween": [(ROOT / "core/tween/tween.rv").read_text()]}
    # The settings firmware belongs to the SDK. Resolve it before tokenizing
    # this module so a project attachment cannot replace the library.
    firmware = (ROOT / "core/arduino/avr_settings.rv").read_text()
    libraries["arduino"][0] = libraries["arduino"][0].replace(
        'embed_text("avr_settings.rv")', json.dumps(firmware, ensure_ascii=False))
    header.append("const RUSTV_LIBRARIES = " + helper_tokens(libraries, wasm) + ";")
    return "\n".join(header + [(ROOT / "playground" / (name + ".js")).read_text() for name in PARTS])


def build_playground(manual, folder, compiled):
    """Use one copy of the compiler and worker for the gallery and the site."""
    compiled.mkdir()
    binary = (BUILD / "rustv-frontend.wasm").read_bytes()
    (folder / "rustv-frontend.wasm").write_bytes(binary)
    worker = worker_source(folder / "rustv-frontend.wasm", entries=manual["api"])
    javascript(compiled / "worker.js", "RUSTV_WORKER", worker)
    javascript(compiled / "compiler.js", "RUSTV_COMPILER", base64.b64encode(binary).decode())
    (folder / "worker.cjs").write_text(worker)
    operations, enums = json.loads(subprocess.check_output([
        "node", "-e", "const worker = require('./worker.cjs');"
                      "console.log(JSON.stringify([worker.operations(), worker.enums()]))"
    ], cwd=folder))
    available = set(operations)
    # rustv1 web --playground reuses this edition's player and compiler.
    # Derive supported imports from the worker instead of a second allowlist.
    (compiled / "playground.json").write_text(json.dumps({
        "version": (ROOT / "VERSION").read_text().strip(),
        "calls": sorted(name for name in available if "." in name),
        "enums": enums,
        "nativeCore": sorted(item["name"] for item in manual["api"]
                             if "." not in item["name"] and item["name"] not in available),
    }, indent=2) + "\n")
    undocumented = available - {item["name"] for item in manual["api"]}
    if undocumented:
        raise ValueError(f"missing playground API entries: {sorted(undocumented)}")
    for item in manual["api"]:
        item["browser"] = item["name"] in available
    # A worker operation can exist before its import or syntax reaches the
    # compiled front end. Exercise the actual examples before publishing.
    projects = {item["id"]: item.get("files", []) for item in manual["lessons"]}
    # A missing sample means a silent program in both kinds of guide.
    programs = [dict(item, output=item.get("output", "")) for item in manual["guideExamples"]]
    for module, guide in manual["apiGuides"].items():
        for topic in guide["topics"]:
            missing = set(topic["calls"]) - available
            if topic["play"] and missing:
                raise ValueError(f"playground does not support {sorted(missing)}")
            if not topic["play"] and set(topic["calls"]) & available:
                raise ValueError(f"add a playground example for {sorted(set(topic['calls']) & available)}")
            if topic["play"]:
                programs.append({"id": f'{module}/{topic["id"]}', "source": topic["source"], "live": topic["live"],
                                 "files": projects.get(topic.get("assets"), []), "output": topic.get("output", "")})
    gallery = [item for item in manual["lessons"] if "gallery" in item]
    if any(not item.get("live") or not re.fullmatch(r"[a-z0-9_-]+", item["id"]) for item in gallery):
        raise ValueError("gallery entries must be live lessons with simple names")
    frames = json.loads(subprocess.check_output(
        ["node", ROOT / "tools/lantern_frames.cjs", folder],
        input=json.dumps(programs + manual["lessons"]).encode(), cwd=ROOT,
    ))
    if set(frames) != {item["id"] for item in gallery}:
        raise ValueError("incomplete Lantern gallery")
    scenes = compiled / "scenes"
    scenes.mkdir(exist_ok=True)
    for key, png in frames.items():
        (scenes / (key + ".png")).write_bytes(base64.b64decode(png, validate=True))
    javascript(compiled / "manual.js", "MANUAL", manual)
    write_notices(compiled)
    javascript(compiled / "player.js", "RUSTV_PLAYER", player_template(worker, compiled))


def main():
    book = Manual()
    manual = book.build()
    with tempfile.TemporaryDirectory(dir=BUILD) as tmp:
        folder = Path(tmp)
        output = folder / "site"
        output.mkdir()
        build_playground(manual, folder, output / "compiled")
        write_reading_view(output, manual, book.chapters, book.renderer)
        for item in ("index.html", "site.css", "reading.css", "api.css", "api.js", "search.js", "examples.js",
                     "highlight.js", "gallery.css", "gallery.js", "site.js", "editor.js", "live.js", "project.js", "files.js",
                     "sprites.css", "sprites.js", "paint.js", "completion.js", "completion.css", "tune.js", "tune.css",
                     "trace.css", "trace.js", "tiles.js", "maps.js", "challenges.css", "challenges.js",
                     "targets.css", "targets.js",
                     "project-tests.css", "project-tests.js",
                     "melody.css", "melody.js", "compose.js"):
            shutil.copy2(DOCS / item, output / item)
        shutil.copytree(DOCS / "assets", output / "assets")
        (output / ".nojekyll").touch()
        shutil.copy2(ROOT / "LICENSE", output / "LICENSE.txt")
        for name in ("RUNTIME-EXCEPTION.md", "CREDITS.md"):
            shutil.copy2(ROOT / name, output / name)
        # A failed gallery render or broken link must leave the working copy
        # and download usable. Publish only after all the outputs are built.
        archive = Path(shutil.make_archive(str(folder / "rustv-docs"), "zip", output))
        # Replace generated directories in full. An overlay leaves obsolete
        # chapters and source listings accessible after their links disappear.
        with tempfile.TemporaryDirectory(dir=DOCS) as tmp_docs:
            staged = Path(tmp_docs)
            for name in ("read", "compiled"):
                shutil.copytree(output / name, staged / name)
            for name in ("read", "compiled"):
                current = DOCS / name
                previous = staged / ("previous-" + name)
                if current.exists():
                    current.rename(previous)
                try:
                    (staged / name).rename(current)
                except OSError:
                    if previous.exists():
                        previous.rename(current)
                    raise
        (folder / "worker.cjs").replace(BUILD / "worker.cjs")
        if (BUILD / "site").exists():
            (BUILD / "site").rename(folder / "previous")
        output.rename(BUILD / "site")
        archive.replace(BUILD / "rustv-docs.zip")
    examples = sum(len(guide["topics"]) for guide in manual["apiGuides"].values())
    print(f"Built {len(manual['pages'])} chapters, {len(manual['apiGuides'])} API guides, "
          f"{len(manual['api'])} calls, {len(manual['apiTypes'])} types, {examples} API examples, "
          f"{len(manual['guideExamples'])} runnable chapter examples, "
          f"{len(manual['lessons'])} lessons and {len(manual['sources'])} source files in build/site")


if __name__ == "__main__":
    main()
