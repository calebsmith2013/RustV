// SPDX-License-Identifier: GPL-3.0-only
// Attach explicit local files to one editor draft. Nothing persists in
// localStorage and no program can open the file picker by itself.
"use strict";
function filesPanel() {
    return '<dialog id="project-files" aria-labelledby="files-heading">' +
        '<div class="replay-title"><h2 id="files-heading">Project files</h2>' +
        '<button class="icon-button" id="close-files" aria-label="Close files">' + icon("close") + '</button></div>' +
        '<p>Each .rv file opens in a source tab. Attach images, sound or text to use in your program.</p>' +
        '<form id="add-source"><input aria-label="New RustV filename" id="source-name" placeholder="score.rv" maxlength="240" required>' +
        '<button type="submit">New source</button></form>' +
        '<button id="choose-files">' + icon("folder") + '<b>Choose files</b> or drop them here</button>' +
        '<input type="file" multiple hidden id="attachments">' +
        '<div id="file-list"></div><div id="file-status" role="status"></div>' +
        '<p>Files stay in memory until you reload. ZIP and HTML downloads include every attachment.</p>' +
        '<div class="project-actions"><input type="file" accept=".zip" id="project-zip" hidden>' +
        '<button id="open-project">Open a RustV project ZIP</button>' +
        '<button class="button primary" id="files-done">Done</button></div></dialog>';
}

// Read only the small, uncompressed archives produced by this editor.
// Re-encoding checks the directory, file sizes and CRCs without extracting.
async function readProject(file) {
    const invalid = () => Error("Choose an unmodified project ZIP downloaded from this playground.");
    if (!file || file.size > 1150000) throw invalid();
    const data = new Uint8Array(await file.arrayBuffer());
    const zip = new DataView(data.buffer);
    const text = new TextDecoder("utf-8", {fatal: true, ignoreBOM: true});
    let pos = 0, source;
    const assets = [];
    while (pos + 30 <= data.length && zip.getUint32(pos, true) === 0x04034b50) {
        const size = zip.getUint32(pos + 18, true);
        const width = zip.getUint16(pos + 26, true);
        if (zip.getUint16(pos + 8, true) || width > 240 || pos + 30 + width + size > data.length) throw invalid();
        pos += 30;
        const name = text.decode(data.subarray(pos, pos + width));
        pos += width;
        const content = data.subarray(pos, pos + size);
        pos += size;
        if (source === undefined) {
            if (name !== "main.rv" || size > 32768) throw invalid();
            source = text.decode(content);
        } else {
            if (assets.length >= 33) throw invalid();
            assets.push([name, content]);
        }
    }
    if (source === undefined) throw invalid();
    // Derived source manifests are recreated on the next download. Verify
    // the byte-for-byte archive including that entry before accepting it.
    let explicit = false;
    if (assets.at(-1)?.[0] === "RustV.toml") {
        const manifest = text.decode(assets.at(-1)[1]);
        // Previous downloads listed every .rv file, including tests.
        // Verify that exact format too, before applying the current rules.
        explicit = manifest === sourceManifest(assets, true);
        if (explicit || manifest === sourceManifest(assets, false)) assets.pop();
    }
    const encoded = new Uint8Array(await projectArchive(source, assets, explicit).arrayBuffer());
    if (encoded.length !== data.length || encoded.some((value, i) => value !== data[i])) throw invalid();
    return {source, args: "", stdin: "", assets};
}

// Decode compact project images with the same RustV raster module as
// the program. Keep the editor responsive while a game worker is paused.
function attachmentDecoder() {
    let api;
    onmessage = ({data: {binary, index, bytes}}) => {
        try {
            if (!api) {
                const module = binary instanceof WebAssembly.Module ? binary : new WebAssembly.Module(binary);
                api = new WebAssembly.Instance(module).exports;
            }
            const ptr = api.sdk_request(bytes.length);
            if (!ptr) throw Error();
            new Uint8Array(api.memory.buffer, ptr, bytes.length).set(bytes);
            const dims = api.sprite_decode();
            if (dims <= 0) throw Error();
            const width = dims >>> 16, height = dims & 65535;
            const data = new Uint8ClampedArray(api.memory.buffer, api.sdk_response(), width * height * 4).slice();
            postMessage({index, width, height, data}, [data.buffer]);
        } catch {
            postMessage({index, error: true});
        }
    };
}

function projectPanel(editor, changed, visible, restore, editSource) {
    const dialog = $("#project-files"), open = $("#open-files");
    const list = $("#file-list"), status = $("#file-status");
    const picker = $("#attachments"), choose = $("#choose-files");
    let files = [], revision = 0;
    let thumbnails;
    function stopPreviews() {
        if (thumbnails) thumbnails.terminate();
        thumbnails = null;
    }
    async function previews(images) {
        if (!images.length || !dialog.open) return;
        const generation = revision;
        try {
            compilerModule ??= WebAssembly.compile(frontendBytes());
            const binary = await compilerModule;
            if (!dialog.open || revision !== generation || !images[0].row.isConnected) return;
            const blob = new Blob(["(", attachmentDecoder.toString(), ")()"], {type: "text/javascript"});
            const url = URL.createObjectURL(blob);
            try { thumbnails = new Worker(url); } finally { URL.revokeObjectURL(url); }
            const worker = thumbnails;
            let pending = images.length;
            worker.onerror = () => { if (worker === thumbnails) stopPreviews(); };
            worker.onmessage = ({data: result}) => {
                if (worker !== thumbnails) return;
                const {row, bytes, suggest} = images[result.index];
                const label = row.querySelector(".asset-info span");
                if (!label) {
                    // The user is editing the path. Finish without touching the input.
                } else if (result.error) {
                    label.textContent = "Cannot preview · " + bytes.length + " bytes";
                } else {
                    const {width, height, data} = result;
                    const canvas = document.createElement("canvas");
                    canvas.width = width;
                    canvas.height = height;
                    canvas.getContext("2d").putImageData(new ImageData(data, width, height), 0, 0);
                    row.querySelector(".asset-icon").replaceChildren(canvas);
                    label.textContent = width + " × " + height + " · " + bytes.length + " bytes";
                    suggest();
                }
                if (!--pending) stopPreviews();
            };
            images.forEach(({bytes}, index) => {
                try { worker.postMessage({binary: index ? null : binary, index, bytes}); }
                catch (error) {
                    if (error.name !== "DataCloneError") throw error;
                    worker.postMessage({binary: frontendBytes(), index, bytes});
                }
            });
        } catch {
            stopPreviews();
        }
    }
    let sound;
    function silence() {
        if (!sound) return;
        sound.button.textContent = "Listen";
        sound.context.close().catch(() => {});
        sound = null;
    }
    async function listen(button, bytes) {
        const same = sound?.button === button;
        silence();
        if (same) return;
        let context;
        try {
            context = new AudioContext();
            sound = {context, button};
            button.textContent = "Stop";
            await context.resume();
            if (sound?.context !== context) return;
            const buffer = await context.decodeAudioData(bytes.slice().buffer);
            if (sound?.context !== context) return;
            const source = context.createBufferSource(), gain = context.createGain();
            source.buffer = buffer;
            gain.gain.value = 0.4;
            source.connect(gain).connect(context.destination);
            source.onended = () => { if (sound?.context === context) silence(); };
            source.start(0, 0, Math.min(buffer.duration, 5));
        } catch {
            if (sound?.context !== context) return;
            silence();
            fail(Error("Could not preview this recording. Choose a short WAV clip."));
        }
    }
    function fail(error) {
        status.textContent = error.message;
        status.className = "file-error";
    }
    function render() {
        stopPreviews();
        const images = [];
        silence();
        const total = files.reduce((sum, [, bytes]) => sum + bytes.length, 0);
        status.textContent = files.length + " of 32 files · " + (total / 1024).toFixed(1) +
            " KiB of 1 MiB · 128 KiB per file";
        status.className = "";
        open.querySelector("span").textContent = "Files" + (files.length ? " (" + files.length + ")" : "");
        $("#download").title = files.length ? "Download project ZIP including all files" : "Download main.rv";
        list.replaceChildren();
        files.forEach(([name, bytes], index) => {
            const row = document.createElement("div");
            row.className = "asset-row";
            const text = /\.(txt|json|md|csv|toml|xml|svg|tsv|rv)$/i.test(name);
            const call = kind => "embed_" + kind + '("' + name + '")';
            row.innerHTML = '<span class="asset-icon"></span><div class="asset-info">' +
                '<strong></strong><span></span></div><button class="rename-file">Rename</button>' +
                '<button class="remove-file icon-button">' + icon("close") + '</button>' +
                '<div class="asset-actions"><button>Insert bytes</button><button>Insert text</button></div>';
            row.querySelector("strong").textContent = name;
            const mark = row.querySelector(".asset-icon");
            mark.innerHTML = icon(text ? "code" : /\.wav$/i.test(name) ? "sound" : "art");
            const size = bytes.length + (bytes.length === 1 ? " byte" : " bytes");
            row.querySelector(".asset-info span").textContent = size;
            if (bytes.length >= 24) {
                const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.length);
                const width = view.getUint32(16), height = view.getUint32(20);
                if (view.getUint32(0) === 0x89504e47 && view.getUint32(4) === 0x0d0a1a0a &&
                    width > 0 && height > 0 && width <= 512 && height <= 512) {
                    const preview = document.createElement("img");
                    preview.alt = "";
                    preview.src = "data:image/png;base64," + projectBase64(bytes);
                    mark.replaceChildren(preview);
                    row.querySelector(".asset-info span").textContent = width + " × " + height + " · " + size;
                }
            }
            const rename = row.querySelector(".rename-file");
            rename.setAttribute("aria-label", "Rename " + name);
            rename.onclick = () => {
                const field = document.createElement("input");
                field.value = name;
                field.setAttribute("aria-label", "Project path");
                const info = row.querySelector(".asset-info");
                info.replaceChildren(field);
                field.onkeydown = event => {
                    if (event.key === "Enter") { event.preventDefault(); rename.click(); }
                    if (event.key === "Escape") { event.preventDefault(); render(); }
                };
                rename.textContent = "Save";
                rename.setAttribute("aria-label", "Save name");
                rename.onclick = () => {
                    const next = files.slice();
                    next[index] = [field.value, bytes];
                    if (!apply(next)) field.focus();
                };
                field.select();
            };
            const remove = row.querySelector(".remove-file");
            remove.setAttribute("aria-label", "Remove " + name);
            remove.title = "Remove " + name;
            remove.onclick = () => apply(files.filter((_, i) => index !== i));
            const actions = row.querySelector(".asset-actions");
            if (name.endsWith(".rv")) {
                const edit = document.createElement("button");
                edit.textContent = "Edit source";
                edit.onclick = () => { dialog.close(); editSource(name); };
                actions.replaceChildren(edit);
                list.append(row);
                return;
            }
            const insert = (button, expression) => {
                button.title = expression;
                button.onclick = () => {
                    dialog.close();
                    editor.focus();
                    editor.setRangeText(expression, editor.selectionStart, editor.selectionEnd, "end");
                    editor.dispatchEvent(new Event("input"));
                };
            };
            for (const [i, button] of actions.querySelectorAll("button").entries()) {
                insert(button, call(i ? "text" : "bytes"));
                if (i === Number(text)) button.className = "suggested";
            }
            const suggest = () => {
                const sprite = document.createElement("button");
                const found = /(?:^|;)\s*use\s+lantern(?:\s+as\s+([A-Za-z_]\w*))?\s*;/m.exec(editor.value);
                const alias = found?.[1] || "lantern";
                sprite.textContent = "Insert sprite";
                insert(sprite, alias + ".decode_sprite(" + call("bytes") + ")?");
                if (found) {
                    actions.querySelector(".suggested")?.classList.remove("suggested");
                    sprite.className = "suggested";
                } else {
                    sprite.title += " · Add use lantern; at the top of the program";
                }
                actions.prepend(sprite);
            };
            if (mark.querySelector("img")) suggest();
            else if (bytes.length >= 2 && (bytes[0] === 66 && bytes[1] === 77 ||
                bytes.length >= 4 && new DataView(bytes.buffer, bytes.byteOffset, 4).getUint32(0) === 0x716f6966))
                images.push({row, bytes, suggest});
            if (text) {
                const edit = document.createElement("button");
                edit.textContent = "Edit text";
                edit.onclick = () => {
                    const field = document.createElement("textarea");
                    field.setAttribute("aria-label", "Contents of " + name);
                    field.rows = 3;
                    field.spellcheck = false;
                    try { field.value = new TextDecoder("utf-8", {fatal: true, ignoreBOM: true}).decode(bytes); }
                    catch { fail(Error("Choose a valid UTF-8 text file.")); return; }
                    const cancel = document.createElement("button");
                    cancel.textContent = "Cancel";
                    cancel.onclick = render;
                    actions.replaceChildren(field, edit, cancel);
                    rename.disabled = true;
                    edit.textContent = "Save text";
                    edit.className = "suggested";
                    edit.onclick = () => {
                        const next = files.slice();
                        next[index] = [name, new TextEncoder().encode(field.value)];
                        apply(next);
                    };
                    field.focus();
                };
                actions.append(edit);
            } else if (/\.wav$/i.test(name)) {
                const play = document.createElement("button");
                play.textContent = "Listen";
                play.onclick = () => listen(play, bytes);
                actions.append(play);
            }
            list.append(row);
        });
        previews(images);
    }
    function load(next) {
        // Restoring an in-memory draft must work even when a temporary
        // edit exceeds the runner's limits. Validate newly supplied files
        // before replacing the current draft in apply or readProject.
        revision++;
        files = next;
        render();
    }
    function apply(next) {
        try {
            validateFiles(next);
            load(next);
            changed();
            return true;
        } catch (error) { fail(error); return false; }
    }
    async function add(chosen) {
        const before = revision;
        try {
            if (!chosen.length) return;
            if (chosen.length + files.length > 32) throw Error("Choose up to 32 assets.");
            const batch = [];
            for (const item of chosen) {
                if (item.size > 131072) throw Error(item.name + " exceeds 128 KiB.");
                batch.push([item.name, new Uint8Array(await item.arrayBuffer())]);
            }
            if (before === revision && dialog.isConnected) apply([...files, ...batch]);
        } catch (error) { fail(error); }
    }
    choose.onclick = () => picker.click();
    $("#add-source").onsubmit = event => {
        event.preventDefault();
        let name = $("#source-name").value.trim();
        if (!name || name === ".rv") { fail(Error("Choose a filename such as score.rv.")); return; }
        if (!name.endsWith(".rv")) name += ".rv";
        if (apply([...files, [name, new Uint8Array()]])) {
            $("#source-name").value = "";
            dialog.close();
            editSource(name);
        }
    };
    const archive = $("#project-zip");
    $("#open-project").onclick = () => archive.click();
    archive.onchange = async () => {
        const file = archive.files[0], before = revision;
        archive.value = "";
        if (!file) return;
        try {
            const project = await readProject(file);
            if (before !== revision || !dialog.isConnected || !dialog.open) return;
            dialog.close();
            restore(project);
        } catch (error) { fail(error); }
    };
    picker.onchange = () => {
        const chosen = Array.from(picker.files);
        picker.value = "";
        add(chosen);
    };
    dialog.ondragover = event => { event.preventDefault(); choose.classList.add("dragging"); };
    dialog.ondragleave = () => choose.classList.remove("dragging");
    dialog.ondrop = event => {
        event.preventDefault();
        choose.classList.remove("dragging");
        add(Array.from(event.dataTransfer.files));
    };
    open.onclick = () => { visible(false); dialog.showModal(); render(); };
    dialog.onclose = () => { stopPreviews(); silence(); visible(true); };
    $("#close-files").onclick = $("#files-done").onclick = () => dialog.close();
    return {load, read: () => files, update(name, source) {
        // Keep draft snapshots immutable without re-rendering the file
        // dialog, playing thumbnails or clearing undo on every keystroke.
        files = files.map(item => item[0] === name ? [name, new TextEncoder().encode(source)] : item);
        revision++;
    }};
}
