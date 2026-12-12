import * as core from '@strudel/core';
import * as mini from '@strudel/mini';
import { evaluate } from '@strudel/transpiler';
import { initAudio, setAudioContext, registerSynthSounds, superdough } from 'superdough';

// SCORE_CODE is supplied only by the local test runner from the checked-in fixture.
await core.evalScope(core, mini);
let cpm = 0;
globalThis.setcpm = value => { cpm = value; };
const { pattern } = await evaluate(SCORE_CODE);
if (cpm !== 3.5) throw new Error('unexpected fixture tempo');
const duration = 60 / cpm;
const rate = 48000;
const context = new OfflineAudioContext(2, Math.ceil((duration + 1) * rate), rate);
setAudioContext(context);
await initAudio({ disableWorklets: true });
registerSynthSounds();
const events = pattern.queryArc(0, 1);
for (const event of events) {
    const begin = Number(event.whole.begin);
    const end = Number(event.whole.end);
    await superdough({ ...event.value }, 0.06 + begin * duration, (end - begin) * duration, cpm / 60, begin);
}
const buffer = await context.startRendering();
const levels = [];
for (let channel = 0; channel < buffer.numberOfChannels; channel++) {
    let peak = 0;
    let sum = 0;
    let over = 0;
    for (const value of buffer.getChannelData(channel)) {
        if (!Number.isFinite(value)) throw new Error('nonfinite PCM');
        const magnitude = Math.abs(value);
        peak = Math.max(peak, magnitude);
        sum += value * value;
        over += magnitude >= 1;
    }
    levels.push({ rms: Math.sqrt(sum / buffer.length), peak, over });
}
globalThis.motifDone = { events: events.length, frames: buffer.length, cpm, levels };
