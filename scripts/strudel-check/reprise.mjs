// Evaluate only the committed static fixture, never imported or model-supplied text.
import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { createHash } from 'node:crypto';
import * as core from '@strudel/core';
import * as mini from '@strudel/mini';
import { evaluate } from '@strudel/transpiler';

const app = resolve(process.argv[2] ?? 'target/release/motif-audio');
const out = resolve(process.argv[3] ?? '.');
const tmp = mkdtempSync(join(tmpdir(), 'motif-reprise-'));
const invoke = (...args) => JSON.parse(execFileSync(app, args, { timeout: 20000 }));
const sha = (p) => createHash('sha256').update(readFileSync(p)).digest('hex');
const afterglow = resolve('examples/scores/afterglow.json');
const fixture = resolve('examples/strudel/returning-light.strudel');
const staticScore = join(tmp, 'static.json');

try {
    assert.equal(invoke('import-strudel', fixture, staticScore).origin, 'static Strudel notes');
    const score = JSON.parse(readFileSync(staticScore));
    await core.evalScope(core, mini);
    let cpm = null;
    globalThis.setcpm = (value) => { cpm = value; };
    const { pattern } = await evaluate(readFileSync(fixture, 'utf8'));
    assert.equal(cpm, score.bpm * 960 / score.length_ticks);
    const round = (n) => {
        const result = Math.round(n);
        assert.ok(Math.abs(n - result) < 1e-6);
        return result;
    };
    const row = (a, b, pitch) => [round(a), round(b), pitch].join(':');
    const expected = score.tracks.flatMap((t) =>
        t.notes.map((n) => row(n.tick, n.tick + n.length, n.midi))
    ).sort();
    for (const cycle of [0, 1]) {
        const actual = pattern.queryArc(cycle, cycle + 1).map((e) => row(
            (Number(e.whole.begin) - cycle) * score.length_ticks,
            (Number(e.whole.end) - cycle) * score.length_ticks,
            e.value.note,
        )).sort();
        assert.deepEqual(actual, expected);
    }
    const snapshot = join(tmp, 'afterglow.strudel');
    const restored = join(tmp, 'restored.json');
    invoke('export-strudel-snapshot', afterglow, 'nocturne', snapshot);
    assert.equal(invoke('import-strudel', snapshot, restored).origin, 'exact Motif snapshot');
    assert.deepEqual(JSON.parse(readFileSync(restored)), JSON.parse(readFileSync(afterglow)));
    const before = join(tmp, 'before.wav');
    const after = join(tmp, 'after.wav');
    invoke('render-score', afterglow, before);
    invoke('render-score', restored, after);
    assert.equal(sha(before), sha(after));
    const existing = sha(restored);
    assert.equal(spawnSync(app, ['import-strudel', snapshot, restored], { timeout: 20000 }).status, 1);
    assert.equal(sha(restored), existing);
    const demo = join(out, 'returning-light.wav');
    const evidence = invoke('render-score', staticScore, demo);
    assert.equal(evidence.over_range_samples, 0);
    assert.ok(evidence.audio.channels.every((c) => c.rms > 0 && c.clipped_samples === 0));
    const result = {events_per_cycle: expected.length, cycles: 2, afterglow_sha256: sha(after),
        demo_sha256: sha(demo), demo: evidence.audio};
    writeFileSync(join(out, 'mosaic-reprise-evidence.json'), JSON.stringify(result, null, 2) + '\n');
    console.log(JSON.stringify(result));
} finally {
    rmSync(tmp, { recursive: true, force: true });
}
