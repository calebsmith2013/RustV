// SPDX-License-Identifier: GPL-3.0-only
// Batch-export the prepared gallery through the same exporter as the editor.
"use strict";
const fs = require("node:fs");
const path = require("node:path");
const {projectPage} = require("../docs/project.js");
const folder = process.argv[2];
const manual = process.argv[3] || path.join(__dirname, "../build/site");
function compiled(name) {
    const text = fs.readFileSync(path.join(manual, "compiled", name + ".js"), "utf8");
    return JSON.parse(text.slice(text.indexOf(" = ") + 3).trim().replace(/;$/, ""));
}
const template = compiled("player");
const compiler = compiled("compiler");
for (const game of JSON.parse(fs.readFileSync(0, "utf8"))) {
    const read = (name, encoding) => fs.readFileSync(path.join(folder, "source", name), encoding);
    const page = projectPage(template, compiler, {
        source: read(game.id + ".rv", "utf8"),
        args: game.args,
        stdin: game.stdin,
        assets: (game.assets || []).map(name => [name, read(name)]),
        hint: game.controls,
        replay: game.replay && read(game.id + ".json", "utf8")
    });
    fs.writeFileSync(path.join(folder, game.id + ".html"), page);
}
