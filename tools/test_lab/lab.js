// SPDX-License-Identifier: GPL-3.0-only
// RustV owns the report, run queue and validation. This file handles browser
// interactions for both the live server and the self-contained HTML export.
document.addEventListener('DOMContentLoaded', () => {
  'use strict';
  const $ = selector => document.querySelector(selector);
  const all = selector => Array.from(document.querySelectorAll(selector));
  const live = !$('#snapshot');
  const selected = new Set();
  const locations = new Map();
  let rows = [], active, group = 'all', generation, revision, timer, fade;
  let busy = live, submitting = false, key, viewId = 0, comparisonId = 0;

  function mode(label) {
    $('#mode').lastChild.textContent = label;
  }
  function warn(message) {
    $('#alert').textContent = message;
    $('#alert').hidden = !message;
  }
  function toast(message) {
    clearTimeout(fade);
    $('#toast').textContent = message;
    $('#toast').hidden = false;
    fade = setTimeout(() => { $('#toast').hidden = true; }, 3200);
  }
  async function copy(command, message = 'Command copied') {
    try {
      await navigator.clipboard.writeText(command);
    } catch {
      const field = document.createElement('textarea');
      field.value = command;
      document.body.append(field);
      field.select();
      const copied = document.execCommand('copy');
      field.remove();
      if (!copied) {
        warn(command);
        return;
      }
    }
    toast(message);
  }
  const failures = () => rows.filter(r => r.box && r.state === 'failed').map(r => r.name);
  function controls() {
    const disabled = busy || submitting || !rows.length;
    $('#refresh').disabled = busy || submitting || !live;
    $('#failed').disabled = disabled || !failures().length;
    $('#start').disabled = disabled;
    $('#verify').disabled = disabled;
    const load = $('#load-run');
    if (load) load.disabled = disabled;
    const stages = $('#stage').value === 'all';
    $('#stage-guide').hidden = !stages;
    const runLabel = selected.size ? 'Run selected (' + selected.size + ')' : 'Run all';
    const scope = selected.size ? 'Run ' + selected.size + (selected.size === 1 ? ' suite' : ' suites') : 'Run all';
    $('#start span').textContent = stages ? scope + ' · 3 stages' : runLabel;
    const opened = $('#history')?.value || '0';
    for (const button of all('#stage-reviews button')) {
      button.disabled = busy || submitting || button.dataset.index === undefined;
      button.setAttribute('aria-pressed', String(button.dataset.index === opened));
    }
    for (const button of all('#detail .launch, #detail .replay, #function-suites .first-replay')) button.disabled = disabled;
  }
  function selection() {
    const visible = rows.filter(r => r.box && !r.row.hidden);
    const checked = visible.filter(r => selected.has(r.name)).length;
    for (const r of rows) if (r.box) r.box.checked = selected.has(r.name);
    $('#select-all').checked = checked > 0 && checked === visible.length;
    $('#select-all').indeterminate = checked > 0 && checked < visible.length;
    $('#select-all').disabled = !visible.length;
    $('#deselect').hidden = !selected.size;
    $('#visible').textContent = $('#suite-count').textContent + ' of ' + rows.length + ' suites' +
      (selected.size ? ' · ' + selected.size + ' selected' : '');
    controls();
  }
  // Moving the existing panel retains open details and selection. Keep
  // every other panel outside document-wide queries, style and layout.
  let inspected;
  function inspect(item, clicked = false) {
    if (item !== inspected) {
      if (inspected) {
        inspected.row.classList.remove('current');
        inspected.nameButton.setAttribute('aria-expanded', 'false');
        inspected.panel.remove();
      }
      inspected = item;
      if (item) {
        item.row.classList.add('current');
        item.nameButton.setAttribute('aria-expanded', 'true');
        for (const button of item.panel.querySelectorAll('.launch, .replay')) {
          button.disabled = busy || submitting;
        }
        item.panel.hidden = false;
        $('#detail').prepend(item.panel);
      }
    }
    $('#no-detail').hidden = Boolean(item);
    $('#detail').scrollTop = 0;
    active = item?.name;
    const replay = $('#copy-preview');
    if (replay) {
      replay.hidden = !item?.box;
      replay.textContent = item?.box ? 'Copy replay for ' + item.name : '';
    }
    if (!item) return;
    // Expand measured functions matching the search. Leave manually
    // opened cases alone when clearing the filter.
    const term = $('#search-box').value.trim().toLowerCase();
    for (const group of item.panel.querySelectorAll('.entries')) {
      let found = $('#status').value === 'case-gaps' && !!group.querySelector('.case-gap');
      for (const chip of group.querySelectorAll('.chips code')) {
        const match = term.length > 1 && chip.textContent.toLowerCase().includes(term);
        chip.classList.toggle('match', match);
        found ||= match;
      }
      if (found && !group.open) {
        group.dataset.auto = 'true';
        group.open = true;
      } else if (!found && group.dataset.auto) {
        delete group.dataset.auto;
        group.open = false;
      }
    }
    if (clicked && matchMedia('(max-width: 840px)').matches) {
      $('#detail').scrollIntoView({block: 'start'});
    } else if (!clicked) {
      const table = $('.scroll');
      const offset = item.row.getBoundingClientRect().top - table.getBoundingClientRect().top;
      if (offset < 40 || offset + item.row.offsetHeight > table.clientHeight) table.scrollTop += offset - 40;
    }
  }
  function filter(next = group) {
    if (!$('#snapshot')) return;
    group = next;
    for (const button of all('[data-group]')) button.setAttribute('aria-pressed', String(button.dataset.group === group));
    const term = $('#search-box').value.trim().toLowerCase();
    const status = $('#status').value;
    for (const r of rows) {
      const match = status === 'all' || status === r.state || status === r.kind ||
        (status === 'gaps' && r.gaps) || (status === 'case-gaps' && r.caseGaps);
      const hide = (group !== 'all' && group !== r.area) || !match || !r.search.includes(term);
      if (r.row.hidden !== hide) r.row.hidden = hide;
    }
    const shown = rows.filter(r => !r.row.hidden);
    prepareCaseReview(shown, status);
    $('#suite-count').textContent = shown.length;
    $('#empty').hidden = shown.length > 0;
    $('.scroll').scrollTop = 0;
    inspect(shown.find(r => r.calls.has(term)) || shown.find(r => r.name === active) ||
            shown.find(r => r.state === 'failed') ||
            shown.find(r => r.state === 'passed') || shown[0]);
    selection();
  }
  function prepareReleaseReview() {
    const actions = $('#release-input-actions');
    if (!actions) return;
    actions.replaceChildren();
    function link(status, label) {
      const button = element('button', 'secondary', label);
      button.type = 'button';
      button.onclick = () => {
        showPane('suites');
        $('#search-box').value = '';
        $('#status').value = status;
        filter('all');
        if (!$('#case-review').hidden) $('#case-next').click();
      };
      actions.append(button);
    }
    if (rows.some(row => row.caseGaps)) link('case-gaps', 'Review missed calls');
    if (rows.some(row => row.kind === 'examples')) link('examples', 'Review fixed examples');
  }
  // Index the cases in the displayed suites, including detached panels.
  // A saved report may contain archived suites that cannot be scheduled.
  function prepareCaseReview(shown, status) {
    const bar = $('#case-review');
    if (!bar) return;
    const fixed = status === 'examples';
    bar.hidden = !shown.length || (!fixed && status !== 'case-gaps');
    if (bar.hidden) {
      bar.querySelector('output').textContent = '';
      for (const button of bar.querySelectorAll('button')) button.onclick = null;
      return;
    }
    const cases = [];
    for (const row of shown) {
      for (const item of row.panel.querySelectorAll(':scope > ul > li')) {
        if (fixed ? !item.hasAttribute('data-fixed') : !item.querySelector('.case-gap')) continue;
        const missed = Array.from(item.querySelectorAll('[data-phase="missed"] .lookup'), b => b.textContent);
        const name = row.name + '/' + item.querySelector('code').textContent;
        cases.push({row, item, line: [name, ...missed].join('\t')});
      }
    }
    if (!cases.length) {
      bar.hidden = true;
      return;
    }
    const total = cases.length;
    const label = fixed ? (total === 1 ? 'fixed example' : 'fixed examples')
                        : (total === 1 ? 'case with missed calls' : 'cases with missed calls');
    const output = bar.querySelector('output');
    const summary = total + ' ' + label;
    output.textContent = summary;
    let position = -1;
    function visit(step) {
      if (position < 0 || cases[position].row.name !== active) {
        const start = cases.findIndex(entry => entry.row.name === active);
        position = step > 0 ? Math.max(0, start) : (Math.max(0, start) + total - 1) % total;
      } else {
        position = (position + step + total) % total;
      }
      const {row, item} = cases[position];
      inspect(row);
      const details = item.querySelector('.entries');
      if (!fixed && details) details.open = true;
      output.textContent = (position + 1) + ' of ' + summary;
      item.tabIndex = -1;
      item.focus({preventScroll: true});
      item.scrollIntoView({block: 'nearest'});
    }
    $('#case-prev').disabled = total === 1;
    $('#case-prev').onclick = () => visit(-1);
    $('#case-next').textContent = total === 1 ? 'View case' : 'Next case';
    $('#case-next').onclick = () => visit(1);
    $('#case-copy').onclick = () => copy(cases.map(entry => entry.line).join('\n'), 'Test list copied');
  }
  // Read only exact, case-sensitive names. Paths can describe private
  // helpers, and a short name can be a prefix of many other operations.
  const lookup = $('#function-tests');
  // Let narrow screens break at name and path boundaries. Keep the
  // original text intact for selection and exact lookups.
  function showName(node, value, path = false) {
    node.replaceChildren();
    for (const part of value.split(path ? /([_/])/ : /([._/])/)) {
      node.append(part);
      if ((!path && part === '.') || part === '_' || part === '/') node.append(document.createElement('wbr'));
    }
  }
  // The RustV view supplies all evidence and statuses. The browser keeps
  // filters, renders just the current page and navigates to existing tests.
  const pageSize = 40;
  let pane = 'suites', directory, moduleName = '', page = 0, matches = [];
  let functionsByKey = new Map(), checksByName = new Map();
  const stateLabel = {passed: 'Passed', failed: 'Failed', partial: 'Partial', pending: 'Not run'};
  const executionLabel = {trial: 'In trials', hit: 'Hit recorded', unknown: 'No hit recorded'};
  const element = (tag, style, label) => {
    const el = document.createElement(tag);
    el.className = style;
    if (label !== undefined) el.textContent = label;
    return el;
  };
  function evidencePill(state, missing, counts) {
    let label = stateLabel[state] || missing;
    if (counts?.cases) label += ' · ' + counts.passed + '/' + counts.cases;
    return element('span', 'index-pill ' + state, label);
  }
  const reviewAreas = {stdlib: 'Standard library', compiler: 'Compiler', kernel: 'Kernels', lantern: 'Lantern'};
  function inArea(item, area) {
    if (area === 'review:all') return !!item.area;
    if (area.startsWith('review:')) return item.area === area.slice(7);
    return area === 'all' || item.api.family === area;
  }
  function safetyMatch(item, state) {
    if (state === 'all') return true;
    if (state === 'listed') return item.checks.cases > 0;
    if (state === 'verified') return item.area && item.review === 'verified';
    if (state === 'unverified') return item.area && item.review !== 'verified';
    if (state === 'fixed') return item.area && item.review === 'fixed';
    if (state === 'generated') return item.area && ['generated', 'verified'].includes(item.review);
    const hitAll = item.checks.cases > 0 && item.check_trials === item.checks.cases;
    if (state === 'complete') return item.safety === 'passed' && hitAll;
    if (state === 'review') return item.safety !== 'passed' || !hitAll;
    if (state === 'hits') return hitAll;
    if (state === 'gaps') return item.check_trials < item.checks.cases;
    return item.safety === state;
  }
  function trialState(check) {
    if (!check.measured) return 'unknown';
    if (!check.sampled.length) return 'none';
    return check.sampled.length === check.names.length ? 'full' : 'partial';
  }
  function planLabel(check) {
    if (check.plan === 'generated') return 'Generated inputs';
    if (check.plan === 'fixed') return 'Fixed example';
    return 'Unknown input type';
  }
  function trialDetail(check, name) {
    if (check.status === 'pending') return 'Not run';
    if (!check.measured) return check.inputs ? 'No trial data' : 'No inputs recorded';
    if (check.sampled.includes(name)) return 'Hit during input trials';
    if (check.observed.includes(name)) return 'Hit only outside input trials';
    return 'No hit in this check';
  }
  function trialCount(measured, hits, total) {
    const note = element('small', 'index-trials', measured ? 'Trial hits · ' + hits + '/' + total : 'No trial data');
    if (measured && hits < total) note.classList.add('incomplete');
    return note;
  }
  function visitSafety(check) {
    const row = rows.find(r => r.name === check.suite);
    if (!row) return;
    lookup.close();
    showPane('suites');
    $('#search-box').value = check.suite;
    $('#status').value = 'all';
    filter('all');
    inspect(row, true);
    const target = Array.from(row.panel.querySelectorAll(':scope > ul > li'))
      .find(item => item.querySelector('code')?.textContent === check.check);
    if (target) {
      target.tabIndex = -1;
      target.focus({preventScroll: true});
      target.scrollIntoView({block: 'center'});
    } else toast('This report predates the selected check.');
  }
  function describeProfile(name) {
    const profile = $('#function-profile');
    profile.replaceChildren();
    const entry = functionsByKey.get(name);
    profile.hidden = !entry;
    if (!entry) return;
    const {api} = entry;
    if (api.signature) {
      const code = element('code', 'signature', api.signature);
      const button = element('button', 'copy-signature', 'Copy signature');
      button.onclick = () => copy(api.signature, 'Signature copied');
      const targets = [api.family, api.targets, api.component].filter(Boolean);
      const platform = element('div', 'platforms', targets.join(' · '));
      platform.append(button);
      profile.append(code, platform);
    }
    if (directory.source === 'stale' || directory.source === 'unknown') {
      profile.append(element('p', 'warning', 'Saved results cannot verify the loaded source.'));
    }
    const safety = checksByName.get(name) || [];
    const group = element('div', 'profile-checks');
    if (!safety.length) group.append(element('span', 'no-check', 'No reviewed safety check for this function.'));
    for (const check of safety) {
      const button = element('button', 'check-link');
      const description = element('span', '', check.title);
      description.append(element('small', 'index-trials', check.category + ' · ' + planLabel(check) + ' · ' + trialDetail(check, name)));
      button.append(evidencePill(check.status), description);
      button.title = check.suite + ' · ' + check.check;
      button.onclick = () => visitSafety(check);
      group.append(button);
    }
    profile.append(group);
  }
  function loadDirectory() {
    const data = $('#index-data');
    directory = data ? JSON.parse(data.textContent) : null;
    functionsByKey.clear();
    checksByName.clear();
    for (const button of all('#lab-nav button')) {
      button.disabled = !directory && button.dataset.pane !== 'suites';
    }
    $('#lab-nav [data-pane="suites"] span').textContent = rows.length;
    if (!directory) return showPane('suites');
    if (pane !== 'suites') $('#index-items').replaceChildren();
    for (const entry of directory.entries) {
      functionsByKey.set(entry.key, entry);
      entry.search = [entry.api.name, entry.key, entry.api.signature, entry.api.module,
        entry.api.family, entry.api.targets, entry.api.component].join(' ').toLowerCase();
    }
    for (const check of directory.checks) {
      check.search = [check.title, check.category, check.suite, check.check, ...check.names].join(' ').toLowerCase();
      for (const name of check.names) {
        if (!checksByName.has(name)) checksByName.set(name, []);
        checksByName.get(name).push(check);
        const item = functionsByKey.get(name);
        if (item) item.search += ' ' + [check.title, check.category, check.suite, check.check].join(' ').toLowerCase();
      }
    }
    $('#lab-nav [data-pane="functions"] span').textContent = directory.entries.length;
    $('#lab-nav [data-pane="safety"] span').textContent = directory.checks.length;
    showPane(pane, true);
  }
  function currentTopic() {
    const value = $('#index-topic').value;
    return pane === 'functions' && value !== 'all' ? value : '';
  }
  function topicCounts(item, topic) {
    return Object.hasOwn(item.topics, topic) ? item.topics[topic] : null;
  }
  function topicMatch(item, topic, state) {
    const counts = topicCounts(item, topic);
    if (state === 'missing') return !counts;
    if (!counts) return false;
    switch (state) {
      case 'generated': return counts.generated > 0;
      case 'examples': return counts.generated === 0;
      case 'hit': return counts.reached > 0;
      case 'gaps': return counts.reached < counts.checks;
      case 'verified': return counts.verified === counts.checks;
      case 'unverified': return counts.verified < counts.checks;
      default: return true;
    }
  }
  function topicDetail(item, topic) {
    const counts = topicCounts(item, topic);
    if (!counts) return 'No review tagged ' + topic;
    const n = counts.checks;
    return topic + ' · ' + n + (n === 1 ? ' check' : ' checks') +
      ' · ' + counts.generated + ' generated · ' + counts.reached + ' hit · ' + counts.verified + ' verified';
  }
  function paintSummary(safety) {
    const d = directory;
    const area = $('#index-group').value;
    const tracked = !safety && area.startsWith('review:');
    const topic = currentTopic();
    const scope = tracked || topic ? d.entries.filter(item =>
      inArea(item, area) && (!moduleName || item.api.module === moduleName)) : [];
    const tiles = topic
      ? [['Functions in scope', scope.length],
         ['Tagged ' + topic, scope.filter(item => topicMatch(item, topic, 'all')).length],
         ['With generated inputs', scope.filter(item => topicMatch(item, topic, 'generated')).length],
         ['All verified', d.source === 'current' ? scope.filter(item => topicMatch(item, topic, 'verified')).length : '—']]
      : tracked
      ? [['Tracked functions', scope.length],
         ['Reviewed functions', scope.filter(item => ['fixed', 'generated', 'verified'].includes(item.review)).length],
         ['All checks use inputs', scope.filter(item => safetyMatch(item, 'generated')).length],
         ['Verified this run', d.source === 'current' ? scope.filter(item => safetyMatch(item, 'verified')).length : '—']]
      : safety
      ? [['Reviewed checks', d.checks.length], ['Passed', d.totals.passed],
         ['Failed', d.totals.failed], ['Not run', d.totals.cases - d.totals.passed - d.totals.failed]]
      : [['Public API calls', d.api_count], ['With direct tests', d.referenced],
         ['Measured hits', d.reached], ['With safety checks', d.protected_calls]];
    $('#index-strip').replaceChildren(...tiles.map(([label, count]) => {
      const tile = element('div', 'index-tile');
      tile.append(element('strong', '', count), element('span', '', label));
      return tile;
    }));
    const messages = [];
    if (!d.complete) messages.push('API tables are incomplete. Some signatures are unavailable.');
    if (d.source === 'stale') messages.push('This report covers another source revision. Rerun the tests for this version.');
    if (d.source === 'unknown') messages.push('The saved run has no matching source identifier.');
    if (d.omitted) messages.push(d.omitted + ' safety entries could not be matched to the loaded tests.');
    $('#index-notice').textContent = messages.join(' ');
    $('#index-notice').hidden = !messages.length;
    $('#index-key').textContent = tracked
      ? 'Totals cover the selected area and module before other filters. Verification requires a passing suite and a measured input hit in every reviewed check for the function.'
      : safety
      ? 'Trial hits count the named functions reached in this check’s input trials. Passing applies only to the tested inputs.'
      : 'Execution includes all tests. Safety trial hits count the reviewed checks that reached this function during input trials. A missing check leaves safety unassessed.';
  }
  function showPane(next, refresh = false) {
    const changed = pane !== next;
    pane = next;
    const suites = pane === 'suites', safety = pane === 'safety';
    document.body.dataset.pane = pane;
    $('#explorer').hidden = suites;
    for (const button of all('#lab-nav [data-pane]')) {
      button.setAttribute('aria-pressed', String(button.dataset.pane === pane));
    }
    $('#view-title').textContent = suites ? 'Test suites' : safety ? 'Safety checks' : 'Function index';
    if (suites || !directory) return;
    $('#function-head').hidden = safety;
    $('#safety-head').hidden = $('#index-plan').hidden = $('#index-trial').hidden = !safety;
    $('#index-safety').hidden = $('#index-execution').hidden = $('#index-group').hidden = safety;
    for (const value of ['partial', 'missing']) $('#index-status option[value="' + value + '"]').hidden = safety;
    $('#groups-title').textContent = safety ? 'Categories' : 'Modules';
    $('#module-search').placeholder = safety ? 'Find category' : 'Find module';
    $('#call-search').placeholder = safety ? 'Search by check, test or function' : 'Search functions, types or targets';
    if (changed || !refresh) {
      $('#call-search').value = $('#module-search').value = moduleName = '';
      for (const select of all('#explorer select')) select.value = 'all';
    }
    const topics = $('#index-topic'), selected = topics.value;
    // Older saved reports may have no per-category data. An empty
    // category cannot stand in for a missing field.
    const categories = directory.entries.every(item => item.topics)
      ? [...new Set(directory.checks.map(item => item.category))].sort() : [];
    topics.replaceChildren(new Option('All review categories', 'all'),
      ...categories.map(topic => new Option(topic, topic)));
    topics.hidden = safety || !categories.length;
    topics.value = categories.includes(selected) ? selected : 'all';
    const group = $('#index-group'), current = group.value;
    const families = [...new Set(directory.entries.map(item => item.api.family))].sort();
    group.replaceChildren(new Option('All SDK areas', 'all'), ...families.map(f => new Option(f, f)));
    const tracked = document.createElement('optgroup');
    tracked.label = 'Review progress';
    for (const [area, name] of Object.entries(reviewAreas)) {
      if (directory.entries.some(item => item.area === area)) tracked.append(new Option('Tracked · ' + name, 'review:' + area));
    }
    if (tracked.children.length) {
      tracked.prepend(new Option('Tracked · All areas', 'review:all'));
      group.append(tracked);
    }
    group.value = Array.from(group.options).some(option => option.value === current) ? current : 'all';
    modules();
    filterIndex();
  }
  function modules() {
    const safety = pane === 'safety', area = $('#index-group').value;
    const terms = $('#module-search').value.trim().toLowerCase();
    const list = safety ? directory.checks : directory.entries.filter(x => inArea(x, area));
    const groups = new Map();
    for (const item of list) {
      const name = safety ? item.category : item.api.module;
      groups.set(name, (groups.get(name) || 0) + 1);
    }
    if (!groups.has(moduleName)) moduleName = '';
    const buttons = [];
    for (const name of ['', ...Array.from(groups.keys()).sort()]) {
      if (name && !name.toLowerCase().includes(terms)) continue;
      const item = element('button', 'module-link', name || (safety ? 'All categories' : 'All modules'));
      item.setAttribute('aria-pressed', String(name === moduleName));
      item.append(element('span', '', name ? groups.get(name) : list.length));
      item.onclick = () => {
        moduleName = name;
        for (const link of buttons) link.setAttribute('aria-pressed', String(link === item));
        filterIndex();
      };
      buttons.push(item);
    }
    $('#module-options').replaceChildren(...buttons);
  }
  function filterIndex() {
    if (!directory || pane === 'suites') return;
    page = 0;
    const safety = pane === 'safety';
    const words = $('#call-search').value.trim().toLowerCase().split(/\s+/);
    const area = $('#index-group').value, result = $('#index-status').value;
    const state = $('#index-safety').value, execution = $('#index-execution').value;
    const source = safety ? directory.checks : directory.entries;
    const topic = currentTopic(), topicState = $('#index-topic-state').value;
    $('#index-topic-state').hidden = !topic;
    const note = $('#topic-note');
    note.hidden = !topic;
    if (topic) note.textContent = 'Counts for ' + topic + ' cover the selected area and module. Each verified check passed and reached the function during input trials. The safety column includes all categories.';
    paintSummary(safety);
    const plan = $('#index-plan').value, trials = $('#index-trial').value;
    matches = source.filter(item => {
      if (moduleName && moduleName !== (safety ? item.category : item.api.module)) return false;
      if (result !== 'all' && result !== (safety ? item.status : item.result)) return false;
      if (!safety && !inArea(item, area)) return false;
      if (!safety && execution !== 'all' && item.execution !== execution) return false;
      if (safety && plan !== 'all' && item.plan !== plan) return false;
      if (safety && trials !== 'all' && trialState(item) !== trials) return false;
      if (!safety && !safetyMatch(item, state)) return false;
      if (topic && !topicMatch(item, topic, topicState)) return false;
      return words.every(word => item.search.includes(word));
    });
    $('#results-title').textContent = moduleName || (safety ? 'All checks' : 'All functions');
    $('#result-total').textContent = matches.length + (matches.length === 1 ? ' entry' : ' entries');
    // Include all pages, deduplicate suites and retain catalog order.
    // Never pass an empty list to the runner, where it means "run all".
    const wanted = new Set(safety ? matches.map(check => check.suite) : matches.flatMap(item => item.suites));
    const names = rows.filter(row => row.box && wanted.has(row.name)).map(row => row.name);
    const label = names.length ? names.length + (names.length === 1 ? ' matching suite' : ' matching suites')
                               : 'No runnable suites';
    $('#index-suites').textContent = label;
    for (const button of all('#index-actions button')) {
      button.disabled = names.length === 0;
      button.onclick = null;
    }
    enableGroup($('#index-actions'), '#select-matches', '#copy-matches', names);
    renderPage();
  }
  function renderPage() {
    const safety = pane === 'safety', start = page * pageSize, end = Math.min(start + pageSize, matches.length);
    const list = $('#index-items');
    const items = matches.slice(start, end).map(item => {
      const wrapper = element('div', 'index-item');
      wrapper.setAttribute('role', 'listitem');
      const line = element('button', 'index-row');
      const first = element('span', 'item-name');
      if (safety) {
        first.append(element('strong', '', item.title), element('small', '', item.suite + ' · ' + item.check + ' · ' + planLabel(item)));
        const result = element('span', 'check-result');
        result.append(evidencePill(item.status), trialCount(item.measured, item.sampled.length, item.names.length));
        line.append(first, element('span', 'category', item.category),
          element('span', 'inputs', item.inputs || '—'), result);
        line.onclick = () => visitSafety(item);
      } else {
        first.append(element('strong', '', item.api.name), element('small', '', item.api.family + ' · ' + item.api.module));
        const topic = currentTopic();
        if (topic) first.append(element('small', 'topic-counts', topicDetail(item, topic)));
        const checks = element('span', 'check-result');
        checks.append(evidencePill(item.safety, 'No check', item.checks));
        if (item.checks.cases) checks.append(trialCount(item.measured_checks, item.check_trials, item.checks.cases));
        line.append(first, evidencePill(item.result, 'No direct test', item.tests),
          element('span', 'execution ' + item.execution, executionLabel[item.execution]), checks);
        line.title = item.api.signature || item.key;
        line.onclick = () => describeFunction(item.key);
      }
      wrapper.append(line);
      return wrapper;
    });
    list.replaceChildren(...items);
    list.scrollTop = 0;
    list.hidden = !matches.length;
    $('#index-empty').hidden = !!matches.length;
    $('#index-prev').disabled = !page;
    $('#index-next').disabled = end >= matches.length;
    $('#index-page').textContent = (matches.length ? start + 1 : 0) + '–' + end + ' of ' + matches.length;
  }
  for (const button of all('#lab-nav button')) {
    button.disabled = true;
    button.onclick = () => { if (pane !== button.dataset.pane) showPane(button.dataset.pane); };
  }
  // The report is replaced when selecting another stage or saved run.
  $('#report').addEventListener('click', event => {
    const button = event.target.closest('[data-area-link]');
    if (!button || !directory) return;
    showPane('functions');
    $('#index-group').value = 'review:' + button.dataset.areaLink;
    $('#index-safety').value = button.dataset.filter;
    modules();
    filterIndex();
    $('#index-group').focus();
  });
  $('#module-search').oninput = modules;
  $('#call-search').oninput = filterIndex;
  $('#index-group').onchange = () => { moduleName = ''; modules(); filterIndex(); };
  $('#index-topic').onchange = () => { $('#index-topic-state').value = 'all'; filterIndex(); };
  for (const id of ['status', 'safety', 'plan', 'trial', 'execution', 'topic-state']) $('#index-' + id).onchange = filterIndex;
  $('#index-clear').onclick = () => { showPane(pane); $('#call-search').focus(); };
  $('#index-prev').onclick = () => { if (page) { page--; renderPage(); } };
  $('#index-next').onclick = () => { if ((page + 1) * pageSize < matches.length) { page++; renderPage(); } };
  document.addEventListener('keydown', event => {
    if (event.key !== '/' || event.altKey || event.metaKey || event.ctrlKey ||
        event.target.closest('input,select,textarea,dialog,[contenteditable]')) return;
    event.preventDefault();
    const field = $(pane === 'suites' ? '#search-box' : '#call-search');
    field.focus();
    field.select();
  });

  function describeFunction(name) {
    describeProfile(name);
    const suites = $('#function-suites');
    suites.replaceChildren();
    const related = [];
    const term = name.toLowerCase();
    let total = 0, trials = 0, unknown = 0, paired = 0, referenced = 0;
    for (const row of rows) {
      if (!row.search.includes(term)) continue;
      const cases = new Map();
      const firstInputs = new Map();
      const sites = new Map();
      for (const site of row.panel.querySelectorAll('.case-site')) {
        if (site.dataset.entry === name) sites.set(site.closest('li'), site.dataset);
      }
      let direct = false;
      for (const button of row.panel.querySelectorAll('.lookup')) {
        if (button.textContent !== name) continue;
        const phase = button.closest('.chips').dataset.phase;
        // Review and gap links do not record executions. The case site
        // still supplies a location for a call with no measured hits.
        if (phase === 'review' || phase === 'missed') continue;
        if (phase === 'direct') direct = true;
        else {
          const entry = button.closest('li');
          cases.set(entry, phase);
          if (phase === 'trial' && button.dataset.firstInput !== undefined) {
            firstInputs.set(entry, button.dataset.firstInput);
          }
        }
      }
      // A source location helps find the test even before execution.
      // Only the independently measured trial phase earns coverage.
      for (const test of sites.keys()) if (!cases.has(test)) cases.set(test, 'unmeasured');
      if (!direct && !cases.size) continue;
      if (row.box) related.push(row.name);
      const block = document.createElement('section');
      const title = document.createElement('button');
      title.className = 'visit';
      showName(title, row.name);
      title.onclick = () => {
        lookup.close();
        showPane('suites');
        $('#search-box').value = name;
        $('#status').value = 'all';
        filter('all');
        inspect(row, true);
        const heading = row.panel.querySelector('h2');
        heading.tabIndex = -1;
        heading.focus();
      };
      const label = document.createElement('span');
      label.textContent = (direct ? 'Direct call' : 'Measured hit') + (row.box ? '' : ' · Archived');
      block.append(title, label);
      if (!cases.size) {
        const note = document.createElement('p');
        note.textContent = 'No test hit recorded in this report.';
        block.append(note);
      } else {
        const list = document.createElement('ul');
        for (const [entry, phase] of cases) {
          const line = document.createElement('li');
          const failed = entry.classList.contains('failed');
          if (failed) line.className = 'failed';
          const test = document.createElement('code');
          showName(test, entry.querySelector('code').textContent);
          const tag = document.createElement('span');
          tag.className = phase;
          tag.textContent = (failed ? 'Failed · ' : '') +
            (phase === 'trial' ? 'Input trials' : phase === 'outside' ? 'Outside trials' :
             phase === 'recorded' ? 'Phase unknown' : 'Source only');
          line.append(test, tag);
          const site = sites.get(entry);
          if (site) {
            const location = document.createElement('small');
            location.className = 'site-location';
            showName(location, row.panel.querySelector('.source').textContent + ':' + site.line +
              (site.helper ? ' · via ' + site.helper : ''), true);
            location.title = 'First source reference in this test or a local helper';
            line.append(location);
            referenced++;
            if (phase === 'trial') paired++;
          }
          const input = firstInputs.get(entry);
          if (input !== undefined) {
            const evidence = document.createElement('div');
            evidence.className = 'first-input';
            const value = document.createElement('code');
            value.textContent = 'First input ' + input;
            evidence.append(value);
            if (row.box) {
              const replay = document.createElement('button');
              replay.type = 'button';
              replay.className = 'first-replay';
              replay.textContent = live ? 'Replay' : 'Copy replay';
              replay.setAttribute('aria-label', replay.textContent + ' ' + input + ' for ' + row.name);
              replay.disabled = live && (busy || submitting);
              replay.onclick = () => {
                lookup.close();
                if (live) run([row.name], input);
                else {
                  try { reproduce(recorded(input, false, [row.name])); }
                  catch (error) { warn(error.message); }
                }
              };
              evidence.append(replay);
            }
            line.append(evidence);
          }
          list.append(line);
          if (phase !== 'unmeasured') total++;
          if (phase === 'trial') trials++;
          if (phase === 'recorded') unknown++;
        }
        block.append(list);
      }
      suites.append(block);
    }
    showName($('#function-name'), name);
    const count = suites.childElementCount;
    // A private function can run both inside the SDK and in a program
    // that links the RustV source directly. Keep the two scopes distinct.
    suites.prepend(...(locations.get(name) || []).map(({row, area}) => {
      const info = row.querySelector('.path-info').cloneNode(true);
      const label = document.createElement('strong');
      label.textContent = area;
      info.querySelector('.path-counts').prepend(label);
      return info;
    }));
    const summary = [count + (count === 1 ? ' suite' : ' suites')];
    if (referenced) summary.push(referenced + (referenced === 1 ? ' test references it' : ' tests reference it'));
    if (!total) summary.push('No recorded test hits');
    else if (!referenced) {
      summary.push(total + (total === 1 ? ' test reached it' : ' tests reached it'));
      if (total > unknown) summary.push(trials + ' during input trials');
    } else if (total > unknown) {
      summary.push(paired + ' matched during trials');
      if (trials > paired) summary.push((trials - paired) + ' other trial hits');
    }
    if (unknown) summary.push(unknown + ' with unknown phase');
    $('#function-summary').textContent = summary.join(' · ');
    $('#function-count').textContent = related.length + (related.length === 1 ? ' runnable suite' : ' runnable suites');
    $('#copy-related').disabled = $('#select-related').disabled = !related.length;
    $('#select-related').onclick = () => {
      for (const suite of related) selected.add(suite);
      selection();
      lookup.close();
      toast('Selection updated');
    };
    $('#copy-related').onclick = () => {
      if (!related.length) return;
      lookup.close();
      try { reproduce(recorded(undefined, false, related)); }
      catch (error) { warn(error.message); }
    };
    lookup.showModal();
    suites.scrollTop = 0;
  }
  function preparePages(container, pages) {
    const page = pages.querySelector('select');
    const [prev, next] = pages.querySelectorAll('button');
    const size = 50;
    let matches = [];
    function display(index) {
      const start = index * size;
      page.selectedIndex = index;
      prev.disabled = index <= 0;
      next.disabled = start + size >= matches.length;
      // The other rows remain searchable and available to the function
      // dialog. Reuse the nodes so expanded details survive a page change.
      container.replaceChildren(...matches.slice(start, start + size).map(entry => entry.row));
      container.scrollTop = 0;
    }
    page.onchange = () => display(page.selectedIndex);
    prev.onclick = () => display(page.selectedIndex - 1);
    next.onclick = () => display(page.selectedIndex + 1);
    return entries => {
      matches = entries;
      pages.hidden = matches.length <= size;
      page.replaceChildren();
      for (let i = 0; i < matches.length; i += size) {
        page.add(new Option((i + 1) + '–' + Math.min(i + size, matches.length)));
      }
      display(0);
    };
  }
  function prepareStageCalls(section, available) {
    const filter = section.querySelector('.source-filter');
    const query = filter.querySelector('input'), clear = filter.querySelector('button');
    const copy = section.querySelector('.copy-calls');
    const list = section.querySelector('.case-group');
    const show = preparePages(list, section.querySelector('.path-pages'));
    const entries = Array.from(list.children, row => {
      const suite = row.querySelector('.visit-case').dataset.suite;
      if (available.has(suite)) {
        for (const replay of row.querySelectorAll('.stage-replay')) {
          replay.hidden = false;
          replay.onclick = () => {
            // This page can show evidence from a different compiler stage.
            // Keep the full unsigned input as a decimal string.
            try { reproduce(recorded(replay.dataset.input, false, [suite], replay.dataset)); }
            catch (error) { warn(error.message); }
          };
        }
      }
      const search = Array.from(row.querySelectorAll('code, span'), item => item.textContent).join(' ').toLowerCase();
      return {row, suite, search};
    });
    function apply() {
      const term = query.value.trim().toLowerCase();
      const matches = term ? entries.filter(entry => entry.search.includes(term)) : entries;
      filter.querySelector('output').textContent = !matches.length ? 'No matching differences' :
        entries.length === 1 ? '1 difference' : matches.length + ' of ' + entries.length + ' differences';
      clear.disabled = !query.value;
      // Use every matching page, deduplicate repeated tests and never
      // produce a command with no suite arguments (the entire catalog).
      const names = Array.from(new Set(matches.map(item => item.suite).filter(name => available.has(name)))).sort();
      copy.hidden = !names.length;
      copy.textContent = 'Copy command for ' + names.length + (names.length === 1 ? ' suite' : ' suites');
      copy.onclick = names.length ? () => copySuites(names) : null;
      show(matches);
    }
    filter.hidden = false;
    query.oninput = apply;
    clear.onclick = () => { query.value = ''; apply(); query.focus(); };
    apply();
  }
  function prepareSources(section) {
    const filter = section.querySelector('.source-filter');
    const query = filter.querySelector('input'), clear = filter.querySelector('button');
    const groups = Array.from(section.querySelectorAll('.source-group'), group => {
      const list = group.querySelector('.chips'), count = group.querySelector('h3 span');
      const show = preparePages(list, group.querySelector('.path-pages'));
      // Keep a shared function and its target names on the same page.
      const entries = Array.from(list.children, row => {
        const keys = Array.from(row.querySelectorAll('.lookup'), node => node.textContent);
        if (row.hasAttribute('aria-label')) keys.push(row.getAttribute('aria-label'));
        return {row, search: keys.join(' ').toLowerCase()};
      });
      return {group, count, show, entries};
    });
    function apply() {
      const term = query.value.trim().toLowerCase();
      let total = 0;
      for (const {group, count, show, entries} of groups) {
        const matches = term ? entries.filter(entry => entry.search.includes(term)) : entries;
        total += matches.length;
        group.hidden = !matches.length;
        count.textContent = term ? matches.length + ' of ' + entries.length : entries.length;
        show(matches);
      }
      clear.disabled = !query.value;
      filter.querySelector('output').textContent = !term ? '' : !total ? 'No matching entries' :
        total === 1 ? '1 matching entry' : total + ' matching entries';
    }
    function reset() {
      query.value = '';
      apply();
    }
    filter.hidden = !groups.length;
    query.oninput = apply;
    clear.onclick = () => { reset(); query.focus(); };
    reset();
    const review = section.id === 'source-coverage' && $('#review-sources');
    if (review) review.onclick = () => {
      reset();
      section.open = true;
      section.querySelector('summary').focus({preventScroll: true});
      section.scrollIntoView({block: 'start'});
    };
  }
  function prepareCoverage(section) {
    const area = section.dataset.area;
    const filters = section.querySelector('.path-filters');
    const query = filters.querySelector('input'), [status, order] = filters.querySelectorAll('select');
    const paths = section.querySelector('.paths'), pages = section.querySelector('.path-pages');
    const show = preparePages(paths, pages);
    const entries = Array.from(paths.children, row => {
      const name = row.dataset.key;
      if (!locations.has(name)) locations.set(name, []);
      locations.get(name).push({row, area});
      return {
        row, name, lines: Number(row.dataset.lines), outcomes: Number(row.dataset.outcomes),
        source: row.querySelector('.path-counts code').textContent.replace(/:\d+$/, ''),
        search: (name + ' ' + row.querySelector('.path-counts code').textContent).toLowerCase()
      };
    });
    const files = section.querySelector('.file-list'), scope = section.querySelector('.file-scope');
    const findFile = files.querySelector('input'), fileRows = files.querySelectorAll('li');
    const actions = scope.querySelector('.review-actions');
    const filePrefix = '#' + section.id.replace(/-coverage$/, '-file-');
    let source;
    findFile.oninput = () => {
      const term = findFile.value.trim().toLowerCase();
      let any = false;
      for (const row of fileRows) {
        row.hidden = !row.querySelector('code').textContent.toLowerCase().includes(term);
        any ||= !row.hidden;
      }
      files.querySelector('.file-empty').hidden = any;
    };
    function related(matches, filtered) {
      // A search or status narrows the current file, including rows
      // outside this page. Cache suite links for successive keystrokes.
      scope.hidden = !source && (!filtered || !matches.length);
      actions.hidden = true;
      for (const button of actions.querySelectorAll('button')) button.onclick = null;
      if (scope.hidden) return;
      const names = new Set(matches.map(entry => entry.name));
      const suites = rows.filter(row => {
        if (!row.box) return false;
        if (!row.related) {
          const sites = row.panel.querySelectorAll('.chips:not([data-phase=review]) .lookup, .case-site');
          row.related = Array.from(new Set(Array.from(sites, node => node.dataset.entry || node.textContent)));
        }
        return row.related.some(name => names.has(name));
      }).map(row => row.name).sort();
      scope.querySelector('.file-name').hidden = !source;
      scope.querySelector('code').textContent = source || '';
      const label = suites.length
        ? suites.length + (suites.length === 1 ? ' related suite' : ' related suites')
        : 'No related suites available';
      scope.querySelector('.file-links').textContent = filtered ? label + ' for filtered functions' : label;
      enableGroup(actions, filePrefix + 'add', filePrefix + 'copy', suites);
    }
    scope.querySelector('.clear-file').onclick = () => {
      source = undefined;
      apply();
      query.focus();
    };
    files.onclick = event => {
      const button = event.target.closest('.visit-file');
      if (!button) return;
      source = button.querySelector('code').textContent;
      files.open = false;
      query.value = '';
      status.value = 'all';
      apply();
      query.focus({preventScroll: true});
      scope.scrollIntoView({block: 'nearest'});
    };
    function apply() {
      const term = query.value.trim().toLowerCase();
      const filter = status.value;
      const matches = entries.filter(({row, search, lines, outcomes, source: file}) => {
        if ((source && source !== file) || !search.includes(term)) return false;
        if (filter === 'outside') return row.hasAttribute('data-outside');
        if (filter === 'trial-gaps') return lines > 0 || outcomes > 0;
        if (filter === 'trial-full') return lines === 0 && outcomes === 0;
        return filter === 'all' || row.dataset.state === filter;
      });
      related(matches, term || filter !== 'all');
      const key = order.value;
      if (key === 'name') matches.sort((a, b) => a.name.localeCompare(b.name));
      if (key === 'lines' || key === 'outcomes') matches.sort((a, b) => b[key] - a[key]);
      section.querySelector('output').textContent = matches.length + ' of ' + entries.length;
      show(matches);
    }
    function reviewTrialGaps() {
      source = undefined;
      files.open = false;
      query.value = '';
      status.value = 'trial-gaps';
      order.value = 'outcomes';
      apply();
      section.open = true;
      const gap = paths.querySelector('.path-info details');
      if (gap) gap.open = true;
      (gap?.querySelector('summary') || status).focus({preventScroll: true});
      section.scrollIntoView({block: 'start'});
    }
    const review = section.querySelector('.review-trial-gaps');
    if (review) review.onclick = reviewTrialGaps;
    if (area === 'Compiler' && $('#review-compiler')) $('#review-compiler').onclick = reviewTrialGaps;
    query.oninput = status.onchange = order.onchange = apply;
    apply();
  }
  // Keep the draw and the value separate. Convert to Number only after
  // bounding the array offset, which is at most 99,999.
  function prepareInputs() {
    const preview = $('#input-preview');
    if (!preview) return;
    const values = preview.dataset.draws?.split(',');
    const first = BigInt(preview.dataset.first);
    const last = first + BigInt(values?.length ?? preview.dataset.sequence) - 1n;
    const edge = $('#preview-edge');
    const index = $('#preview-draw');
    let value;
    function refresh() {
      const boundary = edge?.value;
      const pos = /^[0-9]{1,20}$/.test(index.value) ? BigInt(index.value) : -1n;
      const valid = pos >= first && pos <= last;
      value = boundary || (valid ? (values ? values[Number(pos - first)] : String(pos)) : null);
      index.setAttribute('aria-invalid', String(!value));
      $('#prev-draw').disabled = !!boundary || !valid || pos === first;
      $('#more-draw').disabled = !!boundary || !valid || pos === last;
      $('#preview-value').textContent = value || 'Outside this range';
      $('#preview-note').textContent = value
        ? '0x' + BigInt(value).toString(16).padStart(16, '0')
        : (values ? 'Enter a draw from ' : 'Enter an input from ') + first + ' to ' + last;
      for (const button of preview.querySelectorAll('button.small')) button.disabled = !value;
    }
    if (edge) edge.onchange = refresh;
    index.oninput = () => {
      if (edge) edge.value = '';
      refresh();
    };
    function step(delta) {
      index.value = String(BigInt(index.value) + delta);
      refresh();
    }
    $('#prev-draw').onclick = () => step(-1n);
    $('#more-draw').onclick = () => step(1n);
    $('#copy-value').onclick = () => copy(value, 'Input copied');
    $('#copy-preview').onclick = () => {
      const item = rows.find(row => row.name === active && row.box);
      if (!item || !value) return;
      try { reproduce(recorded(value, false, [item.name])); }
      catch (error) { warn(error.message); }
    };
    $('#load-value').onclick = () => {
      if (!live || !value) return;
      loadSettings('', 1, value);
      $('#input').focus();
    };
    refresh();
  }

  function loadSettings(first, count, replay) {
    const data = $('#snapshot').dataset;
    $('#seed').value = data.seed;
    $('#stage').value = data.stage;
    controls();
    $('#trials').value = count;
    $('#timeout').value = data.timeout;
    $('#from-draw').value = data.fromInput ? '' : first;
    $('#from-input').value = data.fromInput ? first : '';
    $('#input').value = replay;
    $('#measure').checked = data.measure === 'true';
    $('#sdk-coverage').checked = data.sdkCoverage === 'true';
    settings(true);
  }

  function mount(fresh) {
    // A completed job or a history change replaces the report nodes.
    lookup.close();
    $('#function-suites').replaceChildren();
    $('#select-related').onclick = $('#copy-related').onclick = null;
    if (fresh) active = undefined;
    $('#version').textContent = $('#snapshot').dataset.version;
    const stamp = $('time');
    if (stamp && Number.isFinite(Date.parse(stamp.dateTime))) {
      stamp.textContent = new Date(stamp.dateTime).toLocaleString(undefined, {dateStyle: 'medium', timeStyle: 'short'});
    }
    inspected = undefined;
    const panels = Array.from($('#suite-details').content.children);
    rows = all('tbody tr').map(row => {
      const panel = panels[Number(row.dataset.i)];
      const nameButton = row.querySelector('.name');
      nameButton.setAttribute('aria-controls', 'detail');
      nameButton.setAttribute('aria-expanded', 'false');
      if (!live) {
        for (const button of panel.querySelectorAll('.replay')) {
          button.lastChild.textContent = 'Copy replay ' + button.dataset.trial;
        }
      }
      const terms = Array.from(panel.querySelectorAll('code'), code => code.textContent);
      const calls = new Set(Array.from(panel.querySelectorAll(':scope > .chips code'),
                                       code => code.textContent.toLowerCase()));
      return {...row.dataset, row, nameButton, panel, box: row.querySelector('input'),
              calls, gaps: !!panel.querySelector('.call-gap'), caseGaps: !!panel.querySelector('.case-gap'),
              search: [row.dataset.name, ...terms].join(' ').toLowerCase()};
    });
    loadDirectory();
    locations.clear();
    prepareReleaseReview();
    prepareInputs();
    for (const section of all('.by-function')) prepareCoverage(section);
    for (const section of all('#source-coverage, #entry-coverage')) prepareSources(section);
    const available = new Set(rows.filter(r => r.box).map(r => r.name));
    for (const section of all('.stage-calls')) prepareStageCalls(section, available);
    for (const name of selected) if (!available.has(name)) selected.delete(name);
    const baseline = $('#baseline');
    if (baseline) baseline.dataset.shown = baseline.value;
    activateChanges();
    filter();
  }

  function enableGroup(actions, select, copy, names) {
    // An empty selection would run everything. Archived suites can only be reviewed.
    if (!actions || !names.length) return;
    actions.hidden = false;
    actions.querySelector(select).onclick = () => {
      for (const name of names) selected.add(name);
      selection();
      toast('Selection updated');
    };
    actions.querySelector(copy).onclick = () => copySuites(names);
  }

  function copySuites(names) {
    try { reproduce(recorded(undefined, false, names)); }
    catch (error) { warn(error.message); }
  }

  function activateChanges() {
    const available = new Set(rows.filter(r => r.box).map(r => r.name));
    const runnable = selector => Array.from(new Set(all(selector)
      .map(item => item.dataset.suite).filter(name => available.has(name)))).sort();
    for (const batch of all('.batch-time')) {
      const names = Array.from(batch.querySelectorAll('.batch-suite'), button => button.dataset.suite);
      // Replaying a subset would give the group a different workload.
      if (names.every(name => available.has(name))) {
        enableGroup(batch.querySelector('.review-actions'), '.select-related', '.copy-related', names);
      }
    }
    const files = $('#file-edits');
    if (files) {
      const related = new Set();
      for (const row of files.querySelectorAll('li')) {
        const matches = Array.from(row.querySelectorAll('[data-suite]'), chip => chip.dataset.suite)
          .filter(name => available.has(name)).sort();
        for (const name of matches) related.add(name);
        enableGroup(row.querySelector('.review-actions'), '.select-related', '.copy-related', matches);
      }
      enableGroup(files.querySelector(':scope > .review-actions'), '.select-related', '.copy-related',
        Array.from(related).sort());
    }
    const edits = runnable('#catalog-edits li[data-suite]');
    enableGroup($('#catalog-edits .review-actions'), '#select-edits', '#copy-edits', edits);
    const changed = runnable('.comparison .case-group:not(.unchanged) .visit-case');
    const changes = $('.compare-actions');
    if (changes && changed.length) {
      $('#change-count').textContent = changed.length + (changed.length === 1 ?
        ' runnable suite changed' : ' runnable suites changed');
      enableGroup(changes, '#select-changed', '#copy-changed', changed);
    }
  }

  function settings(show) {
    $('#settings-panel').hidden = !show;
    $('#configure').setAttribute('aria-expanded', String(show));
  }
  function check(plan) {
    const unsigned = value => /^[0-9]{1,20}$/.test(value) && BigInt(value) <= 18446744073709551615n;
    if (!unsigned(plan.seed) || (plan.replay !== null && !unsigned(plan.replay))) {
      throw new Error('Seed and replay input must be unsigned 64-bit integers.');
    }
    if (!Number.isInteger(plan.trials) || plan.trials < 1 || plan.trials > 100000 ||
        ![0, 1, 2].includes(plan.stage) ||
        plan.suites.some(name => !/^(stdlib|compiler|language|kernel|lantern)\.[a-z][a-z0-9_]*$/.test(name))) {
      throw new Error('Invalid settings for the selected suites.');
    }
    if (!Number.isInteger(plan.timeout) || plan.timeout < 1 || plan.timeout > 3600) {
      throw new Error('Choose 1 to 3,600 seconds per batch.');
    }
    if (plan.from_input != null) {
      if (plan.from_draw != null || plan.replay !== null) {
        throw new Error('Use only one of First input, First draw or Replay input.');
      }
      if (!unsigned(plan.from_input) || BigInt(plan.from_input) + BigInt(plan.trials - 1) > 18446744073709551615n) {
        throw new Error('First and last input must be unsigned 64-bit integers.');
      }
    }
    if (plan.from_draw != null) {
      if (plan.replay !== null) throw new Error('Clear either First draw or Replay input.');
      if (!unsigned(plan.from_draw) || BigInt(plan.from_draw) + BigInt(plan.trials - 1) > 18446744073709551615n) {
        throw new Error('First and last draw must be unsigned 64-bit integers.');
      }
    }
    return plan;
  }
  function configuration(suites) {
    const stage = $('#stage').value;
    const plan = {suites, seed: $('#seed').value, stage: stage === 'all' ? 0 : Number(stage),
      timeout: Number($('#timeout').value), trials: Number($('#trials').value), replay: $('#input').value || null, measure: $('#measure').checked};
    if (stage === 'all') plan.all_stages = true;
    if ($('#sdk-coverage').checked) plan.sdk_coverage = plan.measure = true;
    if ($('#from-draw').value) plan.from_draw = $('#from-draw').value;
    if ($('#from-input').value) plan.from_input = $('#from-input').value;
    if (plan.trials > 10000 || plan.trials < 1 || !Number.isInteger(plan.trials)) {
      throw new Error('Choose 1 to 10,000 trials.');
    }
    return check(plan);
  }
  function recorded(trial, full = false, suites = [active], data = $('#snapshot').dataset) {
    return check({suites: full ? [] : suites, require_all: full, seed: data.seed, stage: Number(data.stage),
      ...(data.sdkCoverage === 'true' ? {sdk_coverage: true} : {}),
      ...(trial === undefined && data.fromDraw ? {from_draw: data.fromDraw} : {}),
      ...(trial === undefined && data.fromInput ? {from_input: data.fromInput} : {}),
      timeout: Number(data.timeout), trials: Number(data.trials), replay: trial ?? (data.replay || null), measure: data.measure === 'true'});
  }
  function displayedRun() {
    if ($('#copy-check')) return recorded(undefined, true);
    const names = $('#copy-run')?.dataset.suites;
    // No suite arguments would run the entire catalog.
    if (!names) throw new Error('No recorded suites to load.');
    return recorded(undefined, false, names.split(' '));
  }
  function loadRun() {
    if (!live || busy || submitting) return;
    const plan = displayedRun();
    if (plan.trials > 10000) throw new Error('Use the copied command for more than 10,000 trials.');
    if (!plan.require_all) {
      const current = new Set(rows.filter(r => r.box).map(r => r.name));
      if (!plan.suites.every(name => current.has(name))) throw new Error('Some suites are no longer available.');
      selected.clear();
      for (const name of plan.suites) selected.add(name);
      selection();
    }
    loadSettings(plan.from_input ?? plan.from_draw ?? '', plan.trials, plan.replay ?? '');
    $('#stage').focus();
    toast(plan.require_all ? 'Settings loaded. Choose Run full check when ready.' : 'Selection and settings loaded');
  }
  function reproduce(plan) {
    return copy(['python3 tools/contracts.py', ...plan.suites, '--stage', plan.stage, '--seed', plan.seed,
      '--timeout', plan.timeout,
      ...(plan.require_all ? ['--require-all'] : []),
      ...(plan.sdk_coverage ? ['--sdk-coverage'] : plan.measure && !plan.require_all ? ['--measure-stdlib'] : []),
      ...(plan.from_draw == null ? [] : ['--from-draw', plan.from_draw]),
      ...(plan.from_input == null ? [] : ['--from-input', plan.from_input]),
      ...(plan.replay === null ? ['--cases', plan.trials] : ['--replay', plan.replay])].join(' '));
  }

  async function request(endpoint, plan) {
    const headers = {'X-RustV-Session': key};
    const init = {headers, cache: 'no-store', redirect: 'error'};
    if (plan) {
      init.method = 'POST';
      headers['Content-Type'] = 'application/json';
      init.body = JSON.stringify(plan);
    }
    const response = await fetch(endpoint, init);
    if (!response.ok) throw new Error(await response.text());
    return response;
  }
  async function view(index, fresh = false) {
    const id = ++viewId;
    const html = await (await request('/view?' + index)).text();
    if (id !== viewId) return;
    $('#report').innerHTML = html;
    mount(fresh);
  }
  async function saveDownload(button) {
    const {generation: version, index} = $('#downloads').dataset;
    const stage = $('#snapshot').dataset.stage;
    const format = button.dataset.format;
    // Save the comparison on screen, even if the selector is waiting
    // for a new one. Keep the server's encoded numbers intact.
    const baseline = $('#baseline')?.dataset.shown;
    const selection = [version, index];
    if (format === 'html' && baseline) selection.push(baseline);
    button.disabled = true;
    button.setAttribute('aria-busy', 'true');
    try {
      const response = await request('/report.' + format + '?' + selection.join('.'));
      const url = URL.createObjectURL(await response.blob());
      const link = document.createElement('a');
      link.download = 'rustv-stage-' + stage + '-run-' + version + '-' + index + '.' + format;
      link.href = url;
      document.body.append(link);
      try {
        link.click();
      } finally {
        link.remove();
        setTimeout(() => URL.revokeObjectURL(url), 30000);
      }
    } catch (error) {
      if (button.isConnected) warn(error.message);
    } finally {
      button.disabled = false;
      button.removeAttribute('aria-busy');
    }
  }
  async function compareWith(field) {
    const value = field.value, panel = $('#changes');
    const {generation: version, index} = field.dataset;
    const stamp = ++comparisonId;
    field.setAttribute('aria-busy', 'true');
    const current = () => stamp === comparisonId && field.isConnected;
    try {
      const path = '/compare?' + [version, index, value].join('.');
      const html = value === '' ? '' : await (await request(path)).text();
      if (!current()) return;
      panel.innerHTML = html;
      field.dataset.shown = value;
      activateChanges();
      const details = panel.querySelector('.comparison');
      if (details) details.open = true;
    } catch (error) {
      if (current()) {
        field.value = field.dataset.shown;
        warn(error.message);
      }
    } finally {
      if (current()) field.removeAttribute('aria-busy');
    }
  }
  function duration(seconds) {
    return Math.floor(seconds / 60) + 'm ' + String(seconds % 60).padStart(2, '0') + 's';
  }
  const batchToggle = $('#batch-toggle'), batchList = $('#batch-list');
  batchToggle.addEventListener('click', () => {
    batchList.hidden = !batchList.hidden;
    batchToggle.setAttribute('aria-expanded', String(!batchList.hidden));
  });
  function stageReviews(pulse) {
    const reports = pulse.stages || [];
    const active = pulse.active_stage;
    const section = $('#stage-reviews');
    section.hidden = active == null && reports.length === 0;
    all('#stage-reviews button').forEach((button, i) => {
      const report = reports[i];
      delete button.dataset.index;
      let state = 'waiting', label = 'Waiting';
      if (report) {
        button.dataset.index = String(reports.length - 1 - i);
        state = report.failed ? 'failed' : report.gaps ? 'gaps' : 'passed';
        label = report.passed + '/' + report.total +
          (report.failed ? ' · Failed' : report.gaps ? ' · Coverage gaps' : ' passed');
      } else if (active === i) {
        state = 'running';
        label = 'Running';
      } else if (active == null) {
        label = i === reports.length ? 'Stopped' : 'Skipped';
      }
      button.dataset.outcome = state;
      const note = button.querySelector('span');
      if (note.textContent !== label) note.textContent = label;
    });
  }
  function progress(pulse) {
    stageReviews(pulse);
    $('#progress').hidden = !pulse.running;
    if (!pulse.running) {
      batchToggle.setAttribute('aria-expanded', 'false');
      batchList.hidden = true;
      return;
    }
    $('#completion').max = pulse.total;
    $('#completion').value = pulse.completed;
    const prefix = pulse.active_stage == null ? '' : 'Stage ' + pulse.active_stage + ' · ';
    const heading = prefix + pulse.completed + ' of ' + pulse.total +
      (pulse.total === 1 ? ' suite complete' : ' suites complete');
    if ($('#running').textContent !== heading) $('#running').textContent = heading;
    $('#run-failed').hidden = !pulse.failed;
    $('#run-failed').textContent = pulse.failed + ' failed';
    $('#elapsed').textContent = duration(pulse.elapsed) + ' elapsed';
    const names = pulse.batch;
    const key = names.join(' ');
    if (batchList.dataset.names !== key) {
      batchList.dataset.names = key;
      batchList.replaceChildren(...names.map(name => {
        const item = document.createElement('li');
        item.textContent = name;
        return item;
      }));
    }
    batchToggle.hidden = names.length < 2;
    batchList.hidden = batchToggle.hidden || batchToggle.getAttribute('aria-expanded') !== 'true';
    batchToggle.textContent = 'Current batch · ' + names.length + ' suites';
    $('#batch-time').textContent = names.length
      ? (names.length === 1 ? names[0] + ' · ' : '') + duration(pulse.batch_seconds) +
        ' in batch · ' + pulse.timeout + 's limit'
      : pulse.completed ? 'Reviewing results' : 'Preparing tests and SDK';
  }
  async function refreshView(error) {
    // Refreshing the catalog doesn't move run history. Keep the open
    // report, comparison, filters and any selections still available.
    const index = $('#history')?.value || '0';
    const prior = $('#baseline')?.value;
    const before = selected.size;
    await view(index);
    const baseline = $('#baseline');
    if (prior !== undefined && baseline?.dataset.index === index && prior !== baseline.value) {
      baseline.value = prior;
      await compareWith(baseline);
    }
    if (error) {
      warn(error);
    } else {
      const dropped = before - selected.size;
      if (dropped > 0) warn(dropped + ' unavailable ' + (dropped === 1 ? 'suite was' : 'suites were') + ' removed from the selection.');
      toast('Suites refreshed');
    }
  }

  async function poll() {
    clearTimeout(timer);
    try {
      const pulse = await (await request('/state')).json();
      busy = pulse.running || pulse.refreshing;
      $('#refresh').setAttribute('aria-busy', String(pulse.refreshing));
      mode(pulse.refreshing ? 'Refreshing suites' : 'Local runner');
      progress(pulse);
      if (generation !== pulse.generation) {
        await view(0, true);
        generation = pulse.generation;
        revision = pulse.revision;
        warn(pulse.error);
      } else if (revision !== pulse.revision) {
        warn('');
        await refreshView(pulse.error);
        revision = pulse.revision;
      }
    } catch (error) {
      busy = true;
      mode('Disconnected');
      $('#progress').hidden = true;
      warn(error.message);
      generation = undefined;
    }
    controls();
    timer = setTimeout(poll, busy && generation !== undefined ? 800 : 4000);
  }
  async function run(suites, replay, full = false) {
    if (busy || submitting || !live) return;
    try {
      submitting = true;
      controls();
      const plan = replay === undefined ? configuration(suites) : recorded(replay, false, suites);
      if (replay !== undefined) plan.trials = 1;
      if (full) {
        plan.measure = true;
        plan.require_all = true;
      }
      warn('');
      await request('/run', plan);
      busy = true;
      settings(false);
      await poll();
      if (!$('#progress').hidden) $('#progress').scrollIntoView({block: 'nearest'});
    } catch (error) {
      if (replay === undefined) settings(true);
      warn(error.message);
    } finally {
      submitting = false;
      controls();
    }
  }

  $('#refresh').onclick = async () => {
    if (!live || busy || submitting) return;
    submitting = true;
    controls();
    try {
      warn('');
      await request('/refresh', {generation, revision});
      busy = true;
      await poll();
    } catch (error) {
      warn(error.message);
    } finally {
      submitting = false;
      controls();
    }
  };
  $('#guide').onclick = () => $('#help').showModal();
  $('#configure').onclick = () => settings($('#settings-panel').hidden);
  $('#sdk-coverage').onchange = () => {
    if ($('#sdk-coverage').checked) $('#measure').checked = true;
  };
  $('#measure').onchange = () => {
    if (!$('#measure').checked) $('#sdk-coverage').checked = false;
  };
  $('#open-live').onclick = () => copy('make test-lab');
  $('#stage').onchange = controls;
  $('#stage-reviews').onclick = event => {
    const button = event.target.closest('button[data-index]');
    if (button && !button.disabled) view(button.dataset.index, true).catch(error => warn(error.message));
  };
  $('#start').onclick = () => run(Array.from(selected));
  $('#failed').onclick = () => run(failures());
  $('#verify').onclick = () => run([], undefined, true);
  const compactSearch = window.matchMedia('(max-width: 480px)');
  const searchHint = $('#search-box').placeholder;
  function sizeSearchHint() {
    $('#search-box').placeholder = compactSearch.matches ? 'Search' : searchHint;
  }
  compactSearch.addEventListener('change', sizeSearchHint);
  sizeSearchHint();
  $('#search-box').oninput = () => filter();
  $('#status').onchange = () => filter();
  for (const button of all('[data-group]')) button.onclick = () => filter(button.dataset.group);
  $('#report').addEventListener('change', event => {
    const field = event.target;
    if (field.id === 'baseline') {
      compareWith(field);
      return;
    }
    if (field.id === 'history') {
      view(field.value, true).catch(error => warn(error.message));
      return;
    }
    if (field.type !== 'checkbox') return;
    for (const r of rows) {
      if (r.box && (r.box === field || (field.id === 'select-all' && !r.row.hidden))) {
        if (field.checked) selected.add(r.name);
        else selected.delete(r.name);
      }
    }
    selection();
  });
  $('#report').addEventListener('click', event => {
    const target = event.target;
    const file = target.closest('#downloads button');
    if (file) return saveDownload(file);
    const chip = target.closest('.lookup');
    if (chip) return describeFunction(chip.textContent);
    const timed = target.closest('.batch-suite');
    if (timed) {
      const item = rows.find(row => row.name === timed.dataset.suite);
      if (!item) return;
      showPane('suites');
      $('#search-box').value = '';
      $('#status').value = 'all';
      active = item.name;
      filter('all');
      item.nameButton.focus({preventScroll: true});
      item.row.scrollIntoView({block: 'center'});
      return;
    }
    const change = target.closest('.visit-case');
    if (change) {
      const item = rows.find(r => r.name === change.dataset.suite);
      if (!item) return;
      const test = item.panel.querySelectorAll(':scope > ul > li')[Number(change.dataset.testIndex)];
      if (!test) return;
      $('#search-box').value = '';
      $('#status').value = 'all';
      active = item.name;
      filter('all');
      test.tabIndex = -1;
      test.focus({preventScroll: true});
      test.scrollIntoView({block: 'center'});
      return;
    }
    const row = target.closest('tbody tr');
    if (row && !target.closest('input')) inspect(rows[Number(row.dataset.i)], true);
    if (target.closest('#clear')) {
      $('#search-box').value = '';
      $('#status').value = 'all';
      filter('all');
    }
    if (target.closest('#deselect')) {
      selected.clear();
      selection();
    }
    const next = target.closest('#next-draws');
    if (next && live) {
      loadSettings(next.dataset.first, next.dataset.count, '');
      $($('#snapshot').dataset.fromInput ? '#from-input' : '#from-draw').focus();
      return;
    }
    const winhttp = target.closest('[data-winhttp]');
    if (winhttp) return copy(winhttp.dataset.winhttp);
    if (target.closest('.launch')) run([active]);
    const replay = target.closest('.replay');
    try {
      if (target.closest('#load-run')) loadRun();
      if (target.closest('#copy-check, #copy-run')) reproduce(displayedRun());
      if (target.closest('.copy')) reproduce(recorded());
      if (replay && live) run([active], replay.dataset.trial);
      if (replay && !live) reproduce(recorded(replay.dataset.trial));
    } catch (error) {
      warn(error.message);
    }
  });
  if (live) {
    controls();
    key = location.hash.slice(1);
    try {
      if (key) sessionStorage.setItem('rustv.session', key);
      else key = sessionStorage.getItem('rustv.session');
    } catch { /* Session storage may be disabled. */ }
    if (location.hash) history.replaceState(null, '', location.pathname);
    if (/^[0-9a-f]{64}$/.test(key)) poll();
    else {
      mode('Disconnected');
      warn('Open the full session link from your terminal.');
    }
  } else {
    document.body.classList.add('offline');
    mount(true);
    mode(directory?.source === 'unrun' ? 'Test catalog' : 'Saved report');
  }
});
