// SPDX-License-Identifier: GPL-3.0-only
const $ = selector => document.querySelector(selector);
const icon = name => '<svg class="icon" aria-hidden="true"><use href="#icon-' + name + '"/></svg>';
const bytes = text => Uint8Array.fromBase64 ? Uint8Array.fromBase64(text) :
    Uint8Array.from(atob(text), c => c.charCodeAt(0));
const utf8Text = encoded => new TextDecoder("utf-8", {fatal: true}).decode(bytes(encoded));
function download(name, data, type = "text/plain") {
    const link = document.createElement("a");
    link.href = URL.createObjectURL(new Blob([data], {type}));
    link.download = name;
    link.click();
    setTimeout(() => URL.revokeObjectURL(link.href), 10000);
}

// The local preview can run an independent worker using the same compiler
// and project. Never share game memory, input, or saves with another run.
function playerWorker() {
    const url = URL.createObjectURL(new Blob([RUSTV_WORKER], {type: "text/javascript"}));
    try { return new Worker(url); } finally { URL.revokeObjectURL(url); }
}
function playerProject() {
    const source = RUSTV_INPUT.source ? utf8Text(RUSTV_INPUT.source) : undefined;
    const assets = source && RUSTV_INPUT.files ? projectFiles(RUSTV_INPUT.files) : [];
    return {source, assets, binary: () => bytes(RUSTV_GAME)};
}

function sourceDownload(source, assets) {
    $("#source").hidden = !source;
    if (assets.length) $("#source").textContent = "Save RustV project";
    // The CLI may have supplied an explicit list of source files.
    if (source) $("#source").onclick = () => saveProject(source, assets, true);
}

function programSaves() {
    const saveKey = "rustv.saves.v1." + location.pathname;
    const drafts = $("#save-drafts"), warning = $("#save-warning");
    const maximum = 128 * 1024 * 6 + 16 * 1024;
    // Recovery slots belong to this page, separately from the live game.
    // Use fixed indices so stale tabs cannot grow local storage indefinitely.
    const backups = Array.from({length: 4}, (_, i) => "rustv.draft.v1." + i + "." + location.pathname);
    let lastSave, pending, dirty, localCopy, detached, revision = 0;
    const snapshot = raw => raw === null ? "{}" : raw.length <= maximum ? raw : "";
    function action(label, name, run) {
        const button = document.createElement("button");
        button.type = "button";
        button.textContent = label;
        button.setAttribute("aria-label", label + " " + name);
        button.onclick = run;
        return button;
    }
    function presentDrafts() {
        drafts.replaceChildren();
        function row(name, data, key) {
            const line = document.createElement("div"), label = document.createElement("span");
            label.textContent = name;
            line.append(label, action("Download", name, () =>
                download("rustv-draft.json", data, "application/json")));
            if (key) line.append(action("Discard", name, async () => {
                if (!window.confirm("Discard this draft? Your current save will stay in place.")) return;
                try {
                    await exclusive(() => {
                        if (localStorage.getItem(key) === data) localStorage.removeItem(key);
                    });
                    presentDrafts();
                } catch { warn("The browser could not discard the draft."); }
            }));
            drafts.append(line);
        }
        if (localCopy) row("Current session", localCopy);
        try {
            for (const [i, key] of backups.entries()) {
                const saved = localStorage.getItem(key);
                if (saved && saved.length <= maximum && saved !== localCopy) row("Draft " + (i + 1), saved, key);
            }
        } catch { /* Blocked storage can still offer the in-memory copy. */ }
        drafts.hidden = !drafts.childElementCount;
        if (!drafts.hidden) {
            const title = document.createElement("p");
            title.textContent = "Unpublished saves";
            drafts.prepend(title);
        }
    }
    function warn(reason) {
        warning.textContent = reason;
        warning.hidden = false;
    }
    function cancel() {
        revision++;
        pending?.abort();
        pending = undefined;
    }
    function readSaves(options) {
        cancel();
        warning.hidden = drafts.hidden = true;
        lastSave = localCopy = undefined;
        dirty = detached = false;
        if (options.record || options.replay != null) return;
        presentDrafts();
        try {
            lastSave = localStorage.getItem(saveKey);
            return snapshot(lastSave);
        } catch { /* Storage can be unavailable on sandboxed pages. */ }
    }
    function invalidate() { dirty = true; }
    window.addEventListener("storage", event => {
        if (event.key === saveKey || event.key === null) invalidate();
    });
    window.addEventListener("pageshow", invalidate);
    document.addEventListener("visibilitychange", invalidate);
    function changes() {
        if (lastSave === undefined || !dirty) return;
        dirty = false;
        try {
            // Events are hints. Reading the latest value also covers changes
            // while the browser suspended the tab or combined notifications.
            const raw = localStorage.getItem(saveKey);
            if (raw === lastSave) return;
            lastSave = raw;
            return snapshot(raw);
        } catch {
            detach("The browser could not read the save.");
        }
    }
    function detach(reason, data) {
        lastSave = undefined;
        detached = true;
        localCopy = data;
        warn(reason + " Progress stays in this session.");
        presentDrafts();
    }
    function exclusive(operation, signal) {
        // No lock is held across worker execution, rendering or a user prompt.
        return navigator.locks ? navigator.locks.request(saveKey, {signal}, operation) : operation();
    }
    async function writeSaves(result) {
        const data = result.saves && JSON.stringify(result.saves);
        if (result.invalidSaves) return detach("Saved data could not be read.", data);
        if (!data) return;
        if (detached) {
            localCopy = data;
            return presentDrafts();
        }
        if (lastSave === undefined) return;
        const run = revision, controller = pending = new AbortController();
        const timeout = setTimeout(() => controller.abort(), 3000);
        try {
            await exclusive(() => {
                if (run !== revision || controller.signal.aborted) return;
                if (localStorage.getItem(saveKey) !== lastSave) {
                    // Keep both versions. Do not republish a stale session
                    // automatically or evict an earlier unresolved conflict.
                    const slot = backups.find(key => localStorage.getItem(key) === null);
                    if (slot && data.length <= maximum) {
                        try {
                            localStorage.setItem(slot, data);
                            return detach("Another window changed this save. A separate draft was kept.");
                        } catch { /* A full quota still allows a download. */ }
                    }
                    return detach("Another window changed this save.", data);
                }
                if (data === "{}") {
                    localStorage.removeItem(saveKey);
                    lastSave = null;
                } else {
                    localStorage.setItem(saveKey, data);
                    lastSave = data;
                }
            }, controller.signal);
        } catch {
            if (run === revision) detach("The browser could not store the save.", data);
        } finally {
            clearTimeout(timeout);
            if (pending === controller) pending = undefined;
        }
    }
    return {readSaves, writeSaves, changes, cancel};
}

function playLantern() {
    const args = RUSTV_INPUT.args.map(utf8Text);
    const hint = utf8Text(RUSTV_INPUT.hint || "");
    const tape = RUSTV_INPUT.replay ? utf8Text(RUSTV_INPUT.replay) : undefined;
    const {source, assets, binary} = playerProject();
    const stdin = utf8Text(RUSTV_INPUT.stdin || "");
    const canvas = $("#picture"), again = $("#again"), log = $("#output");
    const toggle = $("#console-toggle");
    const actions = $("#console-actions"), copyStatus = $("#copy-status"), last = $("#copy-last");
    async function copyOutput(lastLine) {
        const content = log.textContent;
        const start = lastLine ? content.lastIndexOf("\n") + 1 : 0;
        if (log.hidden || !content) return;
        try {
            await navigator.clipboard.writeText(content.slice(start));
            if (content === log.textContent) copyStatus.textContent = lastLine ? "Last line copied" : "Output copied";
        } catch {
            // Local HTML and embedded players can lack clipboard permission.
            // Select the exact visible text for the browser's Copy command.
            if (content !== log.textContent || !log.firstChild) return;
            const selection = getSelection(), range = document.createRange();
            range.setStart(log.firstChild, start);
            range.setEnd(log.firstChild, content.length);
            selection.removeAllRanges();
            selection.addRange(range);
            copyStatus.textContent = "Text selected. Use Copy.";
        }
    }
    $("#copy-log").onclick = () => copyOutput(false);
    last.onclick = () => copyOutput(true);
    function output(value, error = false) {
        if (value !== log.textContent) {
            log.textContent = value;
            copyStatus.textContent = "";
            last.hidden = !value.includes("\n");
        }
        log.className = error ? "error" : "";
        if (error) toggle.setAttribute("aria-expanded", "true");
        toggle.hidden = !value;
        log.hidden = !value || toggle.getAttribute("aria-expanded") === "false";
        actions.hidden = log.hidden;
    }
    toggle.onclick = () => {
        toggle.setAttribute("aria-expanded", String(log.hidden));
        log.hidden = !log.hidden;
        actions.hidden = log.hidden;
        if (!log.hidden) log.scrollIntoView({block: "nearest"});
    };
    $("#equipment").innerHTML = gameTools();
    let latestFrame;
    frameDownload("lantern", message, () => latestFrame);
    $("#replay-panel").innerHTML = replayPanel();
    sourceDownload(source, assets);
    const lesson = {id: "lantern", exampleReplay: tape};
    let worker, game, timer;
    const {readSaves, writeSaves, changes, cancel} = programSaves();
    const recordings = replays(lesson, play, held => game?.setVisible(!held));
    function message(text, type = "") {
        $("#status").className = type;
        $("#status").textContent = text.split("  ·  ")[0];
    }
    function close() {
        cancel();
        clearTimeout(timer);
        worker?.terminate();
        game?.close();
        worker = game = null;
    }
    function fail(reason) {
        close();
        offerOutput($("#save-file"));
        if (canvas.hidden) $("#title").textContent = "Lantern";
        output(reason, true);
        again.hidden = false;
        message("Could not play the game", "warn");
    }
    function send(data) {
        try {
            worker.postMessage(data, data.binary ? [data.binary.buffer] : []);
            timer = setTimeout(() => fail("The game took too long to respond."), data.binary ? 10000 : 3000);
        } catch (error) { fail(error.message); }
    }
    function showDrawing(frame) {
        close();
        let name = "Lantern drawing";
        try {
            const file = decodeURIComponent(location.pathname.split("/").pop());
            if (/\.html?$/i.test(file)) name = file.replace(/\.html?$/i, "") || name;
        } catch { /* A malformed URL still has a usable drawing. */ }
        const title = RUSTV_INPUT.title ? utf8Text(RUSTV_INPUT.title) :
            name.replaceAll("_", " ").replace(/(^|\s)[a-z]/g, letter => letter.toUpperCase());
        document.title = title + " · RustV";
        $("#title").textContent = title;
        $("#stage").setAttribute("aria-label", "Drawing");
        canvas.parentElement.classList.add("still");
        canvas.setAttribute("aria-label", title);
        // Filter only when there are fewer display pixels than source pixels.
        const fit = new ResizeObserver(([entry]) => {
            const {width, height} = entry.contentRect;
            const scale = Math.min(width / frame.width, height / frame.height);
            canvas.style.imageRendering = scale * devicePixelRatio < 1 ? "auto" : "";
        });
        fit.observe(canvas);
        window.addEventListener("pagehide", () => fit.disconnect(), {once: true});
        $("#caption").hidden = !hint;
        $("#caption").textContent = hint;
        $("#drawing-info").textContent = frame.width + " × " + frame.height + " pixels";
        message("Drawing complete");
        frameDownload(name, message, () => frame);
    }
    async function receive(result, session) {
        clearTimeout(timer);
        if (result.error) return fail(result.error);
        if (!result.frame) return fail("The program ended before drawing a frame.");
        if (!recordings.add(result, !game)) {
            close();
            message("Recording limit reached. Save the recorded portion in Replays.", "warn");
            again.hidden = false;
            return;
        }
        if (!result.status && (result.saves || result.invalidSaves)) {
            await writeSaves(result);
            if (worker !== session) return;
        }
        if (result.status) offerOutput($("#save-file"));
        else if (result.file) offerOutput($("#save-file"), result.file);
        const {frame} = result;
        latestFrame = frame;
        if (canvas.width !== frame.width) canvas.width = frame.width;
        if (canvas.height !== frame.height) canvas.height = frame.height;
        canvas.hidden = false;
        $("#save-frame").hidden = false;
        canvas.getContext("2d").putImageData(new ImageData(frame.data, frame.width, frame.height), 0, 0);
        output((result.stdout + result.stderr).trimEnd(), !!result.stderr);
        if (result.still) {
            if (result.status) return fail("Drawing exited with code " + result.status);
            showDrawing(frame);
            return;
        }
        if (!result.game) {
            close();
            again.hidden = false;
            $("#open-replays").hidden = false;
            if ($("#title").textContent === "Loading…") $("#title").textContent = "Lantern";
            message(result.status ? "Game exited with code " + result.status : "Finished", result.status ? "warn" : "");
            return;
        }
        if (!game) {
            const title = result.game.title || "Lantern";
            document.title = title + " · RustV";
            $("#title").textContent = title;
            $("#open-replays").hidden = false;
            game = liveGame(result.game, hint, devices => send({type: "step", devices, saves: changes()}), () => play(), message);
            canvas.focus({preventScroll: true});
        }
        game.show(result);
    }
    function play(options = {}) {
        close();
        offerOutput($("#save-file"));
        message("Starting…");
        again.hidden = true;
        output("");
        $("#open-replays").hidden = true;
        try {
            worker = playerWorker();
            const session = worker;
            worker.onmessage = event => { if (worker === session) receive(event.data, session).catch(error => {
                if (worker === session) fail(error.message);
            }); };
            worker.onerror = worker.onmessageerror = () => {
                if (worker === session) fail("The browser could not start the game worker.");
            };
            send({binary: binary(), args, source, assets, stdin, ...options, saves: readSaves(options)});
        } catch (error) { fail(error.message); }
    }
    again.onclick = () => play();
    window.addEventListener("pagehide", event => { if (!event.persisted) close(); });
    play();
}

function runConsole() {
    const {source, assets, binary} = playerProject();
    const {readSaves, writeSaves, cancel} = programSaves();
    const inputs = $("#arguments"), stdin = $("#stdin");
    const run = $("#run-program"), stop = $("#stop-program"), status = $("#status");
    document.title = "Console · RustV";
    document.body.classList.add("console-app");
    $(".brand span").textContent = "Console";
    $("#title").textContent = "Run program";
    $("#stage").hidden = true;
    $("#console-app").hidden = run.hidden = false;
    sourceDownload(source, assets);
    stdin.value = utf8Text(RUSTV_INPUT.stdin || "");
    function numberArguments() {
        Array.from(inputs.children).forEach((row, index) => {
            row.firstChild.setAttribute("aria-label", "Argument " + (index + 1));
            row.lastChild.setAttribute("aria-label", "Remove argument " + (index + 1));
        });
        $("#add-argument").disabled = inputs.childElementCount >= 256;
    }
    function argument(value) {
        const row = document.createElement("div"), field = document.createElement("textarea");
        field.rows = 1;
        field.spellcheck = false;
        field.autocapitalize = "off";
        field.value = value;
        // Textareas normalize CRLF. Preserve the exact original argument
        // until the user edits the corresponding field.
        const initial = field.value;
        row.argument = () => field.value === initial ? value : field.value;
        const remove = document.createElement("button");
        remove.textContent = "Remove";
        remove.onclick = () => {
            const focus = row.nextSibling?.firstChild || row.previousSibling?.firstChild || $("#add-argument");
            row.remove();
            numberArguments();
            focus.focus();
        };
        row.append(field, remove);
        inputs.append(row);
        return field;
    }
    for (const text of RUSTV_INPUT.args) argument(utf8Text(text));
    numberArguments();
    $("#add-argument").onclick = () => { argument("").focus(); numberArguments(); };
    let worker, timer;
    function finish(message, error = false) {
        cancel();
        clearTimeout(timer);
        worker?.terminate();
        worker = undefined;
        status.textContent = message;
        status.className = error ? "warn" : "";
        run.disabled = false;
        stop.hidden = true;
    }
    function execute() {
        if (worker) return;
        const args = Array.from(inputs.children, row => row.argument());
        const size = new TextEncoder().encode(args.join(" ") + stdin.value).length;
        if (size > 32768) return finish("Use at most 32 KiB of arguments and input.", true);
        status.className = "";
        status.textContent = "Running…";
        run.disabled = true;
        stop.hidden = false;
        $("#stdout").textContent = $("#stderr").textContent = "";
        $("#program-errors").hidden = true;
        offerOutput($("#save-file"));
        try {
            const session = worker = playerWorker();
            timer = setTimeout(() => finish("Stopped after 10 seconds.", true), 10000);
            session.onmessage = async ({data}) => {
                if (worker !== session) return;
                $("#stdout").textContent = data.stdout || "";
                $("#stderr").textContent = (data.stderr || "") + (data.error || "");
                $("#program-errors").hidden = !$("#stderr").textContent;
                if (data.error) return finish("Program failed", true);
                if (!data.status) {
                    await writeSaves(data);
                    if (worker !== session) return;
                    offerOutput($("#save-file"), data.file);
                }
                finish("Exit code " + data.status, !!data.status);
            };
            session.onerror = session.onmessageerror = () => {
                if (worker === session) finish("The browser could not run the program.", true);
            };
            session.postMessage({binary: binary(), args, source, assets, stdin: stdin.value, saves: readSaves({})});
        } catch (error) { finish(error.message, true); }
    }
    run.onclick = execute;
    stop.onclick = () => finish("Stopped");
    window.addEventListener("keydown", event => {
        if ((event.ctrlKey || event.metaKey) && event.key === "Enter") {
            event.preventDefault();
            execute();
        }
    });
    window.addEventListener("pagehide", () => { if (worker) finish("Stopped"); });
    execute();
}

try { if (RUSTV_INPUT.console) runConsole(); else playLantern(); }
catch (error) { $("#status").textContent = "Could not start the program. " + error.message; }
