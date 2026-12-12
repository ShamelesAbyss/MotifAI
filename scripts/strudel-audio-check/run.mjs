// Browser-audio qualification only. It does not visit strudel.cc, play through
// speakers, or evaluate anything except the application's fixed fixture export.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

import { build } from 'esbuild';
import { chromium } from 'playwright-core';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const fixture = join(root, 'examples', 'scores', 'mosaic-amethyst-return.json');
const browserPath = process.env.MOTIF_CHROME_EXECUTABLE;
assert.ok(browserPath, 'set MOTIF_CHROME_EXECUTABLE to a Chrome or headless shell executable');
const app = resolve(process.argv[2] ?? join(root, 'target/release/motif-audio'));
const tmp = mkdtempSync(join(tmpdir(), 'motif-strudel-web-audio-'));
let browser;
let server;
try {
    browser = await chromium.launch({ executablePath: browserPath, headless: true });
    for (const palette of ['clear', 'nocturne', 'pulse']) {
        const codeFile = join(tmp, palette + '.strudel');
        execFileSync(app, ['export-strudel', fixture, palette, codeFile], { timeout: 10000 });
        const bundle = await build({
            entryPoints: [fileURLToPath(new URL('browser.mjs', import.meta.url))],
            define: { SCORE_CODE: JSON.stringify(readFileSync(codeFile, 'utf8')) },
            bundle: true, write: false, format: 'esm', logLevel: 'silent',
        });
        server = createServer((req, res) => {
            if (req.url === '/') {
                return res.writeHead(200, { 'content-type': 'text/html' })
                    .end('<!doctype html><script type="module" src="/bundle.js"></script>');
            }
            if (req.url === '/bundle.js') {
                return res.writeHead(200, { 'content-type': 'application/javascript' })
                    .end(bundle.outputFiles[0].text);
            }
            res.writeHead(404).end();
        });
        await new Promise((res, reject) => server.listen(0, '127.0.0.1', res).once('error', reject));
        const origin = 'http://127.0.0.1:' + server.address().port;
        const page = await browser.newPage();
        await page.route('**/*', route => new URL(route.request().url()).origin === origin
            ? route.continue() : route.abort());
        const failure = new Promise((_, reject) => page.once('pageerror', reject));
        await page.goto(origin);
        try {
            await Promise.race([page.waitForFunction(() => window.motifDone, {}, { timeout: 20000 }), failure]);
            const result = await page.evaluate(() => window.motifDone);
            assert.equal(result.events, 102);
            assert.equal(result.frames, 870858);
            assert.equal(result.levels.length, 2);
            assert.ok(result.levels.every(channel => channel.rms > 0.002 && channel.peak < 1 && channel.over === 0));
            console.log(JSON.stringify({ palette, browser: browser.version(), ...result }));
        } finally {
            await page.close();
            await new Promise(resolve => server.close(resolve));
            server = null;
        }
    }
} finally {
    if (browser) await browser.close();
    server?.close();
    rmSync(tmp, { recursive: true, force: true });
}
