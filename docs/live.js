"use strict";

// Only a focused canvas consumes input. Do not claim the editor's shortcuts,
// browser shortcuts, or Tab, which lets a keyboard user leave the canvas.
function lanternDevices(canvas, signal, expanded) {
    const names = {
        ArrowLeft: "Left", ArrowRight: "Right", ArrowDown: "Down", ArrowUp: "Up",
        Enter: "Return", NumpadEnter: "Return", ControlLeft: "LeftCtrl", ControlRight: "RightCtrl",
        ShiftLeft: "LeftShift", ShiftRight: "RightShift", AltLeft: "LeftAlt", AltRight: "RightAlt",
        BracketLeft: "LeftBracket", BracketRight: "RightBracket", Quote: "Apostrophe",
        MetaLeft: "LeftGui", MetaRight: "RightGui", Equal: "Equals",
    };
    const buttonOrder = [0, 1, 2, 3, 8, 16, 9, 10, 11, 4, 5, 12, 13, 14, 15, 17];
    const keys = new Set(), pressed = new Set(), repeated = new Set(), released = new Set();
    let x = 0, y = 0, left = false, right = false, origin, transient = {};
    let motion = {};
    const mouseFrames = [];
    // A new click can arrive before the previous one reaches the worker.
    // Preserve complete mouse gestures in order, including their coordinates.
    // Limit the backlog and keep the newest button state on overflow.
    function keepMouse(px, py) {
        if (mouseFrames.length === 16) mouseFrames.pop();
        mouseFrames.push({x: px, y: py, left, right, ...motion});
        motion = {};
    }
    const active = new Map();
    let serial = 0, samples = [], primary;
    const on = (name, fn) => canvas.addEventListener(name, fn, {signal});
    function appendText(value) {
        // The replay format allows 4096 UTF-8 bytes per input sample.
        // 1024 complete scalars always fit, including supplementary planes.
        const line = (transient.text || "") + value;
        transient.text = line.length <= 1024 ? line : [...line].slice(0, 1024).join("");
    }
    function keyboard(event) {
        if (event.isComposing || event.key === "Tab" || (expanded() && event.key === "Escape")) return;
        const key = names[event.code] || event.code.replace(/^Key/, "").replace(/^Digit/, "Num");
        if (event.type === "keyup") {
            if (keys.delete(key)) released.add(key);
            return;
        }
        if ((event.ctrlKey || event.metaKey || event.altKey) && !/^(Control|Alt)/.test(event.code)) return;
        event.preventDefault();
        event.stopPropagation();
        // Keep recordings portable. Text input still accepts characters
        // without a matching physical key in LanternEngine.
        const known = Object.hasOwn(names, event.code) ||
            /^(?:Key[A-Z]|Digit[0-9]|Escape|Space|Backspace|Delete|Home|End|PageUp|PageDown|Minus|Period|Slash|Backslash|Semicolon|Comma|F6|F11)$/.test(event.code);
        if (known) {
            if (!keys.has(key)) pressed.add(key);
            else if (event.repeat) repeated.add(key);
            keys.add(key);
        }
        if (event.key && [...event.key].length === 1) appendText(event.key);
    }
    function cancel(id) {
        const s = active.get(id);
        if (!s) return;
        s.released = s.canceled = true;
        s.pressure = 0;
        active.delete(id);
    }
    function contact(event, u, v) {
        const id = event.pointerId, kind = event.pointerType;
        if (event.type === "pointerdown") {
            cancel(id);
            if (samples.length >= 16) return;
            // Use the same short-lived IDs as the desktop SDK. Keep a final
            // sample if a device reuses its pointerId before the next tick.
            do { serial = ((serial + 1) >>> 0) || 1; } while (samples.some(s => s.id === serial));
            const point = {id: serial, kind, x: u, y: v, dx: 0, dy: 0, pressed: true};
            active.set(id, point);
            samples.push(point);
        }
        const s = active.get(id);
        if (!s) return;
        s.dx += u - s.x;
        s.dy += v - s.y;
        s.x = u;
        s.y = v;
        s.pressure = Math.max(0, Math.min(1, event.pressure || 0));
        if (kind === "pen") {
            s.tiltX = Math.max(-90, Math.min(90, event.tiltX || 0));
            s.tiltY = Math.max(-90, Math.min(90, event.tiltY || 0));
            s.eraser = !!(event.buttons & 32) || event.button === 5;
            s.barrel = !!(event.buttons & 2);
        }
        if (event.type === "pointerup") {
            s.released = true;
            active.delete(id);
        }
    }
    function pointer(event) {
        const direct = event.pointerType === "touch" || event.pointerType === "pen";
        if (event.type === "pointercancel" || event.type === "lostpointercapture") {
            cancel(event.pointerId);
            if (primary === event.pointerId) clearButtons();
            return;
        }
        const rect = canvas.getBoundingClientRect();
        const scale = Math.min(rect.width / canvas.width, rect.height / canvas.height);
        if (!scale) {
            if (event.type === "pointerup") {
                cancel(event.pointerId);
                if (primary === event.pointerId) clearButtons();
            }
            return;
        }
        const u = (event.clientX - rect.left - (rect.width - canvas.width * scale) / 2) / scale;
        const v = (event.clientY - rect.top - (rect.height - canvas.height * scale) / 2) / scale;
        if (event.type === "pointerdown") {
            canvas.focus({preventScroll: true});
            try { canvas.setPointerCapture(event.pointerId); } catch { /* The pointer already left. */ }
        }
        if (direct) contact(event, u, v);
        if (!event.isPrimary || (primary !== undefined && primary !== event.pointerId)) return;
        if (!direct && origin && motion.leftPressed &&
            (Math.abs(Math.trunc(u) - origin.x) > 4 || Math.abs(Math.trunc(v) - origin.y) > 4)) {
            // Even a whole drag between two ticks needs its starting position.
            keepMouse(origin.x, origin.y);
        }
        x = Math.trunc(u);
        y = Math.trunc(v);
        if (event.type === "pointermove") {
            motion.dx = (motion.dx || 0) + event.movementX / scale;
            motion.dy = (motion.dy || 0) + event.movementY / scale;
        }
        if (event.type === "pointerdown") {
            primary = event.pointerId;
            if (event.button === 0) { origin = {x, y}; left = motion.leftPressed = true; }
            if (event.button === 2) right = motion.rightPressed = true;
        }
        if (event.type === "pointerup") {
            primary = undefined;
            if (event.button === 0 && left) {
                if (origin && Math.abs(x - origin.x) <= 4 && Math.abs(y - origin.y) <= 4) {
                    motion.clicked = true;
                    motion.clickedAt = [x, y];
                }
                motion.leftReleased = true;
                left = false;
                origin = null;
            }
            if (event.button === 2 && right) { motion.rightReleased = true; right = false; }
            if (!direct && (motion.leftReleased || motion.rightReleased)) keepMouse(x, y);
        }
    }
    function clearButtons() {
        if (left) motion.leftReleased = true;
        if (right) motion.rightReleased = true;
        left = right = false;
        origin = null;
        primary = undefined;
    }
    function clear() {
        for (const key of keys) released.add(key);
        keys.clear();
        clearButtons();
        for (const id of active.keys()) cancel(id);
        mouseFrames.length = 0;
        motion = {};
        transient = {};
        pressed.clear();
        repeated.clear();
    }
    on("keydown", keyboard);
    on("keyup", keyboard);
    // The first game tick runs before the canvas is mounted. Keep both
    // transitions if the player leaves and returns between worker replies.
    let focused = true, focusLost = false, focusGained = false;
    function loseFocus() {
        if (focused) focusLost = true;
        focused = false;
        clear();
    }
    function checkFocus() {
        if (document.hidden || document.activeElement !== canvas || !document.hasFocus()) {
            if (focused) loseFocus();
        } else if (!focused) {
            focusGained = focused = true;
        }
    }
    on("blur", loseFocus);
    on("focus", checkFocus);
    window.addEventListener("blur", loseFocus, {signal});
    window.addEventListener("focus", checkFocus, {signal});
    document.addEventListener("visibilitychange", checkFocus, {signal});
    on("contextmenu", event => event.preventDefault());
    for (const name of ["pointerdown", "pointermove", "pointerup", "pointercancel", "lostpointercapture"]) {
        on(name, pointer);
    }
    canvas.addEventListener("wheel", event => {
        if (document.activeElement !== canvas) return;
        event.preventDefault();
        transient.wheel = (transient.wheel || 0) - event.deltaY / (event.deltaMode === 0 ? 100 : 3);
    }, {signal, passive: false});
    function pad() {
        if (!focused || document.activeElement !== canvas || !navigator.getGamepads) return;
        try {
            const device = Array.from(navigator.getGamepads()).find(item => item?.connected && item.mapping === "standard");
            if (!device) return;
            return {
                buttons: buttonOrder.map(i => !!device.buttons[i]?.pressed),
                axes: [...[0, 1, 2, 3].map(i => device.axes[i] || 0), device.buttons[6]?.value || 0, device.buttons[7]?.value || 0],
            };
        } catch { /* The browser or embedding page can disable the Gamepad API. */ }
    }
    return {
        clear,
        // A virtual key is down and up in the same update. Text and the
        // confirm press reach the game together, including during recording.
        tap(key, text = "") {
            if (text) appendText(text);
            pressed.add(key);
            released.add(key);
        },
        read(dt) {
            checkFocus();
            const mouse = mouseFrames.shift();
            const values = {dt, keys: [...keys], pressed: [...pressed], released: [...released],
                x, y, left, right, pad: pad(), ...transient, ...(mouse || motion)};
            if (!focused) values.focused = false;
            if (focusLost) values.focusLost = true;
            if (focusGained) values.focusGained = true;
            focusLost = focusGained = false;
            if (!mouse) motion = {};
            if (repeated.size) values.repeated = [...repeated];
            if (samples.length) {
                values.contacts = samples.map(s => ({...s}));
                samples = samples.filter(s => !s.released);
                for (const s of samples) { s.dx = s.dy = 0; s.pressed = false; }
            }
            pressed.clear();
            repeated.clear();
            released.clear();
            transient = {};
            return values;
        },
    };
}

// No AudioContext is opened until the reader presses the sound button.
// The mixer in the worker has already applied the game volume.
function lanternAudio(button, signal, signalStatus) {
    let context, master, opening;
    let nextSegment = 0;
    const voices = new Set();
    function update() {
        button.setAttribute("aria-pressed", String(!!context));
        button.setAttribute("aria-label", button.title = context ? "Mute sound" : "Enable sound");
        button.innerHTML = icon(context ? "sound" : "mute");
    }
    function hush() {
        nextSegment = 0;
        for (const node of voices) node.stop();
        voices.clear();
    }
    function close() {
        hush();
        context?.close().catch(() => {});
        context = null;
        opening = null;
        update();
    }
    button.addEventListener("click", async () => {
        if (context) return close();
        let session;
        try {
            session = new AudioContext();
            context = opening = session;
            master = context.createGain();
            master.gain.value = 0.45;
            master.connect(context.destination);
            update();
            await session.resume();
        } catch {
            if (session && session !== context) return;
            close();
            if (!signal.aborted) signalStatus("Sound is unavailable in this browser.", "warn");
        } finally {
            if (opening === session) opening = null;
        }
    }, {signal});
    update();
    return {
        hush, close,
        play(effects) {
            // Firefox may still be opening the device when the first note
            // arrives. Scheduling against its suspended clock preserves it.
            if (!context || (context.state !== "running" && opening !== context) || !effects?.length) return;
            const when = context.currentTime + 0.006;
            for (const effect of effects) {
                if (effect.kind !== "stereo") continue;
                if (!effect.data?.length || voices.size >= 32) continue;
                const length = effect.data.length / 2;
                const buffer = context.createBuffer(2, length, 44100);
                const left = buffer.getChannelData(0), right = buffer.getChannelData(1);
                for (let i = 0; i < length; i++) {
                    left[i] = effect.data[2 * i];
                    right[i] = effect.data[2 * i + 1];
                }
                const node = context.createBufferSource();
                node.buffer = buffer;
                node.connect(master);
                voices.add(node);
                node.onended = () => { voices.delete(node); node.disconnect(); };
                // Continuous samples need adjacent start times. Render
                // and worker scheduling jitter should never splice the
                // waveform at the next animation frame's wall clock.
                if (effect.segment > 0) {
                    const now = context.currentTime;
                    if (nextSegment < now + 0.001 || nextSegment > now + 0.3) {
                        nextSegment = now + 0.045;
                    }
                    node.start(nextSegment);
                    nextSegment += effect.segment / 44100;
                } else {
                    node.start(when);
                }
            }
        },
    };
}

function gameTools() {
    const button = (id, symbol, label, text = "") =>
        '<button id="game-' + id + '" title="' + label + '" aria-label="' + label + '">' + icon(symbol) + text + '</button>';
    return '<div class="game-tools" hidden role="group" aria-label="Game controls">' +
        button("pause", "pause", "Pause", "Pause") + button("step", "step", "Step one frame") +
        button("restart", "reset", "Restart") + button("sound", "mute", "Enable sound") +
        button("expand", "expand", "Enlarge canvas") +
        '</div><form id="game-typing" hidden autocomplete="off" aria-label="Game text input">' +
        '<input id="game-text" aria-label="Text for the game" placeholder="Game text" ' +
        'maxlength="1024" enterkeyhint="send" autocapitalize="off" spellcheck="false">' +
        '<button id="game-erase" type="button" title="Backspace in game" aria-label="Backspace in game">⌫</button>' +
        '<button type="submit">Enter</button></form><div id="play-hint" hidden></div>' +
        '<div class="frame-info"><p id="drawing-info"></p>' +
        '<button type="button" id="save-frame" title="Save current frame as PNG" hidden>' +
        icon("download") + 'Save PNG</button></div>';
}

// Works with a still, a live canvas, and the last frame after a game ends.
// Snapshot straight RGBA before the browser rounds translucent pixels.
function frameDownload(name, message, latest) {
    const canvas = $("#picture"), save = $("#save-frame");
    save.onclick = async () => {
        const frame = latest();
        if (!frame) return;
        const number = canvas.dataset.frame;
        const file = name + (number === undefined ? "" : "-frame-" + number) + ".png";
        save.disabled = true;
        try {
            download(file, await lanternPng(frame), "image/png");
        } catch {
            if (save.isConnected) message("Could not save this frame as PNG.", "warn");
        } finally {
            save.disabled = false;
        }
    };
}

function liveGame(game, hint, request, restart, message) {
    const controller = new AbortController(), {signal} = controller;
    const panel = $("#canvas"), home = panel.parentNode, canvas = $("#picture"), dialog = $("#enlarged");
    const pause = $("#game-pause"), step = $("#game-step"), wide = $("#game-expand"), sound = $("#game-sound");
    const devices = lanternDevices(canvas, signal, () => dialog.open);
    const typing = $("#game-typing"), field = $("#game-text");
    const audio = lanternAudio(sound, signal, message);
    const reduced = matchMedia("(prefers-reduced-motion: reduce)").matches;
    let paused = reduced, busy = false, visible = true, last, due, animation;
    const interval = 1000 / game.fps;

    // Nearest-neighbor reduction can discard an entire one-pixel stroke.
    // Keep pixel art sharp at native scale and above, including high-DPI
    // displays. Filter when the canvas has fewer device pixels than the game.
    const fitted = new ResizeObserver(([entry]) => {
        if (signal.aborted) return;
        const {width, height} = entry.contentRect;
        const scale = Math.min(width / canvas.width, height / canvas.height);
        canvas.style.imageRendering = scale * devicePixelRatio < 1 ? "auto" : "";
    });
    fitted.observe(canvas);
    signal.addEventListener("abort", () => {
        fitted.disconnect();
        canvas.style.removeProperty("image-rendering");
    }, {once: true});

    canvas.tabIndex = 0;
    canvas.setAttribute("aria-label", game.title || "Lantern game");
    canvas.setAttribute("aria-describedby", "play-hint");
    panel.classList.add("interactive");
    $(".game-tools").hidden = false;
    sound.hidden = !game.audio;
    sound.addEventListener("click", () => canvas.focus({preventScroll: true}), {signal});
    $("#play-hint").hidden = false;

    // Keeping a real text field lets the system keyboard, IME and paste
    // operate normally. A draft enters the game only on explicit submission.
    function textMode(state, initial = false) {
        const hidden = !state.text || !!state.replay;
        if (!initial && typing.hidden === hidden) return;
        $("#play-hint").textContent = state.replay ? "Replaying saved input. Restart to play with live controls." :
            hint || (state.text ? "Type in the box and press Enter to send. ⌫ erases a character in the game." :
                "Click the canvas for keyboard and controller input.");
        if (hidden) {
            if (typing.contains(document.activeElement)) canvas.focus({preventScroll: true});
            field.value = "";
        }
        typing.hidden = hidden;
    }
    typing.addEventListener("submit", event => {
        event.preventDefault();
        if (typing.hidden) return;
        devices.tap("Return", field.value);
        field.value = "";
    }, {signal});
    $("#game-erase").addEventListener("click", () => devices.tap("Backspace"), {signal});
    textMode(game, true);

    function schedule() {
        cancelAnimationFrame(animation);
        if (visible && !document.hidden && !paused && !busy && !signal.aborted) {
            animation = requestAnimationFrame(tick);
        }
    }
    function send(dt, trace = false) {
        busy = true;
        step.disabled = true;
        request(devices.read(dt), trace);
    }
    function tick(time) {
        if (due && time < due - 1) return schedule();
        due = due && time - due < interval ? due + interval : time + interval;
        const dt = last ? (time - last) / 1000 : interval / 1000;
        last = time;
        send(dt);
    }
    function setPause(value) {
        paused = value;
        last = due = 0;
        const name = paused ? "Resume" : "Pause";
        pause.innerHTML = icon(paused ? "play" : "pause") + name;
        pause.setAttribute("aria-label", pause.title = name);
        step.disabled = !paused || busy;
        const title = game.title ? "  ·  " + game.title : "";
        const mode = game.replay ? "Replaying" : game.record ? "Recording" : "Playing";
        message((paused ? "Paused" : mode) + title, paused ? "" : "success");
        if (paused) audio.hush();
        schedule();
    }
    function setVisible(value) {
        visible = value;
        if (!visible || document.hidden) { audio.hush(); devices.clear(); }
        last = due = 0;
        schedule();
    }
    const sibling = panel.nextSibling;
    function dock() {
        home.insertBefore(panel, sibling);
        wide.innerHTML = icon("expand");
        wide.setAttribute("aria-label", wide.title = "Enlarge canvas");
    }
    wide.addEventListener("click", () => {
        if (dialog.open) {
            dialog.close();
            dock();
        } else {
            dialog.append(panel);
            wide.innerHTML = icon("close");
            wide.setAttribute("aria-label", wide.title = "Restore canvas");
            dialog.showModal();
        }
        canvas.focus({preventScroll: true});
    }, {signal});
    dialog.addEventListener("close", () => {
        if (!dialog.open && panel.parentNode === dialog) {
            dock();
            canvas.focus({preventScroll: true});
        }
    }, {signal});
    pause.addEventListener("click", () => {
        setPause(!paused);
        if (!paused) canvas.focus({preventScroll: true});
    }, {signal});
    step.addEventListener("click", () => { if (!busy && paused) send(interval / 1000); }, {signal});
    $("#game-restart").addEventListener("click", restart, {signal});
    document.addEventListener("visibilitychange", () => setVisible(visible), {signal});
    setPause(paused);
    return {
        setVisible,
        pause() { setPause(true); },
        inspect() {
            setPause(true);
            if (busy) return false;
            send(interval / 1000, true);
            return true;
        },
        show(result) {
            busy = false;
            textMode(result.game);
            step.disabled = !paused;
            canvas.dataset.frame = result.game.number;
            const where = result.game.replay ? " of " + (result.game.replay - 1) : "";
            $("#drawing-info").textContent = canvas.width + " × " + canvas.height + "  ·  Frame " + result.game.number + where;
            if (!paused && visible && !document.hidden) audio.play(result.effects);
            schedule();
        },
        close() {
            controller.abort();
            cancelAnimationFrame(animation);
            audio.close();
            if (dialog.open) dialog.close();
            if (panel.parentNode === dialog) dock();
            panel.classList.remove("interactive");
            canvas.removeAttribute("tabindex");
            canvas.removeAttribute("aria-describedby");
            canvas.setAttribute("aria-label", "Lantern drawing");
            delete canvas.dataset.frame;
            $(".game-tools").hidden = true;
            typing.hidden = true;
            field.value = "";
            $("#play-hint").hidden = true;
            $("#drawing-info").textContent = canvas.width + " × " + canvas.height + " pixels";
        },
    };
}

function replayPanel() {
    return '<dialog id="replays" aria-labelledby="replay-heading">' +
        '<div class="replay-title"><h2 id="replay-heading">Game replays</h2>' +
        '<button class="icon-button" id="close-replays" aria-label="Close replays">' + icon("close") + '</button></div>' +
        '<p>Play the current source with saved input. The JSON file stays on this device.</p>' +
        '<div class="replay-row"><button id="replay-demo" class="button primary">' + icon("play") + 'Watch example</button>' +
        '<button id="replay-open" class="button outline">' + icon("book") + 'Open replay</button>' +
        '<input hidden type="file" accept=".json,application/json" id="replay-file"></div>' +
        '<button id="replay-example-file" class="more">Download example JSON ' + icon("download") + '</button>' +
        '<h3>Record a playthrough</h3>' +
        '<p>Recording restarts the game and captures its input, including keys and typed text. ' +
        'It ends when you stop or reach 36,000 frames or 2 MiB. Save your recording before leaving the lesson.</p>' +
        '<button id="replay-record" class="button outline">' + icon("record") + 'Record from start</button>' +
        '<div id="replay-last" hidden><p id="replay-count"></p><div class="replay-row">' +
        '<button class="button primary" id="replay-watch">' + icon("play") + 'Play recording</button>' +
        '<button class="button outline" id="replay-save">' + icon("download") + 'Save JSON</button></div></div>' +
        '<p id="replay-error" role="alert"></p></dialog>';
}

function replays(lesson, play, hold) {
    const dialog = $("#replays"), trigger = $("#open-replays"), input = $("#replay-file");
    const error = $("#replay-error");
    const maximum = 2 * 1024 * 1024;
    let saved, size, full;
    const json = () => JSON.stringify(saved);
    function summary() {
        $("#replay-last").hidden = !saved?.frames.length;
        $("#replay-count").textContent = saved?.frames.length ?
            "Latest recording · " + saved.frames.length + " frames" + (full ? " · limit reached" : "") : "";
        $("#replay-record").lastChild.textContent = saved ? "Replace recording from start" : "Record from start";
    }
    function start(options) {
        if (!dialog.open || !dialog.isConnected) return;
        dialog.close();
        play(options);
    }
    trigger.onclick = () => {
        hold(true);
        summary();
        error.textContent = "";
        dialog.showModal();
    };
    dialog.onclose = () => hold(false);
    $("#close-replays").onclick = () => dialog.close();
    $("#replay-demo").hidden = $("#replay-example-file").hidden = !lesson.exampleReplay;
    $("#replay-demo").onclick = () => start({replay: lesson.exampleReplay});
    $("#replay-example-file").onclick = () =>
        download(lesson.id + ".json", lesson.exampleReplay, "application/json");
    $("#replay-record").onclick = () => start({record: true});
    $("#replay-save").onclick = () => download(lesson.id + "-recording.json", json(), "application/json");
    $("#replay-watch").onclick = () => start({replay: json()});
    $("#replay-open").onclick = () => { input.value = ""; input.click(); };
    input.onchange = async () => {
        const file = input.files[0];
        if (!file) return;
        if (file.size > maximum) {
            error.textContent = "Choose a replay no larger than 2 MiB.";
            return;
        }
        try { start({replay: await file.text()}); }
        catch { error.textContent = "Could not read this file."; }
    };
    const encoder = new TextEncoder();
    return {
        // Freeze the list shown in the export dialog. One more frame may
        // still be in flight when the player pauses.
        snapshot() {
            if (!saved?.frames.length) return null;
            return {...saved, frames: saved.frames.slice()};
        },
        add(result, first) {
            if (!result.recorded) return true;
            if (first) {
                saved = {version: 1, width: result.frame.width, height: result.frame.height, frames: []};
                size = encoder.encode(json()).length;
                full = false;
            }
            const extra = encoder.encode(JSON.stringify(result.recorded)).length + Number(saved.frames.length > 0);
            if (size + extra > maximum || saved.frames.length >= 36000) {
                full = true;
                return false;
            }
            size += extra;
            saved.frames.push(result.recorded);
            if (dialog.open) summary();
            return true;
        },
    };
}
