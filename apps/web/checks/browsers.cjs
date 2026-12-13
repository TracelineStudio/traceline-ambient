// TRA-155: exercise gesture playback, PCM, Stop/restart and parser rejection
// in each browser's own Web Audio implementation.
const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const http = require("node:http");
const path = require("node:path");
const { chromium, webkit } = require(process.env.PLAYWRIGHT_MODULE ?? "playwright");

const [site = "target/ambient/web", screenshots] = process.argv.slice(2);
const files = {
    "/": ["index.html", "text/html; charset=utf-8"],
    "/player.js": ["player.js", "text/javascript"],
    "/score-worklet.js": ["score-worklet.js", "text/javascript"],
    "/traceline_score_web.wasm": ["traceline_score_web.wasm", "application/wasm"],
    "/attic.txt": ["attic.txt", "text/plain; charset=utf-8"],
};

function observeGraph() {
    const sessions = window.observedAudio = [];
    document.addEventListener("click", (event) => {
        if (event.target.id === "play") window.playWasTrusted = event.isTrusted && navigator.userActivation.isActive;
    }, true);
    window.AudioContext = class extends AudioContext {
        constructor(...args) {
            super(...args);
            sessions.push({ context: this, gesture: window.playWasTrusted, outputs: 0 });
        }
    };
    window.AudioWorkletNode = class extends AudioWorkletNode {
        constructor(context, ...args) {
            super(context, ...args);
            this.port.addEventListener("message", ({ data }) => {
                if (data.ready) sessions.find((session) => session.context === context).ready = true;
            });
        }
        connect(destination, ...args) {
            if (destination === this.context.destination) {
                const session = sessions.find(({ context }) => context === this.context);
                session.outputs++;
                session.connectedAfterReady = session.ready === true;
                const splitter = this.context.createChannelSplitter(2);
                super.connect(splitter);
                session.channels = [0, 1].map((channel) => {
                    const analyser = this.context.createAnalyser();
                    analyser.fftSize = 1024;
                    splitter.connect(analyser, channel);
                    return analyser;
                });
            }
            return super.connect(destination, ...args);
        }
    };
    window.readAudio = () => {
        const session = sessions.at(-1);
        if (!session?.channels || session.context.state !== "running") return null;
        return session.channels.map((analyser) => {
            const pcm = new Float32Array(analyser.fftSize);
            analyser.getFloatTimeDomainData(pcm);
            return pcm.every(Number.isFinite) ? pcm.reduce((peak, v) => Math.max(peak, Math.abs(v)), 0) : null;
        });
    };
}

async function check(name, engine, url) {
    const browser = await engine.launch();
    try {
        const page = await browser.newPage({ viewport: { width: 900, height: 600 } });
        const errors = [];
        page.on("pageerror", (error) => errors.push(error.message));
        await page.addInitScript(observeGraph);
        const status = (text) => page.getByRole("status").filter({ hasText: text }).waitFor();
        const capture = (state) => screenshots && page.screenshot({ path: path.join(screenshots, `${name}-${state}.png`) });
        const play = page.getByRole("button", { name: "Play", exact: true });
        const stop = page.getByRole("button", { name: "Stop", exact: true });
        await page.goto(url);
        await status("Ready to play");
        assert.equal(await page.evaluate(() => observedAudio.length), 0);
        assert.equal(await stop.isDisabled(), true);
        await capture("ready");
        for (let count = 1; count <= 2; count++) {
            await play.click();
            await status("Playing Attic");
            const peak = await (await page.waitForFunction(() => {
                const values = readAudio();
                return values?.every((peak) => peak > 0) && values;
            })).jsonValue();
            const graph = await page.evaluate(() => observedAudio.map((session) => ({
                rate: session.context.sampleRate, state: session.context.state, gesture: session.gesture,
                connectedAfterReady: session.connectedAfterReady, outputs: session.outputs,
            })));
            assert.equal(graph.length, count);
            assert.equal(graph.slice(0, -1).every(({ state }) => state === "closed"), true);
            const active = graph.at(-1);
            assert.equal(active.gesture, true);
            assert.equal(active.connectedAfterReady, true, "destination connected before worklet readiness");
            assert.equal(active.outputs, 1);
            console.log(`${name} ${browser.version()} play ${count}: ${active.rate} Hz, stereo peak ${peak.join(", ")}; trusted gesture; prepared before connection.`);
            if (count === 1) await capture("playing");
            await stop.click();
            await status("Stopped");
            assert.equal(await page.evaluate(() => observedAudio.at(-1).context.state), "closed");
            assert.equal(await play.isEnabled(), true);
            assert.equal(await stop.isDisabled(), true);
            console.log(`${name} stop ${count}: context closed, Play re-enabled.`);
            if (count === 1) await capture("stopped");
        }

        await page.route("**/attic.txt", async (route) => {
            const original = await route.fetch();
            const attic = await original.text();
            assert.match(attic, /^format 1$/m);
            await route.fulfill({ response: original, body: attic.replace(/^format 1$/m, "format 0") });
        });
        await page.reload();
        await status("Ready to play");
        await play.click();
        await status(/Could not play Attic: line \d+:.*format/);
        const rejected = await page.evaluate(() => observedAudio.map(({ context, outputs }) => [context.state, outputs]));
        assert.deepEqual(rejected, [["closed", 0]]);
        assert.equal(await play.isEnabled(), true);
        assert.deepEqual(errors, []);
        console.log(`${name} rejection: ${await page.getByRole("status").textContent()} No output connection; context closed.`);
        await capture("rejected");
    } finally {
        await browser.close();
    }
}

async function main() {
    if (screenshots) await fs.mkdir(screenshots, { recursive: true });
    const server = http.createServer(async (request, response) => {
        const file = files[request.url];
        if (!file) return response.writeHead(404).end();
        try {
            const data = await fs.readFile(path.join(site, file[0]));
            response.writeHead(200, { "Content-Type": file[1] }).end(data);
        } catch {
            response.writeHead(500).end();
        }
    });
    await new Promise((resolve, reject) => server.once("error", reject).listen(0, "127.0.0.1", resolve));
    try {
        const url = `http://127.0.0.1:${server.address().port}/`;
        for (const [name, engine] of Object.entries({ chromium, webkit })) await check(name, engine, url);
    } finally {
        server.close();
    }
}

main().catch((error) => { console.error(error); process.exitCode = 1; });
