// Exercise the public reference against the worker shipped with the same build.
"use strict";
const fs = require("node:fs");
const path = require("node:path");
const assert = require("node:assert/strict");
const {highlight, usedCalls} = require("../docs/highlight.js");
const {projectArchive, projectFiles} = require("../docs/project.js");
const build = path.resolve(__dirname, "../build");
const {createRunner, operations} = require(path.join(build, "worker.cjs"));
const binary = new WebAssembly.Module(fs.readFileSync(path.join(build, "rustv-frontend.wasm")));
const assignment = fs.readFileSync(path.join(build, "site/compiled/manual.js"), "utf8");
const manual = JSON.parse(assignment.slice(assignment.indexOf(" = ") + 3).trim().replace(/;$/, ""));
const calls = new Map(manual.api.map(item => [item.name, item]));
const documented = new Set(), playable = new Set();
let examples = 0, outputs = 0;

assert.equal(calls.size, manual.api.length);
assert.deepEqual(Object.values(manual.apiGroups).flat().sort(), Object.keys(manual.apiGuides).sort());

const renamed = [
    "use std archive as pack;",
    "fn print(text line) {}",
    'fn main() { print("pack.finish()"); // pack.link()',
    "    let values = list<text>();",
    "    pack.file(); pack.file ();",
    "}",
].join("\n");
assert.deepEqual(usedCalls(renamed, calls), ["list", "archive.file"]);
const typed = "use std json as data; fn main() { let rows = data.decode::<list<(text, option<int>)>>(raw); }";
assert.deepEqual(usedCalls(typed, calls), ["json.decode"]);
assert.deepEqual(usedCalls("fn main() { json.decode::<int>; }", calls), []);
assert.deepEqual(usedCalls("fn main() { json.decode::<fn(int) -> list<int>>(raw); }", calls), ["json.decode"]);
assert.deepEqual(usedCalls("fn main() { json.decode::<map<text, list<int>>>(raw); }", calls), ["json.decode"]);
assert.deepEqual(usedCalls("fn main() { list<fn(int) -> list<int>>(); map<text, (int, bool)>(); }", calls),
    ["list", "map"]);
assert.deepEqual(usedCalls("use lantern as art; fn main() { let next = art.Tile::{value: x, ..old}; }", calls), ["lantern.Tile"]);
assert.deepEqual(usedCalls("use std grid as g; fn main() { let g.Cell::{x, ..} = at; }", calls), ["grid.Cell"]);
const callbacks = [
    'use std seq as items;',
    'use std text as words;',
    'fn main() {',
    '    let labels = items.map(["Ada", "a,b)"], words.lower);',
    '    let texts = items.map(items.filter([1, 2], valid), int_text);',
    '    let numbers = items.filter_map(texts, parse_int);',
    '}',
].join("\n");
assert.deepEqual(usedCalls(callbacks, calls), ["seq.map", "text.lower", "seq.filter", "int_text", "seq.filter_map", "parse_int"]);
const callbackLinks = new Map(Array.from(calls, ([name, item]) => [name, {types: item.types, title: name, href: "#api/" + name}]));
assert.match(highlight(callbacks, null, callbackLinks), /href="#api\/text.lower"/);
assert.deepEqual(usedCalls('fn main() { custom(rows, text.lower); seq.fold(rows, int_text, add); }', calls), ["seq.fold"]);
assert.deepEqual(usedCalls('fn int_text(int n) -> text { return ""; } fn main() { seq.map([1], int_text); }', calls), ["seq.map"]);
const links = new Map([["archive.file", {href: "#api/archive.file", title: 'write "x" <file>'}]]);
const marked = highlight(renamed, null, links);
assert.equal(marked.match(/class="code-ref"/g).length, 2);
assert.equal(marked.match(/tabindex="-1"/g).length, 1);
assert.match(marked, /title="write &quot;x&quot; &lt;file&gt;"/);
assert.doesNotMatch(highlight(renamed), /<a /);
const template = String.raw`use std math as m;
    print(f"☾ {{m.sin(1.0)}} {m.cos(2.0):.3} {name:>8} {if ready { \"m.tan(3.0)\" } else { \"<i>\" }}");`;
assert.deepEqual(usedCalls(template, calls), ["print", "math.cos"]);
assert.match(highlight(template, "math.cos"), /class="api-highlight">cos</);
assert.doesNotMatch(highlight(template), /<i>/);
assert.match(highlight(template), /class="tok-number">:\.3</);
assert.match(highlight(template), /class="tok-number">:&gt;8</);
const nestedFields = String.raw`use std math as m;
    print(f"{{{text_join(["m.sin(3.0)", "}:🎵//", "<b>"], ", ")}}} {f"{m.cos(1.0):.2}":>8}");`;
assert.deepEqual(usedCalls(nestedFields, calls), ["print", "text_join", "math.cos"]);
assert.match(highlight(nestedFields, "math.cos"), /class="api-highlight">cos</);
assert.doesNotMatch(highlight(nestedFields), /<b>/);
assert.match(highlight(nestedFields), /class="tok-number">:\.2</);
for (const source of [template, nestedFields, 'f" unfinished {call(1)', 'f"{{{n}}}"', 'f"\\u{7b} {label} \\u{7d}"']) {
    const plain = highlight(source).replace(/<[^>]*>/g, "").replaceAll("&quot;", '"')
        .replaceAll("&lt;", "<").replaceAll("&gt;", ">").replaceAll("&amp;", "&");
    assert.equal(plain, source);
}
for (const program of [...manual.lessons, ...manual.guideExamples]) {
    assert.deepEqual(program.uses, usedCalls(program.source, calls), program.id);
    assert.equal(!!program.live, program.uses.includes("lantern.run") || program.uses.includes("lantern.sketch"), program.id);
}

for (const [moduleName, guide] of Object.entries(manual.apiGuides)) {
    assert.ok(guide.title && guide.intro && guide.topics.length, moduleName);
    for (const topic of guide.topics) {
        const id = moduleName + "/" + topic.id;
        assert.deepEqual(topic.uses, usedCalls(topic.source, calls), id);
        assert.ok(topic.title && topic.html && topic.source && topic.calls.length, id);
        const imports = topic.source.replace(/\/\/[^\n]*|"(?:\\.|[^"\\\n])*"?/g, " ")
            .replace(/\b(use\s+(?:(?:std|sdk|lantern)\s+)?\w+)\s+as\s+\w+\s*;/g, "$1;");
        for (const name of topic.calls) {
            const item = calls.get(name);
            assert.equal(item.module, moduleName, name);
            assert.equal(item.topic, topic.id, name);
            assert.ok(item.description && item.summary, name);
            assert.ok(imports.includes(item.statement), name + " import");
            assert.ok(!documented.has(name), name);
            assert.ok(topic.uses.includes(name), name);
            documented.add(name);
            assert.equal(item.browser, topic.play, name + " needs a matching example");
            if (topic.play) playable.add(name);
        }
        if (!topic.play) {
            assert.match(topic.build, /^#guide\/api\//, id);
            continue;
        }
        const files = topic.assets ? manual.lessons.find(l => l.id === topic.assets).files : [];
        const assets = files.map(([name, data]) =>
            [Buffer.from(name, "base64").toString(), Buffer.from(data, "base64")]);
        const run = createRunner();
        let result = run({binary, source: topic.source, assets, args: [], stdin: ""});
        assert.ok(!result.error, id + " " + result.error);
        assert.equal(result.stdout, topic.output || "", id + " playground output");
        if (topic.output) outputs++;
        assert.equal(topic.live, !!result.game, id);
        if (topic.live) {
            // Exercise a press, release, second press and clean exit. Includes
            // both starting and stopping a voice and receiving typed text.
            const pad = {buttons: [true], axes: [1, 0, 0, 0, -1, 0.8]};
            for (const devices of [{keys: ["Space"], text: "A", pad}, {}, {left: true}, {}, {keys: ["Escape"]}]) {
                assert.ok(result.game && result.frame, id + " " + (result.error || result.stderr));
                result = run({type: "step", devices});
            }
            assert.ok(!result.game, id);
        }
        assert.equal(result.status, 0, id + " " + (result.error || result.stderr));
        examples++;
    }
}
assert.deepEqual(documented, new Set(calls.keys()));
assert.deepEqual(playable, new Set(operations()));

async function checkProjects() {
    const folder = path.join(build, "site/read/programs");
    const downloads = fs.readdirSync(folder).filter(name => name.endsWith(".zip"));
    const projects = [...manual.lessons, ...manual.guideExamples];
    for (const {id, source, files = [], checks} of manual.lessons) {
        if (!checks) continue;
        const test = ["tests/" + checks.name + ".rv", checks.tests].map(text => Buffer.from(text).toString("base64"));
        projects.push({id: id + "-tests", source, files: [...files, test]});
    }
    for (const [module, guide] of Object.entries(manual.apiGuides)) {
        for (const topic of guide.topics) {
            if (topic.assets || topic.files) projects.push({id: "api-" + module + "-" + topic.id, source: topic.source,
                files: topic.files || manual.lessons.find(item => item.id === topic.assets).files});
        }
    }
    const attached = projects.filter(item => item.files?.length);
    assert.deepEqual(downloads.sort(), attached.map(item => item.id + ".zip").sort());
    for (const {id, source, files} of attached) {
        const zip = projectArchive(source, projectFiles(files));
        assert.deepEqual(fs.readFileSync(path.join(folder, id + ".zip")), Buffer.from(await zip.arrayBuffer()), id);
    }
    return attached.length;
}
checkProjects().then(projects => console.log("Checked", documented.size, "API entries and ran", examples,
    "examples covering", playable.size, "playground calls with", outputs, "verified outputs and", projects, "project ZIPs"))
    .catch(error => { console.error(error); process.exitCode = 1; });
