// SPDX-License-Identifier: GPL-3.0-only
// Run in an isolated extension host via tests/vscode.py.
'use strict';
const vscode = require('vscode');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const http = require('node:http');
const path = require('node:path');

async function until(test, timeout = 15000) {
    const end = Date.now() + timeout;
    while (Date.now() < end) {
        const value = await test();
        if (value) return value;
        await new Promise(resolve => setTimeout(resolve, 90));
    }
    assert.fail('Timed out waiting for ' + test);
}

async function projectCommands(folder) {
    const {tasks, commands, window, workspace} = vscode;
    const port = workspace.getConfiguration('rustv').get('preview.port');
    function read(path) {
        return new Promise(resolve => {
            const request = http.get({host:'127.0.0.1', port, path, agent:false}, response => {
                let text = '';
                response.setEncoding('utf8');
                response.on('data', chunk => { text += chunk; });
                response.on('end', () => resolve({status: response.statusCode, text}));
                response.on('error', () => resolve(null));
            });
            request.on('error', () => resolve(null));
            request.setTimeout(2000, () => request.destroy());
        });
    }
    const started = [], ended = [];
    const subscriptions = [
        tasks.onDidStartTaskProcess(e => started.push(e.execution)),
        tasks.onDidEndTaskProcess(e => ended.push(e)),
    ];
    async function launch(id, args, cwd) {
        const index = started.length;
        await commands.executeCommand(id);
        const execution = await until(() => started[index], 30000);
        const spec = execution.task.execution;
        assert.ok(spec instanceof vscode.ProcessExecution);
        assert.equal(spec.process, workspace.getConfiguration('rustv').get('server.path'));
        assert.deepEqual(spec.args, args);
        assert.equal(spec.options.cwd, cwd);
        return execution;
    }
    try {
        const test = await launch('rustv.test', ['test'], folder);
        const result = await until(() => ended.find(e => e.execution === test), 60000);
        assert.equal(result.exitCode, 0);
        const cwd = path.join(folder, 'Cloud & Moon', 'tests');
        const doc = await workspace.openTextDocument(vscode.Uri.file(path.join(cwd, 'flight.rv')));
        await window.showTextDocument(doc);
        for (const id of ['rustv.play', 'rustv.playTests']) {
            const args = id === 'rustv.play' ? ['play'] : ['play', '--tests'];
            const preview = await launch(id, [...args, '--no-open', '--port', String(port)], cwd);
            const state = await until(() => read('/state'), 25000);
            assert.equal(state.text, '1\n');
            const suite = await read('/tests');
            if (id === 'rustv.play') assert.equal(suite.status, 404);
            else assert.deepEqual(JSON.parse(suite.text).names, ['test_score']);
            assert.ok(!ended.some(e => e.execution === preview), id + ' exited early');
            preview.terminate();
            await until(() => ended.find(e => e.execution === preview));
            await until(async () => !await read('/state'));
        }
        assert.equal(started.length, 3);
        await commands.executeCommand('workbench.action.closeActiveEditor');
    } finally {
        subscriptions.forEach(s => s.dispose());
        for (const execution of started) {
            if (!ended.some(e => e.execution === execution)) execution.terminate();
        }
    }
}

exports.run = async () => {
    const {workspace, commands, languages, extensions, window} = vscode;
    const folder = workspace.workspaceFolders[0].uri.fsPath;
    const uri = vscode.Uri.file(path.join(folder, 'main.rv'));
    const source = fs.readFileSync(uri.fsPath, 'utf8');
    assert.equal(workspace.isTrusted, true);
    const doc = await workspace.openTextDocument(uri);
    await window.showTextDocument(doc);
    assert.equal(doc.languageId, 'rustv');
    await extensions.getExtension('rustv.rustv').activate();
    assert.ok((await commands.getCommands()).includes('rustv.newLantern'));
    const at = (name, offset = 0) => doc.positionAt(doc.getText().indexOf(name) + offset);
    const execute = (name, ...args) => commands.executeCommand('vscode.execute' + name + 'Provider', uri, ...args);
    const defs = await execute('Definition', at('day.score', 5));
    assert.equal(path.basename(defs[0].uri.fsPath), 'day.rv');
    const symbols = await execute('DocumentSymbol');
    assert.ok(symbols.some(s => s.name === 'main'));
    const refs = await execute('Reference', at('day.score', 5));
    assert.ok(refs.some(ref => ref.uri.fsPath === doc.fileName));
    const matches = await commands.executeCommand('vscode.executeWorkspaceSymbolProvider', 'deliveries.score');
    assert.ok(matches.some(s => s.name === 'score' && path.basename(s.location.uri.fsPath) === 'day.rv'));
    const highlights = await commands.executeCommand('vscode.executeDocumentHighlights', uri, at('day.score', 5));
    assert.ok(highlights.some(h => doc.getText(h.range) === 'score'));
    const rename = await execute('DocumentRename', at('day.score', 5), 'points');
    assert.deepEqual(rename.entries().map(([file, edits]) => [path.basename(file.fsPath), edits.length]).sort(),
        [['day.rv', 1], ['main.rv', 1]]);
    assert.ok(rename.get(uri).every(e => doc.getText(e.range) === 'score' && e.newText === 'points'));
    const items = await execute('CompletionItem', at('day.score', 4), '.');
    assert.ok(items.items.some(s => s.label === 'score'));
    assert.ok(items.items.every(s => s.label !== 'bonus'));
    const cases = await execute('CompletionItem', at('day.Reward::Coins', 12), ':');
    assert.ok(cases.items.some(c => c.label === 'Badge' && c.kind === vscode.CompletionItemKind.EnumMember));
    const hovers = await execute('Hover', at('day.score', 5));
    assert.match(hovers[0].contents[0].value, /fn score/);
    const signatures = await execute('SignatureHelp', at('day.Stop(2)', 9), '(');
    assert.match(signatures.signatures[0].label, /struct Stop/);

    const dirty = source.replace('fn main() {', 'fn main(){').replace('let stops =', 'let stops=').replace('seq.map(stops', 'seq.map(stoops');
    const replace = new vscode.WorkspaceEdit();
    replace.replace(uri, new vscode.Range(doc.positionAt(0), doc.positionAt(source.length)), dirty);
    assert.ok(await workspace.applyEdit(replace));
    const getErrors = () => languages.getDiagnostics(uri).filter(e => e.source === 'RustV');
    const error = await until(() => getErrors().find(d => d.message.includes('stoops')));
    assert.equal(doc.getText(error.range), 'stoops');
    const actions = await execute('CodeAction', error.range, 'quickfix');
    const action = actions.find(a => a.title.includes('with stops'));
    assert.ok(action?.edit && await workspace.applyEdit(action.edit));
    await until(() => getErrors().length === 0);
    const edits = await execute('FormatDocument', {tabSize: 4, insertSpaces: true});
    // VS Code can split a whole-document format into minimal edits.
    assert.ok(edits.length);
    const formatted = new vscode.WorkspaceEdit();
    formatted.set(uri, edits);
    assert.ok(await workspace.applyEdit(formatted));
    assert.equal(doc.getText(), source);
    assert.equal(fs.readFileSync(uri.fsPath, 'utf8'), source);
    await commands.executeCommand('rustv.restart');
    assert.ok((await execute('Definition', at('day.score', 5))).length);
    await commands.executeCommand('workbench.action.revertAndCloseActiveEditor');
    await window.showTextDocument(await workspace.openTextDocument(uri));
    if (!process.env.RUSTV_EDITOR_ONLY) await projectCommands(folder);
    fs.writeFileSync(path.join(folder, 'tested'), 'passed\n');
    console.log('RustV editor providers, verified rename, search, unsaved diagnostics, quick fix, formatting and restart passed');
};
