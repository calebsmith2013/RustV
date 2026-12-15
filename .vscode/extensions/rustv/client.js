// SPDX-License-Identifier: GPL-3.0-only
// Small stdio client so the repository's workspace extension works as-is.
'use strict';
const { spawn } = require('node:child_process');
const os = require('node:os');
const path = require('node:path');

class Client {
    static executable(value) {
        if (value !== 'rustv' && (typeof value !== 'string' || !path.isAbsolute(value))) {
            throw new Error('Set rustv.server.path to rustv or the absolute path of a RustV compiler.');
        }
        return value;
    }

    constructor(executable, log, notify) {
        this.next = 0;
        this.pending = new Map();
        this.buffer = Buffer.alloc(0);
        this.log = log;
        this.notify = notify;
        this.child = spawn(Client.executable(executable), ['lsp', '--stdio'], {
            windowsHide: true, cwd: os.homedir(), stdio: 'pipe',
        });
        this.child.stdout.on('data', bytes => {
            try { this.receive(bytes); }
            catch (error) { this.fail(error); }
        });
        this.child.stderr.on('data', bytes => this.log(bytes.toString()));
        this.child.stdin.on('error', error => this.fail(error));
        this.child.on('error', error => this.fail(error));
        this.child.on('close', code => this.fail(new Error('RustV language server exited (' + code + ')')));
    }

    fail(error) {
        if (this.dead) return;
        this.dead = true;
        if (!this.closing) this.log(error.message + '\n');
        this.child.kill();
        for (const { reject } of this.pending.values()) reject(error);
        this.pending.clear();
    }

    receive(bytes) {
        this.buffer = Buffer.concat([this.buffer, bytes]);
        for (;;) {
            const end = this.buffer.indexOf('\r\n\r\n');
            if (end < 0) {
                if (this.buffer.length > 8192) throw new Error('Invalid language server header');
                break;
            }
            const header = this.buffer.toString('ascii', 0, end);
            const length = Number(/^content-length:\s*(\d+)\s*$/im.exec(header)?.[1]);
            if (!Number.isSafeInteger(length) || length > 64 * 1024 * 1024) throw new Error('Invalid response length');
            const next = end + 4 + length;
            if (this.buffer.length < next) break;
            const message = JSON.parse(this.buffer.toString('utf8', end + 4, next));
            this.buffer = this.buffer.subarray(next);
            if (message.method) {
                this.notify(message.method, message.params);
            } else {
                const request = this.pending.get(message.id);
                if (!request) continue;
                this.pending.delete(message.id);
                if (message.error) request.reject(new Error(message.error.message));
                else request.resolve(message.result);
            }
        }
    }

    send(method, params, id) {
        if (this.dead) return;
        const text = JSON.stringify({jsonrpc: '2.0', method, id, params});
        this.child.stdin.write('Content-Length: ' + Buffer.byteLength(text) + '\r\n\r\n' + text);
    }

    request(method, params, token) {
        if (this.dead || token?.isCancellationRequested) return Promise.resolve(null);
        const id = ++this.next;
        const cancel = token?.onCancellationRequested(() => {
            this.pending.get(id)?.resolve(null);
            this.pending.delete(id);
        });
        return new Promise((resolve, reject) => {
            this.pending.set(id, {resolve, reject});
            this.send(method, params, id);
        }).finally(() => cancel?.dispose());
    }

    async start(rootUri, workspaceFolders) {
        const timer = setTimeout(() => this.fail(new Error('RustV startup timed out')), 15000);
        try {
            const result = await this.request('initialize', {
                processId: process.pid, rootUri, workspaceFolders,
                capabilities: {general: {positionEncodings: ['utf-16']}},
            });
            if (!result?.capabilities) throw new Error('Compiler did not start a language server');
            this.capabilities = result.capabilities;
            this.send('initialized', {});
        } finally { clearTimeout(timer); }
    }

    async stop() {
        if (this.closing || this.dead) return;
        this.closing = true;
        const timer = setTimeout(() => this.child.kill(), 2000);
        this.child.once('close', () => clearTimeout(timer));
        try {
            await this.request('shutdown', null);
            this.send('exit');
            this.child.stdin.end();
        } catch { this.child.kill(); }
    }
}

module.exports = Client;
