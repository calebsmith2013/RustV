// Shared markup for the offline game pack and the interactive manual.
"use strict";
function galleryFilters(projects, selected = "all") {
    const groups = [["all", "All"], ["first", "First sketches"], ["games", "Games"],
        ["art", "Art"], ["music", "Music"]];
    const counts = new Map(groups.map(([id]) => [id, 0]));
    counts.set("all", projects.length);
    for (const {groups: tags, title} of projects) {
        if (!Array.isArray(tags) || !tags.length || new Set(tags).size !== tags.length ||
            !tags.every(tag => tag !== "all" && counts.has(tag))) throw new Error("Invalid gallery group for " + title);
        for (const tag of tags) counts.set(tag, counts.get(tag) + 1);
    }
    if (!counts.get(selected)) selected = "all";
    // CSS filters the links in every edition, including the script-free
    // reading view. Native radio buttons provide arrow-key navigation.
    const filters = groups.filter(([id]) => counts.get(id)).map(([id, title]) =>
        '<label><input type="radio" name="show" value="' + id + '" id="show-' + id + '"' +
        (selected === id ? ' checked' : '') + '><span>' + title + ' <small>' + counts.get(id) +
        '</small></span></label>').join("");
    return '<div class="gallery-filters" role="group" aria-label="Filter projects">' + filters + '</div>';
}
function lanternGallery(lessons, pack = false, selected = "all") {
    const escape = value => value.replace(/&/g, "&amp;").replace(/</g, "&lt;")
        .replace(/>/g, "&gt;").replace(/"/g, "&quot;");
    const games = lessons.filter(item => item.live && item.gallery)
        .sort((a, b) => a.gallery.rank - b.gallery.rank);
    const filters = galleryFilters(games.map(item => item.gallery), selected);
    const link = item => pack ? item.id + ".html" : "#play/" + item.id;
    // Lay out each filter independently. Use rows of two or three so a
    // growing collection doesn't leave a single small preview at the end.
    const featured = (index, count) => count !== 3 &&
        (index < 2 || index >= count - [4, 2, 0][count % 3]);
    const groups = new Map();
    for (const item of games) {
        for (const tag of item.gallery.groups) {
            if (!groups.has(tag)) groups.set(tag, []);
            groups.get(tag).push(item);
        }
    }
    const tile = (item, index) => {
        const {id, gallery: {title, topic, line}} = item;
        if (!/^[a-z0-9_-]+$/.test(id)) throw new Error("Invalid gallery id");
        const tags = item.gallery.groups;
        const label = escape(title);
        const size = featured(index, games.length) ? " featured" : "";
        const wide = tags.filter(tag => {
            const entries = groups.get(tag);
            return featured(entries.indexOf(item), entries.length);
        });
        return '<a href="' + link(item) + '" class="gallery-card' + size + '" data-game="' + id +
            '" data-groups="' + tags.join(" ") + '" data-wide="' + wide.join(" ") + '">' +
            '<div class="game-image"><img src="compiled/scenes/' + id + '.png" alt="" decoding="async">' +
            '<span class="game-go" aria-hidden="true"><svg viewBox="0 0 16 16"><path d="M3 1l12 7-12 7Z"/></svg></span></div>' +
            '<div class="game-about"><h2>' + label + '</h2><span>' + escape(topic) + '</span></div>' +
            '<p>' + escape(line) + '</p></a>';
    };
    return '<section class="game-gallery"><div class="eyebrow"><span class="rule"></span>RustV &amp; LanternEngine</div>' +
        '<h1>Lantern gallery</h1>' +
        (pack ? '<p>Choose a game to play offline. Find its RustV program in the <code>source</code> folder.</p>' :
            '<p>Choose a game to play it beside its RustV source. Edit the code and press <strong>Run</strong> to try your version.</p>') +
        filters + '<div class="game-grid">' + games.map(tile).join("") + '</div></section>';
}
lanternGallery.filters = galleryFilters;
if (typeof module !== "undefined") module.exports = lanternGallery;
