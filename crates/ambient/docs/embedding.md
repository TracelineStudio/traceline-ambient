# Embedding Traceline Score in Rust

Use the existing `traceline-score` crate from `crates/ambient`. Pin the
reviewed Git revision in your dependency or use a local checkout. This
interface does not require a published crate or a particular audio host.

## Choose the interface

| What the host does | Use |
| --- | --- |
| Play a score in a desktop, mobile or web audio host | `Piece::parse_document`, `RenderSpec`, `AmbientEngine::prepare_piece` |
| Schedule reading music and cues against an output clock | `SoundEngine::prepare`, `SoundControl`, `SoundEngine` |
| Render a playlist to a file or another offline sink | `Playlist::parse`, `Playlist::resolve`, `ResolvedPlaylist::start_offline` |

These are entry points into one engine, not a player that owns your audio
session. The host chooses its device, owns the stream and its buffers,
and handles routing, interruption and restart.

The [local browser example](../../../apps/web/README.md) shows this split
with an AudioWorklet and the same Rust engine, without native playback
or SoundFont synthesis.

## Prepare a score on control

Decode incoming bytes as UTF-8 before parsing. `Piece::parse_document`
accepts `&str` and looks up the named companion through your resolver.
The parser does not use a filesystem, network or picker. The byte limit
is 1 MiB per score and per companion (`Piece::MAX_DOCUMENT_BYTES`), with
an additional limit on notation expansion. Bound reads on your side too:
the parser cannot limit how much memory a host allocates to obtain text.
This document path does not define the reading transport's input policy.

`PieceError.line` counts from 1, or is 0 for a document-wide error.
Missing companions point to the score's `album` line; companion syntax
errors name the inner line in `message`. Invalid UTF-8 is a host input
error, separate from `PieceError`, and need not be tied to a line.
An unsupported output rate is a `RenderSpecError`, not an input-text
error. The Rust render calls accept writable slices, not raw pointers or
capacity parameters; adapters must validate those before forming a slice.

```rust
use traceline_score::{AmbientEngine, Piece, RenderSpec, Spatial};

fn prepare(
    score: &str,
    companion: Option<(&str, &str)>,
    rate_hz: u32,
    seed: u64,
) -> Result<AmbientEngine, Box<dyn std::error::Error>> {
    let piece = Piece::parse_document(score, |name| match companion {
        Some((supplied, text)) if supplied == name => Ok(text),
        _ => Err(format!("supply the companion score « {name} »")),
    })?;
    let spec = RenderSpec::new(rate_hz, seed, Spatial::Stereo)?;
    Ok(AmbientEngine::prepare_piece(spec, piece, None)?)
}
```

A render spec takes the negotiated rate (8,000–384,000 Hz inclusive), an
exact `u64` seed and stereo or binaural placement. Binaural output is
still stereo, intended for headphones. The preparation call can also
validate raw `(rate_hz, seed, spatial)` arguments before engine allocation.
A renderer owns the prepared state, so the score text, companion and bank
do not have to live as long as it does. Load assets and prepare on control.

Supply `Some(&bank)` only with an already loaded `SoundBank`. The optional
`soundfont` feature enables SoundFont synthesis. Missing or unsupported
sampled instruments keep their existing stand-ins; an absent named
recording is silent. Before preparation, inspect `piece.players(bank,
rate_hz)` to see which instrument or recording will play each reported
part. Loading and inspection do not belong in the render callback.

## Render on audio, retire on control

- One owner mutates the renderer. Do not render concurrently or change its
  state from another thread while a callback is using it.
- `render` and `render_uninit` borrow caller-owned writable storage only for
  the call. Output is native `f32`, interleaved left then right, at the
  negotiated rate. Supply two samples for each frame. Both forms write
  every element, including an odd trailing sample, which is set to zero
  without advancing the frame clock. An empty slice advances no frames.
- Rendering a prepared score does not allocate, free, lock or block. Reuse
  buffers; if a device needs planar or integer audio, convert on the host
  side with storage prepared before the callback.
- Each complete frame advances `frames_rendered()`. This is the engine's
  clock, not the device's playback clock. `place()` returns the written
  position when available. `over()` means no more notes start, not that
  the release and room are already silent.
- Stop and drain callbacks before moving or dropping the renderer, and
  destroy it off the callback. Prepare for a new rate on control if the
  device changes. Compare exact PCM at the same rate and on the same
  target, not across devices or architectures.

Reading hosts use the separate `SoundControl`/`SoundEngine` pair. Prepare
it off audio, schedule through control, render on audio, and retire on
control. Its accepted frames, transition and cue behavior belong to the
reading API; score playback does not reimplement that contract.

## Resolve a playlist before offline rendering

Parse the [playlist text](playlist.md), then consume it with
`Playlist::resolve`. The lookup receives each file reference as written;
interpret it in the host's document context and return an owned `Piece`
or a `PieceError` (line 0 for a lookup failure). Generated styles need no
lookup. A failure identifies the zero-based entry index, name, reference
and diagnostic. A missing file never becomes a generated score here.

Only `ResolvedPlaylist` can call the new `start_offline` entry point.
The runner borrows the resolved playlist and optional preloaded bank.
`PlaylistRun::render` can prepare and drop engines during a transition:
use it on a worker or when rendering a file, not in an audio callback.
Existing live playback still prepares engines off audio and hands them
to a `Deck` for crossfading.

## Existing Rust APIs

`Piece::parse` reads trusted, self-contained text; `Piece::open` and
`Playlist::open` are file conveniences for tools and existing players.
`AmbientEngine::new`, `with_piece`, `with_bank` and `AmbientConfig` keep
their existing behavior, including clamping the output rate. The legacy
`PlaylistRun::new` still accepts the original playlist type; its score
files must first be loaded to avoid generated fallback.

The `playback` feature supplies the existing CPAL `Player`, including
live playback. Bank tooling, loudness and finish tools, analysis,
individual tracks and the command-line examples remain available
separately from these embedding entry points.
