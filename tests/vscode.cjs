// SPDX-License-Identifier: GPL-3.0-only
// Run in an isolated extension host via tests/vscode.py.
'use strict';
const vscode = require('vscode');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

async function until(test) {
    const end = Date.now() + 15000;
    while (Date.now() < end) {
        const value = test();
        if (value) return value;
        await new Promise(resolve => setTimeout(resolve, 90));
    }
    assert.fail('Timed out waiting for ' + test);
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
    const at = (name, offset = 0) => doc.positionAt(doc.getText().indexOf(name) + offset);
    const execute = (name, ...args) => commands.executeCommand('vscode.execute' + name + 'Provider', uri, ...args);
    const defs = await execute('Definition', at('day.score', 5));
    assert.equal(path.basename(defs[0].uri.fsPath), 'day.rv');
    const symbols = await execute('DocumentSymbol');
    assert.ok(symbols.some(s => s.name === 'main'));
    const refs = await execute('Reference', at('day.score', 5));
    assert.ok(refs.some(ref => ref.uri.fsPath === doc.fileName));
    const items = await execute('CompletionItem', at('day.score', 4), '.');
    assert.ok(items.items.some(s => s.label === 'score'));
    assert.ok(items.items.every(s => s.label !== 'bonus'));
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
    fs.writeFileSync(path.join(folder, 'tested'), 'passed\n');
    console.log('RustV editor providers, unsaved diagnostics, quick fix, formatting and restart passed');
};
