class ScoreProcessor extends AudioWorkletProcessor {
    constructor({ processorOptions: { module, score } }) {
        super();
        const wasm = new WebAssembly.Instance(module).exports;
        const input = wasm.score_input(score.byteLength);
        if (!input) {
            this.port.postMessage({ error: "Use a nonempty score no larger than 1 MiB." });
            return;
        }
        new Uint8Array(wasm.memory.buffer, input, score.byteLength).set(score);
        if (!wasm.score_prepare(sampleRate)) {
            const diagnostic = new Uint8Array(wasm.memory.buffer,
                wasm.score_error_ptr(), wasm.score_error_len());
            this.port.postMessage({ diagnostic });
            return;
        }
        // Preparation can move linear memory. Cache the view only after it ends.
        this.capacity = wasm.score_capacity();
        this.stereo = new Float32Array(wasm.memory.buffer, wasm.score_output(), 2 * this.capacity);
        this.render = wasm.score_render;
        this.port.postMessage({ ready: true });
    }

    process(_inputs, outputs) {
        if (!this.render) return false;
        const bus = outputs[0];
        const left = bus?.[0];
        const right = bus?.[1];
        if (!left || !right || left.length !== right.length) return true;

        for (let offset = 0; offset < left.length;) {
            const frames = Math.min(this.capacity, left.length - offset);
            if (!this.render(frames)) {
                left.fill(0);
                right.fill(0);
                return false;
            }
            for (let frame = 0; frame < frames; frame++) {
                left[offset + frame] = this.stereo[2 * frame];
                right[offset + frame] = this.stereo[2 * frame + 1];
            }
            offset += frames;
        }
        return true;
    }
}

registerProcessor("traceline-score", ScoreProcessor);
