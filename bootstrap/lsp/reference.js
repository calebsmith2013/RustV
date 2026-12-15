// SPDX-License-Identifier: GPL-3.0-only
// All names, links and descriptions are already present in the document.
(() => {
    const search = document.getElementById('rv-search');
    const input = search.querySelector('input');
    const count = document.getElementById('rv-count');
    const menu = document.querySelector('aside details');
    const narrow = matchMedia('(max-width: 48rem)');
    menu.open = !narrow.matches;
    narrow.addEventListener('change', () => { menu.open = !narrow.matches; });
    const rows = Array.from(document.querySelectorAll('nav a'), link => {
        const item = document.getElementById(link.hash.slice(1));
        return { item, link, text: (item.id + ' ' + item.textContent).toLowerCase() };
    });
    const groups = Array.from(document.querySelectorAll('nav div, main section'));
    function filter() {
        const terms = input.value.toLowerCase().split(/\s+/).filter(Boolean);
        let total = 0;
        for (const { item, link, text } of rows) {
            const found = terms.every(term => text.includes(term));
            link.hidden = item.hidden = !found;
            if (found) total++;
        }
        for (const group of groups) {
            group.hidden = !group.querySelector('article:not([hidden]), nav a:not([hidden])');
        }
        count.textContent = total + (total === 1 ? ' declaration' : ' declarations');
        document.getElementById('rv-empty').hidden = total !== 0;
    }
    function select() {
        const id = location.hash.slice(1);
        const target = document.getElementById(id);
        if (target?.hidden) {
            clear();
            target.scrollIntoView();
        }
        for (const { link, item } of rows) {
            if (item.id === id) link.setAttribute('aria-current', 'location');
            else link.removeAttribute('aria-current');
        }
    }
    function clear() {
        input.value = '';
        filter();
    }
    search.hidden = false;
    input.addEventListener('input', filter);
    document.addEventListener('keydown', event => {
        if (event.ctrlKey || event.metaKey || event.altKey) return;
        if (event.key === '/' && document.activeElement !== input) {
            event.preventDefault();
            input.select();
        } else if (event.key === 'Escape' && document.activeElement === input) {
            clear();
            input.blur();
        }
    });
    search.addEventListener('submit', event => {
        event.preventDefault();
        const first = rows.find(r => !r.item.hidden);
        if (first) {
            input.blur();
            first.link.click();
        }
    });
    document.addEventListener('click', event => {
        const link = event.target.closest('a[href^="#"]');
        if (!link) return;
        if (narrow.matches && link.closest('aside')) menu.open = false;
        if (document.getElementById(link.hash.slice(1))?.hidden) clear();
    });
    window.addEventListener('hashchange', select);
    select();
})();
