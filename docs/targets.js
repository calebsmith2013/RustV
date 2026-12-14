// SPDX-License-Identifier: GPL-3.0-only
// Static guidance for the current project. Never evaluate code or assemble
// shell commands from a user's filenames, arguments or module names.
"use strict";

const projectTargets = (() => {
    const syntax = typeof module === "undefined" ? {sourceDeclarations, callSites} : require("./highlight.js");
    const testFile = typeof module === "undefined" ? isTestSource : require("./project.js").isTestSource;

    function scan({source, assets = []}, entries, profiles) {
        const decoder = new TextDecoder("utf-8", {fatal: true, ignoreBOM: true});
        const sources = [["main.rv", source]];
        for (const [name, data] of assets) {
            if (name.endsWith(".rv")) sources.push([name, decoder.decode(data)]);
        }
        const calls = new Map(), blockers = new Map();
        const full = new Set(), graphics = new Set(), excluded = new Set();
        const packages = new Set(), crates = new Set();
        let main = false, native = false, host = false, engine = false, testCount = 0, testFiles = 0;
        function standard(name) {
            if (profiles.full.includes(name)) full.add(name);
            if (profiles.graphics.includes(name)) graphics.add(name);
            if (!profiles.compiledWeb.includes(name)) excluded.add(name);
        }
        for (const [file, text] of sources) {
            const declarations = syntax.sourceDeclarations(text);
            testCount += (declarations.program.match(/\bfn\s+test_\w*\s*[(<]/g) || []).length;
            if (testFile(file)) { testFiles++; continue; }
            main ||= /\bfn\s+main\s*\(/.test(declarations.program);
            function record(group, key, site, label, api) {
                if (group.has(key)) return;
                const {start, end} = site;
                const line = text.slice(0, start).split("\n").length;
                group.set(key, {file, start, end, line, label, api});
            }
            for (const item of declarations.imports) {
                const {kind, name} = item;
                if (kind === "local") continue;
                const label = "use " + (kind === name ? "" : kind + " ") + name;
                if (kind === "std") {
                    standard(name);
                    continue;
                }
                if (kind === "lantern" && name === "lantern") {
                    graphics.add("lantern");
                    continue;
                }
                if (kind === "sdk") packages.add(name);
                else if (kind === "rust") crates.add(name);
                else if (kind === "native") native = true;
                else if (kind === "lantern" && name === "engine") host = true;
                else continue;
                record(blockers, label, item, label);
            }
            for (const site of syntax.callSites(text, entries, declarations)) {
                const {name} = site, entry = entries.get(name);
                record(calls, name, site, name, name);
                if (entry.platform === "standard") standard(entry.module);
                if (entry.module === "io" && !entry.browser) excluded.add(name);
                if (profiles.fullCalls.includes(name)) full.add(name);
                if (entry.module === "lantern") {
                    graphics.add("lantern");
                    if (entry.platform === "engine") engine = true;
                }
                if (entry.platform === "sdk") packages.add(entry.module);
                if (entry.platform === "native") native = true;
                if (entry.module === "engine") host = true;
                if (!entry.browser) record(blockers, name, site, name, name);
            }
        }
        const drawing = ["lantern.run", "lantern.sketch", "lantern.frame"].some(name => calls.has(name));
        const playable = main && drawing && !blockers.size;
        return {files: sources.length, calls, blockers, full, graphics, excluded, packages,
            crates, main, native, host, engine, drawing, playable, testCount, testFiles};
    }

    function commands(report, tests) {
        if (report.native || report.host) return ["rustv doctor --quick"];
        const lines = [];
        if (report.crates.size || report.packages.size || report.full.size || report.engine) {
            lines.push("rustv doctor --quick");
        }
        lines.push(report.main ? "rustv check" : "rustv check --lib");
        if (tests || report.testCount) lines.push("rustv test");
        if (report.playable) lines.push(report.testCount ? "rustv play --tests" : "rustv play");
        else if (report.main) lines.push("rustv run");
        return lines;
    }
    return {scan, commands};
})();

if (typeof module !== "undefined") module.exports = projectTargets;

function targetPanel() {
    return '<details id="project-targets"><summary>Run this project<span class="target-summary"></span></summary>' +
        '<div class="target-body"></div></details>';
}

function targetControls(read, select, tests, discoverTests) {
    const panel = $("#project-targets"), summary = panel.querySelector(".target-summary");
    const body = panel.querySelector(".target-body");
    const entries = new Map(MANUAL.api.map(entry => [entry.name, entry]));
    const list = values => Array.from(values, name => "<code>" + html(name) + "</code>").join(", ");
    let timer;

    function local(report) {
        const {packages, crates, full, graphics, engine, host, native} = report;
        const notes = [];
        if (native) notes.push('Use a <a href="#guide/native">native library</a> and a C or C++ host.');
        if (host) notes.push('Use a <a href="#guide/embedded">synchronous Lantern host</a>.');
        if (crates.size) notes.push('Declare ' + list(crates) +
            ' in <a href="#guide/toolchain/importing-a-cargo-dependency">Cargo.toml</a> with the full toolchain.');
        if (packages.size) notes.push('Install a kit with the <a href="#guide/portable-sdk/select-sdk-packages">SDK ' +
            (packages.size === 1 ? 'package' : 'packages') + '</a> ' + list(packages) + '.');
        if (full.size) {
            const linux = full.has("desktop") || full.has("document");
            notes.push('Use the <a href="#guide/toolchain">full ' + (linux ? 'Linux ' : '') + 'SDK</a> for ' + list(full) + '.');
        }
        if (report.playable) notes.push('Use the <a href="#guide/lantern-web/preview-a-game-while-you-edit">offline manual</a> ' +
            'with a graphics-enabled SDK to play in your browser.');
        else if (graphics.size && !full.size && !crates.size && !engine) notes.push(
            'Choose an SDK with <a href="#guide/portable-sdk/skip-graphics-for-command-line-programs">graphics</a> for ' +
            list(graphics) + '.');
        if (engine) notes.push('Native rendering needs the <a href="#guide/lantern/build-the-development-sdk">Lantern SDK</a>.');
        if (!notes.length) notes.push('Start with the <a href="#guide/toolchain/rustv-projects">standard SDK</a>.');
        return notes.join(" ");
    }

    function browser(report) {
        const {calls, blockers, drawing, excluded, playable} = report;
        if (blockers.size) return 'These imports or calls need a native toolchain. Choose a file to select the source.';
        if (report.testCount && !report.main) return 'Choose <strong>Run tests</strong> to check this library without a main function.';
        if (!calls.size) return 'No calls from the API index found yet. Press Run to check the program.';
        let text = 'The playground supports the listed calls. Press Run to try this code.';
        if (playable) {
            text += ' Choose <a href="#guide/lantern-web/save-a-game-in-the-playground">HTML</a> after a successful run.';
            if (excluded.size) text += ' The compiled Web SDK omits ' + list(excluded) + '.';
            else text += ' For compiled WebAssembly, check the <a href="#guide/lantern-web/what-runs-in-a-compiled-game">Web SDK limits</a>.';
        } else if (drawing) text += ' Add a main function before exporting.';
        else if (report.main) text += ' Choose <a href="#guide/cli/export-a-console-program">HTML</a> after a successful run to save an offline console.';
        return text;
    }

    function render() {
        clearTimeout(timer);
        if (!panel.isConnected) return;
        body.inert = false;
        body.removeAttribute("aria-busy");
        const draft = read();
        let report;
        try {
            report = projectTargets.scan(draft, entries, MANUAL.targetProfiles);
        } catch (error) {
            discoverTests(0);
            summary.textContent = "Check the source files";
            body.textContent = error.message;
            return;
        }
        const {files, calls, blockers} = report;
        discoverTests(report.testCount);
        const sites = Array.from((blockers.size ? blockers : calls).values());
        const issue = blockers.size > 0;
        summary.textContent = files + (files === 1 ? " file" : " files") + " · " +
            (issue ? "Native tools needed" : calls.size + (calls.size === 1 ? " known call" : " known calls"));
        summary.classList.toggle("needs-native", issue);
        if (!panel.open) { body.replaceChildren(); return; }
        const rows = sites.map(({file, line, label, api}, i) => {
            const code = "<code>" + html(label) + "</code>";
            const name = api ? '<a href="#api/' + html(api) + '">' + code + '</a>' : code;
            const to = html(file) + " · " + line;
            return '<li>' + name + '<button type="button" data-site="' + i + '" title="' + to +
                '" aria-label="Select ' + html(label) + ' in ' + html(file) + ' on line ' + line +
                '"><span>' + html(file) + '</span> · ' + line + '</button></li>';
        });
        const commands = projectTargets.commands(report, tests).join("\n");
        const download = tests ? "Extract <strong>Project with tests</strong>" : draft.assets.length ?
            "Extract the downloaded ZIP" : "Download <code>main.rv</code>";
        body.innerHTML = '<section><h2>Playground</h2><p>' + browser(report) + '</p>' +
            (rows.length ? '<ul>' + rows.join("") + '</ul>' : '') +
            '<p class="target-note">This list covers recognized calls in application files, including unused code. ' +
            (report.testFiles ? 'Separate test files run only with Run tests. ' : '') +
            'It cannot verify types, inputs or <a href="#guide/playground/understand-the-browser-target">runtime limits</a>.</p></section>' +
            '<section><h2>Development SDK</h2><p>' + local(report) + '</p><p>' + download +
            ' and open a terminal in its folder.</p><pre><code>' + html(commands) + '</code>' +
            '<button type="button" id="copy-targets" aria-label="Copy project commands" title="Copy project commands">' +
            icon("copy") + '</button></pre></section>';
        body.querySelector("#copy-targets").onclick = () => copy(commands, "Commands copied");
        for (const button of body.querySelectorAll("[data-site]")) {
            button.onclick = () => select(sites[Number(button.dataset.site)]);
        }
    }
    panel.ontoggle = render;
    return function refresh(immediate = false) {
        clearTimeout(timer);
        if (immediate) render();
        else {
            // Disable stale selections without moving content on every keystroke.
            body.inert = true;
            body.setAttribute("aria-busy", "true");
            timer = setTimeout(render, 180);
        }
    };
}
