// CI-only compatibility check. Evaluate exclusively the deterministic exporter’s
// output from known repo fixtures, never user-, model-, or web-supplied JS.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

import * as core from '@strudel/core';
import * as mini from '@strudel/mini';
import { evaluate } from '@strudel/transpiler';

const app = resolve(process.argv[2] ?? 'target/release/motif-audio');
const tmp = mkdtempSync(join(tmpdir(), 'motif-strudel-'));
await core.evalScope(core, mini);
let tempo = null;
globalThis.setcpm = (value) => { tempo = value; };
try {
    let checked = 0;
    const fixtures = [
        ['afterglow', resolve('examples/scores/afterglow.json')],
        ['quiet-orbit', resolve('examples/scores/quiet-orbit.json')],
        ['amethyst-return', resolve('examples/scores/mosaic-amethyst-return.json')],
    ];
    if (process.argv[3]) fixtures.push(['violet-hour', resolve(process.argv[3])]);
    // Exercise shaped score velocities against the actual Strudel gain events.
    for (const motion of ['build', 'recede', 'swell']) {
        const output = join(tmp, `amethyst-${motion}.json`);
        execFileSync(app, ['shape-bars', fixtures[2][1], '5', '6', motion, output], {timeout: 10000});
        fixtures.push([`amethyst-${motion}`, output]);
    }
    const relay = join(tmp, 'amethyst-relay.json');
    execFileSync(app, ['relay-bars', fixtures[2][1], '5-6:build', '1-2:swell', 'breath', relay], {timeout: 10000});
    fixtures.push(['amethyst-relay', relay]);
    const reply = join(tmp, 'night-dialogue-answer.json');
    execFileSync(app, ['answer-melody', resolve('examples/scores/night-dialogue.json'), 'Call', '9', 'minor', reply], {timeout: 10000});
    fixtures.push(['night-dialogue-answer', reply]);
    for (const style of ['echo', 'resolve']) {
        const output = join(tmp, `night-dialogue-${style}.json`);
        execFileSync(app, ['answer-melody', resolve('examples/scores/night-dialogue.json'), 'Call', '9', 'minor', style, output], {timeout: 10000});
        fixtures.push([`night-dialogue-${style}`, output]);
    }
    const guided = join(tmp, 'night-dialogue-guided.json');
    const explained = JSON.parse(execFileSync(app, ['answer-harmony', resolve('examples/scores/night-dialogue.json'), 'Call', 'Night bed', '9', 'minor', 'mirror', guided], {timeout: 10000}));
    assert.equal(explained.guided_notes, 12);
    assert.equal(explained.unsupported_notes, 0);
    fixtures.push(['night-dialogue-guided', guided]);
    for (const [name, source] of fixtures) {
        const score = JSON.parse(readFileSync(source));
        const row = (begin, end, note, gain, pan) => [
            Math.round(begin), Math.round(end), note, +gain.toFixed(5), +pan.toFixed(3),
        ].join(':');
        const expected = score.tracks.flatMap(track => track.notes.map(note => row(
            note.tick, note.tick + note.length, note.midi,
            track.gain * note.velocity / (100 * 127) * 0.48, (100 + track.pan) / 200,
        ))).sort();
        for (const palette of ['clear', 'nocturne', 'pulse']) {
            const output = join(tmp, name + '-' + palette + '.strudel');
            execFileSync(app, ['export-strudel', source, palette, output], { timeout: 10000 });
            const code = readFileSync(output, 'utf8');
            tempo = null;
            const { pattern } = await evaluate(code);
            assert.equal(tempo, score.bpm * 960 / score.length_ticks);
            for (const cycle of [0, 1]) {
                const actual = pattern.queryArc(cycle, cycle + 1).map(event => {
                    const begin = (Number(event.whole.begin) - cycle) * score.length_ticks;
                    const end = (Number(event.whole.end) - cycle) * score.length_ticks;
                    assert.ok(Math.abs(begin - Math.round(begin)) < 1e-6);
                    assert.ok(Math.abs(end - Math.round(end)) < 1e-6);
                    assert.equal(event.value.clip, 1);
                    assert.ok(['sine', 'triangle', 'square', 'sawtooth'].includes(event.value.s));
                    return row(begin, end, event.value.note, event.value.gain, event.value.pan);
                }).sort();
                assert.deepEqual(actual, expected, `${name} / ${palette} / cycle ${cycle}`);
                checked += actual.length;
            }
            if (palette === 'nocturne') {
                assert.ok(pattern.queryArc(0, 1).some(event => event.value.room > 0));
            }
            console.log(`${name}: ${palette}, ${expected.length} events × 2 cycles at ${tempo} cycles/min`);
        }
    }
    console.log(`MOTIF_STRUDEL_EVENTS_VERIFIED=${checked}`);
} finally {
    rmSync(tmp, { recursive: true, force: true });
}
