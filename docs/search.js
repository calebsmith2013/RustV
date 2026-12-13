"use strict";

// Index the same local data as the reader. A result always points to a
// specific heading, call, example or file, including in an unpacked ZIP.
function searchEntries() {
    const list = [];
    const add = (group, name, category, text, href, extra = "", call) => {
        text = text.trim().replace(/\s+/g, " ");
        const title = name.toLowerCase();
        const search = [title, category, text, extra].join(" ").toLowerCase();
        list.push({group, name, title, category, text, href, search, call});
    };
    for (const [key, page] of Object.entries(MANUAL.pages)) {
        for (const [i, section] of page.sections.entries()) {
            const type = key === "api-types" && page.headings[i].depth === 3;
            add(type ? "Types" : "Guides", section.title, type ? "Type" : i ? page.label : "Guide",
                section.text, "#guide/" + key + "/" + section.anchor, i ? "" : page.label);
        }
    }
    for (const [module, guide] of Object.entries(MANUAL.apiGuides)) {
        add("Guides", module, "Module guide", guide.title, "#api/" + module, apiText(guide.intro));
    }
    for (const call of apiIndex().calls.values()) {
        const {entry, topic, description} = call;
        add("API", entry.name, "API", signature(entry) + " " + description, "#api/" + entry.name,
            [entry.statement, apiPlatform(entry), topic.title].join(" "), call);
    }
    list.push(...apiIndex().programs);
    add("Examples", "Lantern gallery", "Gallery", "Play a game and explore its RustV source.", "#gallery");
    for (const path of Object.keys(MANUAL.sources)) {
        add("Source", path.split("/").pop(), "Source", path, "#source/" + path);
    }
    return list;
}

function search() {
    const modal = $("#search-dialog"), query = $("#query"), results = $("#results");
    const scopes = ["All", "Guides", "API", "Types", "Examples", "Source"];
    const filters = $("#search-scopes"), empty = $("#no-results");
    const previous = $("#search-previous"), next = $("#search-next");
    const size = 20;
    let list, matches, terms, scope, index, start;
    filters.innerHTML = scopes.map(name => '<button type="button" data-scope="' + name + '">' +
        name + '<span></span></button>').join("");

    function select(at) {
        const options = results.children;
        for (const [i, link] of Array.from(options).entries()) {
            const active = start + i === at;
            link.classList.toggle("selected", active);
            link.setAttribute("aria-selected", String(active));
        }
        index = at;
        const current = options[index - start];
        if (current) {
            query.setAttribute("aria-activedescendant", current.id);
            current.scrollIntoView({block: "nearest"});
        } else query.removeAttribute("aria-activedescendant");
    }

    function snippet(text) {
        // Center the excerpt on the most specific term. Trim partial words
        // at both edges unless that would cut out the match itself.
        const lower = text.toLowerCase();
        const term = terms.find(part => lower.includes(part));
        const at = term ? lower.indexOf(term) : 0;
        let from = Math.max(0, at - 32);
        if (from && text[from - 1] !== " ") {
            const space = text.indexOf(" ", from);
            if (space >= 0 && space < at) from = space + 1;
        }
        let end = Math.min(text.length, from + 125);
        if (end < text.length) {
            const space = text.lastIndexOf(" ", end);
            if (space >= Math.max(end - 25, at + (term?.length || 0))) end = space;
        }
        // Treat punctuation in pasted signatures literally. Mark the first
        // occurrence of each word without ever searching inside HTML tags.
        const hits = terms.map(part => ({start: lower.indexOf(part, from), length: part.length}))
            .filter(hit => hit.start >= from && hit.start < end)
            .sort((a, b) => a.start - b.start || b.length - a.length);
        let output = from ? "…" : "", cursor = from;
        for (const hit of hits) {
            if (hit.start < cursor) continue;
            output += html(text.slice(cursor, hit.start));
            cursor = Math.min(end, hit.start + hit.length);
            output += "<mark>" + html(text.slice(hit.start, cursor)) + "</mark>";
        }
        return output + html(text.slice(cursor, end).trimEnd()) + (end < text.length ? "…" : "");
    }

    function show(at) {
        start = Math.floor(at / size) * size;
        const end = Math.min(start + size, matches.length);
        results.innerHTML = matches.slice(start, end).map((item, i) =>
            '<a id="result-' + (start + i) + '" role="option" tabindex="-1" href="' + html(item.href) +
            '" aria-posinset="' + (start + i + 1) + '" aria-setsize="' + matches.length + '">' +
            '<span><span class="result-title">' + html(item.name) + '</span>' +
            (query.value.trim() && item.text ? '<span class="excerpt">' + snippet(item.text) + '</span>' : "") +
            '</span><small>' + html(item.category) + '</small></a>').join("");
        results.scrollTop = 0;
        previous.hidden = next.hidden = matches.length <= size;
        previous.disabled = !start;
        next.disabled = end === matches.length;
        $("#search-count").textContent = matches.length > size ?
            (start + 1) + "–" + end + " of " + matches.length :
            matches.length === 1 ? "1 result" : matches.length + " results";
        select(at);
    }

    function update() {
        const value = query.value.trim();
        const exact = value.replace(/\(\)$/, "");
        const parsed = apiQuery(value);
        const phrase = parsed.terms.join(" ");
        terms = parsed.terms.sort((a, b) => b.length - a.length);
        const word = wholeWord(phrase);
        const words = terms.map(wholeWord);
        // An API name or a pasted signature is an explicit destination.
        // For short words prefer "tar archives" to a substring of "start".
        function rank(item) {
            if (!phrase) return 0;
            const title = item.title;
            if (item.name === exact) return item.call && value.endsWith("()") ? -2 : -1;
            if (title === phrase) return 0;
            if (item.call && (title.endsWith("." + phrase) || phrase.startsWith(title + "("))) return 1;
            if (item.call && namesOperation(title, terms)) return 2;
            if (word?.test(title) || terms.length > 1 && terms.every(term => title.includes(term))) return 2;
            if (title.startsWith(phrase) || item.call && title.includes("." + phrase)) return 3;
            if (words.every(pattern => pattern?.test(item.search))) {
                if (item.category === "Module guide") return 4;
                return item.call ? 5 : 6;
            }
            if (title.includes(phrase)) return 7;
            return item.search.includes(phrase) ? 8 : 9;
        }
        const ranked = [], destinations = new Set();
        const counts = new Map(scopes.map(name => [name, 0]));
        for (const item of list) {
            if (parsed.uses.length) {
                if (!item.uses || !parsed.matchesProgram(item)) continue;
            } else if (parsed.filters.length && (!item.call || !parsed.matches(item.call))) continue;
            if (!terms.every(term => item.search.includes(term))) continue;
            destinations.add(item.href);
            counts.set(item.group, counts.get(item.group) + 1);
            if (scope !== "All" && scope !== item.group) continue;
            ranked.push({item, rank: rank(item)});
        }
        const total = destinations.size;
        counts.set("All", total);
        for (const btn of filters.children) {
            const name = btn.dataset.scope;
            btn.setAttribute("aria-pressed", String(scope === name));
            btn.querySelector("span").textContent = value ? counts.get(name) : "";
        }
        matches = ranked.sort((a, b) => a.rank - b.rank).map(match => match.item);
        // A runnable chapter section belongs to Guides and Examples. Keep
        // the best match for its link in All, and list it in either scope.
        if (scope === "All") matches = matches.filter(item => destinations.delete(item.href));
        if (!value && scope === "All") matches = list.filter(item => item.category === "Guide").slice(0, 8);
        empty.hidden = !!matches.length;
        if (!matches.length) {
            const choices = !total && filterChoices(value);
            const suggestion = !total && !choices && apiSuggestion(value);
            empty.innerHTML = total ? 'No matches in ' + scope + '. <button type="button">Show all ' +
                total + (total === 1 ? ' match' : ' matches') + '</button>' :
                choices ? choices :
                suggestion ? 'Did you mean <button type="button" id="search-suggest">' + html(suggestion) + '</button>?' :
                'No matches. Try a shorter name or search for <button type="button">archive.create</button>.';
            empty.onclick = event => {
                const button = event.target.closest("button");
                if (!button) return;
                if (!total) query.value = button.dataset.complete || suggestion || "archive.create";
                changeScope("All");
            };
        }
        show(0);
    }

    function changeScope(name) {
        scope = name;
        update();
        query.focus();
    }

    function open() {
        if (modal.open) { query.focus(); query.select(); return; }
        if (document.querySelector("dialog[open]")) return;
        menu(false);
        list ??= searchEntries();
        query.value = "";
        modal.showModal();
        changeScope("All");
    }
    filters.onclick = event => {
        const button = event.target.closest("button");
        if (button) changeScope(button.dataset.scope);
    };
    previous.onclick = () => { show(start - size); query.focus(); };
    next.onclick = () => { show(start + size); query.focus(); };
    $("#search-open").onclick = open;
    $("#search-close").onclick = () => modal.close();
    modal.onclick = event => {
        if (event.target === modal || event.target.closest("a")) modal.close();
    };
    query.oninput = update;
    query.onkeydown = event => {
        if (event.isComposing) return;
        if (event.key === "Escape") {
            event.preventDefault();
            modal.close();
        }
        if (!matches.length) return chooseCompletion(event, empty);
        if (event.key === "Enter") {
            event.preventDefault();
            results.children[index - start].click();
        }
        if (["ArrowDown", "ArrowUp"].includes(event.key)) {
            event.preventDefault();
            const at = (index + matches.length + (event.key === "ArrowDown" ? 1 : -1)) % matches.length;
            if (at < start || at >= start + size) show(at);
            else select(at);
        }
    };
    document.addEventListener("keydown", event => {
        if (event.key === "Escape") menu(false);
        if (event.defaultPrevented || event.isComposing || event.altKey) return;
        if (event.ctrlKey || event.metaKey ? event.key.toLowerCase() === "k" :
            event.key === "/" && !event.target.closest("input, textarea, select, [contenteditable], dialog, #picture")) {
            event.preventDefault();
            open();
        }
    });
}
