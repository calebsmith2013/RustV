"""Check the script-free, printable manual, including links inside the zip."""
import base64
from html.parser import HTMLParser
from io import BytesIO
from pathlib import Path
from urllib.parse import unquote, urlsplit
import json
import posixpath
import re
import zipfile


class Document(HTMLParser):
    def __init__(self, name, contents):
        super().__init__()
        self.ids, self.links, self.code = set(), set(), []
        self.languages = []
        self.outputs, self.references = [], set()
        self.type_calls, self.current_type = {}, None
        self.in_output = False
        self.in_block = False
        self.output_labels = re.findall(r'<figure class="api-output"><figcaption>([^<]*)</figcaption>',
                                        contents.decode())
        self.name = name
        self.feed(contents.decode())
        self.close()

    def handle_starttag(self, tag, attrs):
        attrs = dict(attrs)
        assert tag != "script", self.name
        if "id" in attrs:
            anchor = attrs["id"]
            assert anchor and anchor not in self.ids, (self.name, anchor)
            self.ids.add(anchor)
        for attribute in ("href", "src"):
            if attribute in attrs:
                self.links.add(attrs[attribute])
        if tag == "details" and "type-calls" in attrs.get("class", "").split():
            self.current_type = attrs["id"].removeprefix("uses-")
            self.type_calls[self.current_type] = []
        if tag == "a" and self.current_type:
            self.type_calls[self.current_type].append(attrs["href"])
        if tag == "pre":
            self.in_block = True
            self.code.append("")
            self.languages.append(attrs.get("aria-label"))
        if self.in_block and tag == "a" and attrs.get("class") == "code-ref":
            assert self.languages[-1] == "RustV", (self.name, attrs["href"])
            self.references.add(attrs["href"])
        if tag == "samp":
            self.in_output = True
            self.outputs.append("")

    def handle_endtag(self, tag):
        if tag == "details":
            self.current_type = None
        if tag == "pre":
            self.in_block = False
        if tag == "samp":
            self.in_output = False

    def handle_data(self, text):
        if self.in_block:
            self.code[-1] += text
        if self.in_output:
            self.outputs[-1] += text


build = Path(__file__).resolve().parents[1] / "build"
with zipfile.ZipFile(build / "rustv-docs.zip") as archive:
    names = set(archive.namelist())
    docs = {name: Document(name, archive.read(name)) for name in names
            if name.startswith("read/") and name.endswith(".html")}
    paths = archive.read("compiled/manual.js").decode()
    manual = json.loads(paths.split(" = ", 1)[1].strip().removesuffix(";"))
    replays = {f'read/lessons/{item["id"]}.html': "data:application/json;base64," +
               base64.b64encode(item["exampleReplay"].encode()).decode("ascii")
               for item in manual["lessons"] if "exampleReplay" in item}
    assert b'href="read/index.html"' in archive.read("index.html")
    assert b'href="read/reference.html"' in archive.read("index.html")
    for name, doc in docs.items():
        for link in doc.links:
            if link == replays.get(name):
                continue
            parts = urlsplit(link)
            if parts.scheme in ("https", "http", "mailto"):
                continue
            assert not parts.scheme and not parts.netloc and not parts.path.startswith("/"), link
            target = (posixpath.normpath(posixpath.join(posixpath.dirname(name), unquote(parts.path)))
                      if parts.path else name)
            assert target in names, (name, link, target)
            if target in docs and parts.fragment:
                assert unquote(parts.fragment) in docs[target].ids, (name, link, target)
    for key, page in manual["pages"].items():
        doc = docs["read/" + key + ".html"]
        for heading in page["headings"]:
            assert heading["anchor"] in doc.ids, (key, heading)
    assert "module-core.html#set_insert" in docs["read/collections.html"].links
    assert "../index.html#play/api-lantern-paint-a-tile-map?tool=tiles" in docs["read/lantern-sketch.html"].links
    assert "module-seq.html#seq.fold" in docs["read/standard.html"].links
    for module in manual["modules"]:
        assert f"module-{module}.html" in docs["read/standard.html"].links, module

    def check_download(doc, key, source, files, prefix=""):
        path = "programs/" + key + (".zip" if files else ".rv")
        assert prefix + path in doc.links, (key, path)
        data = archive.read("read/" + path)
        if files:
            with zipfile.ZipFile(BytesIO(data)) as project:
                assert project.testzip() is None and len(project.namelist()) == 1 + len(files)
                assert project.read("main.rv").decode() == source, key
                for name, payload in files:
                    assert project.read(base64.b64decode(name).decode()) == base64.b64decode(payload)
        else:
            assert data.decode() == source, key

    attachments = {lesson["id"]: lesson.get("files", []) for lesson in manual["lessons"]}
    for item in manual["guideExamples"]:
        key, chapter = item["id"], item["chapter"]
        doc = docs[f"read/{chapter}.html"]
        assert item["source"] in doc.code and item["back"].split("/")[-1] in doc.ids, key
        assert f'data-example="{key}"' in manual["pages"][chapter]["html"], key
        assert "../index.html#play/" + key in doc.links, key
        check_download(doc, key, item["source"], item["files"])
        if "output" in item:
            assert item["output"] in doc.outputs, key
    for name in ["language", "lessons/readings", "module-seq", "sources/examples/station_report.rv"]:
        assert b'class="tok-keyword"' in archive.read(f"read/{name}.html"), name
    embedded = docs["read/embedded.html"]
    prices = [(lang, text) for lang, text in zip(embedded.languages, embedded.code, strict=True)
              if "with_price(" in text]
    assert [lang for lang, _ in prices] == ["RustV", "Rust"], prices
    for key in manual["sources"]:
        expected = {".rv": "RustV", ".rs": "Rust"}.get(Path(key).suffix)
        if expected:
            assert docs["read/sources/" + key + ".html"].languages == [expected], key
    # The greeting uses +. The follow-up in the prose links to text_join.
    assert "module-core.html#text_join" in docs["read/getting-started.html"].links
    for name, link in [
        ("getting-started", "module-core.html#print"),
        ("module-archive", "module-archive.html#archive.file"),
        ("module-seq", "module-text.html#text.lower"),
        ("sequences", "module-core.html#int_text"),
        ("lessons/hello", "../module-core.html#print"),
        ("sources/examples/station_report.rv", "../../module-seq.html#seq.filter_map"),
    ]:
        assert link in docs[f"read/{name}.html"].references, (name, link)
    reference = docs["read/reference.html"]
    examples = docs["read/examples.html"]
    assert "examples.html" in docs["read/index.html"].links
    assert "../index.html#api?examples=1" in examples.links
    assert "module-archive.html#topic-choose-permissions-for-the-output-file" in examples.links
    for item in manual["guideExamples"]:
        _, chapter, anchor = item["back"].split("/")
        assert f"{chapter}.html#{anchor}" in examples.links
    types = docs["read/api-types.html"]
    expected = {}
    for entry in manual["api"]:
        parts = " ".join([*entry["types"], entry["returns"]])
        for key in set(re.findall(r"[A-Za-z_]\w*(?:\.[A-Za-z_]\w*)?", parts)):
            if key not in manual["apiTypes"]:
                continue
            anchor = manual["apiTypes"][key]
            assert "api-types.html#" + anchor in reference.links, key
            expected.setdefault(anchor, set()).add(f'module-{entry["module"]}.html#{entry["name"]}')
    assert types.type_calls.keys() == expected.keys()
    for anchor, targets in expected.items():
        assert sorted(types.type_calls[anchor]) == sorted(targets), anchor
    for name, anchor in manual["apiTypes"].items():
        assert anchor in types.ids, name
    assert "api-types.html" in reference.links
    assert "api-types.html#archivewriter" in docs["read/module-archive.html"].links
    assert "api-types.html#gitentry" in docs["read/api-types.html"].links
    for entry in manual["api"]:
        assert entry["name"] in reference.ids, entry
    for key, guide in manual["apiGuides"].items():
        name = f"module-{key}.html"
        doc = docs["read/" + name]
        assert name in reference.links, name
        assert doc.code == [topic["source"] for topic in guide["topics"]], name
        examples_with_output = [topic for topic in guide["topics"] if "output" in topic]
        assert doc.outputs == [topic["output"] for topic in examples_with_output], name
        assert doc.output_labels == ["Playground output" if topic["play"] else "Program output"
                                     for topic in examples_with_output], name
        for topic in guide["topics"]:
            assert "topic-" + topic["id"] in doc.ids
            assert name + "#topic-" + topic["id"] in examples.links
            example_id = f'api-{key}-{topic["id"]}'
            files = topic.get("files") or attachments.get(topic.get("assets"), [])
            check_download(doc, example_id, topic["source"], files)
            if "use rust url;" in topic["source"]:
                assert not topic["play"] and len(files) == 2
                for encoded_name, payload in files:
                    filename = base64.b64decode(encoded_name).decode()
                    assert filename in {"Cargo.toml", "Cargo.lock"}
                    assert base64.b64decode(payload) == (build.parent / "examples/rust_url" / filename).read_bytes()
            if topic["play"]:
                assert f'../index.html#play/api-{key}-{topic["id"]}' in doc.links
            else:
                assert topic["build"].replace("#guide/api/", "api.html#") in doc.links
            for call in topic["calls"]:
                assert call in doc.ids and name + "#" + call in reference.links, call
    assert "gallery.html" in docs["read/index.html"].links
    assert "gallery.html" in docs["read/playground.html"].links
    gallery = docs["read/gallery.html"]
    for lesson in manual["lessons"]:
        assert "lessons/" + lesson["id"] + ".html" in examples.links
        doc = docs["read/lessons/" + lesson["id"] + ".html"]
        prefix = [lesson["starterCommands"]] if "gallery" in lesson else []
        assert doc.code[:len(prefix) + 1] == [*prefix, lesson["source"]], lesson["id"]
        check_download(doc, lesson["id"], lesson["source"], attachments[lesson["id"]], "../")
        if checks := lesson.get("checks"):
            project_name = f'programs/{lesson["id"]}-tests.zip'
            assert "../" + project_name in doc.links
            with zipfile.ZipFile(BytesIO(archive.read("read/" + project_name))) as project:
                assert project.testzip() is None
                assert project.read("main.rv").decode() == lesson["source"]
                assert project.read(f'tests/{checks["name"]}.rv').decode() == checks["tests"]
        if "gallery" in lesson:
            frame = "compiled/scenes/" + lesson["id"] + ".png"
            assert archive.read(frame).startswith(b"\x89PNG\r\n\x1a\n")
            assert "../" + frame in gallery.links and "../../" + frame in doc.links
            assert "lessons/" + lesson["id"] + ".html" in gallery.links
            assert "../gallery.html" in doc.links
        if "exampleReplay" in lesson:
            replay = "programs/" + lesson["id"] + ".json"
            assert replays[doc.name] in doc.links
            assert archive.read("read/" + replay).decode() == lesson["exampleReplay"]
        if lesson["path"] in manual["sources"]:
            source = docs["read/sources/" + lesson["path"] + ".html"]
            base = "../" * len(Path(lesson["path"]).parts)
            check_download(source, lesson["id"], lesson["source"], attachments[lesson["id"]], base)
        if lesson["output"]:
            assert lesson["output"] in doc.code, lesson["id"]
    for key, text in manual["sources"].items():
        assert docs["read/sources/" + key + ".html"].code == [text], key
    assert "../../collections.html#count-valid-reports" in docs["read/sources/examples/station_report.rv.html"].links
    for index, name in enumerate(["ordered-sets", "readings", "station-report"]):
        assert docs["read/collections.html"].code[index] == docs[f"read/lessons/{name}.html"].code[0]
        assert f'data-example="{name}"' in manual["pages"]["collections"]["html"]
        assert f"programs/{name}.rv" in docs["read/collections.html"].links
        assert "../index.html#play/" + name in docs["read/collections.html"].links
    print(f"Checked {len(docs)} offline HTML pages and {sum(len(doc.links) for doc in docs.values())} links")
