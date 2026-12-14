// SPDX-License-Identifier: GPL-3.0-only
"use strict";

function projectTestPanel() {
    return '<section id="project-tests" aria-labelledby="project-test-heading" hidden>' +
        '<div class="test-heading"><h2 id="project-test-heading">Project tests</h2>' +
        '<span id="test-summary" role="status"></span>' +
        '<button type="button" id="run-tests" class="button outline">Run tests</button></div>' +
        '<ul id="test-results"></ul></section>';
}

// The source scan controls visibility. The worker alone determines the
// cases, their locations and their outcomes. A trace reruns just one case.
function projectTestControls(select, execute, sampleCount, addSamples) {
    const panel = $("#project-tests"), run = $("#run-tests"), list = $("#test-results");
    const summary = $("#test-summary");
    let cases = [], count = 0, running = false;
    run.onclick = () => running || count ? execute() : addSamples();
    function describe() {
        const passed = cases.filter(test => test.pass).length;
        panel.hidden = !count && !sampleCount;
        run.textContent = running ? "Stop tests" : count ? "Run tests" : "Add sample tests";
        summary.textContent = running ? "Running…" : cases.length ?
            passed + " passed, " + (cases.length - passed) + " failed" : count ?
            count + (count === 1 ? " test" : " tests") :
            sampleCount + (sampleCount === 1 ? " sample" : " samples");
        summary.className = running || !cases.length ? "" : passed === cases.length ? "passed" : "failed";
    }
    function discover(amount) {
        if (amount === count) return;
        count = amount;
        describe();
    }
    function clear() {
        cases = [];
        list.replaceChildren();
        describe();
    }
    function busy(value) {
        running = value;
        list.inert = running;
        describe();
    }
    function report(result) {
        if (result.error) {
            clear();
            summary.textContent = "Check the console";
            summary.className = "failed";
            return;
        }
        // Keep the other results in place when tracing a case.
        const single = result.tests.length === 1 ? cases.findIndex(test => test.name === result.tests[0].name) : -1;
        if (single >= 0) cases[single] = result.tests[0];
        else cases = result.tests.slice();
        describe();
        list.replaceChildren();
        for (const test of cases) {
            const {name, pass, file, line, output, error} = test;
            const item = document.createElement("li");
            item.dataset.pass = String(pass);
            const status = document.createElement("strong"), title = document.createElement("code");
            const location = document.createElement("button"), trace = document.createElement("button");
            status.className = pass ? "passed" : "failed";
            status.textContent = pass ? "Passed" : "Failed";
            title.textContent = name;
            location.className = "test-line";
            location.type = trace.type = "button";
            location.title = file + " · line " + line;
            const path = document.createElement("span");
            path.textContent = file;
            location.append(path, " · " + line);
            location.setAttribute("aria-label", "Show " + name + " in " + file + " on line " + line);
            location.onclick = () => select(test);
            trace.className = "test-trace";
            trace.textContent = "Trace";
            trace.setAttribute("aria-label", "Trace " + name);
            trace.onclick = () => execute(name);
            item.append(status, title, location, trace);
            // Neither output nor diagnostics are trusted markup.
            if (error || output) {
                const text = document.createElement("pre");
                text.textContent = [output.trimEnd(), error].filter(Boolean).join("\n");
                item.append(text);
            }
            list.append(item);
        }
    }
    return {discover, clear, busy, report};
}
