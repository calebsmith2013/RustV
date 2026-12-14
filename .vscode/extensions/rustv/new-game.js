// SPDX-License-Identifier: GPL-3.0-only
'use strict';
const {execFile} = require('node:child_process');
const fs = require('node:fs/promises');
const os = require('node:os');
const path = require('node:path');
const run = require('node:util').promisify(execFile);
const Client = require('./client');

const taken = 'That name is in use. Choose a new folder.';

function validate(name) {
    if (!name || name !== name.trim() || /[<>:"/\\|?*\x00-\x1f]|\.$/.test(name) ||
        /^(con|prn|aux|nul|com[1-9]|lpt[1-9])(\.|$)/i.test(name)) {
        return 'Choose a single folder name that works on Linux, macOS and Windows.';
    }
}

async function validateFolder(parent, name) {
    const problem = validate(name);
    if (problem) return problem;
    try {
        await fs.lstat(path.join(parent, name));
        return taken;
    } catch (error) {
        if (error.code !== 'ENOENT') return error.message;
    }
}

function choices(text) {
    const rows = JSON.parse(text);
    if (!Array.isArray(rows) || !rows.length) throw new Error('No Lantern starters available.');
    return rows.map(({name, title, description, tests, demo}) => {
        if (typeof name !== 'string' || !/^[a-z][a-z0-9_-]*$/.test(name) || typeof title !== 'string' ||
            typeof description !== 'string' || !Array.isArray(tests) || !tests.length || typeof demo !== 'boolean') {
            throw new Error('This SDK returned an invalid Lantern starter.');
        }
        const count = tests.length === 1 ? '1 sample test' : tests.length + ' sample tests';
        return {
            label: title, description: title.toLowerCase() === name ? undefined : name,
            detail: [description, count, demo && 'Demo recording'].filter(Boolean).join('  ·  '),
            name, demo,
        };
    });
}

async function createGame({workspace, window, Uri}, play) {
    const folders = workspace.workspaceFolders;
    if (!workspace.isTrusted || !folders?.length) {
        window.showWarningMessage('Open a trusted folder to create a Lantern game.');
        return;
    }
    const folder = folders.length === 1 ? folders[0] :
        await window.showWorkspaceFolderPick({placeHolder: 'Choose a folder for the new game'});
    if (!folder) return;
    const available = () => workspace.isTrusted && folder.uri.scheme === 'file' &&
        workspace.workspaceFolders?.some(item => item.uri.fsPath === folder.uri.fsPath);
    if (!available()) return;

    const executable = Client.executable(workspace.getConfiguration('rustv', folder.uri).get('server.path'));
    // Resolve rustv away from the workspace. The destination is an absolute
    // argument, never a command string or a template-provided path.
    const options = {cwd: os.homedir(), windowsHide: true, timeout: 30000, encoding: 'utf8'};
    const command = args => run(executable, ['new', '--lantern', ...args], options);
    let starters;
    try {
        starters = choices((await command(['--list', '--json'])).stdout);
    } catch (error) {
        throw new Error('Select a development SDK with new --lantern --list --json in rustv.server.path. ' +
            error.message);
    }
    const selected = await window.showQuickPick(starters, {
        title: 'New Lantern Game', placeHolder: 'Choose a game to make your own',
        matchOnDescription: true, matchOnDetail: true,
    });
    if (!selected) return;
    const name = await window.showInputBox({
        title: 'New Lantern Game', prompt: 'Name a new folder inside ' + folder.uri.fsPath,
        value: selected.name, validateInput: name => validateFolder(folder.uri.fsPath, name),
    });
    if (name === undefined || !available()) return;
    const problem = validate(name);
    if (problem) throw new Error(problem);
    const root = path.join(folder.uri.fsPath, name);
    // Reserve a new directory exclusively, including when a link already exists.
    try {
        await fs.mkdir(root);
    } catch (error) {
        if (error.code === 'EEXIST') throw new Error(taken);
        throw error;
    }
    try {
        const args = ['--template', selected.name, '--with-tests'];
        if (selected.demo) args.push('--with-demo');
        await command([...args, root]);
    } catch (error) {
        // The compiler rolls back its own files. Never recursively delete a project.
        await fs.rmdir(root).catch(() => {});
        throw error;
    }
    const editor = await window.showTextDocument(Uri.file(path.join(root, 'main.rv')));
    const action = 'Play with Tests';
    const answer = await window.showInformationMessage('Created ' + selected.label + ' in ' + name + '.', action);
    if (answer === action && available()) await play(editor.document);
}

module.exports = createGame;
