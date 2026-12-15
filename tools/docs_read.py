"""Render a script-free edition of the manual from the same pages and examples."""
import base64
from collections import defaultdict
from html import escape, unescape
import json
from pathlib import Path
import re
import subprocess
from urllib.parse import quote

from markdown_it.token import Token
from docs_guides import TYPE_NAME


def api_routes(guides):
    """Each interactive API route has an equivalent bookmark in read/."""
    routes = {"api": "reference.html"}
    for name, guide in guides.items():
        target = f"module-{name}.html"
        routes["api/" + name] = target
        for topic in guide["topics"]:
            routes[f'api/{name}/{topic["id"]}'] = target + "#topic-" + topic["id"]
            for call in topic["calls"]:
                routes["api/" + call] = target + "#" + call
    return routes


def reading_link(url, routes):
    """Resolve the manual's local routes relative to a chapter in read/."""
    if url.startswith("#guide/"):
        key, _, anchor = url[7:].partition("/")
        return key + ".html" + ("#" + anchor if anchor else "")
    if url.startswith("#play/"):
        if "?" in url or url.startswith(("#play/api-", "#play/guide-")):
            return "../index.html" + url
        return "lessons/" + url[6:] + ".html"
    if url == "#gallery":
        return "gallery.html"
    if url.startswith("#source/"):
        return "sources/" + quote(url[8:]) + ".html"
    if url == "#api" or url.startswith("#api/"):
        return routes[url[1:]]
    if url.startswith("assets/"):
        return "../" + url
    if url.startswith("#"):
        raise ValueError(f"unhandled manual link {url}")
    return url


def example_output(output, playable=True):
    caption = "Playground output" if playable else "Program output"
    blocks = ' class="terminal-blocks"' if "█" in output else ''
    return (f'<figure class="api-output"><figcaption>{caption}</figcaption>'
            f'<samp{blocks}>{escape(output)}</samp></figure>')


def type_references(types, entries, routes):
    """Group each call once per type, including types inside generic arguments."""
    groups = defaultdict(lambda: defaultdict(list))
    for name, entry in entries.items():
        takes = set(TYPE_NAME.findall(" ".join(entry["types"])))
        returns = set(TYPE_NAME.findall(entry["returns"]))
        for key in (takes | returns) & types.keys():
            label = "Accepts and returns" if key in takes and key in returns else (
                "Accepts" if key in takes else "Returns")
            groups[key][label].append(name)

    related = {}
    for key, sections in groups.items():
        count = sum(len(items) for items in sections.values())
        label = "1 call" if count == 1 else f"{count} calls"
        parts = [f'<details class="read-related type-calls" id="uses-{types[key]}">'
                 f'<summary>{label} using {escape(key)}</summary><dl>']
        for role in ("Returns", "Accepts", "Accepts and returns"):
            if role not in sections:
                continue
            parts.append(f"<dt>{role}</dt><dd>")
            for call in sorted(sections[role]):
                dest = routes["api/" + call]
                parts.append(f'<a href="{escape(dest)}">{escape(call)}</a>')
            parts.append("</dd>")
        related[types[key]] = "".join(parts) + "</dl></details>"
    return related


def chapter_html(renderer, tokens, routes, downloads, types, related=None):
    # The interactive page has already been rendered. Reuse its validated
    # link targets and heading IDs without parsing the HTML or Markdown again.
    blocks, after, heading = [], "", False
    for token in tokens:
        if token.type == "heading_open":
            if after:
                blocks.append(Token("html_block", "", 0, content=after))
            after = related.get(token.attrGet("id"), "") if related else ""
            heading = True
        elif token.type == "heading_close":
            heading = False
        blocks.append(token)
        if token.type == "fence" and (example := token.attrs.pop("data-example", None)):
            blocks.append(Token("html_block", "", 0, content=actions(example, downloads, True)))
        if not token.children:
            continue
        children, in_link = [], False
        for child in token.children:
            if child.type in ("link_open", "image"):
                attr = "href" if child.type == "link_open" else "src"
                child.attrSet(attr, reading_link(child.attrGet(attr), routes))
            if child.type in ("link_open", "link_close"):
                in_link = child.type == "link_open"
            # As in the interactive guide, make inline calls usable links.
            # Do not wrap an existing link or a generic word like "list".
            if child.type == "code_inline" and not in_link and not heading:
                name = child.content.partition("(")[0]
                dest = routes.get("api/" + name)
                if child.content in types:
                    dest = "api-types.html#" + types[child.content]
                if dest and "#" in dest and re.search(r"[.(_]", child.content):
                    children.extend([Token("link_open", "a", 1, attrs={"href": dest}), child,
                                     Token("link_close", "a", -1)])
                    continue
            children.append(child)
        token.children = children
    if after:
        blocks.append(Token("html_block", "", 0, content=after))
    content = renderer.renderer.render(blocks, renderer.options, {})
    return (content.replace("<pre><code", '<pre><code tabindex="0"')
            .replace("<table>", '<div class="table-scroll" tabindex="0"><table>')
            .replace("</table>", "</table></div>"))


def page(root, path, title, body, version, route=""):
    target = root / path
    target.parent.mkdir(parents=True, exist_ok=True)
    base = "../" * (len(Path(path).parts) - 1)
    site = base + "../"
    back = escape(site + "index.html#" + route)
    gallery_style = f'<link rel="stylesheet" href="{site}gallery.css">' if route == "gallery" else ""
    target.write_text(f"""<!doctype html>
<html lang="en" class="reader">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<meta name="referrer" content="no-referrer">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src 'self'; style-src 'self'; font-src 'self'; base-uri 'none'; form-action 'none'">
<title>{escape(title)} · RustV {escape(version)}</title>
<link rel="icon" href="{site}assets/mark.svg" type="image/svg+xml">
<link rel="stylesheet" href="{site}site.css">
<link rel="stylesheet" href="{site}reading.css">
{gallery_style}
</head>
<body>
<a class="skip" href="#main">Skip to content</a>
<header class="mast"><div class="bar frame">
<a href="{base}index.html" class="brand" aria-label="RustV reading view home"><img src="{site}assets/mark.svg" alt="" width="33" height="33">RustV</a>
<span class="version">{escape(version)}</span>
<nav aria-label="Reading view"><a href="{base}index.html">Contents</a><a href="{base}reference.html">API</a>
<a href="{back}" title="Open the interactive manual with JavaScript">Interactive view ↗</a></nav>
</div></header>
<main id="main" class="frame" tabindex="-1"><article>{body}</article></main>
<footer class="frame site-footer"><span>RustV {escape(version)} · Reading view</span>
<a href="#main">Back to top ↑</a><a href="{base}index.html">Contents</a>
<a href="{site}compiled/third-party.txt">SDK notices</a></footer>
</body></html>
""")


def index(manual):
    groups = defaultdict(list)
    for name, item in manual["pages"].items():
        groups[item["group"]].append(f'<a href="{name}.html">{escape(item["label"])}</a>')
    groups["Reference"].append(f'<a href="reference.html">All {len(manual["api"])} calls</a>')
    groups["Reference"].append('<a href="examples.html">Worked examples</a>')
    groups["Reference"].append('<a href="#lessons">Tutorial programs</a>')
    groups["Reference"].append('<a href="gallery.html">Lantern gallery</a>')
    body = ['<div class="eyebrow">Reading view</div><h1>RustV documentation</h1>',
            '<p>Read, bookmark or print the guides offline. Open the interactive view to '
            'search the manual and run examples.</p><div class="read-index">']
    for group, links in groups.items():
        body.append(f'<section><h2>{escape(group)}</h2>{"".join(links)}</section>')
    body.append('</div><h2 id="lessons">Tutorial programs</h2><ol class="read-lessons">')
    for item in manual["lessons"]:
        body.append(f'<li><a href="lessons/{item["id"]}.html">{escape(item["title"])}</a></li>')
    return "".join(body) + "</ol>"


def gallery(lessons):
    games = sorted((item for item in lessons if "gallery" in item),
                   key=lambda item: item["gallery"]["rank"])
    filters = subprocess.check_output([
        "node", "-e", "const render = require('./docs/gallery.js').filters;"
        "process.stdout.write(render(JSON.parse(require('fs').readFileSync(0, 'utf8'))));"
    ], cwd=Path(__file__).resolve().parents[1], input=json.dumps([g["gallery"] for g in games]), text=True)
    body = ['<div class="eyebrow">Visual development</div><h1>Lantern gallery</h1>',
            '<p>Choose a scene to read its RustV program, see the controls and download the source. '
            'Open the interactive view to play.</p>', filters, '<ul class="read-gallery">']
    for item in games:
        info, key = item["gallery"], item["id"]
        groups = escape(" ".join(info["groups"]))
        body.append(f'<li data-game="{key}" data-groups="{groups}"><a href="lessons/{key}.html"><img src="../compiled/scenes/{key}.png" alt="">'
                    f'<h2>{escape(info["title"])}</h2></a><p>{escape(info["line"])}</p></li>')
    return "".join(body) + "</ul>"


def chapter(pages, name, html):
    info = pages[name]
    names = list(pages)
    i = names.index(name)
    links = "".join(f'<a href="#{h["anchor"]}" class="depth-{h["depth"]}">{escape(h["title"])}</a>'
                    for h in info["headings"][1:])
    start = f'<div class="eyebrow">{escape(info["group"])} / {escape(info["label"])}</div>'
    if links:
        menu = f'<details class="chapter-menu"><summary>On this page</summary><nav>{links}</nav></details>'
        html = html.replace("</h1>", "</h1>" + menu, 1)
    previous = following = "<span></span>"
    if i:
        key = names[i-1]
        previous = f'<a rel="prev" href="{key}.html">← {escape(pages[key]["label"])}</a>'
    if i+1 < len(names):
        key = names[i+1]
        following = f'<a rel="next" href="{key}.html">{escape(pages[key]["label"])} →</a>'
    return start + html + f'<nav class="pager" aria-label="Chapters">{previous}{following}</nav>'


def code(value, language=""):
    kind = f' class="language-{language}"' if language else ""
    return f'<pre><code tabindex="0"{kind}>{escape(value)}</code></pre>'


def highlight_sources(root, entries):
    """Highlight the reader's escaped source blocks in a single Node invocation."""
    block = re.compile(r'<pre><code tabindex="0" class="language-(rustv?)">([^<]*)</code></pre>')
    pages, snippets = {}, {}
    for path in root.rglob("*.html"):
        text = path.read_text()
        for match in block.finditer(text):
            pages[path] = text
            # The same snippet may appear in both languages. Only RustV
            # examples link to RustV calls.
            snippets[match.groups()] = (match[1], unescape(match[2]))
    # Only the renderer above produces this markup. The highlighter escapes
    # every token, so literal tags stay visible in programs and comments.
    script = """
const {highlight} = require("./highlight.js");
const {sources, links} = JSON.parse(require("node:fs").readFileSync(0, "utf8"));
const calls = new Map(Object.entries(links));
process.stdout.write(JSON.stringify(sources.map(([language, source]) =>
    highlight(source, null, language === "rustv" ? calls : null))));
"""
    links = {name: {"href": f'module-{item["module"]}.html#{name}', "title": item["summary"], "types": item["types"]}
             for name, item in entries.items()}
    data = {"sources": list(snippets.values()), "links": links}
    values = subprocess.check_output(["node", "-e", script], input=json.dumps(data),
                                     text=True, cwd=Path(__file__).resolve().parents[1] / "docs")
    highlighted = dict(zip(snippets, json.loads(values), strict=True))
    for path, text in pages.items():
        prefix = "../" * len(path.parent.relative_to(root).parts)
        def render(match):
            label = "RustV" if match[1] == "rustv" else "Rust"
            body = highlighted[match.groups()].replace('href="module-', f'href="{prefix}module-')
            return (f'<pre role="group" aria-label="{label}"><code tabindex="0" '
                    f'class="language-{match[1]}">{body}</code></pre>')
        path.write_text(block.sub(render, text))


def write_programs(root, manual):
    """Offer the same source and attached files as the playground download."""
    folder = root / "programs"
    folder.mkdir()
    downloads, projects = {}, {}

    def save(key, source, files):
        if not re.fullmatch(r"[a-z0-9_-]+", key) or key in downloads:
            raise ValueError(f"invalid or duplicate example ID {key}")
        if files:
            filename = key + ".zip"
            projects[filename] = [source, files]
        else:
            filename = key + ".rv"
            (folder / filename).write_text(source)
        downloads[key] = filename

    assets = {}
    for item in manual["lessons"]:
        assets[item["id"]] = item.get("files", [])
        save(item["id"], item["source"], assets[item["id"]])
        if checks := item.get("checks"):
            test = [base64.b64encode(part.encode()).decode("ascii")
                    for part in (f'tests/{checks["name"]}.rv', checks["tests"])]
            save(item["id"] + "-tests", item["source"], [*assets[item["id"]], test])
        if "exampleReplay" in item:
            (folder / (item["id"] + ".json")).write_text(item["exampleReplay"])
    for item in manual["guideExamples"]:
        save(item["id"], item["source"], item["files"])
    for module, guide in manual["apiGuides"].items():
        for topic in guide["topics"]:
            key = "api-" + module + "-" + topic["id"]
            save(key, topic["source"], topic.get("files") or assets.get(topic.get("assets"), []))
    if projects:
        # The editor accepts only its exact ZIP format. Reuse its serializer
        # so an offline project can be reopened without extracting it first.
        script = """
const fs = require("node:fs"), path = require("node:path");
const {projectArchive, projectFiles} = require("./project.js");
const projects = JSON.parse(fs.readFileSync(0, "utf8"));
(async () => {
    for (const [name, [source, files]] of Object.entries(projects)) {
        const zip = projectArchive(source, projectFiles(files));
        fs.writeFileSync(path.join(process.argv[1], name), Buffer.from(await zip.arrayBuffer()));
    }
})().catch(error => { console.error(error); process.exitCode = 1; });
"""
        subprocess.run(["node", "-e", script, folder.resolve()], check=True, input=json.dumps(projects),
                       text=True, cwd=Path(__file__).resolve().parents[1] / "docs")
    return downloads


def actions(key, downloads, play, base="", build=None):
    filename = downloads[key]
    if filename.endswith(".zip"):
        label, target = "Download project (.zip)", filename
    else:
        label, target = "Download source (.rv)", "main.rv"
    link = f'<a href="{base}programs/{filename}" download="{target}">{label}</a>'
    if play:
        link += (f'<span><a href="{base}../index.html#play/{key}">Try in the playground ↗</a>'
                 ' (requires JavaScript)</span>')
    elif build:
        link += f'<a href="{escape(build)}">Build instructions</a>'
    return f'<p class="read-run">{link}</p>'


def lesson(item, downloads):
    parent = ('<a href="../gallery.html">Lantern gallery</a>' if "gallery" in item
              else '<a href="../index.html#lessons">Tutorials</a>')
    body = [f'<div class="eyebrow">{parent}</div>',
            f'<h1>{escape(item["title"])}</h1><p>{escape(item["description"])}</p>']
    if "gallery" in item:
        body.append(f'<img class="read-scene" src="../../compiled/scenes/{item["id"]}.png" '
                    f'alt="{escape(item["gallery"]["line"])}">')
    if item.get("controls"):
        body.append(f'<p><strong>Controls</strong> · {escape(item["controls"])}</p>')
    body.extend([f'<p><code>{escape(item["path"])}</code></p>',
                 actions(item["id"], downloads, True, "../")])
    if "exampleReplay" in item:
        # From file:// Chromium displays a linked JSON file in the tab,
        # ignoring download. A data URL saves it in both offline browsers.
        replay = base64.b64encode(item["exampleReplay"].encode()).decode("ascii")
        body.append(f'<p><a href="data:application/json;base64,{replay}" download="{item["id"]}.json">'
                    'Download replay (.json)</a></p>')
    if "starterCommands" in item:
        body.append('<details><summary>Start a local project with rustv1</summary>'
                    '<p>With the compiler and <a href="../lantern-web.html#export-from-the-terminal">offline manual</a>, '
                    'make a fresh copy and export it to HTML.</p>' + code(item["starterCommands"]) +
                    f'<p>Open <code>my-{escape(item["id"])}/game.html</code> in a browser.</p></details>')
    body.append(code(item["source"], "rustv"))
    if item.get("args"):
        body.append("<h2>Arguments</h2><ol>" + "".join(f'<li><code>{escape(arg)}</code></li>'
                                                      for arg in item["args"]) + "</ol>")
    for key, title in (("stdin", "Standard input"), ("output", "Expected output")):
        if item.get(key):
            body.append(f"<h2>{title}</h2>" + code(item[key]))
    body.append('<h2>Exercise</h2><p>' + escape(item["challenge"]) + '</p>')
    if checks := item.get("checks"):
        body.append('<table><thead><tr><th>Call</th><th>Expected return</th></tr></thead><tbody>')
        for case in checks["cases"]:
            body.append(f'<tr><td><code>{escape(case["call"])}</code></td>'
                        f'<td><code>{escape(case["answer"])}</code></td></tr>')
        body.append('</tbody></table><details><summary>Show a hint</summary>'
                    f'<p>{escape(checks["hint"])}</p></details>')
        name = downloads[item["id"] + "-tests"]
        body.append(f'<p><a href="../programs/{name}" download>Download project with tests (.zip)</a>. '
                    'Extract it, then run <code>rustv test</code> with a development SDK.</p>')
    if item.get("goal"):
        body.append('<details><summary>Target output</summary>' + code(item["goal"]) + "</details>")
    return "".join(body)


def declaration(entry, href, types):
    def linked(value):
        def link(match):
            name = match[0]
            if name not in types:
                return name
            return f'<a class="read-type" href="api-types.html#{types[name]}">{name}</a>'
        return TYPE_NAME.sub(link, escape(value))

    name = entry["name"]
    title = entry["returns"] if name in ("set", "list", "map") else name
    args = ", ".join(linked(t) + " " + escape(a) for t, a in zip(entry["types"], entry["args"], strict=True))
    return (f'<dt id="{escape(name)}"><a href="{escape(href)}">{escape(title)}</a>'
            f'({args}) → {linked(entry["returns"])}'
            + (' <span class="read-web">Playground</span>' if entry["browser"] else '') + '</dt>')


def reference(api, guides, types):
    modules = defaultdict(list)
    for item in api:
        modules[item["module"]].append(item)
    names = sorted(modules, key=lambda key: (key != "core", key))
    body = ['<div class="eyebrow">Quick reference</div><h1>API signatures</h1>',
            '<p>Find a call with your browser’s Find command. Choose its name for details and an example. '
            'The playground label marks calls available in the browser. '
            'Choose a type to see its fields and the other calls that accept or return it. '
            '<a href="api-types.html">Browse all types</a>.</p>',
            '<nav class="read-modules" aria-label="Modules">']
    for module in names:
        body.append(f'<a href="#module-{module}">{module}</a>')
    body.append('</nav>')
    for module in names:
        body.append(f'<h2 id="module-{module}">{module}</h2>')
        body.append(f'<p><a href="module-{module}.html">{escape(guides[module]["title"])} →</a></p>')
        body.append('<dl class="read-calls">')
        for entry in modules[module]:
            name = entry["name"]
            href = f'module-{module}.html#{name}'
            body.append(declaration(entry, href, types))
            body.append(f'<dd>{escape(entry["summary"])}</dd>')
        body.append('</dl>')
    return "".join(body)


def example_directory(manual, routes):
    """Support the browser's Find command even without a search script."""
    groups = defaultdict(list)
    uses = defaultdict(list)

    def add(group, item, url):
        title = escape(item["title"])
        link = f'<a href="{escape(url)}">{title}</a>'
        names = item["uses"]
        for name in names:
            uses[name].append((url, link))
        calls = " · ".join(escape(name) for name in names)
        groups[group].append(f'<li>{link}<div>{calls}</div></li>')

    for item in manual["lessons"]:
        add("Lessons", item, reading_link("#play/" + item["id"], routes))
    for item in manual["guideExamples"]:
        add("Chapter examples", item, reading_link(item["back"], routes))
    for module, guide in manual["apiGuides"].items():
        for item in guide["topics"]:
            add(module, item, routes[f'api/{module}/{item["id"]}'])
    body = ['<div class="eyebrow">API reference</div><h1>Worked examples</h1>',
            '<p>Find a task or a call such as <code>archive.file</code> with your browser’s Find command. '
            'Each title opens the program. Calls are listed in order of first use.</p>',
            '<nav class="read-modules" aria-label="Example groups">']
    for i, name in enumerate(groups):
        body.append(f'<a href="#group-{i}">{escape(name)}</a>')
    body.append('</nav>')
    for i, (name, rows) in enumerate(groups.items()):
        body.append(f'<h2 id="group-{i}">{escape(name)}</h2><ul class="read-examples">{"".join(rows)}</ul>')
    return "".join(body), uses


def module_page(name, guide, entries, routes, downloads, types, uses):
    # Only Markdown-generated anchors can carry these internal routes. HTML
    # in code samples and authored Markdown has already been escaped.
    def prose(fragment):
        return re.sub(r'(?<=<a href=")#[^"]+', lambda m: reading_link(m[0], routes), fragment)

    long_guide = len(guide["topics"]) > 6
    outline = (f'<details class="chapter-menu"><summary>Browse {len(guide["topics"])} topics</summary><nav>'
               if long_guide else '<nav class="chapter-menu" aria-label="On this page">')
    body = [f'<div class="eyebrow"><a href="reference.html#module-{name}">API / {name}</a></div>',
            f'<h1>{escape(guide["title"])}</h1>', prose(guide["intro"]),
            outline]
    statement = entries[guide["topics"][0]["calls"][0]]["statement"]
    if statement:
        body.insert(2, f'<p><code>{escape(statement)}</code></p>')
    for topic in guide["topics"]:
        body.append(f'<a href="#topic-{topic["id"]}">{escape(topic["title"])}</a>')
    body.append('</nav></details>' if long_guide else '</nav>')
    for topic in guide["topics"]:
        anchor = topic["id"]
        body.extend([f'<h2 id="topic-{anchor}">{escape(topic["title"])}</h2>',
                     prose(topic["html"]), code(topic["source"], "rustv")])
        if "output" in topic:
            body.append(example_output(topic["output"], topic["play"]))
        build = reading_link(topic["build"], routes) if "build" in topic else None
        body.append(actions(f"api-{name}-{anchor}", downloads, topic["play"], build=build))
        if "after" in topic:
            body.append(prose(topic["after"]))
        body.append('<dl class="read-calls details">')
        for key in topic["calls"]:
            entry = entries[key]
            usage = ""
            if entry["statement"] and entry["statement"] != statement:
                usage += f'<p><code>{escape(entry["statement"])}</code></p>'
            if entry.get("awaitRust"):
                usage += '<p>Use <code>await_rust</code> to obtain the result shown above.</p>'
            body.extend([declaration(entry, "#" + key, types), '<dd>', prose(entry["description"]), usage,
                         f'<a href="#topic-{anchor}">See example ↑</a>'])
            own = routes[f'api/{name}/{anchor}']
            others = [link for url, link in uses[key] if url != own]
            if others:
                label = "1 more example" if len(others) == 1 else f"{len(others)} more examples"
                body.append(f'<details class="read-related"><summary>{label}</summary><ul>')
                body.extend(f"<li>{link}</li>" for link in others)
                body.append('</ul></details>')
            body.append('</dd>')
        body.append('</dl>')
    return "".join(body)


def write_reading_view(site, manual, chapters, renderer):
    root = site / "read"
    version = manual["version"]
    page(root, "index.html", "Contents", index(manual), version, "home")
    downloads = write_programs(root, manual)
    page(root, "gallery.html", "Lantern gallery", gallery(manual["lessons"]), version, "gallery")
    guides = manual["apiGuides"]
    routes = api_routes(guides)
    entries = {item["name"]: item for item in manual["api"]}
    types = manual["apiTypes"]
    directory, uses = example_directory(manual, routes)
    page(root, "examples.html", "Worked examples", directory, version, "api?examples=1")
    page(root, "reference.html", "API signatures", reference(manual["api"], guides, types), version, "api")
    for name, guide in guides.items():
        body = module_page(name, guide, entries, routes, downloads, types, uses)
        page(root, f"module-{name}.html", guide["title"], body, version, "api/" + name)
    for key, info in manual["pages"].items():
        related = type_references(types, entries, routes) if key == "api-types" else None
        content = chapter_html(renderer, chapters[key], routes, downloads, types, related)
        page(root, key + ".html", info["label"], chapter(manual["pages"], key, content),
             version, "guide/" + key)
    for item in manual["lessons"]:
        page(root, "lessons/" + item["id"] + ".html", item["title"], lesson(item, downloads),
             version, "play/" + item["id"])
    lessons = {item["path"]: item["id"] for item in manual["lessons"]}
    for key, source in manual["sources"].items():
        label = "Source file"
        prefix = "../" * len(Path(key).parts)
        section = manual["sourceSections"].get(key)
        if section:
            guide = section["key"]
            label = (f'<a href="{prefix}{guide}.html#{section["anchor"]}">'
                     f'← {escape(manual["pages"][guide]["label"])}</a>')
        controls = actions(lessons[key], downloads, True, prefix) if key in lessons else ""
        language = {".rv": "rustv", ".rs": "rust"}.get(Path(key).suffix, "")
        page(root, "sources/" + key + ".html", key,
             f'<div class="eyebrow">{label}</div><h1 class="read-file">{escape(key)}</h1>'
             + controls + code(source, language),
             version, "source/" + quote(key))
    highlight_sources(root, entries)
