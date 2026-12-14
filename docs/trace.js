// SPDX-License-Identifier: GPL-3.0-only
// The worker reports immutable, bounded previews. Stepping through them
// does not execute the program again or send external input to a game.
function tracePanel() {
    return '<section id="trace" aria-label="Program trace" hidden>' +
        '<div class="trace-bar"><strong id="trace-count" aria-live="polite">Trace</strong>' +
        '<button id="trace-start" title="Run from the beginning with a trace">From start</button>' +
        '<button id="trace-frame" hidden>Next frame</button></div>' +
        '<details id="trace-capture"><summary>Record from cursor</summary>' +
        '<p>Choose a statement in the editor. Record reruns the program and saves steps from this visit onward.</p>' +
        '<form id="trace-location"><span id="trace-target"></span>' +
        '<label>Visit <input type="number" id="trace-visit" min="1" step="1" value="1" required></label>' +
        '<button type="submit" id="trace-record">Record</button></form></details>' +
        '<p id="trace-notice" role="status">Choose From start to inspect a run.</p>' +
        '<div id="trace-state" hidden>' +
        '<input type="range" min="1" value="1" id="trace-range" aria-label="Execution step">' +
        '<div class="trace-actions"><button id="trace-back">Back</button><button id="trace-next">Step</button>' +
        '<button id="trace-over" title="Skip calls inside this statement">Step over</button>' +
        '<button id="trace-out" title="Return to the caller">Step out</button>' +
        '<button id="trace-cursor" title="Find the next visit to the line selected in the editor">To cursor</button></div>' +
        '<div class="trace-place"><button id="trace-line" title="Show this line in the editor"></button>' +
        '<code id="trace-code"></code></div>' +
        '<p id="trace-stack" aria-label="Call stack"></p>' +
        '<h3 id="trace-label"></h3><dl id="trace-values"></dl>' +
        '<p id="trace-more" hidden>Showing the nearest 16 variables.</p>' +
        '<details id="trace-log"><summary>Output so far</summary><pre></pre></details>' +
        '<details id="trace-profile"><summary>Run profile</summary><p id="trace-budget"></p>' +
        '<h3>Most visited lines</h3><ol id="trace-hits"></ol><p id="trace-limit" hidden>' +
        'Counting visits to the first 2,048 different lines.</p></details></div></section>';
}

function traceInspector({editor, current, text, show, position, start, advance}) {
    const panel = $("#trace"), state = $("#trace-state"), range = $("#trace-range");
    const frame = $("#trace-frame"), note = $("#trace-notice"), stack = $(".editor-stack");
    const capture = $("#trace-capture"), visit = $("#trace-visit");
    let trace, index = 0, line, status = "";
    const cursorLine = () => editor.value.slice(0, editor.selectionStart).split("\n").length;
    function cursor() {
        if (capture.open) $("#trace-target").textContent = current() + " · line " + cursorLine();
    }
    capture.ontoggle = cursor;
    $("#trace-location").onsubmit = event => {
        event.preventDefault();
        const count = visit.valueAsNumber;
        if (!Number.isSafeInteger(count) || count < 1) {
            message("Choose a positive whole visit number.");
            return;
        }
        start({file: current(), line: cursorLine(), visit: count});
    };
    function message(value) {
        note.hidden = !value;
        note.textContent = value;
    }
    function sync() {
        const visible = line && !panel.hidden && line.file === current();
        stack.classList.toggle("tracing", !!visible);
        if (!visible) return;
        const style = getComputedStyle(editor);
        const height = parseFloat(style.lineHeight);
        const top = (line.line - 1) * height + parseFloat(style.paddingTop) - editor.scrollTop;
        stack.style.setProperty("--trace-top", top + "px");
        stack.style.setProperty("--trace-height", height + "px");
    }
    function reveal(focus) {
        show(line.file, focus);
        // Keep a reader's caret in place when stepping. To cursor can
        // then find the next visit even across a call into another file.
        if (focus) {
            const offset = rustvCalls.offset(editor.value, line.line, line.column);
            editor.setSelectionRange(offset, offset);
        }
        position();
        const height = parseFloat(getComputedStyle(editor).lineHeight);
        const row = height * (line.line - 1);
        if (row < editor.scrollTop || row + height * 2 > editor.scrollTop + editor.clientHeight) {
            editor.scrollTop = Math.max(row - height * 3, 0);
        }
        sync();
    }
    function valueRow(item) {
        const name = document.createElement("dt"), type = document.createElement("span");
        name.textContent = (item.mutable ? "mut " : "") + item.name;
        type.textContent = item.type;
        name.append(type);
        const value = document.createElement("dd");
        value.textContent = item.value;
        $("#trace-values").append(name, value);
    }
    function profile(data) {
        const percent = (used, limit) => Math.round(used * 1000 / limit) / 10 + "%";
        $("#trace-profile summary").textContent = "Run profile · " + data.statements.toLocaleString() +
            (data.statements === 1 ? " statement" : " statements");
        $("#trace-budget").textContent = (data.frame ? "Frame" : "Program") +
            " used " + percent(data.work, data.workLimit) + " of the work limit and " +
            percent(data.space, data.spaceLimit) + " of the allocation limit.";
        $("#trace-limit").hidden = !data.limited;
        const list = $("#trace-hits");
        list.replaceChildren();
        for (const {file, line, hits} of data.lines) {
            const item = document.createElement("li"), jump = document.createElement("button");
            const label = file + " · line " + line;
            jump.textContent = label;
            jump.onclick = () => {
                const found = trace.steps.findIndex(s => s.file === file && s.line === line && s.action !== "returned");
                if (found < 0) {
                    message(label + " ran outside the recorded steps.");
                } else select(found);
                panel.scrollTop = 0;
            };
            item.append(jump, hits.toLocaleString() + " ×");
            list.append(item);
        }
    }
    function select(i) {
        index = i;
        line = trace.steps[index];
        const amount = trace.steps.length, returned = line.action === "returned";
        $("#trace-count").textContent = "Step " + (index + 1) + " of " + amount;
        range.value = index + 1;
        $("#trace-back").disabled = !index;
        $("#trace-next").disabled = $("#trace-over").disabled = index === amount - 1;
        const caller = trace.steps.findIndex((step, i) => i > index && step.depth < line.depth);
        $("#trace-out").disabled = caller < 0;
        $("#trace-out").onclick = () => select(caller);
        $("#trace-line").textContent = line.file + " · line " + line.line;
        $("#trace-code").textContent = (text(line.file)?.split("\n")[line.line - 1] || "").trim();
        $("#trace-stack").textContent = (line.depth > line.stack.length ? "… → " : "") + line.stack.join(" → ");
        $("#trace-label").textContent = returned ? "Function returned" : "Before this statement";
        const values = $("#trace-values");
        values.replaceChildren();
        if (returned) valueRow({...line.result, name: "return"});
        for (const item of line.locals) valueRow(item);
        if (!values.childNodes.length) values.textContent = "No local values yet.";
        $("#trace-more").hidden = !line.more;
        const printed = trace.stdout.slice(0, line.stdout) + trace.stderr.slice(0, line.stderr);
        $("#trace-log pre").textContent = printed || "No output yet.";
        message(status);
        reveal(false);
    }
    function clear() {
        line = trace = null;
        state.hidden = frame.hidden = true;
        capture.hidden = false;
        $("#trace-record").disabled = false;
        $("#trace-count").textContent = "Trace";
        $("#trace-values").replaceChildren();
        $("#trace-hits").replaceChildren();
        $("#trace-stack").textContent = $("#trace-line").textContent = "";
        $("#trace-log pre").textContent = $("#trace-code").textContent = "";
        message("Choose From start to inspect a run.");
        sync();
    }
    function update(result) {
        trace = result.trace;
        const from = trace?.from;
        frame.hidden = !result.game;
        frame.disabled = false;
        capture.hidden = !!result.game;
        $("#trace-record").disabled = false;
        if (!trace?.steps.length) {
            clear();
            if (from && from.hits < from.visit) {
                message(from.file + " · line " + from.line + " had " + from.hits +
                    (from.hits === 1 ? " visit." : " visits.") + " Choose another line or visit." +
                    (result.error || result.status ? " See Console for the error." : ""));
            } else message(result.error || "No statements ran. Check the console for details.");
            return;
        }
        if (from) capture.open = false;
        status = [result.game && "Paused at frame " + result.game.number + ".",
            from && "Started at visit " + from.visit + " of " + from.hits + " · " + from.file + " line " + from.line + ".",
            (result.error || result.status) && "Execution stopped. See Console for the error.",
            trace.truncated && "Trace limit reached. Later steps are missing."].filter(Boolean).join(" ");
        profile(trace.profile);
        state.hidden = false;
        range.max = trace.steps.length;
        range.disabled = trace.steps.length < 2;
        panel.scrollTop = 0;
        select(result.error ? trace.steps.length - 1 : 0);
    }
    $("#trace-line").onclick = () => reveal(true);
    $("#trace-start").onclick = () => start();
    frame.onclick = advance;
    range.oninput = () => select(Number(range.value) - 1);
    $("#trace-next").onclick = () => select(index + 1);
    $("#trace-back").onclick = () => select(index - 1);
    $("#trace-over").onclick = () => {
        let next = index + 1;
        while (next < trace.steps.length - 1 && trace.steps[next].depth > line.depth) next++;
        select(next);
    };
    $("#trace-cursor").onclick = () => {
        const row = cursorLine();
        const match = step => step.file === current() && step.line === row;
        const next = trace.steps.findIndex((step, i) => i > index && match(step));
        const target = next < 0 ? trace.steps.findIndex(match) : next;
        if (target < 0) message("Line " + row + " was not reached in this trace.");
        else select(target);
    };
    return {
        clear, sync, update, cursor,
        location: () => !panel.hidden && line?.file === current() ? line : null,
        haveSteps: () => !!trace?.steps.length,
        loading() {
            frame.disabled = true;
            $("#trace-record").disabled = true;
            message("Collecting steps…");
        }
    };
}
