"use strict";

// Guide and API examples run in the playground's worker. Use the published
// source and inputs even when the same example has an edited playground draft.
let inlineRun;
function stopExample() {
    if (!inlineRun) return;
    const job = inlineRun;
    inlineRun = null;
    job.cancel?.(true);
    job.clear();
}

function runExample(block, button, example) {
    const again = inlineRun?.button === button;
    stopExample();
    if (again) return;
    if (block.nextElementSibling?.matches(".run-output")) block.nextElementSibling.remove();
    const output = block.nextElementSibling;
    const sample = output?.matches(".api-output") ? output : null;
    const panel = document.createElement("div");
    panel.className = "run-output";
    panel.setAttribute("role", "region");
    panel.setAttribute("aria-label", "Example output");
    panel.innerHTML = '<div class="run-status"><span role="status">Running locally…</span>' +
        '<button type="button" title="Copy output" aria-label="Copy output" hidden>' + icon("copy") + '</button>' +
        '<button type="button" title="Close output" aria-label="Close output">' + icon("close") + '</button></div>';
    const status = panel.querySelector('[role="status"]');
    const [copyButton, close] = panel.querySelectorAll("button");
    if (sample) sample.hidden = true;
    block.after(panel);
    const reset = () => {
        button.innerHTML = icon("play") + "Run here";
        button.setAttribute("aria-label", "Run example here");
    };
    const job = inlineRun = {
        button,
        clear() {
            reset();
            panel.remove();
            if (sample) sample.hidden = false;
        },
    };
    close.onclick = () => {
        if (inlineRun === job) stopExample();
        else job.clear();
        button.focus({preventScroll: true});
    };
    button.innerHTML = icon("stop") + "Stop";
    button.setAttribute("aria-label", "Stop example");
    function finish(result) {
        if (inlineRun !== job) return;
        inlineRun = null;
        reset();
        if (!panel.isConnected) return;
        const {frame, stdout, stderr, error} = result;
        const text = error || (stdout || "") + (stderr || "");
        const failed = error || result.status;
        status.classList.toggle("failed", !!failed);
        status.textContent = error ? "Could not run example" : "Local output · Exit " + result.status;
        if (frame) {
            const canvas = document.createElement("canvas");
            canvas.width = frame.width;
            canvas.height = frame.height;
            canvas.setAttribute("aria-label", example.title);
            canvas.getContext("2d").putImageData(new ImageData(frame.data, frame.width, frame.height), 0, 0);
            panel.append(canvas);
        }
        if (text || !frame) {
            const body = document.createElement("samp");
            body.textContent = text || "No text output.";
            body.classList.toggle("terminal-blocks", text.includes("█"));
            panel.append(body);
        }
        if (text) {
            copyButton.hidden = false;
            copyButton.onclick = () => copy(text, "Output copied");
        }
        // A long example can extend below the window. Leave the reader where
        // they are if they have already scrolled past it while it ran.
        const bounds = button.getBoundingClientRect();
        if (bounds.top >= 0 && bounds.bottom < innerHeight && panel.getBoundingClientRect().bottom > innerHeight)
            panel.scrollIntoView({block: "nearest"});
    }
    prepareCompiler().then(binary => {
        if (job !== inlineRun || !panel.isConnected) return;
        const input = {source: example.source, args: example.args || [], stdin: example.stdin || "",
            assets: projectFiles(example.files || [])};
        job.cancel = runner(input, binary, finish);
    }).catch(error => finish({error: error.message}));
}

// Fit small screens by default. Keep a reader's explicit choice on rotation.
const compactCode = matchMedia("(max-width: 600px)");
function wrapLines(button, enabled) {
    button.closest("pre").querySelector("code").classList.toggle("wrapped", enabled);
    button.setAttribute("aria-pressed", String(enabled));
}
compactCode.addEventListener("change", event => {
    for (const button of document.querySelectorAll(".code-wrap:not([data-manual])"))
        wrapLines(button, event.matches);
});

// Store offsets and explicit wrapping choices, never copies of source or
// output. A code block may have its own scroll position inside a long guide.
function readingOffsets(root) {
    const offsets = [];
    root.querySelectorAll("article pre code, .table-scroll").forEach((node, index) => {
        const wrap = node.closest("pre")?.querySelector(".code-wrap[data-manual]");
        if (wrap || node.scrollTop || node.scrollLeft)
            offsets.push({index, top: node.scrollTop, left: node.scrollLeft, wrapped: wrap?.getAttribute("aria-pressed")});
    });
    return offsets;
}

function restoreOffsets(root, offsets) {
    if (!offsets.length) return;
    const nodes = root.querySelectorAll("article pre code, .table-scroll");
    for (const {index, top, left, wrapped} of offsets) {
        const node = nodes[index];
        if (!node) continue;
        const wrap = node.closest("pre")?.querySelector(".code-wrap");
        if (wrap && wrapped !== undefined) {
            wrap.dataset.manual = "";
            wrapLines(wrap, wrapped === "true");
        }
        node.scrollTo(left, top);
    }
}

function exampleTools(root) {
    for (const block of root.querySelectorAll("pre")) {
        const bar = block.querySelector(".code-tools"), code = block.querySelector("code");
        if (!bar || !code) continue;
        const link = bar.querySelector('a[href^="#play/"]');
        const id = block.dataset.example || code.dataset.example;
        const example = id && (apiIndex().examples.get(id) || MANUAL.guideExamples.find(item => item.id === id) ||
            MANUAL.lessons.find(item => item.id === id));
        // Native examples have an ID but no playground entry. Only complete
        // programs get a download, including their original supporting files.
        if (id) {
            const files = example?.files || apiIndex().nativeProjects.get(id) || [];
            const save = document.createElement("button");
            save.type = "button";
            save.dataset.action = "save";
            save.innerHTML = icon("download");
            save.title = files.length ? "Download project ZIP including all files" : "Download main.rv";
            save.setAttribute("aria-label", save.title);
            save.onclick = () => saveProject(code.textContent, projectFiles(files));
            bar.querySelector("button").before(save);
        }
        if (link && example && !example.live) {
            const run = document.createElement("button");
            run.type = "button";
            run.className = "run-here";
            run.setAttribute("aria-label", "Run example here");
            run.innerHTML = icon("play") + "Run here";
            link.innerHTML = icon("code") + "Playground";
            link.title = "Open in playground";
            link.setAttribute("aria-label", "Open in playground");
            link.before(run);
            run.onclick = () => runExample(block, run, example);
        }
        const wrap = document.createElement("button");
        wrap.type = "button";
        wrap.className = "code-wrap";
        wrap.innerHTML = icon("wrap");
        wrap.title = "Wrap lines";
        wrap.setAttribute("aria-label", "Wrap lines");
        bar.insertBefore(wrap, bar.querySelector("button:not(.run-here)"));
        wrapLines(wrap, compactCode.matches);
        wrap.onclick = () => {
            wrap.dataset.manual = "";
            wrapLines(wrap, !code.classList.contains("wrapped"));
        };
    }
}
