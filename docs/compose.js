// SPDX-License-Identifier: GPL-3.0-only
"use strict";

function melodyPanel() {
    return '<dialog id="melody-panel" aria-labelledby="melody-title">' +
        '<header><h2 id="melody-title">' + icon("music") + 'Melody</h2>' +
        '<select id="melody-choose" aria-label="Edit melody"></select>' +
        '<button id="melody-close" class="icon-button" aria-label="Close melody editor">' + icon("close") + '</button></header>' +
        '<div class="melody-body"><div class="melody-controls">' +
        '<label>Voice <select id="melody-voice">' +
        melodySource.voices.map(v => '<option>' + v + '</option>').join("") + '</select></label>' +
        '<label>Tempo <input id="melody-bpm" type="number" min="30" max="480" step="1" aria-label="Tempo in beats per minute"> BPM</label>' +
        '<div class="melody-transport"><button id="melody-play">' + icon("play") + 'Play</button>' +
        '<label><input id="melody-loop" type="checkbox"> Loop</label>' +
        '<button id="melody-wav">' + icon("download") + 'Save WAV</button></div></div>' +
        '<div class="melody-instrument"><div class="melody-meter">' +
        '<button id="melody-prev" aria-label="Previous eight beats">' + icon("back") + '</button>' +
        '<span id="melody-position"></span><span id="melody-duration"></span>' +
        '<button id="melody-next" aria-label="Next eight beats">' + icon("next") + '</button></div>' +
        '<div id="melody-roll" role="grid" aria-label="Pitch by beat" aria-describedby="melody-help"></div></div>' +
        '<div class="melody-tools"><div><button id="melody-rest" title="Silence this beat">Rest</button>' +
        '<button id="melody-hold" title="Continue the preceding note or rest">Hold</button></div>' +
        '<div><button id="melody-shorter" aria-label="Remove last beat">− Beat</button>' +
        '<button id="melody-longer" aria-label="Add a beat at the end">+ Beat</button></div>' +
        '<div><button id="melody-down" title="Lower every note one semitone">− Pitch</button>' +
        '<button id="melody-up" title="Raise every note one semitone">+ Pitch</button></div>' +
        '<div><button id="melody-undo">Undo</button><button id="melody-redo">Redo</button></div></div>' +
        '<p id="melody-help">Tap a cell to add or remove a note. Scroll for other pitches. Use arrows and Space on the grid.</p>' +
        '<label class="melody-line">Score <input type="text" spellcheck="false" autocomplete="off" id="melody-score" ' +
        'aria-describedby="melody-feedback"></label><p id="melody-feedback" role="status"></p></div>' +
        '<footer><button id="melody-cancel">Cancel</button><button class="button outline" id="melody-apply">Apply</button>' +
        '<button class="button primary" id="melody-run">Apply &amp; run</button></footer></dialog>';
}

function editMelodies(editor, visible, apply, currentFile) {
    const model = melodySource, ui = id => $("#melody-" + id);
    const dialog = ui("panel"), choose = ui("choose"), pattern = ui("score"), voice = ui("voice"), bpm = ui("bpm");
    const roll = ui("roll"), info = ui("feedback"), play = ui("play"), loop = ui("loop"), wav = ui("wav");
    const audition = makeRunner();
    let file, project, entry, score, cursor, pitch, page, error;
    let undo, redo, group, context, gain, source, cancel, turn = 0, animation, sounding, playing;
    const columns = Array.from({length: 8}, () => []);
    const keyAt = (i, n) => columns[i % 8][121 - n];
    const pageOf = index => index - index % 8;

    function keyboard() {
        if (roll.childElementCount) return;
        const fragment = document.createDocumentFragment();
        for (let n = 121; n >= 11; n--) {
            const header = n === 121, label = header ? "" : model.name(n);
            const row = document.createElement("div");
            row.setAttribute("role", "row");
            row.className = header ? "beat-labels" : label.includes("#") ? "sharp" : "";
            const key = document.createElement("span");
            key.setAttribute("role", "rowheader");
            key.textContent = label;
            row.append(key);
            for (const [column, group] of columns.entries()) {
                const cell = document.createElement("button");
                cell.dataset.column = column;
                cell.tabIndex = -1;
                cell.setAttribute("role", header ? "columnheader" : "gridcell");
                if (!header) cell.dataset.key = n;
                group.push(cell);
                row.append(cell);
            }
            fragment.append(row);
        }
        roll.append(fragment);
    }

    function center() {
        const notes = score.beats.flatMap(beat => beat.keys);
        const middle = notes.length ? Math.round((Math.min(...notes) + Math.max(...notes)) / 2) : 65;
        const cell = keyAt(0, middle);
        roll.scrollTop = cell.offsetTop - (roll.clientHeight - cell.offsetHeight) / 2;
    }

    function marker(name, index, enabled) {
        if (index === undefined || pageOf(index) !== page) return;
        for (const cell of columns[index % 8]) cell.classList.toggle(name, enabled);
    }

    function describe(i) {
        const beat = score.beats[i];
        ui("position").textContent = "Beat " + (i + 1) + " / " + score.beats.length + "  ·  " +
            (beat.word === "~" ? "Hold " : "") + (beat.notes.join("+") || "Rest");
    }

    function draw(first = pageOf(cursor)) {
        page = first;
        for (const [i, cells] of columns.entries()) {
            const index = first + i, beat = score.beats[index], number = index + 1;
            for (const [k, cell] of cells.entries()) {
                const n = 121 - k;
                cell.className = "";
                cell.disabled = !beat;
                cell.tabIndex = k && index === cursor && n === pitch ? 0 : -1;
                if (!k) {
                    cell.textContent = beat ? number : "·";
                    cell.setAttribute("aria-label", "Select beat " + number);
                    cell.classList.toggle("bar", !!beat?.bar);
                    continue;
                }
                const on = !!beat?.keys.includes(n), held = on && beat.word === "~";
                cell.setAttribute("aria-selected", String(on));
                cell.setAttribute("aria-label", model.name(n) + " on beat " + number + (held ? ", held" : ""));
                if (held) cell.classList.add("held");
            }
        }
        marker("cursor", cursor, true);
        marker("sounding", sounding, true);
        describe(sounding ?? cursor);
        ui("prev").disabled = first === 0;
        ui("next").disabled = first + 8 >= score.beats.length;
        ui("hold").disabled = cursor === 0;
        ui("shorter").disabled = score.beats.length === 1;
    }

    function help() {
        const shared = model.fields.map(key => entry[key].name).filter(Boolean);
        info.classList.toggle("error", !!error);
        info.textContent = error || (entry.added ?
            "Apply adds " + entry.label + "(). Load it with let cue = " + entry.label + "()?; before the game loop." :
            shared.length ? "Edits to " + shared.join(" and ") + " apply everywhere those constants are used." :
            "Use + for a chord, a dot for a rest, ~ to hold and | to separate bars.");
    }

    function update(fit = false) {
        // A single-line input strips newlines. Show spaces between beats,
        // keeping untouched escape sequences in the source and preview.
        const display = entry.pattern.value.replace(/[\r\n]/g, " ");
        if (pattern.value !== display) pattern.value = display;
        if (voice.value !== entry.voice.value) voice.value = entry.voice.value;
        if (bpm.value !== entry.bpm.value) bpm.value = entry.bpm.value;
        error = "";
        const old = score;
        score = undefined;
        try {
            score = model.parse(entry.pattern.value);
            cursor = Math.min(cursor, score.beats.length - 1);
            draw();
            if (fit || !old) center();
            model.validate(entry, score);
        } catch (e) { error = e.message; }
        roll.inert = !score;
        for (const id of ["down", "up", "rest", "longer"]) ui(id).disabled = !score;
        if (!score) {
            for (const id of ["hold", "prev", "next", "shorter"]) ui(id).disabled = true;
            ui("position").textContent = "Edit the score below";
        }
        ui("duration").textContent = error ? "" : (score.beats.length * 60 / Number(bpm.value)).toFixed(2) + " s";
        ui("undo").disabled = !undo.length;
        ui("redo").disabled = !redo.length;
        play.disabled = wav.disabled = ui("apply").disabled = ui("run").disabled = !!error;
        const badTempo = !!score && !model.tempo(bpm.value);
        bpm.setAttribute("aria-invalid", String(badTempo));
        pattern.setAttribute("aria-invalid", String(!!error && !badTempo));
        help();
    }

    function select(selected) {
        stop();
        entry = selected;
        group = undefined;
        cursor = 0;
        pitch = 60;
        choose.replaceChildren(...project.entries.map((item, i) =>
            new Option(item.label + (item.added ? " · new" : " · line " + item.line), String(i))));
        choose.add(new Option("+ New melody", "new"));
        choose.value = String(project.entries.indexOf(entry));
        update(true);
        if (score?.beats[0].keys.length) focus(0, score.beats[0].keys[0], false);
    }

    // Keep the edit and its inverse together. Selecting a different
    // melody before Undo must not change which literals Redo updates.
    function remember(action) {
        undo.push(action);
        if (undo.length > 64) undo.shift();
        redo = [];
    }

    function restore(from, to) {
        if (!from.length) return;
        const action = from.pop(), back = from === undo;
        to.push(action);
        if (action.added) {
            if (back) {
                project.entries.pop();
                project.names.delete(action.added.label);
            } else {
                project.entries.push(action.added);
                project.names.add(action.added.label);
            }
        } else {
            action.field.value = back ? action.before : action.after;
        }
        select(back ? action.entry : action.added || action.entry);
        if (score && (back || !action.added)) focus(back ? action.cursor : action.beat, action.pitch, false);
    }

    function edit(key, value, join = false, beat = cursor) {
        const field = entry[key];
        if (field.value === value) return;
        stop();
        if (join && group === field) undo.at(-1).after = value;
        else remember({field, entry, cursor, pitch, beat, before: field.value, after: value});
        group = join ? field : undefined;
        field.value = value;
        cursor = beat;
        update();
    }

    function message(text) {
        info.classList.add("error");
        info.textContent = text;
    }

    function change(action) {
        if (!score) return;
        try {
            const next = model.change(score, cursor, action);
            edit("pattern", next, false, action === "add" ? score.beats.length : cursor);
            if (action === "higher" || action === "lower") center();
        } catch (e) { message(e.message); }
    }

    function focus(index, key, move = true) {
        if (!score) return;
        stop();
        marker("cursor", cursor, false);
        keyAt(cursor, pitch).tabIndex = -1;
        cursor = Math.min(score.beats.length - 1, Math.max(0, index));
        pitch = Math.max(11, Math.min(120, key));
        if (pageOf(cursor) !== page) draw();
        marker("cursor", cursor, true);
        describe(cursor);
        ui("hold").disabled = cursor === 0;
        const cell = keyAt(cursor, pitch);
        cell.tabIndex = 0;
        if (move) {
            cell.focus({preventScroll: true});
            const box = cell.getBoundingClientRect(), area = roll.getBoundingClientRect();
            const top = area.top + columns[0][0].offsetHeight;
            if (box.top < top) roll.scrollTop -= top - box.top;
            if (box.bottom > area.bottom) roll.scrollTop += box.bottom - area.bottom;
        }
    }

    roll.onclick = event => {
        const cell = event.target.closest("button");
        if (!cell || !score) return;
        const key = Number(cell.dataset.key);
        focus(page + Number(cell.dataset.column), key || pitch, !!key);
        if (key) change(key);
    };
    roll.onkeydown = event => {
        if (!score || event.ctrlKey || event.metaKey || event.altKey) return;
        switch (event.key) {
            case "ArrowRight": focus(cursor + 1, pitch); break;
            case "ArrowLeft": focus(cursor - 1, pitch); break;
            case "ArrowUp": focus(cursor, pitch + 1); break;
            case "ArrowDown": focus(cursor, pitch - 1); break;
            case "PageUp": focus(cursor, pitch + 12); break;
            case "PageDown": focus(cursor, pitch - 12); break;
            case "Home": focus(0, pitch); break;
            case "End": focus(score.beats.length - 1, pitch); break;
            case "Delete": case "Backspace": case ".": change("."); break;
            case "~": change("~"); break;
            default: return;
        }
        event.preventDefault();
    };
    for (const [key, action] of Object.entries({rest: ".", hold: "~", longer: "add", shorter: "remove",
        up: "higher", down: "lower"})) ui(key).onclick = () => change(action);
    ui("prev").onclick = () => focus(page - 8, pitch, false);
    ui("next").onclick = () => focus(page + 8, pitch, false);
    ui("undo").onclick = () => restore(undo, redo);
    ui("redo").onclick = () => restore(redo, undo);
    dialog.onkeydown = event => {
        if (!(event.ctrlKey || event.metaKey) || event.altKey || /INPUT|TEXTAREA/.test(event.target.tagName)) return;
        const key = event.key.toLowerCase();
        if (key !== "z" && key !== "y") return;
        event.preventDefault();
        if (event.shiftKey || key === "y") restore(redo, undo);
        else restore(undo, redo);
    };
    pattern.oninput = () => edit("pattern", pattern.value, true);
    pattern.onchange = () => { group = undefined; if (score) center(); };
    bpm.oninput = () => edit("bpm", bpm.value, true);
    bpm.onchange = () => { group = undefined; };
    voice.onchange = () => edit("voice", voice.value);
    choose.onchange = () => {
        if (choose.value !== "new") return select(project.entries[Number(choose.value)]);
        const added = model.create(project);
        remember({entry, cursor, pitch, added});
        select(added);
    };

    function stop() {
        turn++;
        playing = false;
        cancel?.(true);
        cancel = null;
        if (source) {
            source.onended = null;
            source.stop();
            source.disconnect();
            source = null;
        }
        cancelAnimationFrame(animation);
        marker("sounding", sounding, false);
        sounding = undefined;
        play.innerHTML = icon("play") + "Play";
        wav.disabled = play.disabled = !!error;
        if (score) {
            if (pageOf(cursor) !== page) draw();
            describe(cursor);
        }
    }

    function startAudio({rate, samples}, version) {
        const buffer = context.createBuffer(2, samples.length / 2, rate);
        const left = buffer.getChannelData(0), right = buffer.getChannelData(1);
        for (let i = 0; i < left.length; i++) {
            left[i] = samples[i * 2];
            right[i] = samples[i * 2 + 1];
        }
        if (!gain) {
            gain = context.createGain();
            gain.gain.value = 0.42;
            gain.connect(context.destination);
        }
        source = context.createBufferSource();
        source.buffer = buffer;
        source.loop = loop.checked;
        source.connect(gain);
        source.onended = () => { if (turn === version) stop(); };
        const when = context.currentTime;
        source.start(when);
        function advance() {
            if (turn !== version) return;
            const elapsed = (context.currentTime - when) % buffer.duration;
            const beat = Math.min(score.beats.length - 1, Math.floor(elapsed * score.beats.length / buffer.duration));
            if (beat !== sounding) {
                marker("sounding", sounding, false);
                sounding = beat;
                if (pageOf(beat) !== page) draw(pageOf(beat));
                marker("sounding", beat, true);
                describe(beat);
            }
            animation = requestAnimationFrame(advance);
        }
        advance();
    }

    async function render(save) {
        if (playing) { stop(); return; }
        playing = true;
        const version = ++turn;
        help();
        wav.disabled = true;
        play.disabled = save;
        if (!save) play.innerHTML = icon("stop") + "Stop";
        const failed = e => {
            if (turn !== version) return;
            stop();
            message(e.message);
        };
        try {
            model.validate(entry);
            if (!save) {
                context ??= new AudioContext();
                await context.resume();
            }
            const binary = await prepareCompiler();
            if (turn !== version) return;
            cancel = audition({type: "melody", voice: voice.value, bpm: bpm.value, pattern: entry.pattern.value, wav: save},
                binary, result => {
                    if (turn !== version) return;
                    cancel = null;
                    if (result.error) return failed(Error(result.error));
                    try {
                        if (save) {
                            download(entry.label + ".wav", result.samples, "audio/wav");
                            stop();
                        } else startAudio(result, version);
                    } catch (e) { failed(e); }
                });
        } catch (e) { failed(e); }
    }
    play.onclick = () => render(false);
    wav.onclick = () => render(true);
    loop.onchange = () => { if (source) source.loop = loop.checked; };

    function cleanup() {
        stop();
        audition.dispose();
        gain?.disconnect();
        gain = null;
        context?.close().catch(() => {});
        context = null;
    }

    function finish(run) {
        if (file !== currentFile() || editor.value !== project.source) {
            message("Your source changed while editing. Reopen Melody to use the latest version.");
            return;
        }
        try {
            const text = model.write(project);
            const spot = model.read(text).entries[project.entries.indexOf(entry)];
            dialog.close();
            apply(text, run, spot);
        } catch (e) { message(e.message); }
    }

    ui("apply").onclick = () => finish(false);
    ui("run").onclick = () => finish(true);
    ui("cancel").onclick = ui("close").onclick = () => dialog.close();
    dialog.onclose = () => {
        if (dialog.open) return;
        cleanup();
        visible(true);
    };
    $("#open-melody").onclick = () => {
        file = currentFile();
        project = model.read(editor.value);
        if (!project.prefix) {
            notify("Add use lantern; to edit a melody.");
            return;
        }
        undo = [];
        redo = [];
        const selected = project.entries.find(item => item.start <= editor.selectionStart && editor.selectionStart <= item.end);
        keyboard();
        visible(false);
        dialog.showModal();
        dialog.scrollTop = 0;
        select(selected || project.entries[0] || model.create(project));
    };
    return cleanup;
}
