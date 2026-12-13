# Local AudioWorklet example

Play **Attic** with the Rust score engine in a browser. This example is
not a package or a website deployment. Its standalone Cargo workspace
uses `wasm32-unknown-unknown` with neither CPAL nor SoundFont synthesis.
It uses the engine's built-in instruments, including embedded samples.

From the repository root, with Rust and Python 3 installed:

```sh
rustup target add wasm32-unknown-unknown
bash apps/web/build.sh
python3 -m http.server 8080 --bind 127.0.0.1 --directory target/ambient/web
```

Open <http://127.0.0.1:8080/>. Wait for **Ready to play**, then click
**Play**. **Stop** closes the session; the next **Play** starts Attic
from the beginning. Stop the local server with Ctrl+C. The build obtains
Attic through the same pinned, verified catalog as the native examples.
Once staged, the browser fetches only from the local server. The server
must serve WASM as `application/wasm`; use loopback or a secure context,
not `file://`.

## What the host owns

- The page loads score bytes and compiles the module before enabling
  Play. The click creates and resumes the `AudioContext` before waiting
  for the worklet. The worklet instantiates once per session, copies the
  bounded input, checks UTF-8, parses via `Piece::parse_document`, and
  prepares for the actual context rate with seed 1 and stereo output.
  The processor constructor runs in the worklet, not the page, so this
  setup happens before the new node is connected and outside `process`.
- The node connects only after preparation acknowledges success. The page
  then sends a start message; earlier pulls leave the renderer at frame
  zero. A missing companion, malformed score or setup error leaves the
  node unconnected. The example does not accept external banks or load
  user scores.
- The processor caches one Float32 view of Rust's interleaved stereo
  scratch buffer after preparation. In `process`, it reads the supplied
  channel lengths and uses calls of at most 256 frames, copying into two
  browser-owned output planes. No parsing, memory growth, new arrays,
  or shared memory belong to this path.
- Stop disconnects the node and closes the audio context before allowing
  a new Play. Each start owns a fresh WASM instance; no renderer handle
  crosses threads. This is a one-score proof, not a way to hot-load or
  crossfade scores in an active audio graph.

## Checks

`node apps/web/checks/blocks.cjs` runs the staged worklet and WASM with
Attic at varied callback lengths, including lengths over the scratch
capacity. It checks that pulls before start do not advance the engine,
then compares exact PCM with a fixed-length schedule and checks that the
memory and view stay unchanged. It does not choose the browser's actual
callback sizes.

The local browser journey requires Node.js and Playwright's Chromium and
WebKit builds. For example, install the runner outside this project:

```sh
runner=$(mktemp -d)
npm install --prefix "$runner" playwright@1.58.2
export PLAYWRIGHT_BROWSERS_PATH="$runner/browsers"
"$runner/node_modules/.bin/playwright" install chromium webkit
PLAYWRIGHT_MODULE="$runner/node_modules/playwright" \
  node apps/web/checks/browsers.cjs target/ambient/web
```

The script starts its own loopback server and closes both browsers. It
checks actual Web Audio output and does not attest physical speakers or
how Attic sounds. Pass a second directory argument to save screenshots.

Use `wc -c` and `gzip -nc | wc -c` to measure the staged files, separating
the files loaded for playback from the included credit and licence files.
The lofi sample and piano table notices, and the score's attribution and
licence, accompany the build under `credits/`; the page links to them.
