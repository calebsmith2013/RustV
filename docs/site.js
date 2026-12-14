"use strict";
const $ = selector => document.querySelector(selector);
const $$ = selector => Array.from(document.querySelectorAll(selector));
const main = $("#main");
const icon = name => '<svg class="icon" aria-hidden="true"><use href="#icon-' + name + '"/></svg>';
const pad = number => String(number).padStart(2, "0");
const stored = {
    get(key) { try { return localStorage.getItem("rustv." + key); } catch { return null; } },
    put(key, value) { try { localStorage.setItem("rustv." + key, value); } catch { /* Storage is optional. */ } },
};
let disposePage = () => {};
let noticeTimer;
function notify(message) {
    const node = $("#notification");
    node.textContent = message;
    node.hidden = false;
    clearTimeout(noticeTimer);
    noticeTimer = setTimeout(() => { node.hidden = true; }, 3200);
}
async function copy(value, success = "Copied") {
    try { await navigator.clipboard.writeText(value); }
    catch {
        const field = document.createElement("textarea");
        field.className = "clipboard";
        field.value = value;
        document.body.append(field);
        field.select();
        const worked = document.execCommand("copy");
        field.remove();
        if (!worked) { notify("Select the text and copy it manually."); return; }
    }
    notify(success);
}
function download(name, value, type = "text/plain") {
    const a = document.createElement("a");
    a.href = URL.createObjectURL(new Blob([value], {type}));
    a.download = name;
    a.click();
    setTimeout(() => URL.revokeObjectURL(a.href), 1500);
}
function theme(name) {
    document.documentElement.dataset.theme = name;
    const dark = name === "dark";
    $("#theme").innerHTML = icon(dark ? "sun" : "moon");
    $("#theme").setAttribute("aria-label", dark ? "Switch to light theme" : "Switch to dark theme");
}

function home() {
    const routes = [
        ["book", "Language guide", "Follow values, control flow and functions from a first program to a complete application.", "language"],
        ["terminal", "Command-line tools", "Parse flags, read a byte stream and print a BLAKE3 checksum using the standard SDK.", "cli"],
        ["art", "Visual development", "Paint a frame, save a PNG and respond to input in a LanternEngine window.", "lantern"],
    ];
    main.innerHTML = '<div class="home"><section class="hero"><div class="hero-copy">' +
        '<div class="eyebrow"><span class="rule"></span>Language documentation</div>' +
        '<h1>Get started<br>with <em>RustV.</em></h1>' +
        '<p>Build native tools and visual applications with an async-first language and a precompiled standard library.</p>' +
        '<div class="actions"><a class="button primary" href="#guide/getting-started">Read the guide' + icon("arrow") + '</a>' +
        '<a class="button outline" href="#play/hello">' + icon("play") + 'Try the playground</a></div></div>' +
        '<figure class="landscape"><img src="assets/postcard.png" width="512" height="288" alt="Pixel illustration of a lighthouse by a mountain lake at sunset">' +
        '<figcaption><span>Rendered with <a href="#guide/lantern">LanternEngine</a></span>' +
        '<a class="source-link" href="#source/examples/lantern/postcard.rv">' + icon("code") + 'postcard.rv</a></figcaption></figure></section>' +
        '<section class="paths"><h2>Explore the docs</h2><a class="all" href="#api">Browse ' + MANUAL.api.length + ' API calls' + icon("arrow") + '</a>' +
        '<div class="cards">' + routes.map(([symbol, title, detail, to]) =>
            '<a class="card ' + symbol + '" href="#guide/' + to + '"><span class="illustration">' + icon(symbol) +
            '</span><h3>' + title + icon("arrow") + '</h3><p>' + detail + '</p></a>').join("") + '</div></section>' +
        '<section class="practice"><div><span class="eyebrow">Hands-on tutorials</span>' +
        '<h2>Learn by editing real programs.</h2><p>Run RustV in your browser. Each of the ' + MANUAL.lessons.length +
        ' lessons includes an exercise, from a simple loop to a scene you can draw.</p><a href="#guide/playground" class="more">See every lesson' + icon("arrow") + '</a></div>' +
        '<div class="lesson-links">' + ["hello", "glow", "cove"].map(id => {
            const index = MANUAL.lessons.findIndex(item => item.id === id);
            return '<a href="#play/' + id + '"><span>' + pad(index + 1) + '</span>' +
                html(MANUAL.lessons[index].title) + icon("play") + '</a>';
        }).join("") + '</div></section></div>';
}

function sidebar(active, toc) {
    let current = "", content = "";
    for (const [key, page] of Object.entries(MANUAL.pages)) {
        if (current !== page.group) {
            current = page.group;
            content += '<div class="eyebrow">' + html(current) + '</div>';
        }
        content += '<a href="#guide/' + key + '"' + (key === active ? ' aria-current="page"' : "") + '>' + html(page.label) + '</a>';
    }
    return '<nav class="sidebar" aria-label="Guide chapters">' + content + '</nav>' +
        '<div class="jump-bar"><details class="drawer"><summary>' + icon("book") + 'Guides' + icon("next") +
        '</summary><nav aria-label="Guide chapters">' + content + '</nav></details>' +
        (toc ? '<details class="chapter-menu"><summary>' + icon("list") + 'On this page' + icon("next") +
            '</summary><nav aria-label="Sections">' + toc + '</nav></details>' : "") + '</div>';
}

function decorateCode() {
    for (const block of $$("article pre")) {
        const code = block.querySelector("code");
        if (!code) continue;
        const codeText = code.textContent;
        code.tabIndex = 0;
        const language = code.className.slice(9);
        const top = document.createElement("div");
        top.className = "code-tools";
        const isRv = language === "rustv";
        const isRust = language === "rust" || language === "rs";
        const label = isRv ? "RustV" : isRust ? "Rust" : language || "text";
        top.innerHTML = '<span>' + html(label) + '</span>';
        if (isRv || isRust) code.innerHTML = highlight(codeText, null, isRv ? apiIndex().links : null);
        if (isRv && code.dataset.example) {
            top.innerHTML += '<a href="#play/' + code.dataset.example + '">' + icon("play") + 'Run</a>';
        }
        top.innerHTML += '<button type="button" title="Copy code" aria-label="Copy code">' + icon("copy") + '</button>';
        top.querySelector("button").onclick = () => copy(codeText, "Code copied");
        block.prepend(top);
    }
    exampleTools(main);
    for (const table of $$("article table")) {
        const holder = document.createElement("div");
        holder.className = "table-scroll";
        holder.tabIndex = 0;
        table.before(holder);
        holder.append(table);
    }
}

function guide(key, anchor) {
    const page = MANUAL.pages[key];
    if (!page) return missing();
    const chapters = Object.keys(MANUAL.pages), index = chapters.indexOf(key);
    const headings = page.headings.filter(h => h.depth > 1);
    const route = "#guide/" + key + "/";
    const toc = headings.map(h => '<a class="depth-' + h.depth + '" href="' + route + h.anchor + '">' +
        html(h.title) + '</a>').join("");
    const link = i => {
        const id = chapters[i];
        if (!id) return "<span></span>";
        return '<a href="#guide/' + id + '">' + (i < index ? icon("back") : "") +
            html(MANUAL.pages[id].label) + (i > index ? icon("arrow") : "") + '</a>';
    };
    main.innerHTML = '<div class="reading">' + sidebar(key, toc) + '<article><div class="guide-meta"><div class="eyebrow">' +
        html(page.group) + ' / ' + html(page.label) + '</div><a class="reading-link" href="read/' + key + '.html">' +
        icon("book") + 'Reading view</a></div>' + page.html +
        '<nav class="pager" aria-label="Chapter navigation">' + link(index - 1) + link(index + 1) + '</nav></article>' +
        '<nav class="toc" aria-label="On this page">' + (toc ? '<div class="eyebrow">On this page</div>' + toc : "") +
        '<a class="toc-action" href="#api">' + icon("code") + 'Open API index</a></nav></div>';
    decorateCode();
    linkCalls();
    const title = $("article h1");
    const links = $$(".toc a:not(.toc-action)"), nodes = $$("article :is(h2,h3,h4,h5,h6)[id]");
    const sections = $$(".chapter-menu nav a"), bar = $(".jump-bar");
    const panel = $(".toc"), chapter = $(".sidebar [aria-current]");
    const jump = target => {
        target.tabIndex = -1;
        target.focus({preventScroll: true});
        target.scrollIntoView();
    };
    for (const heading of nodes) {
        if (key === "api-types" && heading.tagName === "H3") {
            const name = heading.textContent;
            const counts = apiIndex().uses.get(name.toLowerCase());
            if (counts) {
                const uses = document.createDocumentFragment();
                for (const [part, label] of [["type", "call"], ["returns", "return"], ["takes", "accept"]]) {
                    const count = counts[part];
                    if (!count || (part !== "type" && count === counts.type)) continue;
                    const link = document.createElement("a");
                    link.href = "#api?q=" + encodeURIComponent(part + ":" + name);
                    link.className = "api-uses";
                    link.textContent = part === "type" ? count + (count === 1 ? " call" : " calls") :
                        count + " " + label + (count === 1 ? "s it" : " it");
                    link.setAttribute("aria-label", "Find " + count + (count === 1 ? " call " : " calls ") +
                        (part === "type" ? "using " : part === "returns" ? "returning " : "accepting ") + name);
                    uses.append(link);
                }
                heading.after(uses);
            }
        }
        const permalink = document.createElement("a");
        permalink.href = route + heading.id;
        permalink.className = "section-link";
        permalink.setAttribute("aria-label", "Link to " + heading.textContent);
        permalink.title = "Section link";
        permalink.innerHTML = icon("link");
        heading.append(permalink);
    }
    // A link to the current hash does not fire hashchange.
    $(".reading").addEventListener("click", event => {
        const link = event.target.closest("a");
        if (link?.hash !== location.hash || !link.hash.startsWith(route) ||
            event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return;
        event.preventDefault();
        jump(nodes.find(node => route + node.id === link.hash) || title);
    });
    if (chapter) chapter.parentElement.scrollTop = chapter.offsetTop - chapter.parentElement.clientHeight / 2;
    let active = -1;
    function update() {
        let next = -1;
        const threshold = $(".mast").offsetHeight + bar.offsetHeight + 30;
        nodes.forEach((heading, i) => { if (heading.getBoundingClientRect().top < threshold) next = i; });
        if (active === next) return;
        links[active]?.removeAttribute("aria-current");
        sections[active]?.removeAttribute("aria-current");
        active = next;
        $(".reading-link").hash = nodes[active]?.id || "";
        if (!links[active]) return;
        const link = links[active];
        link.setAttribute("aria-current", "location");
        sections[active].setAttribute("aria-current", "location");
        if (!panel.clientHeight) return;
        const y = link.offsetTop - panel.scrollTop;
        if (y < 0 || y + link.offsetHeight > panel.clientHeight)
            panel.scrollTop = link.offsetTop - (panel.clientHeight - link.offsetHeight) / 2;
    }
    const target = [title, ...nodes].find(node => node.id === anchor);
    if (target) jump(target);
    update();
    window.addEventListener("scroll", update, {passive: true});
    window.addEventListener("resize", update);
    disposePage = () => {
        window.removeEventListener("scroll", update);
        window.removeEventListener("resize", update);
    };
    return page.label;
}

function source(key) {
    const body = MANUAL.sources[key];
    if (typeof body !== "string") return missing();
    const lesson = MANUAL.lessons.find(item => item.path === key);
    const section = MANUAL.sourceSections[key];
    const guide = section ? "#guide/" + section.key + "/" + section.anchor : "#guide/playground";
    const label = section ? MANUAL.pages[section.key].label : "Interactive tutorials";
    main.innerHTML = '<div class="source-view"><div class="section-title">' +
        '<a href="' + guide + '">' + icon("back") + html(label) + '</a>' +
        '<h1>' + html(key) + '</h1>' +
        (lesson ? '<a href="#play/' + lesson.id + '" class="button primary">' + icon("play") + 'Run</a>' : "") +
        '<button class="button outline" id="save-source">' + icon("download") + 'Download</button></div>' +
        '<article><pre><code class="language-' + (key.endsWith(".rv") ? "rustv" : html(key.split(".").pop())) + '">' +
        html(body) + '</code></pre></article></div>';
    decorateCode();
    $("#save-source").onclick = () => download(key.split("/").pop(), body);
    return key;
}

function missing() {
    main.innerHTML = '<div class="missing"><h1>Page unavailable</h1><a href="#home">Return to the manual</a></div>';
    return "Page unavailable";
}

function menu(open) {
    $("#menu-button").setAttribute("aria-expanded", String(open));
    $("#nav").classList.toggle("open", open);
}

// Use native disclosures for compact navigation, with a single panel open.
// Keep the current location visible when opening a long list partway down.
function pageMenus() {
    const opened = () => $(".jump-bar details[open]");
    document.addEventListener("toggle", event => {
        const item = event.target;
        if (!item.matches(".jump-bar details[open]")) return;
        menu(false);
        const panel = item.querySelector("nav");
        const current = panel?.querySelector("[aria-current]");
        if (panel) panel.scrollTop = current ? current.offsetTop - panel.clientHeight / 2 : 0;
    }, true);
    function dismiss(event) {
        const item = opened();
        if (item && (!item.contains(event.target) || event.type === "click" && event.target.closest("a")))
            item.open = false;
    }
    document.addEventListener("click", dismiss);
    document.addEventListener("focusin", dismiss);
    document.addEventListener("keydown", event => {
        if (event.key !== "Escape" || event.defaultPrevented) return;
        const item = opened();
        if (!item) return;
        event.preventDefault();
        item.open = false;
        item.querySelector("summary").focus({preventScroll: true});
    });
}

// A hash change rebuilds the document, so the browser would otherwise
// restore the scroll offset against the page we're leaving. Keep a small
// per-tab history keyed by visits (the same URL can have several positions).
const positions = new Map();
let visit, nextVisit = Date.now();
function changePage() {
    if (visit) {
        const active = document.activeElement;
        const position = {top: scrollY, offsets: readingOffsets(main)};
        if (main.querySelector(".topic-menu[open]")) position.topicsOpen = true;
        if (main.contains(active) && active !== main) {
            if (active.id) position.id = active.id;
            else if (active.matches("a[href]")) {
                position.link = active.getAttribute("href");
                position.index = Array.from(main.querySelectorAll("a[href]")).indexOf(active);
                if (active.matches(".code-ref")) position.line = active.getBoundingClientRect().top;
            }
        }
        positions.set(visit, position);
        if (positions.size > 80) positions.delete(positions.keys().next().value);
    }
    visit = history.state?.rustvVisit;
    if (!visit) {
        visit = ++nextVisit;
        history.replaceState({...history.state, rustvVisit: visit}, "");
    }
    return positions.get(visit);
}

function route() {
    const first = !visit;
    const saved = changePage();
    $("#search-dialog").close();
    stopExample();
    disposePage();
    disposePage = () => {};
    menu(false);
    const [path, options] = location.hash.slice(1).split("?");
    const [tab, id, ...parts] = path.split("/");
    const active = tab === "source" ? "guide" : tab;
    $$("[data-tab]").forEach(link => {
        if (link.dataset.tab === active) link.setAttribute("aria-current", "page");
        else link.removeAttribute("aria-current");
    });
    window.scrollTo(0, 0);
    let title;
    if (!tab || tab === "home") home();
    else if (tab === "guide" && Object.hasOwn(MANUAL.pages, id)) title = guide(id, parts[0]);
    else if (tab === "source") title = source([id, ...parts].join("/"));
    else if (tab === "api") title = api(id, parts[0], options);
    else if (tab === "play") title = playground(id || "hello", parts.join("/"), new URLSearchParams(options).get("tool"));
    else if (tab === "gallery") {
        const group = new URLSearchParams(options).get("show");
        main.innerHTML = lanternGallery(MANUAL.lessons, false, group);
        $(".gallery-filters").insertAdjacentHTML("beforebegin",
            '<nav class="gallery-tools" aria-label="Start with a creative tool">' +
            '<a href="#play/guide-koi?tool=sprites">' + icon("art") + 'Paint a koi</a>' +
            '<a href="#play/guide-wind-chimes?tool=melody">' + icon("music") + 'Write a tune</a>' +
            '<a href="#play/api-lantern-paint-a-tile-map?tool=tiles">' + icon("tiles") + 'Map a cove</a>' +
            '<a href="#play/stars?tool=tune">' + icon("tune") + 'Spin stars</a></nav>');
        $(".gallery-filters").onchange = event => {
            const value = event.target.value;
            history.replaceState(history.state, "", value === "all" ? "#gallery" : "#gallery?show=" + value);
        };
        title = "Lantern gallery";
    }
    else title = missing();
    document.title = (title ? title + " · " : "") + "RustV documentation";
    if (saved) {
        if (saved.topicsOpen) main.querySelector(".topic-menu")?.setAttribute("open", "");
        let focus = saved.id && document.getElementById(saved.id);
        if (saved.link) {
            const link = main.querySelectorAll("a[href]")[saved.index];
            if (link?.getAttribute("href") === saved.link) focus = link;
        }
        restoreOffsets(main, saved.offsets);
        const line = saved.line !== undefined && focus?.matches(".code-ref");
        window.scrollTo(0, line ? scrollY + focus.getBoundingClientRect().top - saved.line : saved.top);
        // Keep a deep link's heading focused while it's still on screen.
        const target = document.activeElement;
        const y = target.getBoundingClientRect().top;
        const onHeading = target.matches("h1,h2,h3,h4,h5,h6") && y >= $(".mast").offsetHeight && y < innerHeight;
        if (!onHeading && focus && main.contains(focus)) focus.focus({preventScroll: true});
    }
    if (!first && !main.contains(document.activeElement)) main.focus({preventScroll: true});
}
function init() {
    if (typeof MANUAL === "undefined") {
        $("#startup").textContent = "Build the offline site with make docs, then open build/site/index.html.";
        return;
    }
    $("#version").textContent = $("#foot-version").textContent = MANUAL.version;
    theme(stored.get("theme") || (matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light"));
    $("#theme").onclick = () => {
        theme(document.documentElement.dataset.theme === "dark" ? "light" : "dark");
        stored.put("theme", document.documentElement.dataset.theme);
    };
    $("#skip").onclick = event => { event.preventDefault(); main.focus(); };
    $("#menu-button").onclick = () => menu(!$("#nav").classList.contains("open"));
    $("#nav").onclick = () => menu(false);
    pageMenus();
    search();
    history.scrollRestoration = "manual";
    window.addEventListener("hashchange", route);
    route();
}
init();
