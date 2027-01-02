"""Join task-oriented Markdown guides to the API exported by the compiler."""
import base64
import json
import re
import subprocess

from docs_api import ROOT
from sdk_packages import GUIDES

DIRECTORY = ROOT / "docs/api"
TYPE_NAME = re.compile(r"[A-Za-z_]\w*(?:\.[A-Za-z_]\w*)?")
GROUPS = {
    "Language and tasks": ["core", "algorithms", "autodiff", "bigdecimal", "calendar", "collections", "cron", "error", "graph", "grid", "history", "iter", "log", "math", "matrix", "navigation", "neural", "numeric", "option", "parallel", "random", "ranges", "result", "safetensors",
                           "seq", "task", "tensor", "test", "time", "tokenizer", "tracing", "transformer", "tween"],
    "Text and data": ["binary", "buffer", "bytes", "case", "cbor", "compression", "crc", "crypto", "csv", "decimal", "diff", "editing", "encoding", "forms", "fuzzy", "hash", "hdf5", "html", "humanize", "ids", "json", "packed", "parquet",
                      "regex", "semver", "sketch", "source", "stats", "syntax", "text", "toml", "unicode", "uuid", "xml"],
    "Files and commands": ["archive", "cli", "docopt", "dotenv", "env", "fs", "glob", "io", "process", "storage", "streams", "terminal"],
    "Databases": ["db", "mssql", "mysql", "postgres"],
    "Network and repositories": ["git", "http", "http_stream", "lfs", "modbus", "mqtt", "multipart", "net", "packet", "sse", "url", "webapp"],
    "Graphics and sound": ["atlas", "audio", "avi", "color", "datagrid", "dsp", "engine", "geo", "lantern", "layout", "music", "pcm", "physics", "plot", "qr", "raster", "resample", "sdl", "strokes", "ui", "vision", "wav"],
    "System integration": ["arduino", "desktop", "devices", "devicetree", "disk", "document", "elf", "fat", "firmware", "initrd", "multiboot", "native", "pe", "psf", "sensors", "service", "system", "tar", "uefi", "vault", "wire"],
}
for package, category in GUIDES.items():
    if category not in GROUPS:
        raise ValueError(f"{package}: unknown API guide category {category}")
    GROUPS[category].append(package)
    GROUPS[category].sort()

BUILD_SECTIONS = {"native": "build-a-native-library", "engine": "compile-an-engine-callback"}


def sections(tokens):
    """Yield each heading and the blocks before the next heading, ignoring code."""
    starts = [i for i, token in enumerate(tokens) if token.type == "heading_open"]
    if not starts or starts[0] != 0:
        raise ValueError("expected a module title")
    for start, end in zip(starts, starts[1:] + [len(tokens)]):
        yield tokens[start].tag, tokens[start+1].content, tokens[start+3:end]


def guide(module, entries, manual):
    path = DIRECTORY / (module + ".md")
    renderer = manual.renderer

    def render(blocks):
        for block in blocks:
            for child in block.children or ():
                if child.type == "link_open":
                    url = child.attrGet("href")
                    child.attrSet("href", manual.destination(url, "api/" + module))
        return renderer.renderer.render(blocks, renderer.options, {})

    topics = []
    calls = {name for name, item in entries.items() if item["module"] == module}
    result = {"topics": topics}
    for tag, heading, blocks in sections(renderer.parse(path.read_text())):
        if not blocks or blocks[0].type != "paragraph_open":
            raise ValueError(f"{path}: add an explanation under {heading}")
        if tag == "h1" and "title" not in result:
            result.update(title=heading, intro=render(blocks))
        elif tag == "h2" and "title" in result:
            # Keep the instructions, runnable source and optional follow-up
            # separate. A second example belongs under its own heading.
            start = next((i for i, block in enumerate(blocks) if block.type == "fence"), None)
            if start is None:
                raise ValueError(f"{path}: add a RustV example under {heading}")
            code = blocks[start]
            mode = re.fullmatch(r"rustv(?: (playground)(?: assets=([a-z0-9-]+))?| cargo=([a-z0-9_-]+))?", code.info)
            if code.level or not mode or not code.content.strip():
                raise ValueError(f"{path}: expected a top-level RustV example under {heading}")
            anchor = re.sub(r"[^a-z0-9]+", "-", heading.lower()).strip("-")
            if not anchor or any(topic["id"] == anchor for topic in topics):
                raise ValueError(f"{path}: duplicate topic {heading}")
            topic = {"title": heading, "id": anchor, "html": render(blocks[:start]),
                     "source": code.content, "play": bool(mode[1]), "calls": []}
            after = blocks[start + 1:]
            if after and after[0].type == "fence" and after[0].info == "text":
                output = after.pop(0).content
                if not output.strip():
                    raise ValueError(f"{path}: expected nonempty example output under {heading}")
                topic["output"] = output
            if any(block.type in ("fence", "code_block") for block in after):
                raise ValueError(f"{path}: unexpected code after the example under {heading}")
            if after:
                topic["after"] = render(after)
            if not topic["play"]:
                section = BUILD_SECTIONS.get(module, "build-a-native-program")
                topic["build"] = manual.destination("../api.md#" + section, "api/" + module)
            if mode[2]:
                topic["assets"] = mode[2]
            if mode[3]:
                # Ship only the two Cargo inputs, never the generated target
                # or a local .rustv directory from a developer's checkout.
                directory = ROOT / "examples" / mode[3]
                topic["files"] = []
                for filename in ("Cargo.toml", "Cargo.lock"):
                    asset = manual.local(directory / filename)
                    if asset != directory / filename:
                        raise ValueError(f"unexpected Cargo project file {asset}")
                    topic["files"].append([base64.b64encode(data).decode("ascii")
                                           for data in (filename.encode(), asset.read_bytes())])
            topics.append(topic)
        elif tag == "h3" and topics:
            # Only a topic's lead example reaches the download, call index
            # and Playground. Keep the printable manual in sync with them.
            if any(block.type in ("fence", "code_block") for block in blocks):
                raise ValueError(f"{path}: put the example for {heading} under its own level-two heading")
            name = heading.strip("`")
            if name not in calls:
                raise ValueError(f"{path}: duplicate or unknown call {heading}")
            calls.remove(name)
            topic = topics[-1]
            # Both kinds of Markdown line break have empty content. Keep
            # word boundaries without adding spaces around inline markup.
            text = " ".join(
                "".join(" " if child.type in ("softbreak", "hardbreak") else child.content
                        for child in block.children)
                for block in blocks if block.type == "inline"
            )
            entries[name].update(description=render(blocks), topic=topic["id"],
                                 summary=re.split(r"(?<=\.)\s", text, maxsplit=1)[0])
            topic["calls"].append(name)
        else:
            raise ValueError(f"{path}: unexpected {tag} {heading}")
    if calls or any(not topic["calls"] for topic in topics):
        raise ValueError(f"{path}: empty topic or missing calls {sorted(calls)}")
    return result


def guides(api, manual):
    entries = {entry["name"]: entry for entry in api}
    modules = {entry["module"] for entry in api}
    directory = {path.stem for path in DIRECTORY.glob("*.md") if path.name != "README.md"}
    names = [module for group in GROUPS.values() for module in group]
    if len(names) != len(set(names)) or set(names) != modules:
        raise ValueError(f"check API categories: {sorted(set(names) ^ modules)}")
    if len(entries) != len(api) or modules.intersection(entries):
        raise ValueError("duplicate API route")
    if directory != modules:
        raise ValueError(f"check module guides: {sorted(directory ^ modules)}")
    return {module: guide(module, entries, manual) for module in names}


def index_examples(api, guides, lessons, chapter_examples):
    """Check the worked examples and index calls using the reader's code links."""
    programs = [*lessons, *chapter_examples]
    for module in guides.values():
        programs.extend(module["topics"])
    data = {"names": {item["name"]: {"types": item["types"]} for item in api},
            "sources": [item["source"] for item in programs]}
    script = """
const {usedCalls} = require("./highlight.js");
const {names, sources} = JSON.parse(require("node:fs").readFileSync(0, "utf8"));
const api = new Map(Object.entries(names));
process.stdout.write(JSON.stringify(sources.map(source => usedCalls(source, api))));
"""
    calls = subprocess.check_output(["node", "-e", script], cwd=DIRECTORY.parent,
                                    input=json.dumps(data), text=True)
    omissions = []
    for item, used in zip(programs, json.loads(calls), strict=True):
        item["uses"] = used
        # Classify runnable examples by resolved calls, including renamed
        # imports. Comments and strings mentioning a game do not start one.
        if "chapter" in item or item.get("play"):
            item["live"] = "lantern.run" in used or "lantern.sketch" in used
            if "chapter" in item:
                item["visual"] = item["live"] or "lantern.frame" in used
        missing = set(item.get("calls", [])) - set(used)
        if missing:
            omissions.append(f"Demonstrate {sorted(missing)} in {item['title']}")
    if omissions:
        raise ValueError("\n".join(omissions))


def check_fields(tokens, records):
    """Match each public field to inline code under its own type heading."""
    documented = {
        heading.strip("`"): {child.content for block in blocks for child in block.children or []
                             if child.type == "code_inline"}
        for tag, heading, blocks in sections(tokens) if tag == "h3"
    }
    omissions = []
    for name, fields in records.items():
        missing = set(fields) - documented.get(name, set())
        if missing:
            omissions.append(f"api-types.md: document fields of {name}: {sorted(missing)}")
    if omissions:
        raise ValueError("\n".join(omissions))


def type_links(page, api):
    """Check types in signatures and records reached through their fields."""
    links = {}
    for heading, section in zip(page["headings"], page["sections"], strict=True):
        if heading["depth"] != 3:
            continue
        name = heading["title"]
        if name in links or not TYPE_NAME.fullmatch(name) or not section["text"].strip():
            raise ValueError(f"check type documentation for {name}")
        links[name] = heading["anchor"]
    # `mut` qualifies a callback. The type link still leads to `fn`.
    used = {name for entry in api for value in [*entry["types"], entry["returns"]]
            for name in TYPE_NAME.findall(value.removeprefix("mut "))
            if not re.fullmatch("[A-Z]", name)}
    # Types such as git.Entry are only returned inside a record's fields.
    for section in page["sections"]:
        used.update(re.findall(r"\b[a-z_][a-z0-9_]*\.[A-Z]\w*", section["text"]))
    missing = used - links.keys()
    if missing:
        raise ValueError(f"document the following types in api-types.md: {sorted(missing)}")
    return links
