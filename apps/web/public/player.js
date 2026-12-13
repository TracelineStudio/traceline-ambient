const play = document.querySelector("#play");
const stop = document.querySelector("#stop");
const status = document.querySelector("#status");
const worklet = new URL("./score-worklet.js", import.meta.url);
let assets;
let session;

async function load(path) {
    const response = await fetch(new URL(path, import.meta.url));
    if (!response.ok) throw new Error(`Could not load ${path} (${response.status}).`);
    return response;
}

function show(text, canPlay, canStop) {
    status.textContent = text;
    play.disabled = !canPlay;
    stop.disabled = !canStop;
}

function awaitPreparation(node, signal) {
    return new Promise((resolve, reject) => {
        const timer = setTimeout(() => finish(new Error("The audio worklet did not become ready.")), 10000);
        const abort = () => finish(signal.reason);
        const failed = () => finish(new Error("The audio worklet could not prepare the score."));
        function finish(error) {
            clearTimeout(timer);
            signal.removeEventListener("abort", abort);
            node.removeEventListener("processorerror", failed);
            node.port.onmessage = null;
            if (error) reject(error);
            else resolve();
        }
        signal.addEventListener("abort", abort, { once: true });
        node.addEventListener("processorerror", failed, { once: true });
        node.port.onmessage = ({ data }) => {
            if (data.ready) finish();
            else finish(new Error(data.error ?? new TextDecoder().decode(data.diagnostic)));
        };
    });
}

async function retire(current, message) {
    if (session !== current) return;
    show("Stopping…", false, false);
    current.abort.abort();
    current.node?.disconnect();
    current.node?.port.close();
    try {
        await current.context.close();
    } catch (error) {
        message = `Could not close the audio context: ${error.message}`;
    } finally {
        session = undefined;
        show(message, true, false);
    }
}

play.addEventListener("click", async () => {
    if (session || !assets) return;
    let current;
    try {
        // Start/resume within the gesture, before waiting for the worklet module.
        const context = new AudioContext();
        current = { context, abort: new AbortController(), node: null };
        session = current;
        show("Preparing Attic…", false, true);
        await Promise.all([context.resume(), context.audioWorklet.addModule(worklet)]);
        if (current.abort.signal.aborted) return;

        const node = new AudioWorkletNode(context, "traceline-score", {
            numberOfInputs: 0,
            numberOfOutputs: 1,
            outputChannelCount: [2],
            processorOptions: assets,
        });
        current.node = node;
        await awaitPreparation(node, current.abort.signal);
        if (current.abort.signal.aborted) return;
        node.addEventListener("processorerror", () => {
            if (!current.abort.signal.aborted) void retire(current, "The audio worklet stopped unexpectedly.");
        }, { once: true });
        node.connect(context.destination);
        node.port.postMessage("start");
        show("Playing Attic", false, true);
    } catch (error) {
        if (!current) show(`Could not play Attic: ${error.message}`, true, false);
        else if (!current.abort.signal.aborted) await retire(current, `Could not play Attic: ${error.message}`);
    }
});

stop.addEventListener("click", () => {
    if (session) void retire(session, "Stopped");
});

try {
    if (!globalThis.AudioWorkletNode) throw new Error("Use a browser with AudioWorklet on localhost.");
    const [module, score] = await Promise.all([
        load("traceline_score_web.wasm").then(WebAssembly.compileStreaming),
        load("attic.txt").then(async (response) => new Uint8Array(await response.arrayBuffer())),
    ]);
    assets = { module, score };
    show("Ready to play", true, false);
} catch (error) {
    show(error.message, false, false);
}
