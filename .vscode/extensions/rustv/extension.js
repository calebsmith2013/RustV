// SPDX-License-Identifier: GPL-3.0-only
'use strict';
const vscode = require('vscode');
const Client = require('./client');
const createGame = require('./new-game');
const path = require('node:path');

const selector = { language: 'rustv', scheme: 'file' };
const position = p => ({ line: p.line, character: p.character });
const span = r => ({ start: position(r.start), end: position(r.end) });
const range = r => new vscode.Range(r.start.line, r.start.character, r.end.line, r.end.character);
const location = l => new vscode.Location(vscode.Uri.parse(l.uri), range(l.range));
const textDocument = d => ({ uri: d.uri.toString() });
const active = d => d.languageId === selector.language && d.uri.scheme === selector.scheme;
const completionKinds = {
    2: 'Method', 3: 'Function', 5: 'Field', 6: 'Variable', 8: 'Interface', 9: 'Module', 13: 'Enum',
    14: 'Keyword', 20: 'EnumMember', 21: 'Constant', 22: 'Struct', 25: 'TypeParameter',
};
let server;
let starting;
let serial = 0;

async function activate(context) {
    const { workspace, languages, commands, window } = vscode;
    const output = window.createOutputChannel('RustV');
    const diagnostics = languages.createDiagnosticCollection('rustv');
    const subscriptions = context.subscriptions;
    subscriptions.push(output, diagnostics);

    // Only an explicit command runs a project. Pass the directory to the
    // compiler as its working directory so discovery matches a terminal.
    async function task(name, args, doc = window.activeTextEditor?.document) {
        const folder = doc && active(doc) && workspace.getWorkspaceFolder(doc.uri);
        if (!workspace.isTrusted || !folder) {
            window.showWarningMessage('Open a RustV source file in a trusted workspace to run a project.');
            return;
        }
        try {
            const settings = workspace.getConfiguration('rustv', doc.uri);
            const command = Client.executable(settings.get('server.path'));
            const play = args[0] === 'play';
            if (play) {
                if (!settings.get('preview.openBrowser')) args.push('--no-open');
                const port = settings.get('preview.port');
                if (port) args.push('--port', String(port));
            }
            const cwd = path.dirname(doc.uri.fsPath);
            const task = new vscode.Task(
                { type: 'rustv', action: name, cwd }, folder, name, 'RustV',
                new vscode.ProcessExecution(command, args, { cwd }),
            );
            if (!play) task.group = vscode.TaskGroup.Test;
            task.presentationOptions = {
                reveal: vscode.TaskRevealKind.Always, focus: false,
                panel: vscode.TaskPanelKind.Dedicated, clear: true,
            };
            await vscode.tasks.executeTask(task);
        } catch (error) {
            window.showErrorMessage('Could not start ' + name + '. ' + error.message);
        }
    }
    const playTests = doc => task('Play Lantern with Tests', ['play', '--tests'], doc);
    subscriptions.push(
        commands.registerCommand('rustv.newLantern', async () => {
            try {
                await createGame(vscode, playTests);
            } catch (error) {
                window.showErrorMessage('Could not create a Lantern game. ' + error.message);
            }
        }),
        commands.registerCommand('rustv.test', () => task('Run Project Tests', ['test'])),
        commands.registerCommand('rustv.play', () => task('Play Lantern', ['play'])),
        commands.registerCommand('rustv.playTests', () => playTests()),
    );

    function publish(method, params) {
        if (method !== 'textDocument/publishDiagnostics') return;
        const uri = vscode.Uri.parse(params.uri);
        const doc = workspace.textDocuments.find(d => d.uri.toString() === uri.toString());
        if (params.version != null && params.version !== doc?.version) return;
        diagnostics.set(uri, params.diagnostics.map(d => {
            const result = new vscode.Diagnostic(range(d.range), d.message, d.severity - 1);
            result.source = d.source;
            return result;
        }));
    }

    function open(d) {
        if (active(d)) server?.send('textDocument/didOpen', {
            textDocument: { ...textDocument(d), version: d.version, languageId: d.languageId, text: d.getText() }
        });
    }

    async function start() {
        const id = ++serial;
        const old = server;
        server = undefined;
        diagnostics.clear();
        await old?.stop();
        const config = workspace.getConfiguration('rustv');
        if (id !== serial || !workspace.isTrusted || !config.get('server.enabled')) return;
        let next;
        try {
            next = new Client(config.get('server.path'), text => output.append(text), (method, params) => {
                if (id === serial) publish(method, params);
            });
            const folders = workspace.workspaceFolders?.filter(f => f.uri.scheme === 'file')
                .map(f => ({ name: f.name, uri: f.uri.toString() }));
            await next.start(folders?.[0]?.uri ?? null, folders);
            if (id !== serial) return next.stop();
            server = next;
            workspace.textDocuments.forEach(open);
        } catch (error) {
            await next?.stop();
            if (id !== serial) return;
            output.appendLine(error.message);
            window.showWarningMessage(
                'RustV highlighting is active. For language tools, select a compiler with the lsp command.',
                'Select compiler', 'Show log').then(choice => {
                    if (choice === 'Select compiler') commands.executeCommand('workbench.action.openSettings', 'rustv.server.path');
                    if (choice === 'Show log') output.show();
                });
        }
    }
    const restart = () => (starting = start());
    subscriptions.push(
        commands.registerCommand('rustv.restart', restart),
        workspace.onDidGrantWorkspaceTrust(restart),
        workspace.onDidChangeWorkspaceFolders(restart),
        workspace.onDidChangeConfiguration(e => { if (e.affectsConfiguration('rustv.server')) restart(); }),
        workspace.onDidOpenTextDocument(open),
        workspace.onDidChangeTextDocument(({ document: d, contentChanges }) => {
            if (!active(d) || !contentChanges.length) return;
            server?.send('textDocument/didChange', {
                textDocument: { ...textDocument(d), version: d.version },
                contentChanges: [{ text: d.getText() }],
            });
        }),
        workspace.onDidSaveTextDocument(d => {
            if (active(d)) server?.send('textDocument/didSave', { textDocument: textDocument(d), text: d.getText() });
        }),
        workspace.onDidCloseTextDocument(d => {
            if (!active(d)) return;
            diagnostics.delete(d.uri);
            server?.send('textDocument/didClose', { textDocument: textDocument(d) });
        }),
    );

    async function request(method, doc, params, token) {
        const version = doc.version;
        if (!server) await starting;
        const current = server;
        if (!current || current.dead || doc.version !== version) return;
        try {
            const result = await current.request('textDocument/' + method, {
                textDocument: textDocument(doc), ...params,
            }, token);
            if (current === server && doc.version === version && !token.isCancellationRequested) return result;
        } catch (error) {
            if (method === 'rename' && !token.isCancellationRequested) throw error;
            output.appendLine(error.message);
        }
    }

    subscriptions.push(
        languages.registerCompletionItemProvider(selector, {
            async provideCompletionItems(d, p, token) {
                const rows = await request('completion', d, { position: position(p) }, token);
                return rows?.map(r => {
                    const item = new vscode.CompletionItem(r.label, vscode.CompletionItemKind[completionKinds[r.kind]]);
                    item.detail = r.detail;
                    item.documentation = r.documentation;
                    if (r.insertText) item.insertText = r.insertText;
                    if (r.additionalTextEdits) {
                        item.additionalTextEdits = r.additionalTextEdits.map(e =>
                            vscode.TextEdit.replace(range(e.range), e.newText));
                    }
                    return item;
                });
            }
        }, '.', ':'),
        languages.registerHoverProvider(selector, {
            async provideHover(d, p, token) {
                const h = await request('hover', d, { position: position(p) }, token);
                if (!h) return;
                const [signature, ...notes] = h.contents.value.split('\n\n');
                const hover = new vscode.MarkdownString().appendCodeblock(signature, 'rustv');
                for (const note of notes) hover.appendText('\n\n' + note);
                return new vscode.Hover(hover, range(h.range));
            }
        }),
        languages.registerSignatureHelpProvider(selector, {
            async provideSignatureHelp(d, p, token) {
                const help = await request('signatureHelp', d, { position: position(p) }, token);
                if (!help) return;
                const result = new vscode.SignatureHelp();
                result.activeSignature = help.activeSignature;
                result.activeParameter = help.activeParameter;
                result.signatures = help.signatures.map(s => {
                    const signature = new vscode.SignatureInformation(s.label, s.documentation);
                    signature.parameters = s.parameters.map(p => new vscode.ParameterInformation(p.label));
                    return signature;
                });
                return result;
            }
        }, '(', ','),
        languages.registerDefinitionProvider(selector, {
            async provideDefinition(d, p, token) {
                const result = await request('definition', d, { position: position(p) }, token);
                if (result) return location(result);
            }
        }),
        languages.registerReferenceProvider(selector, {
            async provideReferences(d, p, context, token) {
                const refs = await request('references', d, { position: position(p), context }, token);
                return refs?.map(location);
            }
        }),
        languages.registerDocumentHighlightProvider(selector, {
            async provideDocumentHighlights(d, p, token) {
                if (!server) await starting;
                if (!server?.capabilities.documentHighlightProvider) return;
                const rows = await request('documentHighlight', d, { position: position(p) }, token);
                return rows?.map(h => new vscode.DocumentHighlight(range(h.range)));
            }
        }),
        languages.registerWorkspaceSymbolProvider({
            async provideWorkspaceSymbols(query, token) {
                if (!server) await starting;
                const current = server;
                if (!current?.capabilities.workspaceSymbolProvider || current.dead) return;
                try {
                    const rows = await current.request('workspace/symbol', { query }, token);
                    if (current !== server || token.isCancellationRequested) return;
                    return rows?.map(s => new vscode.SymbolInformation(
                        s.name, s.kind - 1, s.containerName, location(s.location)));
                } catch (error) { output.appendLine(error.message); }
            }
        }),
        languages.registerRenameProvider(selector, {
            async prepareRename(d, p, token) {
                if (!server) await starting;
                if (!server?.capabilities.renameProvider) return;
                const target = await request('prepareRename', d, { position: position(p) }, token);
                return target && { range: range(target.range), placeholder: target.placeholder };
            },
            async provideRenameEdits(d, p, newName, token) {
                if (!server) await starting;
                if (!server?.capabilities.renameProvider) return;
                const versions = new Map(workspace.textDocuments.filter(active).map(doc => [doc, doc.version]));
                const result = await request('rename', d, { position: position(p), newName }, token);
                if (!result?.changes) return;
                const edit = new vscode.WorkspaceEdit();
                for (const [uri, changes] of Object.entries(result.changes)) {
                    edit.set(vscode.Uri.parse(uri), changes.map(e =>
                        vscode.TextEdit.replace(range(e.range), e.newText)));
                }
                for (const [doc, version] of versions) {
                    if (doc.isClosed || version !== doc.version) throw new Error('The project changed. Try Rename again.');
                }
                return edit;
            }
        }),
        languages.registerDocumentSymbolProvider(selector, {
            async provideDocumentSymbols(d, token) {
                const rows = await request('documentSymbol', d, {}, token);
                return rows?.map(s => new vscode.DocumentSymbol(s.name, s.detail, s.kind - 1, range(s.range), range(s.selectionRange)));
            }
        }),
        languages.registerDocumentFormattingEditProvider(selector, {
            async provideDocumentFormattingEdits(d, options, token) {
                const edits = await request('formatting', d, { options }, token);
                return edits?.map(e => vscode.TextEdit.replace(range(e.range), e.newText));
            }
        }),
        languages.registerCodeActionsProvider(selector, {
            async provideCodeActions(d, r, context, token) {
                const issues = context.diagnostics.filter(i => i.source === 'RustV').map(i => ({
                    source: i.source, range: span(i.range), message: i.message,
                }));
                if (!issues.length) return;
                const fixes = await request('codeAction', d, { range: span(r), context: { diagnostics: issues } }, token);
                return fixes?.map(fix => {
                    const action = new vscode.CodeAction(fix.title, vscode.CodeActionKind.QuickFix);
                    action.isPreferred = fix.isPreferred;
                    action.edit = new vscode.WorkspaceEdit();
                    for (const e of fix.edit.changes[d.uri.toString()] ?? []) {
                        action.edit.replace(d.uri, range(e.range), e.newText);
                    }
                    return action;
                });
            }
        }, { providedCodeActionKinds: [vscode.CodeActionKind.QuickFix] }),
    );

    await restart();
}

function deactivate() {
    ++serial;
    return server?.stop();
}

module.exports = { activate, deactivate };
