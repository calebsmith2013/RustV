"use strict";

// Keep the index local. The manual works from file: URLs and from a nested site.
function callName(entry) {
    return ["list", "map", "set"].includes(entry.name) ? entry.returns : entry.name;
}

function signature(entry) {
    const args = entry.args.map((arg, i) => entry.types[i] + " " + arg).join(", ");
    return callName(entry) + "(" + args + ") -> " + entry.returns;
}

const typeToken = /[A-Za-z_]\w*(?:\.[A-Za-z_]\w*)?/g;

// Treat separators in names like fs.read_text as word boundaries too.
function wholeWord(query) {
    if (!/^[a-z0-9_]+(?:\.[a-z0-9_]+)*$/.test(query)) return null;
    return new RegExp("(^|[^a-z0-9])" + query.replaceAll(".", "\\.") + "([^a-z0-9]|$)");
}

// For "archive.Writer finish", prefer the operation named in the query
// to other calls that mention it in passing.
function namesOperation(name, terms) {
    return terms.length > 1 && (terms.includes(name) || terms.includes(name.split(".").at(-1)));
}

// A single inserted, omitted, replaced or transposed character. Only offer
// a correction on an empty result page, and only if one spelling fits.
function oneEdit(a, b) {
    if (a === b || Math.abs(a.length - b.length) > 1) return false;
    if (a.length > b.length) [a, b] = [b, a];
    let i = 0;
    while (a[i] === b[i]) i++;
    if (a.length !== b.length) return a.slice(i) === b.slice(i + 1);
    return a.slice(i + 1) === b.slice(i + 1) ||
        a[i] === b[i + 1] && a[i + 1] === b[i] && a.slice(i + 2) === b.slice(i + 2);
}

function apiSuggestion(value, module = "", webOnly = false) {
    const parts = /^(?:(uses|type|takes|returns):)?([a-z_]\w*(?:\.[a-z_]\w*)?)(?:\(\))?$/i.exec(value);
    if (!parts || parts[2].length < 4) return "";
    const kind = parts[1]?.toLowerCase(), typed = parts[2], query = typed.toLowerCase();
    const {calls} = apiIndex();
    const type = kind && kind !== "uses";
    const available = ({entry}) => (!module || module === entry.module) && (!webOnly || entry.browser);
    let suggestion = "";
    for (const name of type ? Object.keys(MANUAL.apiTypes) : calls.keys()) {
        const key = name.toLowerCase();
        if (key === query) return "";
        if (!oneEdit(query, key)) continue;
        if (type ? !Array.from(calls.values()).some(item => available(item) && item[kind].has(key)) :
            !available(calls.get(name))) continue;
        if (suggestion && suggestion.toLowerCase() !== key) return "";
        // Preserve a capitalized constructor such as geo.Bounds.
        if (!suggestion || oneEdit(typed, name)) suggestion = name;
    }
    return suggestion && (kind ? kind + ":" : "") + suggestion;
}

// Use the same type filters in the API index and the documentation search.
// Keep the two sides of the signature separate, including nested type names.
function apiQuery(value) {
    const terms = [], filters = [], uses = [];
    for (const raw of value.trim().split(/\s+/)) {
        const word = raw.toLowerCase();
        const filter = /^(type|takes|returns):(.+)$/.exec(word);
        if (filter) filters.push({part: filter[1], name: filter[2]});
        else if (/^uses:.+/.test(word)) {
            const name = raw.slice(5).replace(/\(\)$/, "");
            // A constructor and a function can differ only in case, e.g.
            // lantern.Triangle and lantern.triangle.
            const {calls} = apiIndex();
            uses.push(calls.has(name) ? name : Array.from(calls.keys())
                .find(key => key.toLowerCase() === name.toLowerCase()) || name);
        }
        else if (word) terms.push(word.replace(/^([\w.]+)\(\)$/, "$1"));
    }
    const matches = call => filters.every(({part, name}) => call[part].has(name));
    function matchesProgram(program, module) {
        if (!uses.every(name => program.uses.has(name))) return false;
        if (!module && !filters.length) return true;
        return program.calls.some(call => (!module || call.entry.module === module) && matches(call));
    }
    return {terms, filters, uses, matches, matchesProgram};
}

// Offer completions only for an unfinished final filter. Derive them from
// the remaining results so a choice respects the preceding filters, module
// and browser availability. Exact filters still have exact semantics.
function filterChoices(value, module = "", webOnly = false, examples = false) {
    const partial = /^(.*\s)?(uses|type|takes|returns):([\w.]{2,})$/i.exec(value);
    if (!partial) return "";
    const before = partial[1] || "", kind = partial[2].toLowerCase(), stem = partial[3].toLowerCase();
    const {calls, programs} = apiIndex();
    const query = apiQuery(before), choices = new Set();
    const inModule = call => !module || module === call.entry.module;
    const matches = text => query.terms.every(term => text.includes(term));
    function collectTypes(call) {
        if (!inModule(call) || !query.matches(call)) return;
        for (const type of call[kind]) choices.add(type);
    }
    if (examples || kind === "uses" || query.uses.length) {
        for (const item of programs) {
            if (webOnly && !item.play || !matches(item.search) || !query.matchesProgram(item, module)) continue;
            if (kind === "uses") {
                for (const name of item.uses) if (!query.uses.includes(name)) choices.add(name);
            } else item.calls.forEach(collectTypes);
        }
    } else {
        for (const call of calls.values())
            if ((!webOnly || call.entry.browser) && matches(call.text)) collectTypes(call);
    }
    const names = kind === "uses" ? Array.from(choices) :
        Object.keys(MANUAL.apiTypes).filter(name => choices.has(name.toLowerCase()));
    const options = names.filter(name => name.toLowerCase().startsWith(stem)).sort().slice(0, 5);
    if (!options.length) return "";
    return 'Complete the ' + (kind === "uses" ? "call" : "type") + ' name' +
        '<span class="filter-choices">' + options.map(name => {
            const term = kind + ":" + name;
            return '<button type="button" data-complete="' + html(before + term) + '">' + html(name) + '</button>';
        }).join("") + '</span>';
}

// The search fields are separated from the suggestions by navigation and
// scope controls in tab order. Provide a direct keyboard path as well.
function chooseCompletion(event, container) {
    const options = container.querySelectorAll("[data-complete], #api-suggest, #search-suggest");
    if (!options.length) return;
    if (event.key === "Enter" && options.length === 1) {
        event.preventDefault();
        options[0].click();
    } else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
        event.preventDefault();
        options[event.key === "ArrowDown" ? 0 : options.length - 1].focus();
    }
}

function apiText(markup) {
    return markup.replace(/<[^>]+>/g, "").replace(/&lt;/g, "<").replace(/&gt;/g, ">")
        .replace(/&quot;/g, '"').replace(/&#39;/g, "'").replace(/&amp;/g, "&").trim();
}

function signatureHTML(entry, linkTypes = false) {
    function type(value) {
        let text = html(value);
        // Rows are already links. Only the declaration on a call page
        // contains individual type links, including nested generic types.
        if (linkTypes) text = text.replace(typeToken, name => Object.hasOwn(MANUAL.apiTypes, name) ?
            '<a href="#guide/api-types/' + MANUAL.apiTypes[name] + '">' + name + '</a>' : name);
        return '<span class="api-type">' + text + '</span>';
    }
    const args = entry.args.map((arg, i) => type(entry.types[i]) + ' ' + html(arg)).join(", ");
    return '<strong>' + html(callName(entry)) + '</strong>(' + args + ') ' +
        '<span class="api-return">-&gt; ' + type(entry.returns) + '</span>';
}

function apiPlatform(entry) {
    if (entry.module === "engine") return "Synchronous host";
    if (["desktop", "document"].includes(entry.module)) return "Full Linux SDK";
    if (entry.platform === "native") return "Native library";
    if (entry.platform === "sdk") return "SDK package";
    if (entry.platform === "engine") return "Lantern SDK";
    if (entry.module === "lantern") return "Lantern core";
    if (entry.module === "core") return "Built-in";
    return "Standard SDK";
}

// The API directory and global search share a list of complete programs.
// Only calls resolved by the highlighter count towards a uses: filter.
function programIndex(calls) {
    const programs = [];
    function add(item, section, category, text, href, play, extra = "") {
        const names = item.uses || item.calls || [];
        const name = item.title, title = name.toLowerCase();
        text = text.trim().replace(/\s+/g, " ");
        const search = [name, category, text, extra, ...names].join(" ").toLowerCase();
        programs.push({group: "Examples", section, name, title, category, text, href, play, search,
            uses: new Set(names), calls: names.map(n => calls.get(n))});
    }
    for (const lesson of MANUAL.lessons) {
        const gallery = lesson.gallery;
        add(lesson, "Interactive lessons", "Lesson", lesson.description, "#play/" + lesson.id, "#play/" + lesson.id,
            gallery ? [gallery.title, gallery.topic, gallery.line].join(" ") : "");
    }
    for (const item of MANUAL.guideExamples) {
        const notes = apiText((item.intro || "") + (item.after || ""));
        const caption = [MANUAL.pages[item.chapter].label, notes].filter(Boolean).join(" · ");
        add(item, "Chapter examples", "Guide example", caption, item.back, "#play/" + item.id);
    }
    for (const [section, modules] of Object.entries(MANUAL.apiGroups)) {
        for (const module of modules) {
            const guide = MANUAL.apiGuides[module];
            for (const topic of guide.topics) {
                add(topic, section, module + " example", apiText(topic.html + (topic.after || "")), "#api/" + module + "/" + topic.id,
                    topic.play ? "#play/api-" + module + "-" + topic.id : "", guide.title);
            }
        }
    }
    return programs;
}

let apiData;
function apiIndex() {
    if (apiData) return apiData;
    const calls = new Map(), examples = new Map(), nativeProjects = new Map(), uses = new Map(), links = new Map();
    const modules = Object.keys(MANUAL.apiGuides).sort();
    for (const module of modules) {
        for (const topic of MANUAL.apiGuides[module].topics) {
            const id = "api-" + module + "-" + topic.id;
            if (topic.files) nativeProjects.set(id, topic.files);
            if (topic.play) examples.set(id, {
                id, title: topic.title, source: topic.source, output: topic.output,
                intro: topic.html, after: topic.after,
                back: "#api/" + module + "/" + topic.id, module,
                files: topic.assets ? MANUAL.lessons.find(item => item.id === topic.assets).files : [],
                live: topic.live,
            });
        }
    }
    for (const entry of MANUAL.api) {
        const guide = MANUAL.apiGuides[entry.module];
        const topic = guide.topics.find(t => t.id === entry.topic);
        const description = apiText(entry.description);
        const text = [signature(entry), entry.statement, entry.module, apiPlatform(entry),
            description, topic.title, guide.title].join(" ").toLowerCase();
        const takes = new Set(entry.types.join(" ").toLowerCase().match(typeToken));
        const returns = new Set(entry.returns.toLowerCase().match(typeToken));
        const type = new Set([...takes, ...returns]);
        for (const name of type) {
            const counts = uses.get(name) || {type: 0, takes: 0, returns: 0};
            counts.type++;
            if (takes.has(name)) counts.takes++;
            if (returns.has(name)) counts.returns++;
            uses.set(name, counts);
        }
        calls.set(entry.name, {entry, topic, description, text, type, takes, returns});
        links.set(entry.name, {href: "#api/" + entry.name, title: signature(entry) + "\n" + entry.summary, types: entry.types});
    }
    apiData = {calls, examples, nativeProjects, modules, uses, links, programs: programIndex(calls)};
    return apiData;
}

// Link inline call names in both the prose guides and the reference.
function linkCalls(current) {
    const {calls} = apiIndex();
    for (const code of $$("article :not(pre) > code")) {
        if (code.closest("a, pre, button, h1, h2, h3, .api-declaration")) continue;
        const query = code.textContent;
        if (/^(type|takes|returns|uses):\S+/.test(query)) {
            const link = document.createElement("a");
            const programs = apiQuery(query).uses.length > 0;
            link.href = "#api?" + (programs ? "examples=1&" : "") + "q=" + encodeURIComponent(query);
            link.title = programs ? "Find examples" : "Find calls";
            code.replaceWith(link);
            link.append(code);
            continue;
        }
        const name = code.textContent.split("(")[0];
        const type = name === code.textContent && Object.hasOwn(MANUAL.apiTypes, name);
        if (name === current || (!type && !calls.has(name))) continue;
        if (!/[.(]/.test(code.textContent) && !name.includes("_")) continue;
        const link = document.createElement("a");
        link.href = type ? "#guide/api-types/" + MANUAL.apiTypes[name] : "#api/" + name;
        code.replaceWith(link);
        link.append(code);
    }
}

// Match sidebar headings to the visible section. A call or a filtered
// result list has no matching section list, so it needs no scroll handler.
function trackApiSections(panel, nav, compact) {
    const sections = panel.querySelectorAll("section[id] > h2");
    if (!sections.length) return;
    const links = nav.querySelectorAll(".api-subhead, .api-category");
    if (links.length !== sections.length) return;
    const reading = panel.querySelector(".api-guide .api-read");
    const path = reading?.getAttribute("href").split("#")[0];
    const mast = $(".mast"), bar = $(".api-search-row");
    let active = Array.from(links).findIndex(link => link.hasAttribute("aria-current"));
    function update() {
        const top = mast.offsetHeight + (compact.matches ? bar.offsetHeight : 0) + 32;
        let next = -1;
        for (const heading of sections) {
            if (heading.getBoundingClientRect().top > top) break;
            next++;
        }
        if (scrollY && scrollY + innerHeight >= document.documentElement.scrollHeight - 1)
            next = sections.length - 1;
        if (active === next) return;
        links[active]?.removeAttribute("aria-current");
        active = next;
        if (reading) reading.setAttribute("href", path + (active < 0 ? "" : "#" + sections[active].parentElement.id));
        const link = links[active];
        if (!link) return;
        link.setAttribute("aria-current", "location");
        if (!nav.clientHeight || nav.matches(":hover, :focus-within")) return;
        const y = link.offsetTop - nav.scrollTop;
        if (y < 0 || y + link.offsetHeight > nav.clientHeight)
            nav.scrollTop = link.offsetTop - (nav.clientHeight - link.offsetHeight) / 2;
    }
    update();
    window.addEventListener("scroll", update, {passive: true});
    window.addEventListener("resize", update);
    return () => {
        window.removeEventListener("scroll", update);
        window.removeEventListener("resize", update);
    };
}

function api(target = "", section = "", options = "") {
    const {calls, modules, programs} = apiIndex();
    const current = calls.get(target)?.entry;
    if (target && !current && !modules.includes(target)) return missing();
    if (section && !MANUAL.apiGuides[target]?.topics.some(t => t.id === section)) return missing();
    const params = new URLSearchParams(options);
    const all = params.has("all");
    main.innerHTML = '<div class="catalog"><aside class="api-side" aria-label="Browse the API">' +
        '<div class="api-search-row jump-bar"><label class="filter">' + icon("search") +
        '<input id="api-search" type="search" aria-label="Search API calls" placeholder="Search API calls" autocomplete="off" spellcheck="false"></label>' +
        '<details class="api-menu"><summary>' + icon("list") + 'Browse' + icon("next") + '</summary></details></div>' +
        '<div class="filters"><select id="group" aria-label="Module"><option value="">All modules</option>' +
        modules.map(name => '<option value="' + name + '">' + name + '</option>').join("") +
        '</select><label class="web-filter"><input type="checkbox" id="web-only"> Playground only</label>' +
        '<span id="count" role="status"></span></div><nav class="api-nav" aria-label="API navigation"></nav></aside>' +
        '<div id="entries"></div></div>';
    const group = $("#group"), field = $("#api-search"), web = $("#web-only");
    const panel = $("#entries"), nav = $(".api-nav");
    const compact = matchMedia("(max-width: 760px)");
    function layout() {
        const menu = $(".api-menu");
        menu.open = false;
        (compact.matches ? menu : $(".api-side")).append(nav);
        const chosen = nav.querySelector('[aria-current]');
        if (chosen) nav.scrollTop = chosen.offsetTop - nav.clientHeight / 2;
    }
    layout();
    compact.addEventListener("change", layout);
    let stopTracking;
    disposePage = () => {
        compact.removeEventListener("change", layout);
        stopTracking?.();
    };
    group.value = current?.module || target;
    field.value = params.get("q") || "";
    web.checked = params.has("play");
    let active = current;
    // The first filter change should leave a way back to the call, guide or
    // section being read. Subsequent keystrokes edit a single search entry.
    let fromPage = !!(params.has("category") ||
        target && !all && !params.has("examples") && !field.value && !web.checked);
    const modulePath = name => "#api/" + name;
    const countLabel = n => n + (n === 1 ? " call" : " calls");
    const exampleLabel = n => n + (n === 1 ? " example" : " examples");
    const moduleCount = name => MANUAL.apiGuides[name].topics.reduce((sum, t) => sum + t.calls.length, 0);
    const linkButton = '<button class="api-copy-link" type="button" title="Copy link">' + icon("share") + 'Copy link</button>';
    const breadcrumb = name => {
        const reading = params.has("examples") || apiQuery(field.value).uses.length ? "examples.html" :
            active ? 'module-' + active.module + '.html#' + active.name :
            group.value ? 'module-' + group.value + '.html' + (section ? '#topic-' + encodeURIComponent(section) : '') :
            'reference.html';
        return '<div class="api-trail"><a href="#api">API index</a>' +
            (name ? icon("next") + '<a href="#api/' + name + '">' + name + '</a>' : "") +
            '<a href="read/' + reading + '" class="api-read" title="Reading view">' + icon("book") + 'Reading view</a>' + linkButton + '</div>';
    };

    function exampleSections() {
        const sections = new Map();
        for (const program of programs) {
            if (web.checked && !program.play) continue;
            if (!sections.has(program.section)) sections.set(program.section, []);
            sections.get(program.section).push(program);
        }
        return Array.from(sections);
    }

    function navigation(module, examples) {
        const title = '<a class="api-overview" href="#api">' + icon("back") + 'All modules</a>';
        if (module) {
            const guide = MANUAL.apiGuides[module];
            return title + '<a class="api-overview" href="#api/' + module + '">' + icon("book") +
                module + ' guide</a>' + guide.topics.map(topic => {
                    const names = topic.calls.filter(name => !web.checked || calls.get(name).entry.browser);
                    if (!names.length) return "";
                    return '<a class="api-subhead" href="' + modulePath(module) + '/' + topic.id + '"' +
                        (section === topic.id ? ' aria-current="location"' : '') + '>' +
                        html(topic.title) + '</a>' + names.map(name =>
                            '<a href="#api/' + name + '" class="api-short"' +
                            (active?.name === name ? ' aria-current="page"' : "") + '>' +
                            html(name.split(".").at(-1)) + '</a>').join("");
                }).join("");
        }
        const categories = examples ? exampleSections() : Object.entries(MANUAL.apiGroups);
        const prefix = examples ? 'examples=1&amp;' + (web.checked ? 'play=1&amp;' : '') : '';
        return '<div class="eyebrow">' + (examples ? 'Browse examples' : 'Browse by topic') + '</div>' + categories
            .map(([label, names], i) => '<a class="api-category" href="#api?' + prefix + 'category=' + i + '">' +
                html(label) + '<span>' + names.length + '</span></a>').join("") +
            '<a class="api-overview" href="#api?all=1">' + icon("code") + 'All signatures</a>' +
            (examples ? title : '<a class="api-overview" href="#api?examples=1">' + icon("book") + 'Worked examples</a>');
    }

    function directory() {
        return '<div class="api-home"><div class="eyebrow">RustV reference</div><h1>API index</h1>' +
            '<p>Browse ' + modules.length + ' module guides or search ' + calls.size +
            ' calls by name, type or task. Each call includes a worked example.</p>' +
            '<div class="api-links"><a href="#guide/api">How to read a signature</a>' +
            '<a href="#guide/api-types">Types and fields</a>' +
            '<a href="#api?all=1">All signatures</a><a href="#api?examples=1">' + programs.length +
            ' examples</a><a href="read/reference.html">Reading view</a></div>' +
            Object.entries(MANUAL.apiGroups).map(([label, names], i) =>
                '<section id="category-' + i + '"><h2>' + html(label) + '</h2><div class="api-directory">' +
                names.map(name => '<a href="#api/' + name + '"><span><code>' + name + '</code><small>' +
                    moduleCount(name) + '</small></span>' + html(MANUAL.apiGuides[name].title) + icon("next") + '</a>').join("") +
                '</div></section>').join("") + '</div>';
    }

    function row(entry) {
        return '<a class="api-item api-row" id="api-' + entry.name + '" href="#api/' + entry.name + '">' +
            '<span class="signature">' + signatureHTML(entry) + '</span><span class="api-summary">' +
            html(entry.summary) + '</span>' + icon("next") + '</a>';
    }

    function programRow(program) {
        const label = icon("play") + "Playground";
        // A lesson already opens in the editor. For a worked example, keep
        // its explanation one click away alongside a separate editor link.
        const edit = program.play && program.play !== program.href;
        const play = edit ? '<a class="play-label" href="' + html(program.play) +
            '" aria-label="Open ' + html(program.name) + ' in playground">' + label + '</a>' :
            program.play ? '<span class="play-label">' + label + '</span>' : "";
        return '<div class="program-row"><a class="api-program" href="' + html(program.href) + '">' +
            html(program.name) + '</a><small>' + html(program.category) + '</small>' + play +
            (edit ? "" : icon("next")) + '</div>';
    }

    function moreExamples(entry, topic) {
        const own = modulePath(entry.module) + "/" + topic.id;
        const others = programs.filter(item => item.href !== own && item.uses.has(entry.name));
        if (!others.length) return "";
        return '<section class="api-more"><h2>More examples</h2>' + others.slice(0, 3).map(programRow).join("") +
            (others.length > 3 ? '<a class="api-guide-link" href="#api?examples=1&amp;q=uses%3A' +
                entry.name + '">See all ' + exampleLabel(others.length + 1) + icon("arrow") + '</a>' : '') + '</section>';
    }

    function references(query) {
        const q = query.toLowerCase();
        const {uses} = apiQuery(query);
        if (uses.length) {
            const targets = uses.filter(name => calls.has(name));
            return !targets.length ? "" : '<div class="api-links api-references">' + targets.map(name =>
                '<a href="#api/' + name + '">' + html(name) + ' reference</a>').join("") + '</div>';
        }
        const module = modules.find(name => q === name || q.startsWith(name + "."));
        const type = Object.keys(MANUAL.apiTypes).find(name => name.toLowerCase() === q.replace(/^(type|returns|takes):/, ""));
        if (!module && !type) return "";
        return '<div class="api-links api-references">' +
            (module ? '<a href="' + modulePath(module) + '">' + module + ' guide</a>' : "") +
            (type ? '<a href="#guide/api-types/' + MANUAL.apiTypes[type] + '">' + type + ' type</a>' : "") +
            '</div>';
    }

    function results(matches, query, hidden, examples = false) {
        const suffix = group.value ? (examples ? " using " : " in ") + group.value : "";
        const label = examples ? exampleLabel : countLabel;
        const choices = !matches.length && !hidden && filterChoices(query, group.value, web.checked, examples);
        const suggestion = !matches.length && !hidden && !choices && apiSuggestion(query, group.value, web.checked);
        const empty = hidden ? '<p class="empty">The playground filter hides ' + label(hidden) +
            suffix + '.</p><button id="api-include">Include native ' + (examples ? 'examples' : 'calls') + icon("arrow") + '</button>' :
            choices ? '<p class="empty">' + choices + '</p>' :
            suggestion ? '<p class="empty">Did you mean <button id="api-suggest">' + html(suggestion) + '</button>?</p>' :
            '<p class="empty">Try fewer words or a different type.</p>';
        const heading = examples ? "Worked examples" : query ? "Search results" : web.checked ? "Playground calls" : "All signatures";
        const reset = query || group.value || web.checked ?
            '<a href="#api' + (examples ? '?examples=1' : all ? '?all=1' : '') + '">Reset filters</a>' : '';
        const rows = examples && !group.value && !query ? exampleSections().map(([label, items], i) =>
            '<section id="category-' + i + '"><h2>' + html(label) + '</h2>' +
            items.map(programRow).join("") + '</section>').join("") : matches.map(examples ? programRow : row).join("");
        const target = new URLSearchParams();
        target.set(examples ? "all" : "examples", "1");
        if (query) target.set("q", query);
        if (web.checked) target.set("play", "1");
        const switchView = apiQuery(query).uses.length ? "" :
            '<a href="' + html((group.value ? modulePath(group.value) : "#api") + "?" + target) + '">' +
            (examples ? "Find calls" : "Find examples") + '</a>';
        return '<div class="api-matches">' + breadcrumb(group.value) +
            '<h1>' + heading + '</h1>' +
            (examples && !query ? '<p class="example-help">Search by task or try ' +
                '<a href="#api?examples=1&amp;q=uses%3Aseq.map">uses:seq.map</a> to find programs that call a function.</p>' : '') +
            '<div class="api-total"><p>' + label(matches.length) + suffix + (query ? ' for “' + html(query) + '”' : '') +
            '</p>' + reset + switchView + '</div>' +
            references(query) + (matches.length ? rows : empty) +
            (group.value && (query || !matches.length) ? '<button id="api-widen">Search all modules' + icon("arrow") + '</button>' : "") +
            '</div>';
    }

    function example(module, topic, name) {
        const run = topic.play ? '<a class="api-run" href="#play/api-' + module + '-' + topic.id + '">' +
            icon("play") + 'Open in playground</a>' :
            '<a class="api-build" href="' + topic.build + '">' + icon("terminal") + 'Build instructions</a>';
        const blocks = topic.output?.includes("█") ? ' class="terminal-blocks"' : '';
        const caption = topic.play ? "Playground output" : "Program output";
        const output = topic.output ? '<figure class="api-output"><figcaption>' + caption + '</figcaption><samp' + blocks + '>' +
            html(topic.output) + '</samp></figure>' : "";
        return '<pre class="api-example" data-example="api-' + module + '-' + topic.id + '"><div class="code-tools"><span>RustV</span>' + run +
            '<button data-action="copy" title="Copy example" aria-label="Copy example">' + icon("copy") +
            '</button></div><code tabindex="0">' + highlight(topic.source, name, apiIndex().links) + '</code></pre>' +
            output + (topic.after || "");
    }

    function modulePage(module) {
        const guide = MANUAL.apiGuides[module];
        const topics = '<nav class="api-topics" aria-label="Guide topics">' + guide.topics.map(topic =>
            '<a href="#api/' + module + '/' + topic.id + '">' + html(topic.title) + '</a>').join("") + '</nav>';
        const menu = guide.topics.length > 6 ? '<details class="topic-menu"><summary>Browse ' +
            guide.topics.length + ' topics</summary>' + topics + '</details>' : topics;
        return '<article class="api-guide">' + breadcrumb() + '<h1><code>' + module + '</code></h1>' +
            '<p class="api-label">' + html(guide.title) + '</p>' + guide.intro + menu +
            guide.topics.map(topic => '<section id="topic-' + topic.id + '"><h2>' + html(topic.title) +
                '<a class="section-link" href="#api/' + module + '/' + topic.id + '" aria-label="Link to ' +
                html(topic.title) + '" title="Section link">' + icon("link") + '</a></h2>' +
                topic.html + example(module, topic) + topic.calls.map(name => row(calls.get(name).entry)).join("") +
                '</section>').join("") + '</article>';
    }

    function detail(entry) {
        const {topic} = calls.get(entry.name);
        const module = entry.module, statement = entry.statement;
        const related = topic.calls.filter(name => name !== entry.name);
        const extra = entry.mutates ? '<p class="api-note">Pass a mutable binding or field for <code>' +
            html(entry.args[0]) + '</code>. This call updates it in place.</p>' :
            entry.awaitRust ? '<p class="api-note">Wrap this call in <code>await_rust</code> to get the result shown above.</p>' : "";
        const title = (module === "core" ? "" : '<span>' + module + '.</span>') + html(entry.name.split(".").at(-1));
        return '<article class="api-item highlighted" id="api-' + entry.name + '">' +
            breadcrumb(module) + '<h1>' + title + '</h1><div class="api-meta"><span>' + html(apiPlatform(entry)) + '</span>' +
            (entry.browser ? '<a href="#guide/playground/understand-the-browser-target">' + icon("play") +
                'Playground</a>' : '') + '</div>' +
            '<div class="api-intro">' + entry.description + '</div>' +
            '<div class="api-declaration"><div><code>' + (statement ? html(statement) : "No import required") + '</code>' +
            (statement ? '<button data-action="import" title="Copy import" aria-label="Copy import">' + icon("copy") + '</button>' : "") +
            '</div><div><span class="signature">' + signatureHTML(entry, true) + '</span>' +
            '<button data-action="signature" title="Copy signature" aria-label="Copy signature">' + icon("copy") +
            '</button></div></div>' + extra +
            '<section><div class="eyebrow">Example</div><h2>' + html(topic.title) + '</h2>' +
            topic.html + example(module, topic, entry.name) + '</section>' +
            '<a class="api-guide-link" href="#api/' + module + '">' + icon("book") + 'Read the ' + module +
            ' guide' + icon("arrow") + '</a>' +
            moreExamples(entry, topic) +
            (related.length ? '<section><h2>Related calls</h2>' + related.map(name => row(calls.get(name).entry)).join("") +
            '</section>' : "") + '</article>';
    }

    function display() {
        stopTracking?.();
        const module = group.value, query = field.value.trim();
        const {terms, matches: matchesTypes, uses, matchesProgram} = apiQuery(query);
        const examples = params.has("examples") || uses.length > 0;
        field.placeholder = examples ? "Search examples" : "Search API calls";
        field.setAttribute("aria-label", field.placeholder);
        let count = module ? moduleCount(module) : calls.size;
        let title = "API index";
        nav.innerHTML = navigation(module, examples);
        if (examples) {
            const candidates = programs.filter(item => matchesProgram(item, module) &&
                terms.every(word => item.search.includes(word)));
            const matches = web.checked ? candidates.filter(item => item.play) : candidates;
            if (terms.length) {
                const score = item => terms.filter(term => item.title.includes(term)).length;
                matches.sort((a, b) => score(b) - score(a));
            }
            count = matches.length;
            title = "Worked examples";
            panel.innerHTML = results(matches, query, candidates.length - count, true);
        } else if (query || web.checked || all) {
            const matches = [];
            let hidden = 0;
            for (const call of calls.values()) {
                const {entry, text} = call;
                if (module && entry.module !== module) continue;
                if (!matchesTypes(call) || !terms.every(word => text.includes(word))) continue;
                if (web.checked && !entry.browser) hidden++;
                else matches.push(entry);
            }
            if (terms.length) {
                const q = terms.join(" ");
                const exact = query.replace(/\(\)$/, "");
                const word = wholeWord(q);
                const rank = ({name}) => {
                    if (name === exact) return -1;
                    const key = name.toLowerCase();
                    if (key === q) return 0;
                    if (key.startsWith(q)) return 1;
                    if (key.endsWith("." + q)) return 2;
                    if (namesOperation(key, terms)) return 2;
                    if (word?.test(key)) return 3;
                    if (word?.test(calls.get(name).text)) return 4;
                    return key.includes(q) ? 5 : 6;
                };
                matches.sort((a, b) => rank(a) - rank(b));
            }
            count = matches.length;
            panel.innerHTML = results(matches, query, hidden);
        } else if (active) {
            panel.innerHTML = detail(active);
            title = active.name;
        } else if (module) {
            title = module + " guide";
            panel.innerHTML = modulePage(module);
        } else {
            panel.innerHTML = directory();
        }
        $("#count").textContent = (examples ? exampleLabel : countLabel)(count);
        linkCalls(active?.name);
        exampleTools(panel);
        const chosen = nav.querySelector('[aria-current]');
        if (chosen) nav.scrollTop = chosen.offsetTop - nav.clientHeight / 2;
        stopTracking = trackApiSections(panel, nav, compact);
        return title;
    }

    function filter() {
        stopExample();
        active = null;
        section = "";
        const next = new URLSearchParams();
        if (params.has("examples")) next.set("examples", "1");
        else if (all) next.set("all", "1");
        if (field.value.trim()) next.set("q", field.value.trim());
        if (web.checked) next.set("play", "1");
        const url = (group.value ? modulePath(group.value) : "#api") + (next.size ? "?" + next : "");
        if (fromPage && location.hash !== url) {
            history.pushState(null, "", url);
            changePage();
            fromPage = false;
        } else history.replaceState(history.state, "", url);
        document.title = display() + " · RustV documentation";
        window.scrollTo(0, 0);
    }
    field.oninput = group.onchange = web.onchange = filter;
    field.onkeydown = event => {
        if (event.isComposing || !field.value.trim()) return;
        const empty = panel.querySelector(".empty");
        if (empty) chooseCompletion(event, empty);
        else if (event.key === "Enter") panel.querySelector(".api-row,.api-program")?.click();
    };
    panel.onclick = event => {
        const button = event.target.closest("button");
        if (!button) return;
        if (button.dataset.complete || ["api-widen", "api-include", "api-suggest"].includes(button.id)) {
            if (button.dataset.complete) field.value = button.dataset.complete;
            else if (button.id === "api-widen") group.value = "";
            else if (button.id === "api-suggest") field.value = button.textContent;
            else web.checked = false;
            filter();
            field.focus();
        } else if (button.classList.contains("api-copy-link")) copy(location.href, "Link copied");
        else if (button.dataset.action === "import") copy(active.statement, "Import copied");
        else if (button.dataset.action === "signature") copy(signature(active), "Signature copied");
        else if (button.dataset.action === "copy") {
            const block = button.closest(".api-example");
            copy(block.querySelector("code").textContent, "Example copied");
        }
    };
    function jump() {
        const id = section ? "topic-" + section : "category-" + params.get("category");
        const heading = document.getElementById(id)?.querySelector("h2");
        if (!heading) return;
        heading.tabIndex = -1;
        heading.focus({preventScroll: true});
        heading.scrollIntoView();
    }
    $(".catalog").addEventListener("click", event => {
        const link = event.target.closest(".api-subhead, .api-category, .api-topics a, .section-link");
        if (link && link.hash === location.hash && !event.ctrlKey && !event.metaKey && !event.shiftKey && !event.altKey) {
            event.preventDefault();
            jump();
        }
    });
    const title = display();
    if (section || params.has("category")) jump();
    return title;
}
