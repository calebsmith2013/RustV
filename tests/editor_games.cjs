// SPDX-License-Identifier: GPL-3.0-only
// Drive the extension's prompts with the offline compiler used by the manual.
'use strict';
const assert = require('node:assert/strict');
const {execFileSync} = require('node:child_process');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const createGame = require('../.vscode/extensions/rustv/new-game');
const root = path.resolve(__dirname, '..');
const driver = path.resolve(process.argv[2] || path.join(root, 'build/rustv1'));
const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'RustV games '));
const Uri = {file: fsPath => ({scheme: 'file', fsPath})};
const folder = {uri: Uri.file(dir)};
const workspace = {
    isTrusted: true,
    workspaceFolders: [folder],
    getConfiguration: () => ({get: key => key === 'server.path' ? driver : undefined}),
};
const opened = [], played = [], warnings = [];
let game, name, preview;
const window = {
    showWarningMessage(message) { warnings.push(message); },
    showWorkspaceFolderPick() { return folder; },
    showQuickPick(rows) {
        assert.equal(new Set(rows.map(row => row.name)).size, rows.length);
        assert.ok(rows.some(row => row.name === 'glow' && !row.demo && row.detail.includes('1 sample test')));
        assert.ok(rows.some(row => row.name === 'pearlight' && row.detail.includes('Demo recording')));
        return rows.find(row => row.name === game);
    },
    async showInputBox(input) {
        assert.equal(input.value, game);
        for (const bad of ['', ' ', 'abc.', '..', '../escape', 'a/b', 'a\\b', 'x:y', 'NUL', 'COM1.txt']) {
            assert.ok(await input.validateInput(bad), bad);
        }
        assert.match(await input.validateInput('other'), /in use/);
        assert.equal(await input.validateInput('free & clear'), undefined);
        return name;
    },
    showTextDocument(uri) {
        assert.ok(fs.existsSync(uri.fsPath));
        opened.push(uri.fsPath);
        return {document: {uri}};
    },
    showInformationMessage(message, action) { return preview ? action : undefined; },
};
const run = () => createGame({window, workspace, Uri}, doc => played.push(doc.uri.fsPath));
async function test() {
    game = 'pearlight';
    name = 'Pears & Moon 雪';
    workspace.isTrusted = false;
    await run();
    assert.equal(warnings.length, 1);
    workspace.isTrusted = true;
    const other = path.join(dir, 'other');
    fs.mkdirSync(other);
    workspace.workspaceFolders.unshift({uri: Uri.file(other)});
    preview = true;
    await run();
    const orchard = path.join(dir, name);
    const main = path.join(orchard, 'main.rv');
    assert.deepEqual(opened, [main]);
    assert.deepEqual(played, [main]);
    assert.deepEqual(fs.readFileSync(main), fs.readFileSync(path.join(root, 'examples/lantern/pearlight.rv')));
    assert.deepEqual(fs.readFileSync(path.join(orchard, 'demo.json')),
        fs.readFileSync(path.join(root, 'examples/lantern/pearlight.json')));
    const tests = execFileSync(driver, ['test', '--list', orchard], {encoding: 'utf8'});
    assert.match(tests, /test_arrival/);
    assert.match(tests, /test_harvest/);
    fs.writeFileSync(main, 'keep');
    await assert.rejects(run(), /in use/);
    assert.equal(fs.readFileSync(main, 'utf8'), 'keep');
    name = 'other';
    await assert.rejects(run(), /in use/);
    assert.deepEqual(fs.readdirSync(other), []);
    workspace.workspaceFolders.shift();
    name = undefined;
    await run();
    game = undefined;
    name = 'cancelled';
    await run();
    game = 'glow';
    name = '../invalid';
    await assert.rejects(run(), /single folder/);
    assert.equal(opened.length, 1);
    assert.equal(fs.readdirSync(dir).length, 2);
    name = 'Lamp';
    preview = false;
    await run();
    assert.equal(opened.length, 2);
    assert.equal(played.length, 1);
    assert.deepEqual(fs.readdirSync(path.join(dir, name)).sort(), ['RustV.toml', 'flight_test.rv', 'main.rv']);
    console.log('Lantern picker passed trust, folder selection, cancellation, existing files, recordings and tests');
}
test().finally(() => fs.rmSync(dir, {recursive: true, force: true})).catch(error => {
    console.error(error);
    process.exitCode = 1;
});
