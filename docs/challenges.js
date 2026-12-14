// SPDX-License-Identifier: GPL-3.0-only
"use strict";

function challengePanel(checks) {
    if (!checks) return "";
    const rows = checks.cases.map(({call, answer}, i) =>
        '<li><code>' + html(call) + '</code><span>Expect <code>' + html(answer) + '</code></span>' +
        '<span class="case-result">Ready</span>' +
        '<button data-case="' + i + '" aria-label="Trace ' + html(call) + '">Trace</button></li>');
    return '<section id="lesson-checks" aria-label="Function checks">' +
        '<div class="check-tools"><button id="check-all" class="button primary">' + icon("play") + 'Check answers</button>' +
        '<button id="check-download" class="button outline">' + icon("download") + 'Project with tests</button></div>' +
        '<details><summary>Show a hint</summary><p>' + html(checks.hint) + '</p></details>' +
        '<ol>' + rows.join("") + '</ol>' +
        '<p class="check-note">Each run checks the return values. Choose Trace to follow one call. ' +
        'To try the same cases locally, extract the project and run <code>rustv test</code> with a development SDK.</p></section>';
}

function challengeControls(lesson, execute, read) {
    const {checks} = lesson;
    if (!checks) return;
    const rows = $$("#lesson-checks li"), feedback = $("#feedback");
    $("#check-all").onclick = () => execute();
    $("#check-download").onclick = () => {
        try {
            const {source, assets} = read();
            const tests = ["tests/" + checks.name + ".rv", new TextEncoder().encode(checks.tests)];
            const files = assets.some(([name, data]) => name === tests[0] && data.length === tests[1].length &&
                data.every((byte, i) => byte === tests[1][i])) ? assets : [...assets, tests];
            download(lesson.id + ".zip", projectArchive(source, files), "application/zip");
        } catch (error) { notify(error.message); }
    };
    for (const [index, row] of rows.entries()) {
        row.querySelector("button").onclick = () => execute(index);
    }
    function clear(label = "Ready") {
        feedback.textContent = "";
        for (const row of rows) {
            delete row.dataset.pass;
            row.querySelector(".case-result").textContent = label;
        }
    }
    function report(results) {
        if (!results) { clear(); return false; }
        let passed = 0;
        for (const [index, row] of rows.entries()) {
            const answer = results[index];
            const cell = row.querySelector(".case-result");
            row.dataset.pass = String(answer.pass);
            if (answer.pass) passed++;
            // Actual values and diagnostics come from user code.
            cell.textContent = answer.pass ? "✓ Passed" : answer.error || "Got " + answer.actual.value;
        }
        const solved = passed === rows.length;
        feedback.className = solved ? "success" : "";
        feedback.textContent = passed + " of " + rows.length + " calls passed." +
            (solved ? " Exercise complete." : " Try tracing a missed case.");
        return solved;
    }
    return {clear, report};
}
