"use strict";
const drafts = new Map();
let compilerBytes, compilerModule;

// Classic scripts also work when the manual is opened from file://.
// Keep the compiler and export template out of the reader's initial load.
const playgroundScripts = new Map();
function loadPlaygroundScript(name) {
    if (!playgroundScripts.has(name)) {
        const ready = new Promise((resolve, reject) => {
            const script = document.createElement("script");
            script.src = "compiled/" + name + ".js";
            script.onload = () => resolve();
            script.onerror = () => {
                script.remove();
                playgroundScripts.delete(name);
                reject(new Error("Could not load compiled/" + name + ".js. Keep the manual's files together and try again."));
            };
            document.head.append(script);
        });
        playgroundScripts.set(name, ready);
    }
    return playgroundScripts.get(name);
}

function prepareCompiler() {
    compilerModule ??= Promise.all([loadPlaygroundScript("compiler"), loadPlaygroundScript("worker")])
        .then(() => WebAssembly.compile(frontendBytes()))
        .catch(error => { compilerModule = null; throw error; });
    return compilerModule;
}

// Keep one idle worker between runs. Disposing a lesson detaches its view,
// so a late reply cannot update the next lesson. Do not interrupt a worker
// while the browser is deserializing a module just because the route changed.
function makeRunner() {
    let worker, active, waiting, timer;

    function complete(result, discard = false) {
        clearTimeout(timer);
        const job = active;
        active = null;
        if (!job?.done && result?.game) discard = true;
        if (discard && worker) {
            worker.onmessage = worker.onerror = worker.onmessageerror = null;
            worker.terminate();
            worker = null;
        }
        job?.done?.(result);
        start();
    }

    function start() {
        if (active || !waiting) return;
        const job = active = waiting;
        waiting = null;
        try {
            if (!worker) {
                const url = URL.createObjectURL(new Blob([RUSTV_WORKER], {type: "text/javascript"}));
                try { worker = new Worker(url); } finally { URL.revokeObjectURL(url); }
                worker.onmessage = event => complete(event.data);
                worker.onerror = worker.onmessageerror = () =>
                    complete({error: "The browser could not start the playground worker."}, true);
                try {
                    worker.postMessage({...job.input, binary: job.binary});
                } catch (error) {
                    if (error.name !== "DataCloneError") throw error;
                    worker.postMessage({...job.input, binary: frontendBytes()});
                }
            } else worker.postMessage(job.input);
            // Match the exported player. A cold start also needs to compile
            // the user's source, initialize the game and draw its first frame.
            const seconds = job.input.type === "step" ? 3 : 10;
            timer = setTimeout(() => complete({error: "Execution stopped after " + seconds + " seconds."}, true),
                seconds * 1000);
        } catch (error) {
            complete({error: error.message}, true);
        }
    }

    function submit(input, binary, done) {
        const job = waiting = {input, binary, done};
        start();
        return interrupt => {
            job.done = null;
            if (job === waiting) waiting = null;
            if (job === active && interrupt) complete(null, true);
        };
    }
    submit.dispose = () => {
        waiting = null;
        if (active) active.done = null;
        complete(null, true);
    };
    return submit;
}
const runner = makeRunner();

function frontendBytes() {
    if (!compilerBytes) {
        if (Uint8Array.fromBase64) compilerBytes = Uint8Array.fromBase64(RUSTV_COMPILER);
        else {
            const data = atob(RUSTV_COMPILER);
            compilerBytes = new Uint8Array(data.length);
            for (let i = 0; i < data.length; i++) compilerBytes[i] = data.charCodeAt(i);
        }
    }
    return compilerBytes;
}

function parseArgs(source) {
    const result = [];
    let text = "", quote = "", escaped = false, active = false;
    for (const ch of source) {
        if (escaped) { text += ch; escaped = false; }
        else if (ch === "\\" && quote !== "'") { escaped = true; active = true; }
        else if (quote) {
            if (quote === ch) quote = "";
            else text += ch;
        } else if (ch === '"' || ch === "'") { quote = ch; active = true; }
        else if (/\s/u.test(ch)) {
            if (active) result.push(text);
            text = "";
            active = false;
        } else { text += ch; active = true; }
    }
    if (quote || escaped) throw new Error("Finish the quote or escape in the command arguments.");
    if (active) result.push(text);
    return result;
}
function encodeDraft({source, args, stdin}) {
    const bytes = new TextEncoder().encode(JSON.stringify({source, args, stdin}));
    if (bytes.length > 24000) throw new Error("This draft is too long for a link. Download it as a file.");
    let binary = "";
    for (const byte of bytes) binary += String.fromCharCode(byte);
    return btoa(binary).replaceAll("+", "-").replaceAll("/", "_").replace(/=+$/, "");
}
function decodeDraft(data) {
    if (!/^[a-zA-Z0-9_-]{1,32000}$/.test(data)) throw new Error("Invalid shared program.");
    const bytes = Uint8Array.from(atob(data.replaceAll("-", "+").replaceAll("_", "/")), c => c.charCodeAt(0));
    const value = JSON.parse(new TextDecoder("utf-8", {fatal: true}).decode(bytes));
    if (!value || !["source", "args", "stdin"].every(k => typeof value[k] === "string")) {
        throw new Error("Missing program fields.");
    }
    return value;
}

function playground(id, shared, openTool) {
    const {lessons} = MANUAL;
    const index = lessons.findIndex(lesson => lesson.id === id);
    const example = MANUAL.guideExamples.find(item => item.id === id) || apiIndex().examples.get(id);
    const lesson = example || lessons[index];
    if (!lesson) return missing();
    const initial = {source: lesson.source, args: (lesson.args || []).map(x => JSON.stringify(x)).join(" "),
        stdin: lesson.stdin || "", assets: projectFiles(lesson.files || [])};
    let draft = drafts.get(id) || initial;
    if (shared) {
        try { draft = {...decodeDraft(shared), assets: initial.assets}; }
        catch { notify("Unable to open that link. Loaded the starter program."); draft = initial; }
    }
    const complete = item => stored.get("solved." + item.id) === "1";
    const narrow = matchMedia("(max-width:760px)");
    // Put a playable lesson within reach on a phone. A draft still opens
    // on the source so the reader can inspect it before choosing Run.
    const playFirst = lesson.live && !shared && draft === initial;
    const prev = lessons[index - 1], next = example ? null : lessons[index + 1];
    const option = item => '<option value="' + item.id + '"' + (item === lesson ? " selected" : "") + '>' +
        pad(lessons.indexOf(item) + 1) + ' · ' + html(item.title) + (complete(item) ? " ✓" : "") + '</option>';
    const tool = (key, symbol, name) => '<button class="tool" id="' + key + '" title="' + name + '" aria-label="' +
        name + '">' + icon(symbol) + '<span>' + name + '</span></button>';
    main.innerHTML = '<section class="playground"><div class="work-heading">' +
        (example ? '<div><a class="more" href="' + example.back + '">' + icon("back") +
            html(example.chapter ? MANUAL.pages[example.chapter].label : example.module + " guide") + '</a></div>' :
        '<div><h1 class="eyebrow" aria-label="Interactive tutorial · ' + html(lesson.title) +
        '"><label for="lesson">Interactive tutorial</label></h1>' +
        '<select id="lesson" aria-label="Choose a lesson">' + lessons.map(option).join("") + '</select></div>' +
        '<span id="progress"></span><nav class="lesson-nav" aria-label="Lessons">' +
        (prev ? '<a class="icon-button" href="#play/' + prev.id + '" aria-label="Previous lesson">' + icon("back") + '</a>' : '') +
        (next ? '<a class="icon-button" href="#play/' + next.id + '" aria-label="Next lesson">' + icon("arrow") + '</a>' : '') +
        '</nav>') + '</div>' +
        (example ? '<h1 class="instruction">' + html(example.title) + '</h1>' :
            '<p class="instruction">' + html(lesson.description) + '</p>') +
        '<div class="workbench' + (playFirst ? " play-first" : "") + '"><div class="source-panel"><div class="tools">' +
        '<span class="filename">' + icon("code") + '<span id="source-label">main.rv</span></span>' + tool("reset", "reset", "Reset") +
        tool("share", "share", "Share") + tool("download", "download", "Download") +
        '<button class="button primary run" id="run" title="Run (Ctrl or Command + Enter)">' + icon("play") + 'Run</button></div>' +
        '<div id="source-tabs" role="group" aria-label="Source files" hidden></div>' +
        '<div class="editor-stack"><pre class="gutter" id="lines" aria-hidden="true"></pre>' +
        '<div class="typing"><pre id="mirror" aria-hidden="true"></pre>' +
        '<textarea id="editor" aria-label="RustV source" wrap="off" autocomplete="off" autocorrect="off" autocapitalize="off" spellcheck="false"></textarea></div></div>' +
        '<div class="editor-foot"><span id="position"></span>' +
        '<button id="open-calls" aria-controls="call-tips" aria-expanded="false" title="Find a call or field (Ctrl + Space)">' +
        icon("book") + 'Calls</button>' +
        '<button id="open-tune" hidden aria-haspopup="dialog" title="Edit constant values">' + icon("tune") + 'Tune</button>' +
        '<button id="open-sprites" aria-haspopup="dialog" title="Edit pixel art">' + icon("art") + 'Sprites</button>' +
        '<button id="open-tiles" hidden aria-haspopup="dialog" title="Paint a tile map">' + icon("tiles") + 'Tiles</button>' +
        '<button id="open-melody" hidden aria-haspopup="dialog" title="Edit and listen to a melody">' + icon("music") + 'Melody</button>' +
        '<button id="open-files" aria-haspopup="dialog">' + icon("folder") + '<span>Files</span></button>' +
        '<span class="editor-shortcut">Ctrl / ⌘ + Enter to run</span></div></div>' +
        '<div class="result-panel"><div class="tools tabs" aria-label="Program results">' +
        '<button data-view="console">Console</button><button data-view="canvas">Canvas</button>' +
        '<button data-view="rust" title="Generated Rust module">Rust</button>' +
        '<button data-view="trace" title="Trace program execution">Trace</button>' +
        '<button id="open-replays" hidden aria-label="Game replays" title="Game replays">' + icon("record") + '<span>Replays</span></button>' +
        '<button id="export-game" hidden aria-label="Export HTML game" title="Export HTML game">' + icon("download") + '<span>HTML</span></button>' +
        '<button id="copy-output" class="icon-button" title="Copy output" aria-label="Copy output">' + icon("copy") + '</button></div>' +
        '<div class="result-body"><pre id="console" role="log" aria-live="polite"></pre>' +
        '<div id="canvas" hidden><canvas id="picture" width="256" height="144" aria-label="Lantern drawing"></canvas>' +
        gameTools() + '</div>' +
        '<pre id="rust" hidden></pre>' + tracePanel() + '</div><div class="result-footer">' +
        '<div class="result-status" id="status" role="status">Ready to run</div>' +
        (playFirst ? '<button id="edit-game">' + icon("code") + 'Edit code</button>' : '') + '</div>' +
        '<button id="save-file" class="button outline" hidden></button>' +
        (lesson.output ? '<details class="original-output"><summary>Original output</summary>' +
            '<samp' + (lesson.output.includes("█") ? ' class="terminal-blocks"' : '') + '>' +
            html(lesson.output) + '</samp></details>' : '') +
        '<details class="input-drawer"' + (draft.args || draft.stdin ? " open" : "") + '><summary>Arguments &amp; standard input</summary>' +
        '<div class="inputs"><label for="args">Command arguments</label>' +
        '<input id="args" autocomplete="off" placeholder="e.g. &quot;pear apple pear&quot;" spellcheck="false">' +
        '<label for="stdin">Standard input</label><textarea id="stdin" placeholder="Optional input lines" rows="3" spellcheck="false"></textarea></div></details></div></div>' +
        projectTestPanel() + targetPanel() +
        (example?.intro || example?.after ? '<article class="example-notes"><h2>About this example</h2>' +
            (example.intro || "") + (example.after || "") + '</article>' : '') +
        (example ? '' : '<div class="exercise"><div><h2>Try it yourself</h2><p>' + html(lesson.challenge) +
        '</p><p id="feedback" role="status"></p>' + challengePanel(lesson.checks) + '</div>' +
        (next ? '<a class="button outline" href="#play/' + next.id + '">Next lesson' + icon("arrow") + '</a>' :
            '<a class="button outline" href="#guide/lantern">Open the Lantern guide' + icon("arrow") + '</a>') +
        '</div>') +
        (lesson.starterCommands ? '<details id="starter-cli"><summary>Start a local project with rustv1</summary>' +
            '<article><p>With the compiler and <a href="#guide/lantern-web/export-from-the-terminal">offline manual</a>, ' +
            'make a fresh copy of ' + html(lesson.gallery.title) + '. Use <strong>Download</strong> to keep your current edits.</p>' +
            '<pre><div class="code-tools"><span>Terminal</span>' +
            '<button id="copy-starter" type="button" aria-label="Copy terminal commands" title="Copy terminal commands">' +
            icon("copy") + '</button></div><code tabindex="0">' +
            html(lesson.starterCommands).replace(/\S+/g, word => "<span>" + word + "</span>") + '</code></pre>' +
            '<p>Open <code>my-' + html(lesson.id) + '/game.html</code> in a browser.' +
            (lesson.exampleReplay ? ' Choose <strong>Replays</strong> to play the demo.' : '') +
            '</p></article></details>' : '') +
        '<p class="local-note">Runs locally in a worker with the RustV WebAssembly front end and a teaching interpreter. ' +
        '<a href="#guide/playground/understand-the-browser-target">Supported features and limits</a></p></section>' +
        '<dialog id="enlarged" aria-label="Lantern game"></dialog>' + replayPanel() + filesPanel() +
        spritePanel() + tilePanel() + tunePanel() + melodyPanel() +
        '<dialog id="web-save" aria-labelledby="web-heading"><div class="replay-title">' +
        '<h2 id="web-heading">Save a playable game</h2>' +
        '<button class="icon-button" id="close-export" aria-label="Close export">' + icon("close") + '</button></div>' +
        '<p>Open this HTML file in a browser offline. It includes your RustV source, all attachments, arguments and standard input. ' +
        'Check them for personal information before sharing.</p>' +
        '<label for="game-hint">Controls shown below the game</label>' +
        '<textarea id="game-hint" rows="3" maxlength="512" placeholder="Drag to move"></textarea>' +
        '<fieldset id="export-replay"><legend>Replay to include</legend>' +
        '<label><input type="radio" id="without-replay" name="export-tape">No replay</label>' +
        '<label id="include-demo"><input type="radio" id="with-demo" name="export-tape">Lesson example</label>' +
        '<label id="include-recording"><input type="radio" id="with-recording" name="export-tape" ' +
        'aria-describedby="recording-note"><span id="recording-label"></span></label>' +
        '<p id="recording-note"></p>' +
        '</fieldset>' +
        '<p>This file runs with the playground interpreter. ' +
        'For compiled WebAssembly, use <code id="web-command">rustv web</code> with the Lantern component.</p>' +
        '<button id="save-html" class="button primary">' + icon("download") + 'Download HTML</button></dialog>';
    if (example?.intro || example?.after) linkCalls();
    if (lesson.starterCommands) $("#copy-starter").onclick = () => copy(lesson.starterCommands, "Commands copied");
    const editor = $("#editor"), mirror = $("#mirror"), gutter = $("#lines"), run = $("#run"), log = $("#console");
    const command = $("#args"), stdin = $("#stdin"), status = $("#status"), feedback = $("#feedback");
    if (playFirst) $("#edit-game").onclick = () => {
        editor.focus({preventScroll: true});
        $(".source-panel").scrollIntoView({block: "start"});
    };
    const hints = assistCalls(editor);
    let running, undoReset, currentView = "console", currentOutput = "", frame, rust = "";
    const replay = replays(lesson, options => {
        stop();
        executeProgram(true, options);
    }, held => running?.player?.setVisible(!held && currentView === "canvas"));
    let supportsReplay = !!lesson.live;
    let exportKind;
    let activeFile = "main.rv", entrySource = "";
    const cursors = new Map();
    const attachments = projectPanel(editor, () => {
        if (activeFile !== "main.rv") showSource("main.rv", false);
        renderSources();
        changed();
    },
        active => running?.player?.setVisible(active && currentView === "canvas"),
        project => {
            const previous = snapshot();
            load(project);
            changed();
            undoReset = previous;
            $("#reset span").textContent = "Undo";
            view("console");
            log.textContent = "Project opened. Review the source and press Run when ready.";
            message("Project opened", "");
        }, showSource);
    const read = () => ({source: entrySource, args: command.value, stdin: stdin.value, assets: attachments.read()});
    function selectSource({file, start, end, line, column}) {
        showSource(file);
        const offset = start ?? rustvCalls.offset(editor.value, line, column);
        editor.setSelectionRange(offset, end ?? offset);
        editor.scrollTop = Math.max(0, line - 3) * parseFloat(getComputedStyle(editor).lineHeight);
        editor.scrollLeft = 0;
        position();
        $(".source-panel").scrollIntoView({block: "start"});
    }
    const samples = projectFiles(lesson.starterTests || []);
    function addSamples() {
        const previous = snapshot();
        const assets = [...previous.assets, ...samples];
        // Validate the entire batch before modifying the draft. The download,
        // editor and preview must never replace a reader's existing files.
        try { validateFiles(assets); }
        catch (error) { notify(error.message); return; }
        attachments.load(assets);
        renderSources();
        projectTests.clear();
        refreshTargets(true);
        drafts.set(id, read());
        undoReset = previous;
        $("#reset span").textContent = "Undo";
        notify("Sample tests added. Choose Run tests to check your game.");
    }
    const projectTests = projectTestControls(selectSource, testName => {
        if (running?.testing) { stop("Tests stopped"); return; }
        stop();
        executeProgram(true, {type: "tests", testName, trace: testName !== undefined});
    }, samples.length, addSamples);
    const refreshTargets = targetControls(read, selectSource, !!lesson.checks, projectTests.discover);
    const challenge = challengeControls(lesson, traceCase => {
        stop();
        executeProgram(true, {trace: traceCase !== undefined, traceCase});
    }, read);
    // Undo returns to the edited file and selection, even after importing
    // another project. Do not send editor positions to the runner or ZIP.
    const snapshot = () => ({...read(), file: activeFile, selection: [editor.selectionStart, editor.selectionEnd],
        top: editor.scrollTop, left: editor.scrollLeft});
    function sourceText(file) {
        if (file === "main.rv") return entrySource;
        const item = attachments.read().find(([name]) => name === file);
        return item && new TextDecoder("utf-8", {fatal: true, ignoreBOM: true}).decode(item[1]);
    }
    function renderSources() {
        const bar = $("#source-tabs");
        const names = ["main.rv", ...attachments.read().map(([name]) => name).filter(name => name.endsWith(".rv"))];
        $("#source-label").textContent = activeFile;
        $(".filename").title = activeFile;
        bar.hidden = names.length === 1;
        bar.replaceChildren();
        if (bar.hidden) return;
        for (const file of names) {
            const button = document.createElement("button");
            button.textContent = button.title = file;
            button.setAttribute("aria-pressed", String(activeFile === file));
            button.onclick = () => showSource(file);
            bar.append(button);
            if (activeFile === file) bar.scrollLeft = Math.max(0, button.offsetLeft - 20);
        }
    }
    function showSource(file, focus = true) {
        const text = sourceText(file);
        if (text === undefined) return;
        if (activeFile !== file) {
            cursors.set(activeFile, [editor.selectionStart, editor.selectionEnd, editor.scrollTop, editor.scrollLeft]);
            activeFile = file;
            hints.hide();
            editor.value = text;
            const [from, to, top, left] = cursors.get(file) || [0, 0, 0, 0];
            editor.setSelectionRange(from, to);
            editor.scrollTop = top;
            editor.scrollLeft = left;
            redraw();
            renderSources();
        }
        if (focus) editor.focus({preventScroll: true});
    }
    const panelVisibility = active => running?.player?.setVisible(active && currentView === "canvas");
    function applySource(text, play, selection, assets = attachments.read()) {
        if (text !== editor.value || assets !== attachments.read()) {
            const previous = snapshot();
            if (assets !== previous.assets) attachments.load(assets);
            hints.hide();
            editor.value = text;
            if (selection) {
                editor.setSelectionRange(selection.start, selection.end);
                editor.scrollTop = Math.max(0, selection.line - 3) * parseFloat(getComputedStyle(editor).lineHeight);
                editor.scrollLeft = 0;
            }
            redraw();
            changed();
            undoReset = previous;
            $("#reset span").textContent = "Undo";
        }
        if (play) { stop(); executeProgram(true); }
        else editor.focus({preventScroll: true});
    }
    const closeSprites = paintSprites(editor, panelVisibility,
        (text, play, which) => applySource(text, play, spriteSource.read(text).entries[which]), () => activeFile);
    tuneProgram(editor, panelVisibility, applySource, () => activeFile);
    const closeTiles = editTiles(editor, panelVisibility, applySource, () => activeFile, attachments.read);
    const closeMelody = editMelodies(editor, panelVisibility, applySource, () => activeFile);
    const inspection = traceInspector({
        editor, current: () => activeFile, text: sourceText, show: showSource, position,
        start: startTrace, advance: traceFrame
    });
    let traceTarget;
    function startTrace(traceFrom) {
        stop();
        view("trace");
        executeProgram(false, {trace: true, traceFrom, ...traceTarget});
    }
    function traceFrame() {
        if (!running?.player || running.collecting) return;
        inspection.loading();
        running.collecting = true;
        // A normal tick may still be in flight. Wait for its reply before
        // requesting exactly one traced frame on the same running game.
        const job = running;
        job.waitTrace = !job.player.inspect();
    }
    function progress() {
        if (example) return;
        $("#progress").textContent = lessons.filter(complete).length + " / " + lessons.length + " solved";
        const title = narrow.matches && lesson.gallery ? lesson.gallery.title : lesson.title;
        $("#lesson").options[index].textContent = pad(index + 1) + " · " + title + (complete(lesson) ? " ✓" : "");
    }
    function scroll() {
        mirror.scrollTop = gutter.scrollTop = editor.scrollTop;
        mirror.scrollLeft = editor.scrollLeft;
        inspection.sync();
    }
    function position() {
        inspection.cursor();
        const selected = inspection.location();
        if (selected && document.activeElement !== editor) {
            $("#position").textContent = "Ln " + selected.line + ", Col " + selected.column;
            return;
        }
        const rows = editor.value.slice(0, editor.selectionStart).split("\n");
        $("#position").textContent = "Ln " + rows.length + ", Col " + ([...rows.at(-1)].length + 1);
    }
    let painted;
    function redraw() {
        painted = editor.value;
        $("#open-tune").hidden = !tuneSource.read(painted).length;
        $("#open-tiles").hidden = $("#open-melody").hidden = $("#open-sprites").hidden =
            !/\buse\s+lantern\b/.test(painted);
        mirror.innerHTML = highlight(painted) + "\n";
        const count = painted.split("\n").length;
        gutter.textContent = Array.from({length: count}, (_, i) => i + 1).join("\n") + "\n";
        scroll();
        position();
    }
    function load(data) {
        hints.hide();
        cursors.clear();
        entrySource = data.source;
        command.value = data.args;
        stdin.value = data.stdin;
        attachments.load(data.assets);
        activeFile = data.file || "main.rv";
        editor.value = sourceText(activeFile);
        renderSources();
        redraw();
        projectTests.clear();
        refreshTargets(true);
        if (data.selection) editor.focus({preventScroll: true});
        editor.setSelectionRange(...(data.selection || [0, 0]));
        editor.scrollTop = data.top || 0;
        editor.scrollLeft = data.left || 0;
        scroll();
        position();
    }
    function view(name) {
        currentView = name;
        running?.player?.setVisible(name === "canvas");
        for (const btn of $$("[data-view]")) {
            const active = btn.dataset.view === name;
            btn.setAttribute("aria-pressed", String(active));
            document.getElementById(btn.dataset.view).hidden = !active;
        }
        $("#copy-output").hidden = name === "canvas" || name === "trace";
        inspection.sync();
        position();
        $("#open-replays").hidden = name !== "canvas" || !supportsReplay;
        const html = $("#export-game");
        html.hidden = !exportKind || name !== (exportKind === "console" ? "console" : "canvas");
        if (!html.hidden) html.setAttribute("aria-label", html.title = "Export HTML " + exportKind);
        $("#picture").hidden = !frame;
        $("#save-frame").hidden = !frame || !exportKind;
        $("#drawing-info").textContent = frame ? frame.width + " × " + frame.height + " pixels" : "Create a Lantern frame to see a drawing.";
    }
    function message(label, type) {
        status.className = "result-status " + type;
        status.textContent = label;
    }
    frameDownload(id, message, () => frame);
    function stop(reason) {
        const job = running;
        running = null;
        job?.player?.close();
        job?.cancel?.(Boolean(reason));
        if (job?.player) runner({type: "dispose"}, job.binary, () => {});
        if (job?.testing) projectTests.busy(false);
        if (job) inspection.clear();
        run.innerHTML = icon("play") + "Run";
        if (reason) message(reason, "warn");
    }
    function draw(picture) {
        const canvas = $("#picture");
        if (canvas.width !== picture.width) canvas.width = picture.width;
        if (canvas.height !== picture.height) canvas.height = picture.height;
        canvas.getContext("2d").putImageData(new ImageData(picture.data, picture.width, picture.height), 0, 0);
    }
    function consoleOutput(result) {
        log.classList.remove("error");
        currentOutput = result.stdout + result.stderr;
        log.textContent = result.stdout;
        if (result.stderr) {
            const stderr = document.createElement("span");
            stderr.className = "error";
            stderr.textContent = result.stderr;
            log.append(stderr);
        }
        if (!currentOutput) log.textContent = "No text output.";
    }
    function evaluateGoal(result) {
        if (example) return;
        const solved = challenge ? challenge.report(result.checks) :
            result.status === 0 && !result.stderr && result.stdout === lesson.goal;
        if (solved) {
            if (!challenge) feedback.textContent = "Expected output matched. Exercise complete.";
            feedback.className = "success";
            stored.put("solved." + id, "1");
            progress();
        } else if (!challenge && !result.game && !result.error && !result.status && result.stdout !== lesson.output) {
            feedback.textContent = "The exercise expects " + JSON.stringify(lesson.goal.trimEnd()) + ".";
            feedback.className = "";
        }
    }
    function receive(job, result) {
        if (job !== running) return;
        if (result.file && !result.status && !result.error) offerOutput($("#save-file"), result.file);
        if (!replay.add(result, !job.player)) {
            stop("Recording limit reached. Save the recorded portion in Replays.");
            return;
        }
        if (!result.game) {
            if (job.player && !result.rust) result.rust = rust;
            finish(result, performance.now() - job.start);
            if (result.trace?.steps.length || result.trace?.from) {
                traceTarget = job.testing ? {type: "tests", testName: job.testName} : {traceCase: job.traceCase};
                view("trace");
                inspection.update(result);
                if (job.testing || job.traceCase !== undefined) $("#trace").scrollIntoView({block: "center"});
            }
            return;
        }
        frame = result.frame;
        draw(frame);
        if (!job.player || currentOutput !== result.stdout + result.stderr) {
            consoleOutput(result);
            if (feedback) feedback.textContent = "";
            evaluateGoal(result);
        }
        if (!job.player) {
            rust = result.rust;
            supportsReplay = true;
            exportKind = "game";
            $("#rust").innerHTML = highlight(rust);
            view("canvas");
            const request = (devices, trace) => {
                if (job !== running) return;
                if (!trace && inspection.haveSteps()) inspection.clear();
                job.cancel = runner({type: "step", devices, trace}, job.binary, reply => receive(job, reply));
            };
            job.player = liveGame(result.game, lesson.controls, request, () => {
                stop();
                executeProgram(true);
            }, message);
            if ($("dialog[open]")) job.player.setVisible(false);
            else if (job.focus) {
                const picture = $("#picture");
                picture.focus({preventScroll: true});
                if (narrow.matches) {
                    const rect = picture.getBoundingClientRect();
                    if (rect.top < $(".mast").getBoundingClientRect().bottom || rect.bottom > innerHeight) {
                        picture.scrollIntoView({block: "center"});
                    }
                }
            }
        }
        if (result.trace) {
            job.collecting = false;
            job.player.pause();
            view("trace");
            inspection.update(result);
        }
        job.player.show(result);
        if (job.waitTrace) {
            job.waitTrace = false;
            job.player.inspect();
        }
    }
    function finish(result, elapsed) {
        const testing = running?.testing;
        const showDiagnostic = running?.focus && (testing || playFirst) && narrow.matches;
        stop();
        if (testing) projectTests.report(result);
        frame = result.frame;
        if (result.error || result.status) offerOutput($("#save-file"));
        if (result.still) supportsReplay = false;
        exportKind = testing || result.error || result.status ? null :
            !frame ? "console" : result.still ? "drawing" : "game";
        rust = result.rust || "";
        $("#rust").innerHTML = rust ? highlight(rust) : "Run a valid program to see its generated Rust module.";
        if (feedback) feedback.textContent = "";
        log.replaceChildren();
        if (result.error) {
            currentOutput = result.error;
            log.textContent = currentOutput;
            log.classList.add("error");
            message("Could not run", "warn");
            const match = currentOutput.match(/^(.+?\.rv):(\d+):(\d+)/);
            if (match) {
                const [, file, row, col] = match;
                const jump = document.createElement("button");
                jump.className = "jump";
                jump.textContent = "Go to " + (file === "main.rv" ? "" : file + " ") + "line " + row;
                jump.onclick = () => {
                    showSource(file);
                    const line = Number(row) - 1;
                    const offset = rustvCalls.offset(editor.value, line + 1, Number(col));
                    editor.focus();
                    editor.setSelectionRange(offset, offset);
                    editor.scrollTop = Math.max(0, (line - 3) * parseFloat(getComputedStyle(editor).lineHeight));
                    position();
                };
                log.append(document.createTextNode("\n\n"), jump);
                const source = sourceText(file);
                const repair = source && rustvCalls.repair(source, "main.rv" + result.error.slice(file.length));
                if (repair) {
                    const fix = document.createElement("button");
                    fix.className = "jump";
                    fix.id = "apply-fix";
                    fix.textContent = repair.label;
                    fix.onclick = () => {
                        if (sourceText(file) !== source) return;
                        showSource(file);
                        hints.apply(repair);
                        editor.scrollTop = Math.max(0, (Number(row) - 3) * parseFloat(getComputedStyle(editor).lineHeight));
                        position();
                    };
                    log.append(document.createTextNode("   "), fix);
                }
            }
            view("console");
            if (showDiagnostic) log.scrollIntoView({block: "center"});
            return;
        }
        consoleOutput(result);
        if (frame) draw(frame);
        view(frame && !result.status ? "canvas" : "console");
        const label = testing ? result.status ? "Tests failed" : "Tests passed" : "Exit " + result.status;
        message(label + "  ·  " + Math.round(elapsed) + " ms", result.status ? "warn" : "success");
        if (!testing) evaluateGoal(result);
    }
    async function executeProgram(focus = false, options = {}) {
        if (running) { stop("Run stopped"); return; }
        clearExports();
        challenge?.clear();
        if (options.trace) inspection.loading();
        const start = performance.now();
        const testing = options.type === "tests";
        const job = running = {start, focus, testing, testName: options.testName,
            collecting: options.trace, traceCase: options.traceCase};
        if (testing) projectTests.busy(true);
        try {
            const input = read();
            input.args = testing ? [] : parseArgs(command.value);
            if (testing) input.stdin = "";
            else input.assets = applicationFiles(input.assets);
            run.innerHTML = icon("stop") + "Stop";
            message(testing ? "Running tests…" : "Running…", "busy");
            const binary = await prepareCompiler();
            if (job !== running) return;
            job.binary = binary;
            job.cancel = runner({...input, checks: lesson.checks, ...options}, binary,
                result => receive(job, result));
        } catch (error) {
            if (running === job) finish({error: error.message});
        }
    }
    function clearExports() {
        inspection.clear();
        traceTarget = undefined;
        offerOutput($("#save-file"));
        exportKind = null;
        $("#export-game").hidden = true;
        $("#save-frame").hidden = true;
    }
    function changed() {
        if (activeFile === "main.rv") entrySource = editor.value;
        else attachments.update(activeFile, editor.value);
        refreshTargets();
        if (running) stop();
        for (const button of log.querySelectorAll(".jump")) button.remove();
        clearExports();
        projectTests.clear();
        challenge?.clear();
        if (feedback) feedback.textContent = "";
        undoReset = null;
        $("#reset span").textContent = "Reset";
        drafts.set(id, read());
        message("Edited · run to refresh", "");
    }
    function key(event) {
        if ((event.ctrlKey || event.metaKey) && event.key === "Enter" && !$("dialog[open]")) {
            event.preventDefault();
            executeProgram(true);
        }
    }
    load(draft);
    progress();
    view("console");
    if (!example) $("#lesson").onchange = event => { location.hash = "#play/" + event.target.value; };
    $("#download").onclick = () => {
        try { saveProject(entrySource, attachments.read()); }
        catch (error) { notify(error.message); }
    };
    const save = $("#web-save");
    let recording;
    $("#game-hint").value = lesson.controls || "";
    $("#export-game").onclick = async () => {
        running?.player?.setVisible(false);
        const button = $("#save-html");
        button.disabled = true;
        const game = exportKind === "game", terminal = exportKind === "console";
        $("#web-heading").textContent = terminal ? "Save a console program" : game ? "Save a playable game" : "Save a drawing";
        $("#web-command").textContent = terminal ? "rustv web --console" : "rustv web";
        // A lesson may have been edited to use a different canvas size.
        // Never carry permission to share recorded input over to the next save.
        const fits = tape => tape && tape.width === frame.width && tape.height === frame.height;
        const demo = game && lesson.exampleReplay && fits(JSON.parse(lesson.exampleReplay));
        const latest = game ? replay.snapshot() : null;
        recording = fits(latest) ? latest : null;
        $("#export-replay").hidden = !demo && !latest;
        $("#include-demo").hidden = $("#with-demo").disabled = !demo;
        $("#include-recording").hidden = $("#with-recording").disabled = !recording;
        $("#recording-note").hidden = !latest;
        if (latest) {
            const count = latest.frames.length;
            $("#recording-label").textContent = "My recording · " + count + (count === 1 ? " frame" : " frames");
            $("#recording-note").textContent = recording ?
                "If you include your recording, anyone with the file can read your keys and typed text." :
                "Your recording needs a " + latest.width + " × " + latest.height + " canvas. Record again to use this size.";
        }
        $(demo ? "#with-demo" : "#without-replay").checked = true;
        $('label[for="game-hint"]').hidden = $("#game-hint").hidden = !game;
        save.showModal();
        try {
            await loadPlaygroundScript("player");
            button.disabled = false;
        } catch (error) {
            if (save.isConnected && save.open) { save.close(); notify(error.message); }
        }
    };
    save.onclose = () => {
        recording = null;
        running?.player?.setVisible(currentView === "canvas");
    };
    $("#close-export").onclick = () => save.close();
    $("#save-html").onclick = () => {
        try {
            const game = exportKind === "game";
            const draft = read();
            const page = projectPage(RUSTV_PLAYER, RUSTV_COMPILER, {
                ...draft, args: parseArgs(draft.args), hint: game ? $("#game-hint").value : "",
                console: exportKind === "console",
                title: exportKind === "drawing" && (example?.title || lesson.title),
                replay: game && (recording && $("#with-recording").checked ? JSON.stringify(recording) :
                    !$("#with-demo").disabled && $("#with-demo").checked && lesson.exampleReplay)
            });
            download(id + ".html", page, "text/html;charset=utf-8");
            save.close();
        } catch (error) { save.close(); notify(error.message); }
    };
    $("#share").onclick = () => {
        try {
            if (attachments.read() !== initial.assets && (attachments.read().length || initial.assets.length)) {
                notify("Use Download to keep custom files. Links only include code and inputs.");
                return;
            }
            const fragment = "#play/" + id + "/" + encodeDraft(read());
            copy(location.href.split("#")[0] + fragment, "Link copied with source and inputs");
        } catch (error) { notify(error.message); }
    };
    $("#reset").onclick = () => {
        stop();
        const previous = snapshot(), restoring = !!undoReset;
        clearExports();
        challenge?.clear();
        load(undoReset || initial);
        undoReset = restoring ? null : previous;
        $("#reset span").textContent = restoring ? "Reset" : "Undo";
        drafts.set(id, read());
        if (restoring) message("Restored · run to refresh", "");
        else executeProgram();
    };
    $("#copy-output").onclick = () => copy(currentView === "rust" ? rust : currentOutput);
    for (const tab of $$("[data-view]")) tab.onclick = () => {
        view(tab.dataset.view);
        if (currentView !== "trace" || inspection.haveSteps() || running?.collecting) return;
        if (running?.player) traceFrame();
        else startTrace();
    };
    // A single multiline insertion can produce hundreds of input events
    // with the same final text. Repaint, look up calls and save the draft
    // just once, while keeping ordinary keystrokes synchronous.
    editor.oninput = event => {
        if (editor.value === painted) return;
        redraw();
        changed();
        hints.input(event);
    };
    command.oninput = stdin.oninput = changed;
    editor.onscroll = scroll;
    editor.onfocus = editor.onselect = editor.onkeyup = editor.onclick = position;
    editor.onkeydown = event => {
        hints.key(event);
        if (event.defaultPrevented) return;
        // Preserve ordinary Tab navigation for keyboard and screen reader users.
        if (event.key !== "Enter" || event.ctrlKey || event.metaKey || event.shiftKey || event.isComposing) return;
        const line = editor.value.slice(0, editor.selectionStart).split("\n").at(-1);
        const indent = line.match(/^[ \t]*/)[0] + (line.trimEnd().endsWith("{") ? "    " : "");
        if (!indent) return;
        event.preventDefault();
        editor.setRangeText("\n" + indent, editor.selectionStart, editor.selectionEnd, "end");
        editor.dispatchEvent(new Event("input"));
    };
    run.onclick = () => executeProgram(true);
    document.addEventListener("keydown", key);
    narrow.addEventListener("change", progress);
    disposePage = () => {
        stop();
        closeSprites();
        closeTiles();
        closeMelody();
        document.removeEventListener("keydown", key);
        narrow.removeEventListener("change", progress);
    };
    if (!shared && draft === initial) executeProgram();
    else log.textContent = "Press Run to execute this draft locally.";
    // Shared source always opens for review. Let Escape take the reader
    // back to the tool button even when the gallery opened the dialog.
    if (!shared && ["sprites", "tiles", "melody", "tune"].includes(openTool)) {
        const button = $("#open-" + openTool);
        if (!button.hidden) {
            button.focus({preventScroll: true});
            button.click();
        }
    }
    return lesson.title + " · Playground";
}
