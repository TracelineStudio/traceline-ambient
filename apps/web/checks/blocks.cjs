// TRA-155: the worklet must render actual lengths without growing its memory.
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const vm = require("node:vm");

const site = process.argv[2] ?? "target/ambient/web";
const read = (file) => fs.readFileSync(path.join(site, file));
const moduleBytes = read("traceline_score_web.wasm");
const moduleWasm = new WebAssembly.Module(moduleBytes);
const score = read("attic.txt");
const source = read("score-worklet.js");
const rate = 48000;
assert.deepEqual(WebAssembly.Module.imports(moduleWasm), []);

function prepare() {
    let Processor;
    let exports;
    const calls = [];
    const messages = [];
    const wasm = {
        Instance: class {
            constructor(module) {
                exports = new WebAssembly.Instance(module).exports;
                this.exports = { ...exports, score_render(frames) {
                    calls.push(frames);
                    return exports.score_render(frames);
                } };
            }
        },
    };
    vm.runInNewContext(source, {
        sampleRate: rate,
        registerProcessor(_name, processor) { Processor = processor; },
        AudioWorkletProcessor: class { port = { postMessage: (message) => messages.push(message) }; },
        WebAssembly: wasm,
    });
    const processor = new Processor({ processorOptions: { module: moduleWasm, score } });
    assert.equal(messages.length, 1);
    assert.equal(messages[0].ready, true);
    assert.equal(exports.memory.buffer instanceof ArrayBuffer, true);
    return { processor, exports, calls };
}

function render(schedule, delayStart = false) {
    const { processor, exports, calls } = prepare();
    const memory = exports.memory.buffer;
    const stereo = processor.stereo;
    assert.equal(stereo.buffer, memory);
    if (delayStart) {
        for (const frames of [128, 383, 128]) {
            const left = new Float32Array(frames);
            const right = new Float32Array(frames);
            assert.equal(processor.process([], [[left, right]]), true);
            assert.ok(left.every((sample) => sample === 0));
            assert.ok(right.every((sample) => sample === 0));
        }
        assert.equal(calls.length, 0, "pre-connection pulls must not advance WASM");
    }
    processor.port.onmessage({ data: "start" });
    assert.equal(processor.process([], []), true);
    assert.equal(processor.process([], [[new Float32Array(2)]]), true);
    assert.equal(calls.length, 0);

    const channels = [[], []];
    for (const frames of schedule) {
        const left = new Float32Array(frames).fill(NaN);
        const right = new Float32Array(frames).fill(NaN);
        assert.equal(processor.process([], [[left, right]]), true);
        assert.equal(exports.memory.buffer, memory);
        assert.equal(processor.stereo, stereo);
        assert.ok(left.every(Number.isFinite) && right.every(Number.isFinite));
        channels[0].push(...left);
        channels[1].push(...right);
    }
    return { channels, calls, bytes: memory.byteLength };
}

const regular = render(Array(256).fill(128));
const variable = render([0, 1, 127, 257, 383, ...Array(125).fill(256)], true);
assert.deepEqual(variable.calls, [1, 127, 256, 1, 256, 127, ...Array(125).fill(256)]);
assert.deepEqual(variable.channels, regular.channels);
assert.ok(regular.channels.every((samples) => samples.some((sample) => sample !== 0)));
assert.notDeepEqual(regular.channels[0], regular.channels[1]);
console.log(`Attic at ${rate} Hz: ${regular.channels[0].length} exactly matching stereo frames from frame zero.`);
console.log("Three pulls before start left both planes silent without calling the renderer.");
console.log(`0/1/127/257/383-frame blocks plus 125 × 256: max WASM call ${Math.max(...variable.calls)} frames.`);
console.log(`Both channels finite, nonzero and distinct; cached view and ${variable.bytes} memory bytes unchanged.`);
console.log("No WASM imports; linear memory is not shared.");
