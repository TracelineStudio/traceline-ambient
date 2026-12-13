# Sound for a reading app

`SoundEngine` plays a generated scene or a written format 1 score from
text supplied by the app. It never opens a piece file. Scene, style and
cue names are exact and case-sensitive, and separate from notation.

| Field | Names |
| --- | --- |
| Scene | `polar`, `thriller`, `scifi`, `grotte`, `taverne`, `feucamp`, `foret`, `action`, `train`, `sousmarin`, `laboratoire` |
| Style | `lofi`, `ambient`, `folk`, `pulse` |
| Event | `battement`, `pluie_debut`, `pluie_fin`, `cloche`, `craquement`, `porte`, `pas`, `alarme`, `aiguillage`, `trompe`, `plongeon`, `bulles`, `arc` |
| Transition | `phrase`, `lente`, `immediate` |

Prepare the two halves on the control side. Give the app's one audio
callback the renderer and keep a serialized control producer in the app.
The app chooses the device and supplies its negotiated rate and a buffer
of interleaved Float32 stereo samples. Stop and drain the callback before
moving the renderer back to the control thread to drop it.

```rust
use traceline_score::{
    seed_from_text, Intensity, Scene, SoundEngine, SoundEvent, SoundState,
    Style, Transition,
};

let state = SoundState {
    scene: Scene::named("scifi").unwrap(),
    style: Style::named("ambient").unwrap(),
    intensity: Intensity::new(3).unwrap(),
    seed: seed_from_text("4f2a91"),
    silence: false,
};
let (mut control, mut audio) = SoundEngine::prepare(48_000, state).unwrap();
let next = SoundState { style: Style::Folk, ..state };
control.apply_state_at(24_000, &next, Transition::Immediate).unwrap();
control.trigger_at(27_000, SoundEvent::Cloche).unwrap();
let mut buffer = [0.0_f32; 256 * 2];
audio.render(&mut buffer);
```

`Intensity::new` and `intensity_from_level` reject everything outside
1–5. The levels map to 0, 0.25, 0.5, 0.75 and 1. Intensity is taken up
at the next loop start, band decision or harmonic turn, not on held notes.
A gain ramp can react faster, but cannot change notes already chosen.
`seed_from_text` is FNV-1a 64 over exact UTF-8 bytes: `4f2a91` becomes
`0x97e12fc417cf2010`. There is no normalization, trimming, or hex parsing.

## Train, underwater and laboratory

| Scene | Sound at level 1 | Change up to level 5 |
| --- | --- | --- |
| `train` | An interior roll, soft double rail joints and rare metal rubs | Joints tighten from every two beats to twice a beat; the roll and metal harden |
| `sousmarin` | Distant wash, muffled bubbles and the short reflection of a pool | The regulator exhales more often and the noise darkens; bubbles gather around the breath |
| `laboratoire` | Electrical hum, low bubbling, occasional glass | Two uneven machine cycles shorten, with more activity and soft sparks |

These three places are synthesised and work in all four styles. Train
joints use the style clock, including Ambient's virtual 80 BPM grid;
they do not change the music's tempo or phase. Lofi keeps its groove,
using synthetic keys and a rhythm box only in the three new scenes.
Older Lofi scenes still use their original instruments; timbres blend
when the same deck fades between the two kinds of scene.

Aiguillage plays rail strikes; trompe is a distant two-tone horn.
Plongeon adds a splash and submerged tail, bulles a cluster of small
resonances, and arc a soft fizz. Submit the five cues explicitly; the
continuous place does not trigger them. No cue changes the place. The
place glides between intensity levels, shares the transport fade and
freezes with the music after the silence ramp. A written score does not
inherit a generated place, even when it follows a scene. No notation
keyword was added. Rust consumers with exhaustive matches on `Scene` or
`SoundEvent` must handle the new variants.

See the [matched place sketches] for A/B takes at level 3 and the nine
unnormalised level 1, 3 and 5 excerpts.

[matched place sketches]: ../pieces/sketches/reading-places.md

## Play a written score

Keep the original `SoundState`, `prepare`, and `apply_state*` for scenes.
Use `ReadingState` to choose between a scene and a prevalidated score:

```rust
use traceline_score::{ReadingScore, ReadingState, SoundSource, Transition};

// Run on the serialized control producer; text comes from the app.
let score = ReadingScore::parse(text, 7)?;
let next = ReadingState { source: SoundSource::Score(score), silence: false };
control.apply_reading_state_at(48_000, &next, Transition::Phrase)?;
// Or start a fresh session with SoundEngine::prepare_reading(rate, next).
// Return to a scene using apply_state, or let ReadingState::from(scene)
// convert a SoundState and submit it through apply_reading_state.
```

A `PieceError` gives a line (starting at 1, or 0 for a whole-score error)
with a reason and a correction. Parsing rejects without publishing a
state. A score is reusable at any supported rate. Deck preparation uses
that session's rate, then publishes the prepared music. The callback
never parses, allocates, frees, waits, locks, or calls JNI. The control
producer reclaims retired decks; stop and drain before destroying a
session.

The score follows `play` and loops at `loop`, or the beginning if no
loop point is named. To play an introduction once, put it first in
`play` and put `loop` on a later section. `repeat no` is rejected, not
silently turned into a loop. Repair it with `repeat yes` and an authored
loop point, or keep it for the standalone player.

Exact UTF-8 text and the fixed seed identify the score. Resending that
target, even with a separately prepared handle, does not reserve a frame
or restart the music or its fade. After leaving a score, returning to it
starts at the beginning. A change to the text or seed selects a new
target. The seed fixes choices in `play` and `or:` and the synthesiser's
variations, not the written notes. A scene's style and intensity have no
effect on a written score. A later extension could let the author group
tracks by intensity level (1–5) and change which sound at the next
musical boundary, without restarting playback.

### Reading profile

The profile requires sections and accepts built-in synthesis, including
synthesised percussion. It refuses companion albums, sampled
instruments or kits even with a fallback, recorded instruments
(including `keys`), recorded voices and the `[lofi]` band. The additive
`piano` is not enabled without qualifying its worst-case load. The
profile also refuses generated parts, free drones, grain clouds,
`again`, and tempo curves. A steady tempo may differ by section. These
checks do not limit the standalone player.

| Limit | Maximum |
| --- | ---: |
| UTF-8 score text | 64 KiB |
| Parser expansion (source and expanded items) | 16,384 units |
| Sections / bars per section | 32 / 64 |
| Expanded `play` positions / choices per position | 128 / 4 |
| Tracks per section / versions per track, including varied takes | 8 / 4 |
| Marks scanned per step / note and percussion starts per step | 256 / 20 |
| Events per step, including internal messages and breaths | 32 |

A score uses one texture across all its sections: up to three built-in
monophonic tracks (an arpeggio counts as `sequence`), or `strings` with
up to six notes per chord. Both can add percussion. The voices in one
section can still ring in the next, so putting another texture in a
separate section does not fit the same score. Split the score instead.

Use the track's synthesiser and up to two oscillators per patch. The
waves are `saw`, `square`, `triangle` and `sine`. Named lines, `pad`,
instrument overrides and voice formants are outside the initial mobile
budget. Synthesiser curves can change only `rate` and `depth`. Leave
`swell`, `drift`, `track`, `bend`, `drive`, `chorus`, `still`, `delay`,
`walls` and `shimmer` at zero; the standard room and echo remain
available. These restrictions do not change standalone playback.

Limits apply after expansion, including copies, `like`, `or:` and
motifs. In a chord each note counts as a start. A section-wide limit
reports the section when it is the combination of tracks that exceeds
it. A score-wide texture limit reports the section that introduces the
conflict.

## When a change takes effect

- `phrase` waits for the next unrendered musical phrase boundary after
  the initial downbeat, then fades over 250 ms. Lofi uses the band's
  real chord phrase (16 to 19 bars). Folk and Pulse use their four-bar
  pattern. Free ambient uses four virtual 4/4 bars at 80 BPM (12 s)
  without moving its loops onto the grid. A score uses its next section
  entry or four-bar boundary, not the initial downbeat.
- `lente` starts at the accepted output frame and fades over four 4/4
  bars at the outgoing tempo (80 BPM for ambient). For a score, use
  the section tempo at fade start; a later tempo change does not bend
  the fade.
- `immediate` starts at the accepted output frame and fades over 50 ms.
  This is a mix duration, not a limit on preparation or device latency.
  Control renders 50 ms of a score ahead, or 100 ms for a replacement
  that may enter and leave in consecutive fades. While playing normally,
  each score replaces one buffered frame for each one consumed. During
  an immediate crossfade it consumes those frames without refilling.
  The buffer includes phrase and tempo markers; cues stay live and
  silence freezes consumption. Scenes are never rendered ahead. At
  48 kHz the longer reserve holds 4,800 stereo frames and their markers.
  This shifts preparation work off the callback, not out of the engine.

A new style, scene seed, or score target prepares a fresh deck on the
producer, never in the callback. At most two decks render at a time. Once
a session accepts a score, its two-deck limit also includes decks being
prepared, queued or awaiting recycling. Scene-only sessions keep the
original admission rules. A replacement opens under the transport fade
alone; the initial deck still has its usual opening.
Scene and intensity changes do not replace a playing deck or restart a
loop. A deck that has not started is prepared from the latest complete
target. A repeated target does not restart anything. For a scene change,
the shade glides and the two place signals crossfade; held notes are not
rewritten. Existing scores may keep using
`AmbientEngine::with_piece` and the separate `ta_player_v1_*` ABI.

`silence` uses a separate 30 ms gain ramp whose reversal starts at its
current gain. The ramp plays the music until zero, then freezes the deck
positions, the room and any ongoing fade. At resume, the latest musical
target is taken up with its requested transition. If a target supersedes
a frozen overlap, the old overlap ends at zero gain. Without a new
target, that overlap resumes unchanged. If both slots are occupied in a
session that has accepted a score, a request that needs a fresh deck
returns `Busy` without preparing or queuing it. Resume with the last
accepted target, let the frozen fade finish, then retry with a current
frame. Returning to the still-active score can cancel a muted, unstarted
target without another deck, provided no earlier queued wake can switch
the active score first. Output frames keep counting.

## Scheduling and overload

Frame 0 is the first output sample pair. The timestamped calls do not
round to a buffer boundary. Queued timestamps must be nondecreasing in
the state stream and the cue stream, independently. An identical state
request succeeds without queuing a command or reserving its frame.
Same-frame states stay in submission order and are read before cues.
`apply_state` and `trigger` address the first unclaimed frame at
publication; the returned
frame is the command time, not necessarily the start of its audible fade.
Save accepted frame numbers for reproducible playback. Give a timestamped
state enough preparation lead, and retry with a new frame if it is late.

| Result | Meaning |
| --- | --- |
| `Busy` | A musical target is queued, waiting for a phrase or fading, or publication lost bounded retries to render. Keep the latest desired state and retry from control. At zero gain, a session that has accepted a score also needs a free deck slot if the request requires preparation. |
| `Full` | The cue lane or separately reserved silence lane has 31 queued commands. Nothing is overwritten. |
| `Late` | The target frame has already been claimed, or exceeds the supported clock range. |
| `OutOfOrder` | The target precedes a command already submitted to that stream. |

A silence-only request uses its own lane, including while a fade is busy.
To mute without waiting for a busy musical transition, submit the last
accepted musical fields with only `silence` changed. If that target is
queued for a future frame, queue the silence at or after that frame; an
immediate request before it returns `OutOfOrder`. A combined change is
accepted or rejected as one command. Cues take the scene at their
start, including the incoming scene from the start of a fade. On a
score they take a neutral colour, with no added scene texture. `trigger`
never waits for an available voice: four may sound together, and further
cues are suppressed without cutting those already playing. Cues while
silence is requested are suppressed and not replayed. The cumulative
`missed_cues` snapshot counts accepted cues suppressed for those reasons;
queue rejections are separate. The two rain cues do not change the place.

The same seed, rate and accepted command frames produce the same PCM on a
given target for any block partition. Rust, C and other consumers share
the exact same text hash; PCM need not be bit-identical across targets.

## Measure callback headroom

Use the release native probe in the two bridge guides, at the same rate
and block sizes for each scenario: one scene, one score, scene–scene,
scene–score, and score–score. Run the score scenarios with both upper
textures: three monophonic lines with five percussion tracks, and
six-note string chords with all six percussion tracks. Both use tempo
300 and synthesiser-setting curves. Lines start every half step and
strings every step. The probe submits four cues together.
Keep the `--reading-budget` rows for solo playback and immediate fades:
these fades consume the score reserve. Also run `--reading-budget-live`
with `scene-scene`, `scene-score` and `score-score` at each block size,
using both textures for each score overlap. This times two seconds of
`lente` in each direction, with four cues repeatedly triggered together.
Both `lente` and `phrase` refill the score reserve while they mix; the
live probe times that synthesis, not the wait for a phrase boundary.
Compare each overlap only to the same mode and block's scene–scene row.
Compare the time spent in the callback, not the app's audio routing:
`p99`, `p99.9`, maximum, missed deadlines and process peak resident
memory. Require `p99` strictly below 1.5 times the comparable generated
case, maximum below half a buffer period, and no overruns on the slowest
device. A simulator or desktop reading is not a measurement on a phone
or e-ink reader. A timing result is not a listening judgment.

For the three places, append `[lines|strings] --place PLACE STYLE` to
`--reading-budget SCENARIO BLOCK` or `--reading-budget-live SCENARIO
BLOCK`. `PLACE` is `train`, `sousmarin`, `laboratoire` or `control`; the
control uses SciFi and Tavern. The probes keep the same style, level 5,
command schedule and four simultaneous `arc` cues in each pair. The
original invocations keep their timings, scenes and cues unchanged.

Run `scene` solo, `scene-scene` with a shared seed (one deck),
`scene-deck` with different seeds (two decks), and `scene-score` in both
modes (both directions, lines and strings). Use separate processes for
peak RSS. For each place, compare solo with `control` solo, one-deck
with `control` one-deck, and two-deck or score overlap with `control`
`scene-deck` in the same mode, style and block size. Use the raw
nanosecond values for the strict inequality. At minimum, include Lofi
and Ambient on the target e-ink reader. A skipped physical run is not
proof of the threshold.

To compare historical PCM, build the same `reading_history` example
against both revisions on one target. Compare stdout byte for byte. It
exercises the original eight scenes and cues and all four styles at
44.1 and 48 kHz, with fixed and varying blocks. The ignored
`scene_pcm_transcript` transport test adds its longer transition and
silence journey.

See the [iOS bridge checks](../../ios-bridge/README.md), the
[Android JNI and native callback guide](../../android-bridge/README.md),
and the [matched cue sketches](../examples/scores/reading-cues.md) for
reproduction.
