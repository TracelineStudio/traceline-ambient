# Roadmap

What Traceline Score is meant to do next. An entry says what is wanted
and why, not how. What is built is kept to a line or two, so that what is
left is read against it; how it was built is in the commits.

The gaps of the piece notation itself are not listed here: they are in
[`notation.md`](notation.md) § *What the format cannot do yet*.

Last gone through on 2026-11-28, against the commits of that day.

## Where things stand

- **Three kinds of piece in one notation**, written, generated and groove,
  and pieces that mix them. Thirty shipped pieces, an album of eight, a
  smaller one of three and a piece in four parts among them, and five
  playlists.
- **A player** that plays a piece or a playlist, reloads a file as it is
  saved, and places the sound for headphones or loudspeakers by itself.
- **A renderer** that writes a piece or a whole playlist to a file.
- **A versioned general SoundFont package** can be built from its pinned
  recipe, with complete upstream notices in both files. See the
  [distribution guide](../bank/README.md). The iPhone player offers the
  published general package as an optional Wi-Fi download for fresh
  playback runs. Built-in sounds remain the default. The package does
  not add a new sound choice judged by ear.
- **Four wind colours** for sectioned pieces: the original `classic`,
  `breeze`, `gusts` and `whistle`, chosen by `wind-profile` in the header.
  Three matched sketches propose the new colours. Tide uses `gusts`
  and Attic uses `whistle`, with their notes and wind levels unchanged.
  Measurements and compatibility checks are not an ear's approval.
  Solstice gives a colour to each of its parts: `gusts` under the widow,
  `breeze` over the lion with its wind at four tenths, `classic` in the
  finale. The author kept that on 2026-11-29, from excerpts rendered in
  each colour.
- **Reading scenes** keep the score names separate from the app names.
  Tavern adds moving filtered air and a low fire; Action adds a drum
  pattern under free ambient. Folk uses spaced plucked arpeggios in major
  modes unless Action takes precedence. Pulse uses a straight synthetic
  bass and a quiet rhythm box. Matched renders measure timing and levels;
  the [sketches](../examples/scores/reading-palette.md) are not yet choices
  by ear.
- **Train, underwater and laboratory** add synthesised places and five
  text-triggered cues. Lofi uses synthetic keys and drums only in the
  new places. The [matched place sketches] let the author compare two
  variants and three strengths by ear. No author listening decision or
  physical e-ink reader timing has been recorded.
- **The [reading transport](reading.md)** schedules scenes, written
  synthesis scores and cues by output frame. The app supplies score text;
  the engine validates it on control and loops it at its written point.
  The C ABI serves iOS and the Android callback; JNI stays on control.
  The [cue sketches] offer matched takes. The reading profile's timing
  probes measure callback work, not how transitions sound. The first
  mobile run exceeded the relative p99 budget on iPhone despite no
  missed callbacks. The reduced texture profile still exceeded the
  relative budget for fades at 128 frames. The renderer now skips the
  unused voice group and updates modulation without rebuilding patches;
  that change also missed the relative target at 128 frames on iPhone.
  With score frames prepared ahead of immediate overlaps, all iPhone
  score scenarios met the budget at 128 and 256 frames, including fades
  with live synthesis. One solo-scene call took 2.933 ms in a 2.667 ms
  period, so the full matrix failed. The iPhone ran `d6852d2`, before
  integration with the shared native render loop. The integrated binary
  has not been timed on iPhone. No physical Android phone was measured.
- **About two hundred tests**, run by hand: see the last entry.

[matched place sketches]: ../pieces/sketches/reading-places.md
[cue sketches]: ../examples/scores/reading-cues.md

What a day of listening settled, and should not be undone without an ear:

- A melody belongs near the middle, in stereo and on headphones; the
  width comes from the echo, the strings and the drums.
- Parts with a tempo are never heard together at full strength: one is
  left at its own end, over a section made to be left.
- A note is never said again faster than half a beat in a varied line.
- New melodies are proposed several at a time, as sketches, and chosen by
  ear; slides are used sparingly in them.
- What plays behind a melody must vary from piece to piece in what it
  plays, not only in its sound.
- What is played to its end, an album or a piece, ends without a tail:
  after its last chord the sound dies in a few seconds, and nothing
  comes up over it, the wind least of all. A wind coming up is for
  leaving a part that another follows.

Read on 2026-11-29 against what a tool for making records is asked for,
which this is not yet. Four entries came of it: a way in and a way out, a
desk the piece sets, a tool that is installed, and a piece that sounds
tomorrow as it does today.

## A player for piece files, with playlists

Built: a playlist of pieces and styles, each with its mood and the fade
that brings it in, played by the clock or changed from the keyboard; an
entry counted in `passes` rather than minutes, left at the piece's own end
so that the next comes in over its last section; a playlist that ends
(`repeat no`) and goes down to silence; a piece's own `level` beside
others; the whole of it written to one 16-bit file by the renderer. See
[`playlist.md`](playlist.md).

What is left:

- **A change asked from the keyboard waits for nothing musical.** By the
  clock an entry can now be left at its end; `n` and `go` still start
  their fade at once, in the middle of a phrase.
- **Moving within a piece on demand.** Built, for whoever works on a
  piece: the player goes to a section, stays in one until it is let go,
  goes to a time, where the piece is then exactly what it is there, and
  leaves any of its sounds alone or out (`from`, `loop`, `solo`, `mute`).
  Left: a move to a section is taken on the next step, not at the next
  bar or the end of a phrase, and what was sounding is left to end; that
  wait for a musical moment is the same need as a live event, below.
  Going to a time is worked out at thirty times the speed of the music
  and no faster. The three drums are left alone or out together, and so
  is the band of a groove. A sound that gives way under the kick still
  does when the drums are left out, since leaving a sound out changes
  what is heard and not what the piece does: whether a bass that dips to
  a kick no one hears is what is wanted is for an ear to say.
- Two pieces in different keys still overlap for the length of a fade.
  Leaving a piece at its end, over a quiet section, hides it; nothing
  makes the arriving piece take the key of the one that leaves.
- Coming back to an entry starts it again: a place is not taken up where
  it was left.
- **An album that also goes round.** The Nebula playlist ends, as an album
  does; to write to it for hours it needs a second playlist, or a setting
  that says how many times it is played before it stops.
- The end of a playlist is timed by the clock of the machine in the
  player, and to the frame only in the renderer.
- No random order; the playlist file is not reloaded while it plays.
- The renderer writes WAV only. The album was made an MP3 with a tool
  from outside; a compressed format of the renderer's own is not needed
  as long as that is one command. What a distributor asks beyond that is
  in the entry on a way in and a way out.

## A somewhat graphical editor for piece files, built with GPUI

A first desktop player lives beside the engine in `crates/player`, using
GPUI directly. It opens local scores with a native file picker and shows
the title, state, elapsed time and section, with Play, Stop and Volume.
The charcoal-and-green window uses the existing player and built-in
sounds; it does not edit scores. Since 2026-12-01 it reads the open score
again each time it is saved, and has a switch per section to stay in one
and a switch per sound to take it out of what is heard or leave it alone:
what the `play` example does from typed lines, for whoever changes a
score in a text editor beside the window. Its display says where to
listen in the harmony of what is written, as `check` reads it from the
text, and says it again with each saved version. Its tests cover the
reading again, the state kept and that reading; the switches and the
reading were seen in the native window on macOS. The author tried it on
Landing and on Lantern the same day and found it good; what was found
wanting on Landing is below. The native window and
controls were checked on Linux with X11 and a clocked null output, and
on macOS with a runtime-shader debug build driven by events posted inside
the app. The Mac check opened a score, played, stopped, changed volume,
kept playing after an invalid file, and closed cleanly. Callback readings
were measured, not heard. Windows remains unchecked. The later marker
journey and its recorded-audio listening result are described below.
Library callers can set the gain for the first sample with
`Player::start_engine_with_volume`. For ordinary Play and marker Replay,
the desktop player shares the window's current gain through
`Player::start_engine_with_shared_volume`, so a mute after preparation
still reaches the first callback.
The desktop marker entry below describes the project-owned macOS Quit
protection and its reviewed native checks. See the player README for the
checks and listening journey. On macOS,
`crates/player/install-macos.sh` now builds a release app in the user's
Applications folder, with runtime shaders and embedded sounds. Its
installed window was checked outside the source folder, without playing
audio; that launch is not a listening check.

New scores use `.tlscore`. On macOS and iPhone, the installed player
registers it as a text score it can view. The viewer opens one score and
waits for Play. Older `.tlambient` and score `.txt` files still open by
hand. The iPhone reads
external scores without looking for companion files; bundled score taps
still play. This changes opening, not the sound of a score. A player
reader for playlists or packaged albums is still separate work.

A piece is still written in a text editor; a graphical score editor is
left for later.

Noticed by the author on Landing on 2026-12-01, of the switches for
sounds, and built on 2026-12-02:

- **The band of a groove was one sound.** In a lofi piece the piano, the
  bass, the drums and the melody are all the band's, so its switch took
  out nearly everything, and nothing left the bass alone or the drums
  out. Each player now has a name `heard` decides and the band's mix
  obeys: `keys`, `bass` and `drums`, with `band` for the three. `bass`
  and `drums` are also the machines of those names, so one switch is
  the bass whoever plays it. A player is turned down before the tape,
  and the hiss and the crackle stay while one of them is heard. With
  everything heard the render is identical to the bit: thirty-four
  renders, every shipped piece, Attic whole and for headphones, and the
  lofi style on two seeds. Tests pin the names and that each player is
  heard alone and left out. Measured and tested, not heard: no one has
  listened to a player alone. Left: the melody apart from the chords,
  both being the piano's, and the hats apart from the kick and the
  snare.

Done since, on 2026-12-01: the window has a switch only for the sounds
the piece gives something to play, which `heard` says: Landing, which
wrote no line of its own then, showed `wind`, `band` and `place`, and no
longer the synthesisers it wrote nothing for. Tests pin the list; the
window was not looked at again and nothing was heard, as no sound
changes. The command-line player still takes every name.

Wanted: an editor for piece files with some graphics to it, built with
[GPUI](https://www.gpui.rs/), the Rust interface toolkit of the Zed editor.
The text file stays the piece: the editor is another way to read and write
it, not a second format.

- GPUI was chosen for the player. No public MoonlightHQ toolkit could be
  verified; Anomaly's Rune is a newer alternative, not the Rune scripting
  language. Neither is a dependency.
- Open questions: what is drawn and what stays text (the sections along a
  timeline, the drum grids, the curves, the parts and their levels per
  section are the obvious candidates); whether the text is edited in the
  window, which needs a text area of several lines that the player does
  not have; where the playhead is shown. It plays the piece itself, with
  the hot reload the `play` example has. The player already lives in a
  separate app crate, keeping GPUI out of the engine's default
  dependencies.

## A format a musician composes in

The notation was built up feature by feature, and it reads like it: three
kinds of piece, a dozen kinds of line, and words that are the engine's
rather than a musician's.

Wanted: that a musician can sit down with the reference and compose, not
only tweak a shipped piece.

Built: named motifs, moved by degrees of any of twelve scales, slowed,
quickened, turned over, reversed, cut down, varied, or played without
the strengths they are written with; an album file that several pieces
take their motifs and sounds from; sections that take from one another,
and backings written to be taken.

What is left:

- Chord names (`Dm7`, `F/A`) beside spelled chords.
- **A chord by its degree, which the band follows.** Built on 2026-11-30:
  a `chords` track takes a degree of the key, `2:32`, and the band of a
  piece with sections plays its bars on it, where it drew chords of its
  own. It came of reading the band against Band-in-a-Box, where the
  writer says the harmony and a style plays it. Heard: the author
  listened on 2026-11-30 to the sketch `attic-chords-degrees`, Attic on
  the chords its band draws at seed 1, and, asked whether sections that
  open on their own chords are worth a harmony that comes round the same
  every 104 seconds, found it convincing. Measured: 58 renders, of the
  shipped pieces, two sketches and the two styles, are the same to the
  bit before and after, and no shipped piece wrote a degree then. The two
  sketches beside it, spelled chords and chord names, are not built.
  Whether Attic itself takes a grid is not said. Left: a chord outside
  the key, a chord shorter than a bar, and a bass on another note than
  the root. Chords that change from one pass to the next need nothing
  built: a second section, `like` the first with other chords, and a
  choice in the `play` line. Two sketches of Attic do it, proposed on
  2026-11-30: `attic-chords-vary-whole`, where the second section has
  another progression, and `attic-chords-vary-endings`, where it has the
  same four bars and another close. Heard: the author listened that day
  to an excerpt holding both, then to *endings* as it plays, and kept
  *endings*. Measured: at three seeds, the band is on the degree written
  for the section played on each of their first 113 bars. Landing is
  written this way. Found on the way, at three seeds: a phrase the
  band draws is at least its bars, not exactly, so Attic's `phrase 8`
  does not keep its chords in step with its sections for long.
- **A phrase of chords that is its bars and no more.** Built on
  2026-11-30. The band plays the last chord of a phrase to its end: of
  10 000 phrases of eight bars, 39 in 100 run over, by one to three bars.
  Under Attic's sections of eight bars, one section in eleven opens on a
  phrase at seed 2 and four at seed 3. `cut`, after the bars, cuts that
  chord where the phrase ends: `phrase 8 cut`. Heard: of two ways to keep
  a phrase to its bars, cutting its last chord or holding the one before
  it, the author kept *cut* on 2026-11-30, from a reel of bars 5 to 12 of
  Attic as it ships and of each way, at seed 24. The other is not built
  any more. Attic writes the word since that day, on the author's word
  after the reel, whose first two takes are Attic before and after at
  seed 24. Measured: with the word, every one of the first eleven
  sections opens on a phrase at seeds 1 to 3. Of 58 renders one changes,
  Attic at seed 2. At its default seed Attic is what it was, to the bit,
  until bar 73, 3:53; the tavern of the adventure playlist changes at
  1:18, and the evening playlist at 30:23, soon after Attic begins
  there. `check` does not mark Attic: 5.4 dB, against 4.7 before. Heard
  too, the same day, before it was committed: bars 69 to 78 of Attic at
  its default seed, as it was and then as it is. Not heard: Attic
  further on, and in the two playlists. Left: the lofi style, whose
  phrases run over one time in two, does not write the word.
- **A piece written on a grid.** Proposed on 2026-11-30, as three
  sketches to choose from by ear: `landing-major`, `landing-minor` and
  `landing-lydian`, one lofi piece on the same band, tempo, form and
  seven notes, at home on F, on D or on B flat. Every section writes its
  chords as degrees and closes two ways. Nothing was built for them.
  Heard: the author listened that day to the first 1:48 of each, and to
  *major* as it plays, and kept *major*. Measured: the band is on the
  degree written on each bar looked at, and `check` marks none. By
  reading, each wanted one of the things left above: *minor* a chord
  outside the key, *lydian* a bass on another note than the root, *major*
  a chord shorter than a bar. *Major* shipped that day as
  `pieces/landing.txt`, on the author's word and under the title the
  sketches had: the same music, to the bit, as the 1:48 that was heard.
  It is kept as a sketch since 2026-12-02, on the author's word again,
  as `sketches/landing.txt`: the same file but for its header.
  `check` does not mark it: 5.2 dB. Not heard: Landing past its first
  chorus, at another seed, or at another tempo than the three sketches
  shared. No playlist plays it.
- **A theme for Landing.** Proposed on 2026-12-01, as three sketches to
  choose from by ear: `landing-theme-call`, `landing-theme-line` and
  `landing-theme-riff`, eight bars of melody on a `lead` over the head,
  on the band's own electric piano, opening one way and closing two, as
  the chords do. Nothing was built for them: a section's tracks play over
  the band, which no shipped piece had asked of it. Heard: the author
  listened that day to a minute of each, the theme closing open and then
  at home, and kept *line*, one long phrase of few notes. It stays a
  sketch, on the author's word of 2026-12-02, and so does Landing, kept
  as a sketch since that day, which writes the theme since, on the
  author's word again. Measured: every note is in the key, and every
  held one on its chord but an eleventh; the theme stands three decibels
  under the band; `check` does not mark Landing. It changes at 0:12,
  where the theme comes in, and with the theme muted it is the file it
  was, to the bit, over six minutes at two seeds. Found on the way, by
  `check`: at its usual level the theme stood four decibels above the
  band, and its long notes came back by up to 8.6 dB in the room that
  moves; `still 1` and a harder strike hold them under a decibel. Not
  heard: Landing as it plays, where the theme comes once a chorus and
  its two closes by chance.
- **A track is taken whole.** A section takes another with `like`, or
  one of its tracks with `as`, and an album holds backings its pieces
  take from: Nebula's four chords and its held bass are written once, in
  the album, and its renders did not change by a sample. What is not
  shared is what differs by a little: a bass taken cannot be moved onto
  other chords, so the walking bass is still written out for each
  progression, and three drum grids are no shorter taken than written.
  Solstice plays the same eight bars over C where they were
  over A, which is its whole point: its chords and its bass are written
  out twice.
- **What is chosen rather than measured is set once for the piece**: the
  kit, a wave, a vowel. A section cannot change kit. A voice goes from
  one vowel to another since 2026-12-03, a note each, in an order set
  once for the piece: a section cannot give it other vowels.
- **A written line on an instrument.** Built on 2026-11-29: the sound
  block of a line of single notes names an instrument, sampled, struck,
  the recorded piano or a string machine, and the line's notes go to it;
  without a bank the line falls back on its own synthesiser, to the bit.
  The level a line is played at was set by measure, so that a cello
  stands where the lead stood. Used since in Solstice, where the widow's
  theme is a viola and the lion's a horn, each chosen by ear among three
  recorded instruments. Left: such a line has no tape echo, no slide and
  no place of its own for headphones. Measured in Solstice: two voices on
  one horn stand at the same spot, where of the two synthesisers the
  second stood 5 dB to the left. And a level moves a recorded line twice
  as far as it moves a synthesiser: set 4 dB lower an oboe fell by 8, and
  a choir set 4 dB higher rose by 8. It is how hard the line is played
  and nothing else, so a line was no louder than its hardest note. Built
  on 2026-11-30, for that: `strike`, a setting of the line, says how hard
  it is played apart from its level, which is then its place in the mix,
  glides as a synthesiser's does, and makes a held note grow under a
  curve. A piece without it renders as it did, to the bit, checked on
  ninety-seven renders. Measured, not heard. Left: a generated part still
  has one level for both, which is why the choirs of Solstice are set as
  they are; and no strike is harder than the engine strikes. The pad and
  the strings cannot be given an instrument; and the six instruments a
  loop makes for itself cannot play a line. More than five lines, each
  with its instrument, is the entry on the desk.

  Built on 2026-11-30: a note said again on a recorded instrument is let
  go at its own time. The player a bank is read by lets go of a key, not
  of one note on it, and a lead holds each note until a little after the
  next has started: of a note said twice running, the second was let go
  with the first, as it began. On the bank's horns a short D after a long
  one ended 26 dB under the same note moved to E, and is now within 2;
  of a triplet after a held A, the last two notes were 31 dB under what
  they are now. It was so wherever two notes of one instrument met on a
  key: of two loops of a generated part, the one whose time was over
  first ended both. A key that is held is now played on another channel
  of that player, so nothing is cut short for it either. The engine's
  own instruments keep a voice to each note and never did this, measured
  on each one a line can name.

  Rendered before and after with one seed, twelve minutes of each piece
  that asks the bank and three of the others. With no bank the
  seventy-eight files read as pieces are the same to the bit. With our
  bank, or with a general one, thirteen of the fifteen that ask the bank
  differ and every other is the same to the bit: the three parts of
  Solstice and six sketches of them, the march, the chorale and the
  ostinato among the epic sketches, and `piano.txt`; not Chapel. What
  comes back is on bowed and blown instruments. In Solstice III the
  viola says a D twice and the second, two and a half seconds long, was
  let go 37 ms after it began; its horn says a C twice, further on than
  the album goes. The march says eighty-three such notes on its horns
  in twelve minutes and twenty-four on its trombones, the chorale two
  hundred and fifty-one on its brass and its timpani. A plucked or
  struck note rings on once let go, so little was lost there: what
  changes is some 30 dB under the music for the piano, 57 for the harp
  of Solstice II and 75 for the plucked strings of the ostinato. As its
  playlist plays it, the album differs in four places: at 6:18 and
  6:46, where of two cellos on a low C one is now held two or three
  seconds longer; at 11:40, a harp note, by nothing that can be heard;
  and at 17:32, the viola's D. Measured, not heard: Solstice was heard
  and settled with those notes missing, and so was the march.
- **A piano written as a piano: chords on a line, and a pedal.** Built
  on 2026-12-02, after three sketches for a piano alone had to spread it
  over the five lines of single notes and hold every note by hand. A
  line that an instrument plays writes chords as the strings do,
  `[f4 a4]:8`, its notes struck together. A chord is refused, with what
  to write, on a line that a synthesiser plays or would play without a
  bank. And a section writes a pedal, a track of spans: `pedal: ped:16`
  alone is the pedal changed on every bar. Under it a note rings on once
  its key is let go, until the pedal comes up: on the engine's piano, on
  a bank's pianos and on the recorded electric piano. A synthesiser does
  not hear it. How the pedal is spelled was chosen by eye among three,
  from `sketches/notation-piano.md`. `sketches/piano-song-pedal.txt` is
  the song of those sketches written so: the same notes on two lines and
  a pedal, where the first takes five. Measured: a piece that writes
  neither renders as it did, to the bit, on the first minute of the
  twenty-nine shipped pieces, the first three of the five albums, two
  seeds and fourteen renders of sketches and of pieces with a bank; and
  the song as first written is still the file the author heard, to the
  byte. Against it the song with a pedal is as loud, within 0.2 dB.
  Given the two in one file, the song as first written and then with the
  pedal, the author kept the one with the pedal (2026-12-02).
  Left: a chord has one strength, and nothing spreads one from the
  bottom; one pedal for both hands, which comes up where its section
  ends; no chord in a motif. The strings that answer when the dampers
  are off came after: see the next entry.
- **Under the pedal, the piano's free strings answer.** Built on
  2026-12-02. With the dampers off, the strings that are not struck ring
  with those that are, where they have a partial in common. It could
  not be measured: the recording the piano's table is drawn from holds
  its notes one by one and none with the pedal down. So it is a model:
  each partial of each string that has a damper, its first eight up to
  8 kHz, is a resonator at the frequency the table gives it, ringing as
  long as the table says that partial lingers, and what the piano sounds
  drives them while the pedal is down. A change of pedal stops them.
  A piano has one set of strings: the engine keeps one for a piece, and
  gives it what every line on its piano sounds.
  How loud they are was chosen by ear and by nothing else: given four
  bars of `sketches/piano-song-pedal.txt` with no reverberation, three
  times in one file, without them, with them 24 dB under the piano and
  with them 14 dB under, the author kept the 24 (2026-12-02). That file
  was made outside the engine, from its render; the engine's own answer
  is as loud within half a decibel, and differs from the one heard by a
  sound 14 dB under the answer itself. Then given
  `sketches/piano-rocking.txt` as the engine plays it with them, under
  the reverberation the piece has, the author said that it holds
  (2026-12-03). Only the engine's piano has it: a bank's piano is its
  notes one by one. A piece that writes no pedal renders as it did, to
  the bit; the five sketches that write one on the engine's piano
  change, as meant. Left: the strings are given the piano's sound and
  not the keys struck, so a string that is struck answers itself too,
  which a piano's does not; no half pedal. And it costs: some five
  hundred strings a side are worked out for every frame the pedal is
  down, and a piece for piano alone that pedals throughout takes nearly
  twice the processor it took, measured on a machine busy with other
  work.
- **A lighter touch on the same grand.** Three [pedal song sketches]
  keep the notes and placement: the grand as it was, both hands struck
  at about 89% of their original strength, and the lighter touch with a
  6 dB cut at 1.4 kHz. Nothing changes for an existing score.
  Measured: at seed 7 and 48 kHz, the original score and the pinned
  grand render to the same PCM. With each hand measured alone, the gap
  between them stayed within 0.05 dB of the original. The darker clip
  took a further 0.87 dB of gain. All three decoded clips measured
  −22.46 LUFS, with peaks at or below −5.66 dBTP. Both output modes gave
  the same samples for these scores. The piece check passed; both hands
  had held-note returns to listen for, as on the original.
  Heard: the author kept the pedal version over the one without a pedal.
  These three touches have not been judged by ear; note clarity and the
  sound under the pedal are still for listening.
- **The drone stays on the tonic.** A section sets how loud it is, not
  its note. Where the bass of Solstice leaves A for C the drone can only
  be silenced, not carried there. Measured on 2026-11-30 in the three
  parts of Solstice: where a note of the drone stands a semitone from
  the written chord. Three of those places were heard by the author, each
  with the drone and without it. In the storm of the first part the A is
  held twice for 32 s under the chord of B flat, at its loudest: it does
  not rub, and stays. By measure that chord hardly sounds: it is written
  on a silent track, and only the flame plays its B flat, 20 dB under
  the drone. In the finale the drone is on E, and in `close` it stood
  under the F of the chord and of the widow: the end grated a little and
  was better without it. Of four versions of the ending the author kept
  the one where the drone steps out of `close` and comes back on the E
  of `alone`, over the drone held through, out of `alone` instead, and
  out of both. It changes the last half minute of the album and nothing
  before. By measure the drone is 5 and 12 to 15 dB under the rest in
  the three chords with an F of the finale's `meeting` and of its
  `answer`, 3.6 s each. `meeting` was heard too, as written and then
  without its drone: the author had no clear preference, and the drone
  stays there. Not listened to for this: `answer`, and the short
  stretches of the first part, where by measure the drone is 7 to 16 dB
  under the rest. The measure took the drone for the tonic at first, and
  so missed that the finale's is on E: it now reads the notes the
  drone's layers hold.
- **A loop reads the chords ahead.** Built on 2026-11-29: a loop that
  comes round on a written chord takes, among its notes, one that will
  not come to stand a semitone from a chord it is held over. Found by
  measuring Solstice, where a cello took its note on one chord and held
  it against the next. Read within a section at first: the author heard
  excerpts of Solstice before and after, found it better and kept it for
  every piece. Read on past a section's end on 2026-11-30, into every
  section that may follow where the order offers a choice, since a bell
  still rubbed, lightly, where the lion's `camp` begins. As the albums
  play them, and Mirage with the default seed, it changes eighteen notes
  of Solstice, eleven of Nebula III and nine of Mirage, and leaves
  Nebula VI and VII untouched. Heard by the author on 2026-11-30, on a
  reel for each of the five pieces that plays every changed place as it
  was and then as it is, and accepted. Shore was said untouched as well,
  read over its first two minutes, and it changes after them. Found on
  2026-11-30, when the music was rendered again to be published: nine
  minutes of Shore with the default seed, before the rule and after it,
  are the same up to 2:33 and differ from there to the end. In nine
  stretches of two to eight seconds, from 2:35 to 8:17, what differs
  stands within 12 dB of the music. The whole is as loud as it was, to
  0.02 dB, and its highest peak is lower, 0.39 of full scale against
  0.46. Not heard: a reel of those places, as they were and then as they
  are, was made the same day. In Solstice the only loop still held half
  a second or more a semitone from its chord is the horn of the storm,
  written to be. `check`, which plays the stand-ins, now marks the lion:
  its second seed stands 6.2 dB above itself where `camp` begins,
  against 5.7 before; rendered with the bank, that stretch did not move.
  Left: a loop knows the chords, not the melody: in the finale's
  `answer` a cello still holds an F under the E of both voices, which
  was heard and seemed fine.
- **A loop's note may leave its part's register.** The register says
  which notes the loops are given; on a written chord the nearest note of
  the chord is taken wherever it is, six semitones outside at most.
  Measured on 2026-11-30 in the eight pieces that have parts and written
  chords, with the seeds the playlists give them and Mirage with the
  default one: 30 of the 668 notes their loops play, all on a written
  chord, by five semitones at most. Among them the B flat and the A
  under the lowest string of Solstice's cellos, and the E of the men
  that the finale ends on, a third above their register. Two ways of
  keeping a loop inside were tried outside the repository, the nearest
  note inside and the same note an octave nearer: each changes those 30
  notes and no other. The author heard the cellos of the storm the three
  ways and kept them as they are. Three other excerpts were made, of the
  finale's women and men and of the chime of Nebula III: nothing was
  said of them. The notation said that a register is the lowest and
  highest note: it now says what the engine does.
- **A loop does not know the melody.** It reads the chords, now and
  ahead, and neither the notes a written line sings nor when it sings.
  Measured on 2026-12-01 in the eight pieces that have loops and a
  written line, with the seeds the playlists give them and Mirage with
  the default one, each played twice through and the parts of Solstice
  once, the colour parts left out. A loop holds a note a semitone from
  a note of a line for half a second in each of the first two parts of
  Solstice and 9.6 s in its finale, 4.7 s in Nebula III, under a second
  in Nebula VI and in VII, never in Shore, and 78 s in Mirage, most of
  it in stretches shorter than a second. In stretches of a second or
  more that is 5.6 s in the finale, 2.9 s in Nebula III and 10.5 s in
  Mirage, the longest of them 2.8 s. Heard: the finale's alone, the
  cello's F under the E of both voices. The repository's measure reads
  Solstice only: the five other pieces were measured the same way
  outside it. Nothing is wanted of this. Where chords are written a loop
  holds a note of the chord and no other, so a line that passes a
  semitone from a loop passes a semitone from the chord: a tension
  written with the line. Two things would be possible, and neither
  before an ear points at a place:
  - **A loop that keeps clear of the line.** It stays out of the octave
    a line sings in, or waits while the line sings. No one asked for it,
    and no measure calls for it.
  - **The long notes of a line read as the chords are.** The reading
    ahead already knows where the playhead is, so by the look of it this
    is little work, the day a held note is heard to rub against one.
- A motif whose notes are not in the key cannot be moved onto a chord.
  Three pieces write out a figure for one chord for that reason: where
  the sequence sits on F in Mirage, on C and on A in the album. Built on
  2026-11-30: `in`, a word after a motif, plays it in another scale on
  the piece's own tonic, `pulse down 3 in harmonic-minor` being the
  figure on the dominant of a minor key. Checked on the two sketches
  that wrote that figure out: taken by the word, each renders as it did,
  to the bit. Not tried on the three pieces, which still write theirs
  out. Left: the scale changes and not the tonic, so a motif is not
  played in another key for a passage, though a whole section now is,
  under *Music that marches and rises* below; and the scale asked for
  has as many notes as the key's.
- **What a take adds, read and not heard.** Built on 2026-11-30: `check`
  reads the harmony of what is written, without rendering it. It says
  where a chord starts over a bass note it does not have, and what the
  takes of a varied line add a semitone from a note another track plays
  with it. Run on every shipped piece: the bass is on the chord at each
  of the 255 places a chord starts over it, and still at each of 479
  when the takes of a varied bass are counted, which the tool does not
  read. Four notes are added for a beat or more: two in Mirage, where
  the line as written holds the same two notes, one in Nebula V and one
  in Nebula VI. The counts are measured. The two Nebula takes are
  written out to be heard, in
  `sketches/check-harmony-horizon.txt` and `-joy.txt`, and
  `check-harmony.md` beside them has the counts, with three other things
  `check` could say and why they were left.

  Heard on 2026-11-30, Nebula VI. The take draws a G natural from the
  key the piece names, A minor, in a section that is in A major. It was
  set beside the same take with its G made sharp, in two renders alike
  to the sample until that note, the notes a take adds at the strength
  a take gives them. The author kept the G natural. So nothing here
  asks for a section to have a key of its own.

  Heard the same day, Nebula V. The F a take slips in over the E of the
  strings' chord was set beside the same take without it, in two
  renders alike to the sample until the F. The author heard a passing
  note and no fault. So nothing asks for a rule in how a take is made,
  and both marks stay what `check` says they are: places to listen.
- **How a section and a piece end, read and measured, not heard.** Built
  on 2026-11-30, after a piece in four parts was first heard through. A
  kick written four bars long in a section of eight came round, and its
  three strokes were heard a second time under the last chord as it
  died; and the choir took ten seconds to die where five were kept.
  Neither asks for a rule: a short track repeats, which is how a pattern
  of one bar is written, and how long an ending rings is for the ear.
  `check` points at both. Without rendering, it says which tracks have a
  length that does not divide their section's, their last pass cut
  short, and which come round once every other track of their section
  has started its last note. Rendering, it plays each written piece
  through once, and with `--playlist` a playlist that ends to its end,
  and says how long the sound rings after the last thing written
  starts: until it is 40 dB under the loudness of the whole for good, as
  a number with no mark.

  Counted on the 95 files of `pieces/` and `pieces/sketches/` that read
  as pieces, 26 shipped and 69 sketches. No track is cut short. One
  comes round with nothing else left to start: the hat of Shore's
  `drift`, a pattern of one bar in a section of sixteen, whose last bar
  falls where the bass rests. A row says how long the track is beside
  its section, which is what tells that hat from a slip. The slip that
  was heard is marked when it is written again, in a section of six
  bars and of eight, and with the choir held under it to the end. That
  is why the other tracks are counted where they start their last note
  and not where it ends: counted where they end, the same one hat is
  marked, and a slip under a chord held to the end is not. Counted note
  by note rather than pass by pass, on the 86 files there were when it
  was tried, 38 tracks in 21 files were marked, which is no reading at
  all.

  The ringing, at the default seed. Solstice rings 21.0 s after the last
  note of its `alone`, which starts 21.8 s before the end; Nebula 2.8 s
  after the last chord of its `fade`, 4.1 s before the end. Of the 80
  pieces that write a last note, none played alone has a number: each
  is still above 40 dB under itself at its end, where it is cut. On the
  last part of the draft, which is not shipped, the sound falls to its
  wind and its bed of air, 29 dB under the piece, and stays there; in
  its playlist the fade takes it 40 dB under 6.9 s after the last note,
  and 25 dB under after 5.1 s, nearer the five seconds the ear said.

  All of it is measured, on the stand-ins of the sampled instruments,
  and none of it heard. Left: 40 dB is one depth and `--died` asks for
  another, but which one an ear means by a sound that has died is not
  settled; a piece alone has no way to end but to be cut, so its number
  is seldom one; and the loops, the band and the drone are not read, so
  a section where they play on is read as if they did not.
- **Each line alone, section by section, measured and not heard.**
  Built on 2026-12-02, after a sketch where the author heard three
  things `check` had said nothing of: cracks, a verse that fell away
  after its refrain, and a piano that could not be heard. Each was then
  found by hand, rendering every line alone and measuring it section
  by section. `check` now does that. It plays each written piece
  through once, whole and then once for each of its sounds alone, cuts
  each render into the sections played, and gives a table of the
  loudness of the whole and of each line in each. Under the table it
  marks the melody, `lead` or the line `--melody` names, where it is
  more than 4 dB under what it was in the section before; a line that
  starts a note in a section and is more than 20 dB under the loudest
  line there; and a click, a step from one sample to the next of a
  hundredth of full scale or more that is two and a half times the
  largest step within four hundredths of a second of it. `--fall`,
  `--under` and `--no-clicks` make each fail the command; without
  them they are places to listen. The drums and the band are left out
  of the last two: a stroke is a jump by design, and too short for its
  loudness to say how well it is heard.

  Where a section starts is read from the piece as the default seed
  plays it, by the walk that already found a piece's last note: each
  step as long as the tempo makes it there, the order followed where
  it offers a choice, and a piece that loops played to the end of its
  order, once.

  The click is set on the one that was heard. On a lead of three
  sawtooths sung on « o », notes joined, the engine as it was before
  the crack was cured has nine such steps in eleven seconds, between
  2.6 and 7.3 times the largest step near them; as it is now, no step
  of that line stands above its neighbours at all. A test holds the
  line to that.

  Run on the 28 shipped pieces written in sections, with no bank: no
  click, no line more than 20 dB under the loudest of a section it
  plays in, and one melody that falls, the lead of Nebula into its
  last section, `drift`, 5.6 dB under what it was in `theme`, where
  the whole falls 6.7. That piece was approved by ear as it is: the
  mark is a place to listen and nothing more.

  Run again with both banks: still no click and no line far under
  another, and five melodies that fall. Nebula's is the same. The lead
  of Blazing Rides I falls 4.2 dB into `echo` and 11.6 into `leave`,
  on the bank's horn; on the synthesiser that stands in for it, it
  rises by 0.8 there. Solstice's falls 4.5 dB into `prayer`, and the
  lion's 5.3 into `dusk`. So what a bank's instrument does to a line's
  level is only seen with the bank, and under each table `check` names
  the lines it heard as a stand-in.

  None of this is heard, and the thresholds are set on one sketch.

  Left: a line alone is that line with its share of the echo and the
  room, not what is left of it under the others, so nothing here says
  what another line hides; what is cast and not written has its level
  said and is never marked, since nothing says where it plays; a
  melody is compared with the section just before and no further
  back; and it is one render for each line, a quarter of an hour for
  the shipped pieces on the machine it was written on.
- Triplets, other time signatures, ties across a bar.
- Errors that propose the fix, and a `check` command that reads a file
  and says what it will play (sections, lengths, who plays) without
  playing it. See also the entry on loudness, which wants the same
  command to say how loud.
- A short tutorial, from an empty file to a finished piece, beside the
  reference; and the vocabulary reviewed by a musician.
- **How a piece is played has no way of its own to be said.** Found on
  2026-11-29, after `tuning`, `late` and `loose` each joined `swing`,
  `shimmer`, `air` and `level` at the top of the file, and each came
  with the same three limits: it is for the whole piece, a section
  cannot change it, no curve moves it. A limit that is written again
  for every setting is a rule the notation lacks. Wanted, in this
  order, and not before a shipped piece runs into the limit, so that
  the need says what the words are:
  - **One rule for where a setting holds.** Whatever says how the piece
    is played is set for the piece, set again in a section, and may
    follow a curve: a verse on the grid and a chorus that is loose,
    without anything made for `loose` alone.
  - **A way of playing that has a name.** The four lines of the sketch
    `feel-loose` are written once and taken by name, as motifs and
    sounds are through an album: a block such as `[feel lazy]`, then
    `feel lazy` in a piece or a section. The word is then a musician's,
    played behind the beat, and not the engine's, 0.14 of a step.
  - **Strength that is uneven as time is.** Built since as a line of
    its own, `uneven`: see *Where a track sits*. It belongs with `late`
    and `loose` in a named way of playing.

  Not wanted: marks of this kind note by note, such as one note a
  little late. A line of notes says what is played and stays readable
  because it carries three signs only; how it is played is said beside
  it, as « laid back » is at the top of a score.

[pedal song sketches]: https://github.com/TracelineStudio/traceline-score-music/blob/c3cc3eac0d56b634d95b11770dda4d815e846df8/sketches/piano-song-pedal-listening.md

## Music that marches and rises

Found on 2026-11-29, by writing four sketches with what existed,
`pieces/sketches/epic-*.txt`: one theme as a march, as a chorale of brass
and on the engine's own machines, and one figure on every instrument that
could carry it. None of the four has been heard: each says at its top
what it ran into, and its levels are set by measure.

Built since, on 2026-11-30, and used by the sketches. Measured, and
heard only where a line says so:

- A line's `strike`, apart from its level, under *A written line on an
  instrument* above.
- A note said again on a recorded line, under the same entry: the
  theme says its tonic twice, long and short, and on the horns of the
  march the short one was let go as it began.
- A line's `length`: how much of its written length a note sounds for.
  A sequence let a note go at three quarters of it and a bass at nine
  tenths, on an instrument too, so that in the chorale the trombones
  breathed after every note; only the two leads held one for all of it.
  It is now a setting of any line of single notes, whose default is what
  each did, and a curve moves it. A piece without it renders as it did,
  to the bit, checked on ninety-seven renders. Left: the pad, the strings
  and the drums have none.
- A motif played `in` another scale, under *A format a musician composes
  in* above: the figure on the dominant of the march and of the wall is
  no longer written out.
- **The bank's string section made to speak on a short note.** Three
  instruments were made to choose from: `bank/sketches/short-strings.txt`
  makes them and `sketches/epic-short-strings.txt` plays them one
  after the other, against the section as the bank has it. **The author
  kept the second on 2026-11-30, by ear**: its notes start where the
  recording has risen to half the level it holds. What was read from
  the file, which an earlier entry here had wrong: the bank gives its
  section a rise of 300 ms and lets a note die away in 1.3 s; it means
  the rise to shorten with the strength of a note, down to 30 ms, by a
  modulator, and the player the engine uses reads no modulator, so the
  rise is 300 ms at every strength. And the recordings swell by
  themselves: they start 11 to 33 dB under the level they hold, and have
  risen to half of it after 35 to 155 ms. A shorter rise alone is
  therefore not enough. Measured on sixteenth notes at 96 to the minute,
  on four notes: the bank's section is 14 to 18 dB under the same note
  held; with a rise of 20 ms and 300 ms to die away, 8 to 9 dB under,
  and at half its level after 18 to 57 ms.
  So a take of the recipe says three things, each in place of what the
  bank says: `attack`, `release`, and `past`, where in its recording a
  note starts, by how far the recording has risen. Starting past half
  its level, a note is 5 to 8 dB under the same note held and at half
  after 16 to 19 ms; past seven tenths, 4 to 6 dB under, after 14 to
  17 ms. « Past half » is `short-strings` in the recipe. The figure of
  the march is theirs, in place of the solo cello: **the author kept
  them there too on 2026-11-30, by ear**, the two heard in the same
  march. Their level is a measure's, where the cello stood, and takes
  all a level can give.
- **A place for an instrument of our own making.** A sampled instrument's
  number now says its bank in the SoundFont as well as its General MIDI
  program, written `48.1`, and ours live in bank 1 under the number of
  what they are made from. A general bank lacks `short-strings` and the
  stand-in plays: it is never asked for it under the number of another.
  Every piece and sketch there was renders as it did, to the bit, checked
  on ninety-seven renders.
- **The brass and the timpani in our bank**: the trumpet, the trombone,
  the tuba, the timpani and the tremolo strings, taken whole, under
  those names. The sketches name them and play on our bank as they did
  on the general one, to the bit, and the eleven other pieces that name
  a recorded instrument render from the bank built now as from the one
  built before. None was judged against the engine's own, as the first
  twenty were.
- **A note shorter than a step, and three to a beat.** Nothing was
  shorter than a sixteenth, so timpani could not roll and there were no
  triplets. The author chose how it is written on 2026-11-30, among
  three wordings of one passage: a length may be a part of a step,
  `a2:1/2` or `a2:4/3`, rather than a line or a section counted another
  way. The step stays a sixteenth for everything else a piece counts in
  steps, an echo, a swing, a drum grid. `faster` now halves a sixteenth,
  so a roll is a motif of sixteenths played `faster`, and the timpani of
  the march roll once, at the end of its middle: **the author kept that
  roll on 2026-11-30, by ear**, against the four eighth notes that were
  there. A section with such a note is counted finer by the engine and
  one without is counted as it was: a hundred renders are what they
  were, to the bit. Measured, and not heard beyond that roll: in a test
  a note of half a step starts where it is written and ends half a step
  before the same note of a whole one, and three to a beat fall a third
  of a beat apart; in the march the roll alone stands a decibel under
  the four eighth notes it took the place of. The march was turned down
  as a whole by a little over a decibel, its level from 0.7 to 0.6: on
  one seed in five its last chord reached the limiter.
- **Every track of a section is played.** Found on 2026-11-30, writing
  the piece below: a section may hold ten tracks, the strings, the pad,
  five lines and three drums, and a playhead kept a place for eight. The
  ninth and the tenth went unplayed without a word. It keeps ten, and a
  section with more tracks than there are places is now refused as it is
  read, which none can be while every kind of track has its place: a
  test counts the kinds against the places. No shipped piece had more
  than eight: every piece and sketch that was there renders as it did,
  to the bit, on a hundred and thirty renders. The epic sketches had a
  snare written ninth under their fullest sections, which the author
  therefore never heard: it is taken out of those already listened to,
  so that they stay what was heard.
- **A piece in four parts, « Blazing Rides ».** The author heard four
  themes written over the march's ground on 2026-11-30,
  `pieces/sketches/epic-theme-*.txt`, and kept all four; heard the four
  at once, which was too loaded; and kept, of three lighter ways for
  them to meet, two at a time, `epic-finale-pairs.txt`. The piece is
  made of them, `pieces/blazing-rides-*.txt` and the playlist
  `playlists/blazing-rides.txt`, four parts of six and a half minutes in
  all: a march, a gallop, a chorale and a last part that ends on the two
  pairs. The author heard a first draft through once that day and said
  two things, both of its last seconds: three strokes of the kick came
  round again under the choir as it died, a grid written shorter than
  its section, which is corrected; and the choir took too long to die
  under a wind coming up, so it is let go soon after the brass and the
  wind stays down, which the author heard and kept. **The author heard
  it through again on 2026-12-01 and said it holds for this version**,
  which may be reworked later; nothing was said of one part apart from
  the others. It was heard from the player, on headphones, and so placed
  around the listener. Its levels are a measure's. It was first called a
  small album: on 2026-12-01 the author said that, if it is published,
  it will be as a piece, because of its length. It was kept as a sketch
  until then, under a working title, which the author kept that day.
  Moving it among the shipped pieces changed nothing in its sound: the
  playlist renders as it did, to the bit. Its ending was then lifted a
  tone, at the author's word, which is the next entry.
  Its balance was looked at on 2026-12-03, each line alone with both
  banks. Two places of the second part stood out and were put to the
  author in one file, the passage as it was and then corrected, at the
  level each has: the timpani's roll at the end of `ford` was the
  loudest second of the part, 3 to 5 dB above the charge it leads to,
  and the trumpet's last note, in `leave`, 4 dB above the theme it had
  just played while everything else went. The roll is 4 dB lower and
  the note 6: **the author heard both and kept them**. By `check`, the
  timpani are level with the trombones in `ford`, -21 LUFS for both,
  where they stood 4 dB above, and the trumpet goes from -21 in
  `charge` to -23 in `leave`, where it rose to -17. Left as it is: the
  figure, the short strings of the bank, 6 to 10 dB under the theme
  with its level as high as a level goes, which a harder strike
  brings up by 2 dB and no more; and the rolls of the other parts,
  none of which stands above what it leads to.
- **A section in another key.** Asked for on 2026-12-01, once the piece
  above had been heard. A key is said once, for the piece, and a motif
  moves by degrees: the lift a theme is given the last time it comes
  round could not be written, and the second and third parts of the
  piece each write the ground out again, a fifth away. The author chose
  how it is written that day, among three wordings of one passage: a
  section says how far it sounds from where it is written, `higher 2`
  or `lower 7`, in semitones, rather than its key, or a key for each of
  its motifs. Every pitch of the section is moved, what it takes with
  `like` as well, and its mode is not. Every piece and sketch there was
  renders as it did, to the bit, on a hundred and fifty-one renders.
  `sketches/epic-lift.txt` plays the end of the piece as it is
  and then with its second pair of themes and its close a tone higher,
  two sections of two lines each: **the author heard it on 2026-12-01
  and said the lift holds**, then asked for it in the piece. The last
  part says `higher 2` in its second pair and in its close, and the
  piece ends in E minor. The lift was heard in that sketch, from the
  four bars that lead to the two pairs, and not in the piece played
  through. Measured in the sketch: where D and A stood out in the first,
  E and B do in the second, by 8 dB at least, and `check` finds the bass
  on its chord at every place a chord starts. Measured in the piece: the
  playlist renders as it did, to the sample, up to the second pair, at
  5:49, and differs from there to its end; the pair before it is what it
  was, and over the last chord E and B stand out where D and A did.
- **A tempo that broadens or presses.** Asked for on 2026-12-02. A tempo
  was said once for a section and jumped at the next: a piece could not
  broaden into its last chord. `tempo` is now a curve like the wind's,
  `tempo: 104 > 104 > 80`, which the playhead reads a step at a time:
  each step lasts a sixteenth note at the tempo the curve has reached, a
  note held through it lasts as long as the steps it is written for, and
  the echo and a slow oscillator counted in steps are told of each new
  length. It was not put to the author as a choice of wordings: a curve
  is how the notation already says that something moves through a
  section. Every piece and sketch there was renders as it did, to the
  bit, on a hundred and seventy-seven renders: where no tempo moves,
  each line that turns a tempo into time is the one it was.
  `sketches/epic-broaden.txt` plays the end of « Blazing
  Rides » as it is, and then with the last two bars of its second pair
  slowing from 104 to 80 and its close at 80: **the author heard it on
  2026-12-02 and said the broadening holds**. The piece itself is not
  changed by it. Measured: the fifty-one strokes of the kick found there
  fall within a millisecond of the steps the curve gives; the two bars
  that slow last 2.44 s and 2.78 s, where the six before them last
  2.31 s each.
- **A recorded choir under the chorale.** A line that an instrument
  plays writes chords since 2026-12-02, as a piano's hand does, so what
  holds the chords of a piece need not be the string machine. Three
  sketches of the chorale of « Blazing Rides »,
  `pieces/sketches/epic-bed-*.txt`, hold its chords on the string
  machine set as a choir, as the piece does, on the bank's choir, and on
  its string section, each on the line the chorale leaves free and at
  the level the first measures alone. **The author heard the three on
  2026-12-02 and kept the recorded choir.** The piece itself is not
  changed. `check` marks the chords the recorded line holds, which come
  back by 4.3 dB: read, and not heard as a fault.
- **The strings on an instrument.** Built on 2026-12-02, once the
  recorded choir was kept. A chord on a line takes one of the five
  lines, and in the last part of the piece all five are taken: the
  horns, the trombones, the figure, the timpani and the bass. So the
  strings' own sound block may name an instrument for their chords, as
  a line's does, `instrument sampled choir or ensemble`, with a `strike`
  beside its level. The chords are written as they were; each is struck
  at once and held for as long as it is written, which a chord now says
  as it is played, where the string machine holds one until the next.
  An instrument is let through at a share set by measure, so that it
  stands where the string machine stood at the same level: a first
  trial without it left the choir 10 dB over under the last chord,
  where a curve moves the strings' level. Every piece and sketch there
  was renders as it did, to the bit, on two hundred and seven renders.
  `sketches/epic-choir-tutti.txt` is the end of the piece with
  one block more, and no level in it: **the author heard it on
  2026-12-02, after the same ending as the piece has it, and said the
  recorded choir is better and holds in the tutti**, though it has not
  yet the power of a real choir. The piece itself is not changed.
  Measured: the bank's choir alone stands 0.1 dB under the string
  machine alone through the two pairs of themes, and 0.7 dB under it on
  the last chord. **Put into the piece on 2026-12-02, at the author's
  word**: the file its parts share names the bank's choir for the
  strings, with no stand-in, so that without a bank the string machine
  sings as it did and the piece renders as it was, to the bit, part by
  part and whole. With the bank, the choir alone stands within a decibel
  of the string machine alone in each of the four parts, and no part of
  the piece moves by more than 0.3 dB. **The author heard it open the
  first part and pass from the first to the second, beside the same
  passages as they were, and said it holds.**

What is left, in the order proposed:

- **Of the piece in four parts**: the author may rework it, and has not
  heard it through since its ending was lifted, nor since its choir is
  the bank's: of its first two parts with that choir, only the opening
  of the first and the passage to the second were heard. Its brass is
  tongued,
  each note let go at nine tenths, because a note said again on a
  recorded line was silenced by the end of the one before; and `check`
  still marks four held notes in it, since it reads a held note with the
  settings of its sound and not with a section's curve, which is how
  those notes are sent to the room that holds still. It marks a fifth
  since the lift: the last note of the trombones, which no curve sends
  to that room, comes back by 3.3 dB on E where it did by 1.5 on D, read
  on what stands in for them without a bank.
- **Of notes shorter than a step**: a drum grid writes them since
  2026-12-01, as a group that fills a beat, under *Electronic music
  with a beat* below; a motif played `varied` must be in whole
  steps; a step is cut in 2, 3, 4, 6 or 12, with no five to a beat; and
  a note shorter than a sixteenth is never as late as it is long,
  whatever `late` and `loose` ask, because a line holds one note that
  waits and the next would silence it.
- **Of the short strings**: they have all a level can give in the march
  and no more to give if they are wanted louder; and a general bank that
  keeps a variation of its own in its bank 1 under the section's number
  would be played for ours. The bank has no recording of a tremolo
  either: its « Strings Tremolo » is the same section with its level and
  brightness wavered eleven to fourteen times a second.
- **Of a section in another key**: the loops, the drone and the band
  stay in the key of the piece, so a moved section must be without them
  and is refused otherwise; its mode cannot change; a passage shorter
  than a section is not moved; and nothing prepares a lift but what the
  piece writes before it.
- **Of a tempo that moves**: it moves in straight lines through one
  section, a step at a time, and the next section starts at its own;
  nothing holds one note beyond its time, as a pause does; the tape
  echo's repeats bend in pitch while its time changes, which nothing
  turns off; and it has not been tried under a band.
- **Of the strings on an instrument**: the recorded choir has not yet
  the power of a real choir, the author said on 2026-12-02. It was heard
  struck at 0.8 and standing, by measure, where the string machine
  stood: struck harder, given more notes to a chord, or laid over the
  string machine, it has not been tried. Its chords are struck at the
  usual strength, with no mark to play one harder or softer; it is not
  placed for headphones, as no instrument of a line is; and the pad is
  still a synthesiser's alone.
- Beyond these: more than five lines, drums other than the three of one
  kit, and a room shorter than the one there is. The first is the entry
  on the desk.

## Electronic music with a beat

Found on 2026-12-01, the same way: three sketches written with what
existed, `pieces/sketches/electro-*.txt`, each leaning on another side
of that music. A figure on the piano that never stops, a beat under it
and a wall of driven chords; a synthesiser in front, with a bass whose
filter opens in time; and a low figure heard thin, said again shorter
and shorter, then heavy under chords shut between the half beats. Each
says at its top what it ran into, and its levels are set by measure.
None has been judged: the third was played once, and nothing was said
of it.

What they ran into, by what each would open:

| Missing | What there is | What it would open |
| --- | --- | --- |
| A recording played by a piece | no track plays a sound from outside, and the cloud takes only its own synthesiser's last seconds | a beat cut in pieces, a scratch, a sound played backwards, a word |
| Drums that hit | three drums of one kit at one level, a character a step | a clap, an open hat, a cymbal, toms; a roll; the kick of one kit under the snare of another |
| A hard saturation | one `drive`, a soft curve after the filter, and no driven guitar in the bank | a bass that bites, a wall of guitars, a sound worn down to a few bits |
| Cuts | nothing says a slice of the sound again, shuts the echo and the room, or filters a passage as a whole | a stutter, a tape that stops, a passage heard thin and then let open |
| A cast of one's own | the entry on the desk, below | four or five layers of synthesisers, each in its place |

Built since, on 2026-12-01. Measured, and heard only where a line says
so:

- **A slow oscillator that keeps time, and its shapes.** `turn`, a
  setting of a synthesiser's sound, counts the pace of its slow
  oscillator in steps, in place of turns a second: it then follows the
  tempo, a section's own included, and starts its turn with each pass
  of a section. A curve moves it, so one section may go round at a pace
  of its own, or faster and faster. `lfo_shape` is the path it takes:
  `sine`, as it always was, `square`, `fall`, `rise`, or `random`, a
  new place each turn, drawn from the piece's own chance. A shape with
  a corner is come round in four thousandths of a second, so that a
  level moved by it does not click. A piece without them renders as it
  did, to the bit, checked on a hundred renders of ten minutes.

  Measured, in tests: a tremolo counted in steps is at its top a
  quarter of a turn into each beat and silent three quarters in, at
  two tempos, a turn of three steps in a bar of sixteen included, and
  from the first step of a section that alone asks for it; whatever
  the size of the blocks asked for, the render is the same.

  Two of the sketches use it. In `electro-wobble` the bass was in time
  by arithmetic, 4 turns a second at 120 to the minute: it now counts
  two steps. The filter of its arpeggio takes a new place on every
  step, and its line is brought down on every beat, which the pump
  does not ask of a lead. In `electro-glitch` the chords were shut by a
  curve of sixty-five values for two bars, and fell by 15 dB between
  the half beats: a square shuts them now, by 20 dB and more. Heard the
  same day, the four bars shut by the curve and then by the square, in
  one file at one level: asked which to keep, the square if neither
  stood out, the author said to keep it. Of `electro-wobble` as it is
  now, nothing has been said.

  Left: a synthesiser has one slow oscillator, which moves one thing.
  Counted in steps it starts again with each pass of a section and
  cannot run on across two, and it counts even steps whatever the
  swing. A `square` is up for half its turn, no more and no less, and
  no shape can be drawn. A generated part that plays a synthesiser is
  not told the steps. The strings and the drums have none.

- **A sound worn down, as an early digital machine wore it.** `crush`
  and `downsample`, two settings of a synthesiser's sound and of the
  drums, each from 0 to 1, each moved by curves. The first keeps the
  sound to fewer levels than it has, from twelve bits down to three;
  the second reads it fewer times a second than it moves, from
  twenty-four thousand down to a thousand, and holds each reading till
  the next, so that what the sound has above folds back under it. Both
  come after the `drive` and before the sound's level, its chorus, its
  echo and its room. The pad is worn as a chord, each drum on its own,
  and a generated part that plays a synthesiser as its line is. A
  piece without them renders as it did, to the bit, checked on a
  hundred renders of ten minutes.

  Measured, in tests: crushed all the way, a pure tone as loud as a
  line is kept to four levels each side of nothing, never further than
  half of one from itself, and what stays under half a level is
  silence; read a thousand times a second it takes a thousand values
  in the second, the same at the same moments when the engine runs
  twice as fast, but for the frame a reading lands on; and a line
  twice as loud in the mix is the same worn sound, twice as loud.

  Three sketches, `pieces/sketches/wear-*.txt`: one groove heard whole
  for four bars and then worn for four, the three differing by the
  lines of the worn section and nothing else. Fewer levels, four bits
  or so; fewer readings, some four thousand a second; and both, a
  little, eight bits and eight thousand readings. Measured against the
  same bars left whole: what the wear adds or takes stands 20 dB under
  the groove in the first, 10 dB under it in the second and 12 dB in
  the third, and the groove is as loud worn as whole, to a tenth of a
  decibel. Their amounts are set by guess. The first and the third
  were played on 2026-12-01, and nothing was said of how they sound;
  the second was not played. For an ear to say: whether each is a
  colour or a fault, and whether the two are worth having apart.

  Left: the strings are not worn, nor a line on a recorded instrument,
  nor a passage as a whole; each goes by an amount, not by a number of
  bits or of readings; and nothing rounds the staircase of a sound
  read slowly, as the filter after an old converter did. Of a hard
  saturation the rest is as it was: one soft `drive`, no amplifier and
  no cabinet after it, and no driven guitar in the bank.

- **A roll, and three to a beat, in a drum grid.** The drums divide
  into four pieces of work, and the author chose on 2026-12-01 to start
  with this one, written as it was proposed: a group of characters
  between braces takes the place of four of them, one beat, and its
  strokes share the beat between them, 2, 3, 4, 6, 8, 12, 16, 24 or 48
  of them, a `.` being a place left silent. `{xxx}` is three to a beat,
  `{x...xxxx}` a roll that ends one. A stroke shorter than a step is
  never as late as it is long, as a note of a line is not: a drum holds
  one stroke that waits, and a track that drags would lose the strokes
  of its roll. A piece without a group renders as it did, to the bit,
  checked on a hundred and three renders of ten minutes.

  Measured, in tests: the strokes of a group fall evenly through their
  beat, a third, an eighth and a sixteenth of it apart, and the kick
  under them is where it was; where the hat drags by four tenths of a
  step, its strokes of a quarter of a step are late by nine tenths of
  their own length and no more.

  The fills of the three sketches are written with it: in
  `electro-hook` and `electro-wobble` the snare ends its fill on a
  beat of eight strokes where it had four; in `electro-glitch` it
  follows the figure, twice as fast and twice as fast again, and the
  hat of the heavy bars ends on six to a beat. Heard on 2026-12-01 in
  `electro-glitch`, the passage without them and then with them in one
  file: asked whether they would do, the author said yes. The two
  others were not heard.

  Asked by the author on hearing them: whether the strokes of a roll
  should grow or fall. Both, each saying another thing: a roll that
  leads to a strong beat rises to it, one that follows an accent falls
  away from it, as a stick bounces, and one that does neither is a
  machine's. Built the same day, as it was proposed: a `<` in a group
  makes the strokes after it rise, evenly, from a soft stroke to an
  accented one, and a `>` makes them fall from an accented one to a
  soft one, whatever each is written. Strokes before the sign are
  played as written, so `{X...<xxxx}` is a stroke on the beat and a
  roll that climbs to the next; that the sign may stand elsewhere than
  at the head of its group was not in what was proposed. Without a
  sign a roll is level, as it was, and a piece without one renders as
  it did, to the bit, checked on a hundred and three renders. The
  rolls of the three sketches rise and the hat of `electro-glitch`
  falls. Measured in `electro-hook`, the snare alone: level, the eight
  strokes of its roll are within half a decibel of one another;
  rising, the last is 5 dB over the first, the drive of the drums
  taking some of the rise. None of it has been heard.

  Left: a group fills one beat, no more and no less, so three to two
  beats cannot be written; and a rise or a fall goes from a soft
  stroke to an accented one or back, no less far, and starts over with
  each group.

- **The hat of a refrain, silent until now.** The refrain of
  `electro-hook` writes nine tracks, its hat the ninth, and this work
  was begun before *Every track of a section is played* above: the hat
  was written and not played. The same defect was found again on the
  way to more drums, on 2026-12-01, and what was done for it here gave
  way to what was already there. The hat is played now, and the sketch
  stays under the limiter over three seeds. Its refrain had not been
  heard without it either.

- **A clap, an open hat and a cymbal.** Built on 2026-12-01, the
  second piece of the drums. Three tracks more, `clap`, `open` and
  `crash`, written as the three others are, grids with their groups,
  each sitting, dragging and struck unevenly on its own. They are a
  rhythm box's, made of noise as its hat is. A clap is three bursts a
  hundredth of a second apart and one tail. The open hat is the hat
  left to ring, and a stroke of the closed one closes it at once,
  whatever kit plays that stroke. The cymbal rings for seconds, past
  where the box's other drums are silent. Each of the three boxes has
  its own; the recorded kit and the hand drum have none, and are given
  the usual box's. They go where the drums go: into their drive, their
  wear, their echo and their room, at their level. A section may now
  hold thirteen tracks, and a playhead has a place for each. A piece
  that plays none of the three does not run them, and renders as it
  did, to the bit, checked on a hundred and twenty renders of ten
  minutes.

  Measured: over its first tenth of a second a clap is as loud as its
  box's snare, and the open hat and the cymbal a little over it, which
  ring where it does not. In `drums-three-more`, one groove on three
  drums for four bars and on six for four, the open hat struck on the
  last half beat of a bar falls from 27 dB under full scale to under
  58 within a step of the next bar, the closed hat having fallen
  there; left alone it is still at 39. In `electro-hook` a cymbal
  opens each half of the refrain and a clap is on its snare; in
  `electro-wobble` the hat is struck open on every half beat and
  closed on the beat. All three sketches stay under the limiter over
  three seeds, and every level is set by measure. Heard on 2026-12-01
  in `drums-three-more`: asked whether the clap is hands, whether the
  open hat is closed cleanly and whether the cymbal is a cymbal, the
  author said yes. The two sketches of electronic rock were not heard
  with them.

  Left: no tom, no ride and no second cymbal; the three are the box's
  alone; and the six drums still share one kit and one level.

- **A level and a kit for each drum.** Built on 2026-12-01, the third
  piece of the drums. Each drum has a block of its own, by the name of
  its track, `[sound kick]` and the five others, with two settings.
  `level` is how loud it is beside the others, under the level of the
  drums: a curve moves it, and it comes after what drives the drum and
  wears it, so that a drum turned down is the same drum, quieter. `kit`
  takes the drum from another kit than the drums': a kick from the
  long low box under a snare of the usual one, a hat from the recorded
  kit over both. The clap, the open hat and the cymbal are a box's,
  and a kit that has none of them is refused for them. The rest stays
  the drums', all six together: one drive, one wear, one share of the
  echo and of the room. A piece that sets no drum apart renders as it
  did, to the bit, checked on a hundred and twenty-one renders of ten
  minutes.

  Measured, in tests: a drum at half its level is the same drum at
  half the loudness, on a box and on the recorded kit, and the others
  are what they were, to the sample; a drum given a kit is that kit's
  drum, to the sample. A sketch, `drums-apart`, has the six drums of
  `drums-three-more` each set apart: the kick of the long low box, the
  hat of the recorded kit, the open hat of the dry box, the clap and
  the cymbal turned down. Which is taken where is a guess, not a
  choice. The same four bars on one kit, and then each apart, are
  within 0.3 dB of one another. In `electro-hook` the clap and the
  cymbal are turned down beside the others, and in `electro-wobble`
  the open hat of the half beats under the kick it answers. The drums
  of `electro-hook` are also back at the level they were meant to keep:
  a line meant for the piece's level had lowered theirs with it, by
  half a decibel, and was merged so. None of it has been heard.

  Left: a drum's drive, its wear, its echo and its room are not its
  own; on the recorded kit its level is taken as it is struck; and no
  drum can be tuned, made longer or made shorter.

- **Two kits that hit.** Built on 2026-12-02, the fourth piece of the
  drums, as two candidates to choose from and not one answer: `kit
  hard` and `kit gated`, two more makes of the rhythm box. What
  hits in them is the kick and the snare, by what they are made of.
  The kick starts far above its fall and is down in a few thousandths
  of a second, which is its click; it falls from higher and faster
  than the usual one, and holds before it dies. The snare has the
  stroke itself, a burst of noise no filter rounds, a crack above its
  band that dies with the stroke, and a tone that falls onto its
  pitch. `hard` is those and nothing more, as short as the usual box.
  `gated` is the same strokes made big: its kick holds three times as
  long and is then gone sooner than the usual one, and the noise of
  its snare is held up for a sixth of a second and shut, the whole
  drum with it, as a room that a gate closes. Their hat, clap, open
  hat and cymbal are the usual box's, to the sample. A third candidate
  was thought of and not made, each drum cut flat by itself: the
  `drive` of the drums does that already, pushed as far as it goes. A
  piece that names neither renders as it did, to the bit, checked on a
  hundred and thirty-six renders of ten minutes.

  Measured, a stroke alone at its usual strength. The kicks are within
  half a decibel of the usual box's at their loudest; over its first
  tenth of a second `hard` is as loud as it and `gated` 2 dB louder;
  and between 1 and 4 kHz, in their first fiftieth of a second, both
  stand some 50 dB over the usual kick, which has next to nothing
  there. The snares are 4 dB louder than the usual one at their
  loudest, still under the kick, and 3 to 4 dB louder over their
  first tenth of a second, with 8 dB more above 4 kHz as they start.
  A fifth of a second after its stroke the gated snare is 15 dB under
  the usual one, which is still dying: it is shut.

  Two sketches differ only in the kit, `sketches/kit-hard.txt`
  and `kit-gated.txt`: four bars of the drums alone, not driven, then
  the same four under a driven bass and a wall of fifths. With the
  band in, the whole is as loud on `hard` as on the usual box and
  0.6 dB louder on `gated`, and both sketches stay under the limiter
  over three seeds. Every number of the two kits is a guess, set by
  measure.

  **Heard by the author on 2026-12-02**, in one file: four bars on the
  usual box, then on `hard`, then on `gated`, each the last two bars
  of the drums alone, with their roll, and the first two with the band
  in, at the levels the measure gave them. Asked which to keep, and
  told that neither would be kept if neither hit: both may be useful,
  and both stay. Nothing was said of what the ear was asked to listen
  for, whether the click is a beater or a tick in the ear, whether the
  snare cracks or hisses, and whether what the gate holds up is a room
  or a burst of hiss; nor of one against the other. No piece uses
  either yet.

  Left: the hat and the cymbals of these kits are the usual box's; how
  long the gate holds cannot be set, and `gated` is a drum made that
  way, not a gate: nothing shuts the room of another drum, which is
  what *A guide to the effects of electronic music* means by the drums
  shut by a gate; and the drums made from their modes, a snare the
  author chose by ear among them, are still instruments a line of
  notes is given, and no kit of the grid.

- **A recording played by a line.** Built on 2026-12-02, the first
  step of a recording played by a piece. Asked how a piece should point
  at a sound the engine did not make, the author chose that day: the
  piece calls it by a name, and whoever plays the piece gives the file,
  as a bank is given. So a line's sound block says `instrument
  recording break`, and `play` and `render` take `--recording
  break=FILE.wav`, a WAV of 16 bits. The piece is read without it:
  nothing of the engine's can stand in for a sound from outside, so a
  line whose recording was not given is silent, the rest plays as
  written, and `play` says which line and what to pass. The note is the
  pace the recording is read at, middle C as it was made and an octave
  up twice as fast; its length cuts it; and `from`, a setting a curve
  moves, says how many seconds into the recording a note starts, which
  each note takes as it starts. A cloud beside such a line is made of
  grains of the recording. A piece that names no recording renders as
  it did, to the bit, checked on a hundred and forty-five renders of
  ten minutes.

  Measured, in tests: at middle C a recording is what was made, as
  loud, frame for frame, and an octave up it is every second frame;
  without its file, or with a bank that holds another, the piece is
  what it is with the line at rest, to the sample; and the render is
  the same whatever the size of the blocks asked for.

  A sketch, `crates/ambient/examples/scores/recording-break.txt`, as the author chose
  for a first sound to try it on: two bars of the engine's own drums,
  rendered to a file by `recording-break-source.txt`, with nothing to
  fetch and no licence to read. It plays them as made, then their first
  half bar said again shorter and shorter, twice as fast, half as fast,
  and in sixteen slices the last first. Measured on it: a part said
  again is the first time over, to 66 dB; each of the sixteen slices is
  the one it should be; and where a note starts inside the recording,
  on a stroke, coming in over a thousandth of a second takes a decibel
  from its first five thousandths. Two defects were found by measuring
  it and put right before anything was heard. A note joined to the
  next ran a fiftieth over its length, as a lead's does, and said the
  start of the next stroke of the recording under the note that
  followed: a line given a recording is now cut where its note ends,
  having died away by then. And a note came in over three thousandths
  of a second whatever the line said, which took 3 dB from a stroke:
  it comes in over the line's `attack`.

  **Heard by the author on 2026-12-02**, the five ways one after the
  other in one file, some five seconds each: it holds. Asked to say
  where, should a note click as it starts, a cut be unclean or the
  slices not hold together as a rhythm, the author named no place.
  Nothing was said of one way apart from the others.

- **A line heard through a recorded voice.** Built on 2026-12-02, for a
  break where a synthetic piece wants a human voice saying « la la la »
  on its melody, from an author who does not sing: a vocoder, in
  `vocoder`. A line's sound block names the voice as a line names a
  recording it plays, `spoken recording lala`, the file is given the
  same way, `--recording lala=FILE.wav`, and `vocoder`, from 0 to 1 and
  0 unless told, is how much of the line the voice takes, which a curve
  brings in for a section. The author chose both that day, against
  naming the recording with `vocoder` itself, and against a voice
  played by the notes of another line: the voice starts with the
  section, `from` seconds into its file, and again each time a section
  starts. `bands`, 4 to 32, `follow`, the seconds a band takes to follow
  the voice, and `consonants`, how much of the voice's own top is let
  through, are its other settings. The recording is brought to one
  level where it speaks when the engine is built, so that how loud a
  take was made does not count. Without its file a line sounds as it is
  written, and `play` says which and what to pass. A piece that names
  no voice renders as it did, to the bit, checked on twenty-two renders
  of a minute and a half.

  Measured, in tests: the line is heard where the voice speaks, about
  as loud as it was written, and all but gone between two syllables;
  the line keeps its pitch and takes the bands of the vowel; a take
  twenty times quieter gives the same; without the file, with a bank
  that holds another, or at a `vocoder` of 0, the piece is what it is
  without a voice, to the sample; the voice starts again with each
  section; and the render is the same whatever the size of the blocks
  asked for.

  A sketch, `sketches/vocoder.txt`: a phrase of two bars on a
  wall of seven sawtooths, as written, through the voice, half through
  it, in six bands, in thirty-two, and followed over a seventh of a
  second. No recording of a voice exists yet: its voice is the engine's
  own, a synthesiser through a mouth saying seven syllables, rendered
  to a file by `vocoder-voice.txt`. Measured on it: through the voice
  the phrase is as loud as written, within half a decibel, in sixteen
  bands and in six, and 3 dB under in thirty-two; between two syllables
  it falls to a tenth of what it is on them.

  **Heard by the author on 2026-12-02**, the six ways one after the
  other in one file, four seconds each: it works. Nothing was said of
  one way apart from the others, nor of the defaults, sixteen bands
  and a fiftieth of a second. What was heard is the engine's own
  voice, which is not one: whether a spoken « la la la » is understood
  on a line, and whether it belongs in the break it was made for, are
  still for the author's ear, on a take of the author's voice. The
  levels, the span of the bands, 110 to 7600 Hz, and how wide they
  are, are set by measure.

  Left: the pad's chords, which are what a vocoder is best known on,
  have no voice, nor has a line given an instrument; a voice cannot be
  placed later in a section than its start, cut into syllables or said
  in another order, which a voice played by the notes of a line would
  give; nothing tells a consonant from a vowel, so `consonants` is the
  top of the voice all the time it speaks; and a take is a WAV of 16
  bits, which a telephone's recording must first be turned into.

  Left then: reading backwards and slices by number, which the next
  entry is; and what that entry leaves.

- **Slices of a recording, and a note read backwards.** Built on
  2026-12-02, the second step. Asked how a note should name a slice
  and how a piece should say backwards, the author chose that day:
  the pitch of the note, and a mark on the note. `slices` cuts a
  recording into so many equal parts, from where its notes start to
  its end, and the note is then the slice and no longer the pace:
  middle C the first, each semitone up the next, each read as it was
  made. A `~` before a note, a slide on a synthesiser, reads the
  stretch that note would have read, its last moment first. A piece
  with neither renders as it did, to the bit, checked on a hundred
  and eighty-five renders of ten minutes.

  Measured, in tests: a slice is the part of the recording it names,
  frame for frame, and a note that names none is silent; read
  backwards, a note starts where it would have been let go and comes
  back, at whatever pace. A sketch, `crates/ambient/examples/scores/recording-slices.txt`,
  on the two bars of the first step cut into sixteen: the slices in
  order, another beat made of them, that beat with every second slice
  turned round, and the two bars backwards on one note. Measured on
  it: in order, the slices are the two bars as made, within a frame,
  the file being a frame short of two bars; and the loudness of each
  backwards note, hundredth by hundredth, is that of its slice turned
  round.

  **Heard by the author on 2026-12-02**, the four one after the other
  in one file, some five seconds each: it holds well. Asked to say in
  which of the four, should something be wrong, the author named none.

  Left, of a recording: slices are equal parts, and nothing finds the
  strokes in one; the pace does not move inside a note, so there is no
  scratch; the engine does not know a recording's tempo, so nothing
  fits one to the bars of a piece or makes it longer without lowering
  it; it is one channel, of 16 bits; a drum grid cannot strike one,
  nor a generated part play one; `check` and the desktop player are
  given none; and there is no recipe that fetches recordings with
  their licences, as the banks have. The sound it was tried on is the
  engine's own: a beat from a record and a word are still to be given
  to it.

Built elsewhere the same day, under *Music that is dark and hard*
below, and met as `main` was brought in: what a drive does, `bite`,
which is the hard saturation this entry lacked; a share of the pump
for each synthesiser, so that a sequence or a lead may give way; and
toms, snares and cymbals made from their modes, which a line of notes
is given. They are instruments, not drums of a grid: a kit has none.

**A line in a singer's place** (2026-12-02). This music is often sung,
and the engine has no singer. A voice does not play the same part from
one record to the next, so three sketches, `pieces/sketches/sung-*.txt`,
give a line one part each, over the same chords, bass and drums and
from the same two bars: a lead phrased as a singer phrases, with
breaths, slides and a late waver; the two bars said four times the
same while the chords change under them, through a mouth and worn; and
the two bars cut into syllables that two synthesisers say in turn, one
on « a » and one on « o ». The three lines alone are at one level by
measure. Asked which sings best, the author answered the lead. So a
sung line is written for a lead, and neither a vowel that moves nor a
recording is waited for to write one. The refrain of `electro-hook`
was then written again that way, its mouth taken away: four phrases of
two bars, each with its breath, in place of eight bars of notes set
down. Heard against the refrain as it was, in one file with the lead
at one level, and kept.

Two parts of a voice are not a line that sings, and each had three
sketches the same day, the same four bars on three sounds at one level.
**Words said in time**, `said-*.txt`: syllables a sixteenth long on
struck keys, on a taut tom, through a mouth. The author leaned to the
tom, too dull and too much of a drum. `said-drum-bright`, the skin
struck harder and doubled by a click high up, was heard and is still too
much of a drum. `said-mouth-struck` turns the shares round, the mouth
for the body and the tom for its blow, at half the mouth's level: heard
after the tom alone, in one file at one level, and kept as a stand-in,
in the author's words, until something better is found. Until then words
said in time are written for two lines on the same notes, a mouth and a
skin under it; their sound is not settled. **A shout**, `shout-*.txt`: a
held note come at from under, on a throat that breaks up, on metal, on a
voice gone hoarse. None rasped or burst enough. `shout-burst`, its level
thrown about twenty times a second with a blow of noise where it starts,
was heard, and the author's word is that it is not a shout. So a shout
is not written as a line of a synthesiser, and no further sound of one
is tried: what is left for it is a recording of one, which a line may be
given since the entry above was built. None has been, nor a word for
what is said in time. Nothing here goes round faster than twenty times a
second, where a throat that rasps beats thirty to eighty times; that was
not tried, and no ear asked for it.

- **A passage heard thin, and let open.** Built on 2026-12-02, the
  first of the cuts, which the author chose to start with. Two curves
  of a section, with no machine before them, say what the whole piece
  is heard through, its room and its echo with it: `dull`, the hertz
  above which it is taken away, and `thin`, the hertz under which it
  is. Each is gentle, with no peak where it cuts, and at its far end
  takes nothing. A section that says nothing hears the piece whole,
  whatever the one before it did, the filter letting go over a few
  hundredths of a second. A piece with neither renders as it did, to
  the bit, checked on a hundred and eighty-nine renders of ten
  minutes.

  Measured, in tests: dulled above 300 Hz a section keeps its bottom
  and loses three quarters of its top, and thinned under 1500 Hz the
  other way round; the section after it is the piece whole again, to
  the sample; and the render is the same whatever the size of the
  blocks asked for. A sketch, `sketches/cut-thin.txt`: one
  groove four bars at a time, as down a telephone, as from the next
  room, opening, and whole. Measured on it: the telephone has 22 dB
  less under 250 Hz and 17 dB less over 4 kHz than the whole, and is
  11 dB quieter in all, nothing making up for what is taken away; the
  next room has 41 dB less over 4 kHz and its bottom whole; and no
  step where a section gives way to the next is larger than those of
  the music itself.

  **Heard by the author on 2026-12-02**, the four passages one after
  the other in one file, ten seconds each: it holds. Told beforehand
  that the telephone is 11 dB quieter than the rest, and asked to say
  in which passage should something be wrong, the author named none.

  Left, of this one: a passage is filtered as a whole or not at all,
  not one sound of it; the filter has no peak, so it does not sing as
  a synthesiser's does; and what it takes away is not made up for.

- **A slice of what was just heard, said again.** Built on 2026-12-02,
  the second of the cuts. A section writes it as a track of its own,
  `again`, in spans, as a pedal is written: `x` and a length says that
  many steps again, and a rest is the piece playing on. The first span
  of a run says the steps just before it, and one that follows another
  without a gap says the start of that same slice for its own length,
  so that shorter and shorter a slice stutters. What is said is the
  whole piece as it was heard, its room and its echo with it, and the
  piece plays on underneath, unheard: where the saying is over it is
  where it would have been. The engine keeps the last eight seconds
  heard, for a piece that has such a track and for no other. A piece
  without one renders as it did, to the bit, checked on a hundred
  and ninety renders of ten minutes.

  Measured, in tests: a beat said again is the beat before it, to the
  sample, once the change has been eased over sixty-four frames; a
  slice that follows says the first half of the same beat; the bar
  after is the piece as it is, to the sample; and no frame of a change
  jumps further than half as much again as the music does. A sketch,
  `sketches/cut-again.txt`: a groove as it is, then with a fill
  made of its second beat said again and halved, then climbing, a
  beat said four times, half of it eight and a quarter of it sixteen.
  Measured on it: each slice is the stretch it should be, within the
  last bit of a file of 16, and the largest step is that of the
  groove left alone, within a tenth.

  **Heard by the author on 2026-12-02**, the three passages one after
  the other in one file, ten seconds each: it holds. Asked whether
  the fill is one that would be played or a record that skips, and
  whether the climb climbs, the author said no more than that.

  Left, of this one: a slice is of the whole piece, not of one sound;
  it is said as it was, never backwards, slower or higher; and it is
  counted in steps from where it is said, so it cannot reach further
  back than the steps just before it.

- **The room and the echoes, shut.** Built on 2026-12-02, the third
  and last of the cuts. Two curves of a section, with no machine
  before them: `room` is how much comes back from the reverberation,
  its first walls with it, and `echoes` how much from the echoes, the
  tape's and each synthesiser's own, from 1 to 0. What each sound
  sends there is not changed: they shut what comes back, tails and
  all, over a few thousandths of a second. A piece with neither
  renders as it did, to the bit, checked on a hundred and ninety-one
  renders of ten minutes.

  Measured, in tests: with both shut, a second after a note far in
  both, nothing is left but the air of the piece, and each alone
  leaves the other's share; the room shut goes on unheard, and the
  section after it is what the piece would have been, to the sample;
  the echoes go on too, but what they would have sent to the room was
  not sent, and the room after them is not what it was. A sketch,
  `sketches/cut-room.txt`: a groove with its drums and its
  line far in the room, as it is, then with both shut, then with both
  let back through four bars. Measured on it: shut, the passage is
  0.2 dB quieter in all, the room and the echoes being a small part
  of so full a groove; and no step where a passage gives way to the
  next is larger than those of the music itself.

  **Heard by the author on 2026-12-02**, the three passages one after
  the other in one file, ten seconds each: it holds. Told beforehand
  that the passage shut is only 0.2 dB quieter, and offered a barer
  sketch should the difference hardly be heard, the author asked for
  none.

  Left, of the cuts: a tape that stops, which is a pace and a pitch
  that fall together, is none of the three. Of this one: the room and
  the echoes are shut for the whole piece, not for one sound, which a
  sound's own `reverb` and `echo` already do; and a curve moves in
  straight lines, so shut at once is another section.

- **A piece of cinematic electronic rock, « Daemon Eleison ».** Set
  down on 2026-12-02 from a draft the author wrote as a MIDI file, and
  worked on by ear from sketches, `pieces/sketches/daemon-*.txt`: what
  is under the refrain, what the voice sings in it, the two themes, a
  riff on a driven guitar the engine stands in for, and three passages
  for the bank's choir. The author chose among each set, and kept the
  three of the choir. `pieces/daemon-eleison.txt` says at its top what
  was heard and what was not: the whole piece has not been heard since
  the riff and the choir's passages went into it, where each went is
  not the author's choice yet, and its levels are a measure's. The
  author means the refrain for a classical soprano and the wall for a
  real driven guitar: the wall is a synthesiser here.
- **A recorded voice for the soprano of « Daemon Eleison ».** No
  general bank holds a classical soprano. Three sketches on
  2026-12-03, `pieces/sketches/daemon-soprano-*.txt`, each the two
  themes and the refrain: the general bank's voice recorded alone, its
  voices on « ooh », and the synthesiser made one singer. **Heard by
  the author that day**, against the piece's three sawtooths through a
  mouth, the voices matched by measure within a decibel: the voice
  alone. It is in our bank, asked for by its number, 85, and is the
  piece's voice; without the bank the sawtooths still sing. Measured
  there, the voice alone: within half a decibel of the old one in the
  themes and the verse, a decibel to a decibel and a half above it in
  the two refrains, which is the level the sketch was heard at.
  **Heard by the author that day**, the piece through: it holds. Left: a
  classical soprano is still to be found, as a recording with a licence
  that lets it into the bank.
- **Recorded guitars for the wall and the low string of « Daemon
  Eleison ».** Two rounds of sketches on 2026-12-03,
  `pieces/sketches/daemon-guitar-*.txt`, each the first refrain and the
  riff, on the driven guitars of the general bank, which are recorded
  already driven, one note at a time. **Heard by the author that day**:
  of the first three, against the piece, the guitar through a
  distortion laid over the synthesiser's wall and the guitar muted by
  the palm on the low string were the best; of the second three, which
  put those two together, the plain one, `daemon-guitar-both.txt`,
  against one with an overdrive and one with the guitar ahead of the
  wall. It is in the piece, and our bank takes the two guitars, 30 and
  28. Measured, with the bank: the wall and its guitar together, and
  the low string, are within a decibel of what the synthesisers were,
  in the two refrains and the riff. Without a bank the guitar on the
  wall is two sawtooths through a fuzz, and the piece is not what it
  was: its wall is half a decibel to a decibel louder and its low
  string four and a half decibels quieter, the level of a line being
  its recorded instrument's and its synthesiser's at once. **Heard by
  the author that day**, the piece through with the guitars: it holds.
  Not heard: the piece without a bank. For it, a chord on a line of the piece's own no
  longer needs a stand-in named: such a line holds a few notes on its
  synthesiser, and a sampled instrument falls back on it, chord and
  all. Left: a recorded instrument on a line cannot be placed left or
  right, its `pan` is not read, so a rhythm guitar cannot be doubled on
  the two sides; and the author's question, whether recorded guitars
  could refine the engine's wall: these cannot, a chord of them being
  three driven notes and not strings driven together.
- **An instrument on a line of the piece's own is set to one side.**
  Built on 2026-12-03, for the guitar on the wall of « Daemon Eleison »,
  which stood in the middle whatever its block said. The `pan` of such
  a line now moves the instrument that plays it: what its two sides
  share goes to that side at equal power, and what sets them apart
  narrows on the way. At 0, or left unsaid, nothing is touched: every
  piece renders as it did, checked to the bit on « Daemon Eleison ». A
  section also has a place for every line a piece declares, eight
  beside the thirteen of the cast, where a fourteenth track was
  refused. Measured on the guitar alone at a `pan` of 0.8, the room
  included: the far side is 9 to 11 dB under the near one. Three
  sketches, `pieces/sketches/daemon-wide-*.txt`, each the first refrain
  and the riff: the guitar played twice, one each side, the right one
  with its chord turned over; two guitars, a distortion and an
  overdrive; and three, the middle kept. The guitars together are as
  loud as the one, by measure. **Heard by the author that day**: the
  choice was hard; the two guitars drew the most, but for a dark one
  to the left and a bright one to the right. Measured on it, the
  guitars alone: the left has 2.7 dB more under 250 Hz, the right
  1.2 dB more between 1 and 4 kHz. A fourth sketch,
  `daemon-wide-quad.txt`, gives each side both guitars, each playing
  the chord as written on one side and turned over on the other: the
  sides then weigh the same within a decibel. Heard against the two
  guitars, and taken: it is in the piece, and our bank takes the
  overdrive, 29. Its guitars are 1.5 dB over the piece's one guitar in
  the refrain and 0.7 dB under it in the riff, which one level could
  not bring closer. Not heard: the whole piece with it. **Said by the
  author as it went in: the sound is still a little mushy at times**,
  and is to be worked on; where and when was not said. Left: an
  instrument on one of the five machines' lines is not moved, a `pan`
  there meaning the machine's; and for headphones a moved line stands
  between the two sides, as for loudspeakers.
- **A clearer refrain and riff for « Daemon Eleison ».** The author
  had said the sound was still a little mushy at times, without saying
  where. Measured in the first refrain, as a guess at it: the limiter
  is not what does it, holding back 0.3 dB at most; what is above
  2 kHz is 8 to 16 dB under what is below 1 kHz, and is the drums'
  alone; five things sound between 60 and 250 Hz; and the bass alone
  falls only 2 dB between two notes of its gallop. Three sketches on
  2026-12-04, `pieces/sketches/daemon-clear-*.txt`, each the first
  refrain and the riff, as loud as the piece within 0.1 dB: a tighter
  bottom, the bass and the low string let go sooner, the bass with
  less of its pure tone, the wall and the guitars drier; more at the
  top, the guitars turned up over a wall opened and turned down, 3 dB
  more between 2 and 4 kHz; and both. **Heard by the author that
  day**, the four in one file: both, which is in the piece. The
  piece's `level` goes from 0.75 to 0.81 so that the refrains and the
  riff are as loud as they were; measured on the whole piece, what
  has neither wall nor gallop is 0.7 dB louder for it, and the verse
  0.2 dB. Not heard: the whole piece with it, the last refrain among
  it. Not touched: the voice and the choir, dull above 2 kHz, and the
  engine's own dip around 450 Hz. `check` still marks the last
  refrain, 6.9 dB above the piece.
- **An instrument on one of the five lines, or on the strings, has
  its equaliser.** Built on 2026-12-04, for the voice and the choir of
  « Daemon Eleison », which the clearer sound left as they were.
  Measured first: on a recorded voice or choir `eq` and `eq_gain` did
  nothing, and a harder `strike` made the voice louder and no
  brighter, and left the choir as it was. The bell a line of the
  piece's own already had under an instrument is now every line's and
  the strings'. At an `eq_gain` of 0, or left unsaid, nothing is
  touched: checked to the bit on « Daemon Eleison », « Lantern »,
  « Chapel » and the sketches `eq.txt` and `cast-mix.txt`. Measured
  beside eighteen long notes of real sopranos, sung loud: of the
  whole, the piece's recorded voice has 7 dB less than they between 1
  and 4 kHz; the choir lacks nothing between 2 and 4 kHz and falls
  away above. Three sketches, `pieces/sketches/daemon-bright-*.txt`,
  each the first refrain and the riff: the voice opened by 7 dB
  around 2500 Hz; the choir by 5 dB around 3500 Hz, which no measure
  asks for; and both. Each is turned down to be as loud as it was,
  and the whole is as loud as the piece within 0.1 dB. Measured on
  the voice alone: 2.7 dB more between 1 and 2 kHz and 5.4 dB more
  between 2 and 4 kHz; in the whole refrain that is 0.6 dB more
  between 1 and 2 kHz. **Heard by the author that day**, the four in
  one file: both, which is in the piece. There the voice and the
  choir are turned down in every section by what the excerpt asked;
  measured section by section, the voice is within 0.5 dB of what it
  was where it sings, the choir within 0.2 dB, and the whole within
  0.2 dB. Not heard: the whole piece with it.
- **Something new where « Daemon Eleison » says again what it said.**
  Said by the author on 2026-12-04, the piece heard through: the whole
  is a little monotonous over its length, and wants enriching and
  melodic variations. Read in the piece: its two themes are heard four
  times note for note, on the piano, the voice twice and the choir,
  and its refrain twice. Three sketches,
  `pieces/sketches/daemon-vary-*.txt`, each another kind of answer:
  the verse on the themes varied; the last refrain with its second half
  lifted to the C sharp above, ending on the dominant held high; and
  the melodies left alone over a line added under the voice, a cello
  in the verse and horns in the last refrain. Measured: the varied
  voice is 1.6 dB louder in the verse and 1 dB in the last refrain,
  singing higher; the cello stands at the piano's level and the horns
  3 dB under the choir. **Heard by the author that day**, the varied
  verse alone: it sounds strange or false in places. Read against the
  chords: it held a ninth over C sharp minor, a seventh against the A,
  and a fourth and a third over the dominant's held fourth; `check`
  marks none of this, hearing the bass against the chords and not the
  melody. Written again on the notes of the chords, and no higher
  than the refrain goes: **heard, and still false**, at three places
  the author named, where the voice leaps a fourth or holds the note
  it leapt to. Measured on the voice alone, dry: every note from E4
  to C sharp 6 is in tune within 15 cents; in the verse a note leapt
  to starts 25 to 45 cents under; and with its room a note left rings
  on as loud as the next for a second. That this is what was heard is
  a guess. Written a third time, by step as the themes go and leaping
  no further than a third: **heard, and it sounds right**, but a
  little muddled at its start, said on 2026-12-05. Read there: four
  notes all different in its first bar, and an E and a D sharp one
  after the other, which ring together in the voice's long room.
  Written a fourth time: it starts as the theme does, turns over the
  top where the theme turned under, and its first theme has no half
  step left: **heard, its notes are right, its rhythm does not
  sit**. Read there: the rhythm is the theme's note for note, but
  the E was sung at the end of the first bar and again on the next,
  one note held over the bar line in that room. The first bar now
  ends on its C sharp said again, and the E comes on the beat: a
  guess, which the author set aside, the impression having come from
  the sketch itself, which played the themes bare and then the verse
  over its drums and bass. **Heard against the verse as it is, over
  the same drums and bass: a rush is left in the notes that end its
  phrases.** Read there: where the themes end a phrase on a note
  said twice, the variation moves through three or four. The piece
  keeps its verse; each rewriting has brought the variation nearer
  the theme, and what the bank's voice sings cleanly leaves little
  room for one. The two other sketches were written again from the
  piece with its richer wall, the cello on notes of the chords only,
  for a hearing of each against the piece over the same
  accompaniment. **Heard by the author that day, and taken: the
  cello under the verse and the last refrain lifted**, which are in
  the piece; the horns were not taken. Measured on the whole piece:
  the verse is 0.5 dB louder for the cello, the last refrain 0.2 dB,
  and the amen 1 dB, the voice's last note now held high and ringing
  into it; the five sections before the verse are identical to the
  bit. Not heard: the whole piece with them. The two
  other sketches were played by the author, who has not said what of
  them.
- **A richer wall of guitars for « Daemon Eleison ».** Said by the
  author on 2026-12-05: what makes the piece monotonous may be the
  wall above all, its riff being poor. Read in the refrain: the
  synthesiser and the four guitars strike one chord, root, fifth and
  octave, the same five times in every one of its eight bars. Three
  sketches of the first refrain, `pieces/sketches/daemon-wall-*.txt`:
  the strokes varied from bar to bar, two pushed off the beat, a chord
  held under the voice's rest, a stop under its last note; a figure
  in eighths through the notes of each chord on two of the four
  guitars, one each side, the right one starting where the left is
  halfway; and both. Read by hand: every note of the figure is of the
  chord under it. Measured: the whole is as loud as the piece within
  0.1 dB, the four guitars together within 0.4 dB, the two of the
  figure turned up to stand where their chords stood. **Heard by the
  author that day**, the four in one file: both, which is in the
  piece. The last refrain has it too, its wider wall on the same
  strokes; measured, every section is as loud as it was within
  0.1 dB. Not heard: the last refrain with it, nor the whole piece.
  The riff after the refrain is not touched.
- **Strokes that move in pitch on the guitars of « Daemon Eleison ».**
  Said by the author on 2026-12-05: the rhythm section, dark as it
  should be, adds to the monotony, driven guitars playing long, long,
  short, short, short on the same note; its notes could vary. Read
  in the refrain: the richer wall changed when four of its eight
  bars are struck, and every stroke of a bar is still one chord in
  one place. Three sketches of the first refrain,
  `pieces/sketches/daemon-chug-*.txt`: the strokes of each bar
  climbing through the chord, the long ones low and the short ones a
  fifth and an octave up; bars that climb and bars that come down;
  and that with a chord leading to the next bar's twice, on D before
  the C sharp and on B before the E, the bass and the low string
  going there too. Read by hand against the voice and the choir: the
  first two add no note to the chords; the leading chords are placed
  only where the voice rests or sits on them and the choir is silent.
  Measured: each is as loud as the piece within 0.1 dB, the guitars
  within 0.4 dB. **Heard by the author that day**, the four in one
  file: the third, with a wish, to keep the square figure in places,
  for contrast and for bluntness. A fourth sketch,
  `daemon-chug-brut.txt`, is the third with bars 1, 3 and 7 struck as
  the piece struck them, where a phrase starts, and bars 2, 5 and 6
  moving. **Heard against the third, and taken**: it is in the
  piece, in both refrains, the last one's wider wall moving the same
  way. Measured: the first refrain is as loud as the sketch heard,
  and every section within 0.2 dB of what it was. Not heard: the
  last refrain with it, nor the whole piece.
- **A longer « Daemon Eleison ».** Said by the author on 2026-12-05,
  the piece heard through, 2:49 long: it is perhaps short for its
  kind, and a longer one needs other ways to vary. Two sketches,
  `pieces/sketches/daemon-form-*.txt`, each adding eight bars, 22
  seconds, and each played between what would come before and after
  it. `second`: the refrain a second time, after the verse, its first
  four bars stripped to the voice, the choir, a bass struck with a
  kick in half time and the cello rising by half steps, the wall and
  the kit coming in on the fifth. `lift`: the last refrain twice, the
  second time a tone higher, in D sharp minor, with no chord to
  prepare it; the voice sings the refrain as the first has it, then
  lifted, and the ending moves with it, onto D sharp major. Read by
  hand: every note of the cello is of the chord under it. Measured:
  in `second` the verse, the stripped half and the full half stand
  at -23.3, -19.9 and -18.0 dB; in `lift` the voice reaches the D
  sharp above, a tone over its highest note in the piece, every held
  note of it within 11 cents, and the voice is 2 dB louder the second
  time. **Heard by the author on 2026-12-06, and both taken**: the
  piece has them, and is 3:33 long. Not heard: the whole piece with
  them.
- **A rhythm that reads in the refrain of « Daemon Eleison ».** Said
  by the author on 2026-12-06, the longer piece heard through: its
  rhythm section no longer reads well, and is something of a muddle.
  Read in the refrain, and not heard: the guitars' strokes have gaps,
  and the figure in eighths of the two other guitars, as loud as the
  strokes, fills every one of them; the kick has one pattern for
  every bar, which is the strokes of four bars and falls across
  those of the four others. Three sketches of the first refrain,
  `pieces/sketches/daemon-read-*.txt`: `under`, the figure set under
  the strokes and nothing else changed; `lock`, the kick falling in
  each bar where the guitars strike; `square`, every bar struck on
  the one rhythm, the kick's, the strokes still moving in pitch.
  Measured: each is as loud as the piece within 0.2 dB, and in
  `under` the figure is 4.7 dB lower. **Heard by the author that day**,
  the four in one file: `under` is taken, and is in the piece, in
  its four refrains. Not heard: the whole piece with it.
- **What the engine gained since, set against « Daemon Eleison ».**
  Asked by the author on 2026-12-06. Two are taken up. The piece
  says `repeat no`: it came round to its piano after the last chord,
  which the author heard in a render asked six seconds too long.
  Measured: the render is what it was up to its last tenth of a
  second, and a render with no length asked is 3:42 long, the choir's
  last chord dying to silence. Not heard. And a recorded kit, in two
  sketches of the first refrain, `pieces/sketches/daemon-drums-*.txt`:
  `room`, the whole kit from the bank's « room », and `kick`, the
  same over the box's kick. Measured: the drums of `room` are where
  the box's stood within 0.2 dB, those of `kick` 0.8 dB over; under
  the recorded kit the limiter turned the refrain down by up to
  2.8 dB on a hit, where the box asks 0.8 dB of it, and with
  `clip 3`, which both sketches have, by 0.65 dB at most. **Heard by
  the author that day**, the three in one file: `room` is taken, and
  is in the piece with `clip 3`, the levels its sections give their
  drums raised as the kit's is. Not heard: the kit outside the first
  refrain. Without a bank the box plays, 3.5 dB louder than it did.
  Left, read and not tried: `room even` for the voice's held
  notes, and a section's `room` to shut the room on a stop.
- **A piece says how long it takes to rise from silence.** Asked by
  the author on 2026-12-03, hearing « Daemon Eleison » through: its
  piano alone came in under the four seconds every piece takes to rise
  as it starts. `rise`, a line of the piece, gives those seconds, from
  0 to 30; left unsaid they are four, and every other piece renders as
  it did. The piece has `rise 0`. Measured on it: its first second is
  30 dB louder than it was, and from its sixth second on the render is
  identical to the bit. **Heard by the author that day**, the piece
  through: the start holds.

What is left, in the order proposed: of a recording played by a
piece, what its entry leaves; of the cuts, what theirs leaves; and
of the cast, what the entry on the desk leaves, now that a piece
declares lines of its own.

## Music that is dark and hard

Found on 2026-12-01, by writing three sketches with what existed,
`pieces/sketches/brut-*.txt`: the synthesiser music of the 1980s kind
that borrows its riffs from heavy metal. A riff in sixteenths on a
driven bass over a kick on every beat; chords struck short under a theme
of seven sawtooths; and eight bars that climb into the riff. Each says
at its top what to listen for, and its levels are set by measure.

Heard by the author on 2026-12-01:

- **The struck chords did not strike enough.** Measured since, the pad
  alone: a chord was a block of a quarter of a second, as loud at its
  end as at its start, whatever its filter did and however short it was
  written. A note of a synthesiser rose and was let go, and its level
  did not fall while it was held.
- **The stand-ins of the climb will do, and real drums are wanted**, which
  might be modelled. The roll and the crash of that sketch are noise on
  the second sequence and the second lead, with their tone filtered out.

Built since, on 2026-12-01, and heard once:

- **A note that falls while it is held**: `sustain`, the share of its
  level a note is held at, and `decay`, the seconds it takes to fall
  there, for the six synthesisers. A `sustain` of 1, the default, asks
  nothing: every piece and sketch renders as it did, to the bit, checked
  on ninety-nine renders. On the pad of the anthem alone, `decay 0.09`
  and `sustain 0.15` make a chord loudest as it starts and a third of
  that after a tenth of a second,
  where it stood level for a quarter of a second; its peak is then
  lower, 0.24 against 0.42, since a wall of oscillators takes a moment
  to add up, and the pad already has all a level can give. **The
  author kept it on 2026-12-01, by ear**, among three versions of the
  chords of the anthem: as they were, with the fall alone, and with the
  fall and the mix made around it, which is the one kept: the bass and
  the drums turned down, `pump` from 0.6 to 0.25, the whole turned up.
  Heard on the pad of that sketch and nowhere else. **The theme of
  the anthem was heard in that mix on 2026-12-02: it stands over the
  chords.** Measured before that, the lead is 2 dB under the rest as
  a whole and 5 to 6 dB over it between 400 Hz and 3 kHz, where it
  sings. Not said of the choir, 13 dB under the lead.

- **Toms made from their modes**, as the other struck instruments are:
  `tom`, a plain skin; `tom-taut`, the same skin stretched by the blow,
  which starts above its pitch and comes down to it; and `tom-deep`, a
  skin of three modes that falls a long way, as the drum machines of the
  1980s made theirs. A line of notes is given one, and the note is the
  drum. What a body may now say is how far above its pitch it starts; a
  body that says nothing is played as it was, and every piece and sketch
  renders as it did, to the bit. Three sketches differ only in the skin,
  `sketches/brut-tom.txt`, `brut-tom-taut.txt` and
  `brut-tom-deep.txt`. **Heard by the author on 2026-12-01**, the three
  one after the other: all three stay, and the deep one is the choice
  for this music, not a verdict on the others. Their levels are set by
  measure: alone, their peaks stand at two thirds of the rhythm box's.
  **Heard in `brut-build.txt` on 2026-12-02**, its last bar and the
  riff after it: the toms are heard well enough. Measured before
  that, they are 5 to 8 dB under the rest in each of their three
  fills, and close to the recorded toms of a rhythm box, nearly all
  in their lowest mode; recorded toms under a stick have 12 to 18 dB
  more between 600 Hz and 5 kHz, which ours do not have and were not
  asked to.

- **Snare drums and cymbals made the same way**, with one thing more: a
  body may say that a noise goes on after its blow, how much, for how
  long against its lowest mode, and from how many hertz up. It is the
  wires of `snare` and of `snare-deep`, the same drum longer and darker,
  and the wash of `cymbal` and of `cymbal-wash`, which has next to no
  metal standing out of it. A cymbal written short is a hat and written
  long a crash; a snare on a line has a room the kick has not, and
  rolls. A body that says nothing draws no noise: every piece and
  sketch renders as it did, to the bit. Four sketches,
  `sketches/brut-snare.txt`, `brut-snare-deep.txt`,
  `brut-cymbal.txt` and `brut-cymbal-wash.txt`. **Heard by the author
  on 2026-12-01**, each pair one after the other: `snare` and `cymbal`
  are the choice for this music, and the four stay. Nothing was said of
  how like a cymbal the cymbal is. Their levels are set by measure. The
  riff now has that snare in place of the rhythm box's, far in the room
  over a dry kick, and that cymbal struck where a section starts: not
  heard there.

- **What the drive does, as a choice**: `bite`, for the six
  synthesisers. `soft` is the drive there was, and the default: every
  piece and sketch renders as it did, to the bit. `fuzz` cuts the peaks
  flat before the filter and `fold` turns them back on themselves after
  it. A fourth was made and taken out, a flat cut after the filter:
  measured on the bass and the sequence of the riff at a `drive` of 1,
  it stood 1.5 to 2 dB above `soft` over 4 kHz and no more, `soft`
  being all but flat already when driven that far; `fold` stands 8 dB
  above, and `fuzz` is no brighter, the filter coming after it. The
  three are within a decibel of one another in the whole. **Heard by
  the author on 2026-12-01**, the four one after the other on four bars
  of the riff: `fuzz` and `fold` are kept, and `fuzz` is the choice
  for the riff, on its bass and its sequence, there and where the climb
  falls into it. The anthem keeps `soft` on its bass: its mix was
  chosen by ear with it.

- **A share of the pump for each synthesiser**: a `pump` of its own, 1
  for the bass and the pad unless told and 0 for the sequences and the
  leads, so that every piece and sketch renders as it did, to the bit.
  Measured: a held note of the sequence told to take all of it stands
  under half of itself just after a kick. **Heard by the author on
  2026-12-01** on four bars of the riff, its sequence playing through
  the kick and then giving way with the bass: it works, and the
  sequence of the riff gives way, there and where the climb falls into
  it. A lead that gives way was not heard.

- **A pitch that a curve moves**: `bend`, how far a synthesiser stands
  from its written notes, in semitones. A curve carries a held note up
  or down through a section, the pitch following in a fiftieth of a
  second so that it is not heard to climb in steps. A bend of 0, the
  default, asks nothing: every piece and sketch renders as it did, to
  the bit. Measured: a held A bent by 12 is an octave higher half a
  second on, and no frame on the way is further from the one before
  than in the note it arrives at. **Heard by the author on
  2026-12-01** on the climb of the sketches, its chord held and then
  rising an octave through its last four bars: it rises.

- **A chord driven as one sound**: `grind`, a setting of the pad alone.
  The drive is each note's own, so the notes of a chord did not grind
  against one another. With it the chord is pushed into one curve, its
  notes together, and dulled after as by a loudspeaker; it is driven as
  if at its full level and given its level back, so that a chord that
  dies away is not brought back up. A first version without that was
  measured on the struck chords of the anthem: 7 dB louder in the
  whole for the same peaks, the tails come back up, which undid what
  `sustain` had given them. A grind of 0, the default, asks nothing.
  Measured: two pure tones a fifth apart driven together sound a
  third, their difference, twenty times louder than clean; the struck
  chords of the anthem stand within 2 dB of where they stood. **Heard
  by the author on 2026-12-01** on four bars of those chords, with
  none of it, 0.5 and 1: the anthem takes 0.5.

What is left, by what the sketches ran into:

- **Drums.** The grids are still three drums of one kit, with one level
  and one share of the reverberation, and one stroke a step. A drum
  made from its modes is a line of notes, so it takes one of the five a
  piece has: toms, a snare and a cymbal leave two for the music. A
  generated part that names one plays it at its own notes, which was
  not tried. A cymbal's six modes are few: nothing was done to hear
  whether it rings like a cymbal or like a bell in noise.
- **Two cymbals.** The drums of the grids have since gained a `crash`,
  made elsewhere, and `cymbal` on a line is the same sound near enough
  where it only opens a section: struck at the same place and heard
  alone, the two measure 0.054 and 0.059 at their loudest, 5.0 and
  5.1 dB down above 6 kHz, and 20 dB down after 2.0 and 2.6 s. The
  author asked that the riff take the grid's, which costs no line; the
  notation says which is for what. **Heard by the author on
  2026-12-01**, in the riff: the grid's crash is too loud there. It
  goes through the drums' drive, which the cymbal on its line did not,
  and under a drive of 0.9 it stands 2 dB under the rest of the drums
  together for its first second, struck plainly or with an accent
  alike; struck softly, 3 dB less. And of `cymbal`, heard again beside
  it on a note of four bars: it does not sound like a cymbal at all,
  but like a squeak. Its six modes are pure tones between 1.3 and
  5 kHz that ring for as long as the wash does. A trial was heard the
  same day and not kept: `cymbal` as it is, `cymbal` with its modes
  dying with the stroke, and `cymbal-wash`, on four bars of the riff.
  **None of the three sounds like a cymbal.** So the fault is not in
  the modes alone, and the two instruments are not cymbals by ear:
  the choice of `cymbal` for this music, made on notes of two bars
  without the question being put, does not stand. The drums' `crash`
  is the engine's cymbal that an ear has passed. **The author chose
  it for the riff, struck softly, by ear**, among three: struck
  plainly, struck softly, and `cymbal` on its line. A drum of the
  grids has no level of its own, so softly is all that could be done.
  The author also thought there was a fault in the engine, heard most
  with `cymbal` on its line. Heard: it goes when the snare and the
  cymbal are kept out of the reverberation, and it stays when what
  the reverberation returns is moved 0.1 s earlier, darkened above
  4 kHz, or rid of the tones it holds. Then said: **the cymbal seems
  saturated, in general.** Measured: nothing saturates it. Alone it
  peaks at 0.21, and inside the riff it is itself to within half a
  decibel. What sounds saturated is the recipe: its noise is as loud
  at 20 kHz as at 5. No fault was found in the engine. **`cymbal` was
  made again**, of metal and no longer of noise: six square waves at
  ratios nothing tuned would choose, kept above a frequency, with a
  top that comes down as it dies. Three were proposed, each alone and
  on two bars of the riff: the waves summed, the same with a third of
  noise, and the waves multiplied two by two with a little noise.
  **The author chose the third by ear**, then asked whether it had
  been set against a recording. It had not. Measured, five recorded
  cymbals of a general bank are much alike and far from all of ours:
  most of their sound lies between 2 and 4 kHz, with a body from
  200 Hz up and next to nothing above 12 kHz, and they have lost
  14 dB half a second after the stroke and 22 after a second, where
  the third had lost 4 and 6 and the first cymbal 0.3 and 1.5. A
  fourth was made of the same metal with those numbers, kept from
  2.5 kHz up and falling four times as fast. **The author chose the
  fourth by ear**, heard after a recorded crash and the third, alone
  and on two bars of the riff. Not heard: whether the cymbal is still
  heard as saturated in the room.
- **A riff that is more its own.** Asked whether the riff of
  `brut-riff.txt` could be published as original: nothing in it is
  copied, and it is made of the commonest figures of this music, a
  pedal in sixteenths, accents on the third, the fifth and the
  seventh, a tritone to end on, over E minor, C and D. Three variants
  were proposed, which differ from it in their notes alone:
  `brut-riff-turn.txt`, accents three steps apart and a last bar on B
  major; `brut-riff-line.txt`, a bass that walks through four chords;
  and `brut-riff-stop.txt`, F natural over the pedal and a fourth bar
  that stops twice. **Heard by the author on 2026-12-02**, four bars
  of each after the first: `brut-riff.txt` stays the sketch it was,
  and the third is chosen for a piece still to be made. Not checked,
  and not something a measure can say: that none of them is some
  existing riff. Not heard: their « open » sections, where the second
  and the third change the chords under the pad.
- **A piece from that riff, « Foundry ».** Shipped on 2026-12-06,
  at the author's word, `pieces/foundry.txt`: until then it was kept
  as a sketch, and what follows was written of it as one. 1:57: the
  riff alone, doubled, over
  a pad, a bar that holds and rolls into a theme, the theme and its
  answer, the riff again, and an end on the bar that stops. It was
  first put among the shipped pieces, which the author had not asked
  for, and moved back the same day. Every sound in it is one an ear has
  passed on a sketch. Three themes were proposed over the riff,
  `brut-theme-long.txt`, `brut-theme-stops.txt` and
  `brut-theme-fall.txt`. **Heard by the author on 2026-12-02: the
  second sounds out of tune and the third is on the edge of it.**
  Looked up in the notes played: the riff strikes F natural, with an
  accent, on the second beat of its bars on E, and those two themes
  hold an E over it, a semitone under; the first holds a B. The piece
  takes the first, of which nothing was said. **Heard in the piece:
  a run of high notes catches at the start of a line**, then, after
  three places a semitone or a tritone from the riff were rewritten,
  **many notes still catch.** Heard layer by layer: the theme is clean
  over the bass and the drums, and **catches once the sequence comes
  in.** Measured: the sequence's filter opens to 3 kHz with a
  resonance, and it has as much sound between 800 Hz and 3 kHz, where
  the theme sings, as in its own register. Under the theme alone it
  is set lower, opens less and does not resonate. **Heard: the
  catching is gone.** The rewritten notes were not the cause and stay,
  being what was heard at the last. **Heard through after that: the
  theme's movement makes some notes far too bright beside the
  others.** Measured note by note: all are about as bright, and the
  four written with an accent are 4 dB louder, up to 6 at their
  loudest. The accents were taken out of the theme. **Heard: its
  notes are even.** **Heard through once more: the theme is a little
  too loud**, and is 2 dB lower, chosen by ear beside what it was; and
  a stray sound at the end, which was the render and not the piece,
  a quarter of a second of the piece starting over. Nothing else was
  said of the form, of the « open » section, where the pad holds E
  under the riff's F, or of the end.
  The theme then said one thing, the same phrase of four bars three
  times in four. Its sixteen bars were written again three ways:
  `foundry-theme-varied.txt`, the phrase turned upward the second
  time; `foundry-theme-second.txt`, a second idea in short notes that
  stops where the riff stops; `foundry-theme-grown.txt`, the phrase a
  third higher. No note of them is held a semitone from the riff,
  read in the notes before they were heard. **The author chose the
  second by ear**, the three one after the other, and the piece takes
  it. The riff came back after the theme as it was before it, eight
  bars the same as « open ». That return was made again three ways:
  `foundry-back-short.txt`, four bars only; `foundry-back-bare.txt`,
  four bars of the bass and the kick alone, then the rest at once;
  `foundry-back-echo.txt`, the theme's second idea under the last
  four bars. **The author chose the second by ear**, each heard from
  the close of the theme to the end. Measured on 2026-12-03, under
  the theme: the piece sits at its ceiling, and the limiter turns the
  whole of it down by up to 2.2 dB on its loudest strokes, by more
  than 0.4 dB a tenth of the time. With `clip 3` the deepest dip is
  0.3 dB and the piece is half a decibel louder; `clip 4` and
  `clip 6` measure the same. **Heard by the author**, eight bars of
  the theme with and without it at one loudness: the piece keeps
  `clip 3`. The riff's fourth bar stops twice, and measured on the
  same day those stops were not silent: the room behind the snare
  drum, struck half a beat before each, filled them, their second
  half 11 to 13 dB under the bar's first beat. A `room` curve now
  shuts the room in each stop, in « riff », « open », « back » and
  « out ». **Heard by the author** on « riff », beside what it was
  (`foundry-stops-shut.txt`): the stops are kept shut. Measured, they
  are then 18 to 19 dB under the first beat in « riff », and hardly
  lower than before wherever the pad plays, since it holds its chord
  through them: 1 to 3 dB. Under the theme the room is left open: the
  theme holds a note through the stops of its fourth bar, and nothing
  was heard there. The author then asked that the piece not fade in:
  it rose from silence over four seconds, as every piece does that
  says nothing, which swallowed the riff's first bars. It now says
  `rise 0`; measured, its first stroke is whole. Not heard yet.
  **Heard by the author** after that: the theme's sound is shrill and
  annoying, and not as worked as a finished record's. Measured under
  the theme, it stood 5 to 6 dB over everything else from 1 to 3 kHz
  and had nothing under 500 Hz. Three sounds were proposed, as loud to
  0.2 dB: its top taken off, a swaying square, and two layers.
  **The author chose the third by ear** (`foundry-lead-stacked.txt`):
  the saws under a filter an octave lower, with no resonance and half
  the drive, and the same notes an octave under them on a square, a
  line of the piece's own. It is level with the rest from 2 to 3 kHz
  and has a body from 250 to 500 Hz.
  The riff then: a bass and a sequence an octave over it, measured as
  nearly all under 120 Hz, each band from 250 Hz to 4 kHz 18 to 23 dB
  under the whole, and the sides 10.6 dB under the middle from 250 Hz
  to 2 kHz. Three ways of giving it more layers were proposed: the
  sequence said twice more far to each side, a driven square near
  900 Hz, and a pluck an octave over. **The author chose the first by
  ear** (`foundry-riff-wide.txt`), **and heard its two sides as too
  loud.** They could not give way under the kick: a line of the
  piece's own had no `pump`, and now has one. In the piece the two
  take all of it and are 3 dB lower: measured, the
  sides are 7.4 dB under the middle and the whole 0.3 dB louder than
  it was. **Heard by the author**, the riff three ways: that balance
  is kept.
  The stops again, where the pad plays: measured in « open », their
  second half was 11 to 12 dB under the bar's first beat for the
  first stop of a bar and 7 to 8 dB for the second. A rest written in
  the pad's line changes nothing, the pad taking more than a second
  to die away; without the pad at all they are 18 dB under. Its
  level is turned down in each stop by a curve, which brings the
  first to 18 dB and leaves the second at 9: the hat strikes twice
  there, to bring the next bar in. **Heard by the author**, « open »
  three ways: the pad turned down and the hat's last stroke left out
  of a bar that stops is kept, both stops then 18 to 19 dB under, in
  « open », « back » and « out ». Under the theme nothing is changed.
  The four bars before the theme, « hold »: measured, they rose by
  4 dB, all of it from the drums coming back, and from 500 Hz to
  2 kHz nothing moved until the theme, 8 dB over them there. Three
  were proposed: the pad's chord rising an octave with a noise that
  climbs, the bottom of the whole piece drained away up to 900 Hz,
  and a last beat with the bass and the pad stopped. **Heard by the
  author on 2026-12-04: the second fails, « it sounds like a fault in
  the sound »**: its last bar is 11 dB under what it was, and nothing
  rises to say the loss is meant. **The author chose the first by
  ear** (`foundry-build-climb.txt`), which adds 8 dB from 2 to 8 kHz
  in the last bar; nothing was said of the third. Heard from the
  build on, without the section before it.
  Not said: whether the piece through holds with its new theme and
  its new return.
- **A hat of its own.** The hat of `brut-cymbal.txt` was `cymbal`
  written in eighth notes, in the room. Heard beside a recorded closed
  hat: **ours rings more and is higher.** Measured on what was heard:
  it does ring more, held by the room 16 dB under its stroke where
  the recorded one has lost 40 dB in a quarter of a second; and it is
  not higher but lower, around 3.8 kHz against 8.5, with lines
  between 0.5 and 3.6 kHz where the recorded one has no note. A
  recorded hat lies level from 4 to 16 kHz and has lost 17 dB a tenth
  of a second after the stroke. `hat` was made, the cymbal's metal
  kept above 6 kHz, short and dry. Three were proposed after the
  recorded one, each alone and on two bars of the sketch: the metal
  nearly alone, half metal and half noise, and nearly all noise.
  **The author chose the first by ear.** The notation said a cymbal
  written short is a hat; it no longer does. `cymbal-wash` is as it was, and no ear takes it for a
  cymbal; the riff keeps the drums' `crash`, chosen before. Measured on
  the way and not heard as a fault: the reverberation returns nothing
  of a stroke for 0.1 s, and holds the modes of a struck instrument
  as tones, the snare's at 183 Hz some 25 dB over what surrounds it.
- **A pump that keeps time.** The time to come back is fixed, a sixth of
  a second, and does not follow the tempo; a line given an instrument
  takes none of it, and what a line sent to the echo does not give way.
- The rest is the entry on the desk.

Looked at on 2026-12-02: what a driven sound folds back, the tones
that belong to no note. Measured on one held note of one oscillator,
from A2 to E6, as what is not a harmonic of it: a sound that is not
driven keeps it 64 dB under itself or lower; `fuzz` 26 to 45 dB under,
nearly as much at a `drive` of 0.3 as at 1; `fold` driven all the way
through a filter at 6 kHz 10 to 18 dB under; `soft` 25 to 39 dB under
there, and 54 or lower through a filter at 1500 Hz. No shipped piece
uses `fuzz` or `fold`; nineteen sketches do, Foundry among them. A
fuzz cut between the frames folded back 14 dB less on those notes, at
the same level; in twelve bars of Foundry it stood 37 dB under the
music. Heard: the author listened the same day to those bars with the
fuzz as it is and with that one, and kept the fuzz as it is. `fold`
and a bright `soft` were measured and not heard.

## A way in and a way out: MIDI, stems, files to hand on

Found on 2026-11-29, by reading the crate against what a tool for making
records is asked for.

The engine is a closed circuit. Music comes in as text typed in a file
and goes out as one stereo mix: nothing played on a keyboard reaches a
piece, and nothing of a piece reaches another tool but its finished
sound. Whoever makes records works across several tools, and what this
one lacks can be finished in another only if the music can leave it in
pieces.

Wanted, by what each would open:

- **Stems**: every sound of a piece in a file of its own, rendered
  together so that the files add up to the piece. It is what whoever
  mixes it elsewhere asks for, and a label that wants the piece without
  its melody, and a game that brings a layer in and out. Built on
  2026-12-04, see below.
- **MIDI out**: the notes of a piece as a MIDI file, track by track, with
  its tempo and its sections, so that a line written here can be played
  on any instrument elsewhere. What is generated is written as it fell
  for one seed.
- **MIDI in**: the notes of a file read into the notation, as a track or
  as a motif; and a keyboard heard through a piece's machines while the
  piece plays, to look for a melody over it, with what was played kept
  as text. Today a melody is found by writing it.
- **Files a distributor takes**: 24 bits, a compressed format that loses
  nothing, a title and a track number in the file. Like the MP3 the
  album was made into, these can come from a tool from outside for as
  long as that is one command. What only the renderer can do is cut an
  album into its tracks: a playlist is written to one file, and the
  renderer alone knows where a part gives way to the next.
- Other formats of sampled instruments are in the entry on the bank.

**Stems, built on 2026-12-04.** `render --stems FOLDER` writes the piece
and, in the folder, one file for each sound that `solo` lists, each with
its own share of the echo and of the reverberation. `Tracks`, in
`engine`, runs one engine for the whole and one for each sound, frame by
frame; each of the others takes from the first what it decided of the
whole sound: how far the reverberation's return is turned down, how much
the machines and the band are widened, what the band's tape made of what
was on it, and what the limiter and the stage after it made of each
side. The hiss and the crackle of the band's record go on the track of
its first player. A track starts with the other sounds already out,
where `set_heard` fades them.

Measured, not heard: there is nothing here for an ear to settle, the
piece itself is rendered to the bit as before. Over a minute and a half
with the bank, the tracks added up are the piece to 132 dB under it for
Lantern, 138 for Chapel and 137 for Attic, which is what adding 32-bit
numbers loses. The same sounds rendered one by one with `--solo` were
13.5, 22.9 and 31.3 dB under it. A test holds it for a written piece
with drums past the limiter, for the lofi band and for what the engine
composes by itself.

Left open: groups in place of single sounds (the drums, the bass, what
carries the harmony, what sings), which whoever mixes can make by adding
files; and tracks without their echo and reverberation, with the room in
a file of its own. `--stems` is for one piece: not for a playlist, and
not with `--finish`, which is done to the whole.

## A desk the piece sets

Found on 2026-11-29, the same way.

The machines of a written piece are a fixed cast, the instruments of a
record of the 1970s: two sequences, two leads, one bass, one pad, one
string machine, and three drums that share a level. A piece sets how
loud each is and how much of it goes into the echo and into the room.
It does not set where one stands between left and right, there is one
reverberation for all of them, and the dip the engine cuts in the low
middle is kept or given up, not moved. Each of these is a line of
[`notation.md`](notation.md) § *What the format cannot do yet*. Together
they are one thing a piece cannot do: say what its band is.

It was the point. One palette, chosen and balanced once, is why a piece
of a hundred lines sounds mixed. It is also what keeps the tool to one
kind of record.

Wanted: that a piece can say what plays it and how it is mixed, as far
as it wishes and no further. Tracks in the number it needs, each with
the instrument it names, its place between left and right, and its
share of more than one room; and the engine's own choices, the dip among
them, as settings whose defaults are what they are today. A piece that
says nothing must sound exactly as it does now.

- It is the largest piece of work in this file. The machines are one
  module written around that cast, and the placement for headphones and
  the pumping each name its members.
- To be decided before any of it: whether the fixed cast stays the
  engine's and a freer desk is one more kind of piece beside it, as a
  groove is beside a written piece, or whether one takes the place of
  the other.
- Two other entries are this one seen from a side: a piece that chooses
  where its machines stand, under enveloping sound, and each sound in a
  file of its own, under a way in and a way out.

Built on 2026-12-02, of what a room is: `walls`, a setting of the piece,
gives the room its first echoes. The reverberation answers a sound 97 ms
after it and gives nothing before, a tail behind an instrument that
stands nowhere; twelve echoes between 11 and 74 ms now come in between,
of what each sound sends to the reverberation. Heard: the author
listened on 2026-12-02 to one passage of Lantern without them and with
them at `1`, three bars of the arpeggio alone and seven with the bass
and the strings, and kept them. Measured on that passage: what they add
stands 17 dB under the whole, which is 0.15 dB louder for it. With none
asked, six renders, of four pieces and the two styles, are the same to
the bit before and after. No shipped piece asks for them, Lantern
included: which do is not said. Left: it is one amount for the whole
piece, every sound has the same walls at the same distance, and nothing
was heard on headphones, on sampled instruments or under a band.

Built on 2026-12-02, the first of those settings: `pan`, where a
sequence or a lead stands between left and right, and around the
listener for headphones. The fixed cast stays: the setting's default is
the place each line had, and a line that is moved keeps its weight.
Measured: with none written, 35 renders, of every shipped piece and of
Foundry, five of them for headphones, are the same to the bit before and
after. Heard: the author listened the same day to the sketch `pan`,
the arpeggio of Lantern where a sequence stands, then crossing from the
left to the right under a lead that does not move, and kept the
setting. Nothing was heard for headphones. Braid is the first piece to
write it: its two sequences, which weave one figure, stand at -0.5 and
0.5 where two lines of a kind stand at 0.22 either side. The author
chose that on 2026-12-02 from twenty seconds of the piece as it was
and with them apart; measured there, what its two sides do not share
went from 13.4 dB under what they share to 8.3. Lantern is the second:
its arpeggio, which is its melody, stands in the middle, at 0. The
author chose that the same day from twenty seconds of the piece as it
was and with the arpeggio there. Measured: alone, the arpeggio no longer
leans left by 3.5 dB, and is narrower for it, its echo answering from
the middle too, what the two sides do not share going from 6.9 dB under
what they share to 12.3; once the bass and the strings are in, nothing
measured moves. Left: the bass, the pad, the strings, the drums and
the echo are not placed by the piece, nor a line given an instrument;
and a second line stays where it was when its first is moved.

Built on 2026-12-02, one of the engine's own choices as a setting:
`dip`, in a piece's header, says how much the piece keeps of the dip cut
in the low middle, from none to all of it. Left unsaid it is what it
was, all of it under synthesisers and none under a band. Heard: the
author listened on 2026-12-02 to 25 seconds of Chapel on its recorded
instruments, from 1:12, with the dip and without it at the same level,
and chose it without: Chapel now writes `dip 0`. Measured on that
passage: what the dip took out stood 12 dB under the piece, which has
2.7 dB more of itself between 250 and 700 Hz without it and is 1 dB
louder. Chapel was not heard whole without it, nor on the instruments
that stand in for a bank. No other piece writes it: Solstice and the
other pieces for recorded instruments were not tried. Left: where the
dip is cut and how wide are the engine's.

Built on 2026-12-02, of how a line is mixed: `eq` and `eq_gain`, an
equaliser of one bell on each synthesiser, the pad and the strings,
about an octave and a half wide, up to 12 dB either way. Measured first,
on six pieces, each line alone against the whole: under 120 Hz the bass
is alone, the other lines 13 dB under the whole or far more, so that
nothing useless is there to cut; between 120 and 600 Hz the sequence,
the strings and the bass stand within a few decibels of each other, and
the dip at 450 Hz is cut into all of them at once. Measured on Lantern
with its strings dug by 6 dB at 200 Hz: alone they lose 5.4 dB between
170 and 240 Hz, and the whole 1.4 dB there and 0.4 dB in all. With no
depth asked, thirty-seven renders are the same to the bit. The author
played that passage of Lantern on 2026-12-03, as it is and then with
its strings dug, at the same loudness, and chose them dug: Lantern is
the first piece to use it, and is 0.4 dB quieter for it there, the
level not being made up in the piece. A sketch is in
`sketches/eq.txt`.
Left: more than one bell, a shelf for the top or the bottom, and the
drums, which have none.

Built on 2026-12-03, of how a line is mixed: `squeeze`, a compressor on
one generated part as a whole, off unless the part asks for it. Measured
first, each line alone, the spread between its loud moments: 0.5 to
1 dB on a synthesiser's bass and 3 to 5 dB on the other lines of the
machines, which a compressor has nothing to even; 9 to 21 dB on Chapel's
recorded instruments. Chapel's harp has two loops, one 9 to 10 dB under
the other: with `squeeze -34.3 4 5.5` they stand 2 dB apart, the harp
alone as loud as it was within a decibel. A piece without the setting
renders the same to the bit. The author played a passage of Chapel on
2026-12-03, as it is and then with its harp and flute evened, at the
same loudness, and chose them evened: Chapel is the first piece to use
it. Measured and not heard: without a bank the stand-ins, louder than
the recorded instruments, pass the same thresholds further, and the
harp's is 5 dB quieter for it, the flute's 2 dB. Left: the machines,
the band and the written lines, which have none. `check` says where
each generated part stands, in the decibels a threshold is counted in:
the highest it reached, what it is while it sounds, and the most its
`squeeze` turned it down. On Chapel with the bank it gives the harp at
-14.4 dB and the flute at -25.2 dB at their loudest, as measured by
hand before.

Built on 2026-12-03, of how a part is played: `touch`, by which each
note of a generated part is struck softer or firmer than the last, by
chance, where every note was struck alike. Measured first on Chapel:
the phrases of its harp came back within 1 dB of each other and those
of its flute within 2 dB, though never as the same notes. The chance is
drawn apart from every other of the piece, so that the notes fall where
they fell, and a piece without the setting renders the same to the bit.
With `touch 0.5` on the harp and the flute, the two alone differ from
what they were by -2 to +3 dB from one quarter of a second to another,
their `squeeze` taking back part of it. The author played a passage of
Chapel on 2026-12-03, as it was and then with that touch, at the same
loudness, and chose the touch. Not heard: Chapel without a bank, and
any other piece. Left: the written lines, whose strengths are written,
and the band.

Decided on 2026-12-03, of what was to be decided before any of it: the
fixed cast stays the engine's, and a piece declares lines of its own
beside it, each under a name it chooses. The author chose that over
more lines of the fixed kind, `lead3` and the like, and over placing
first what is not placed.

Built the same day, the first of it: `[line NAME]`, a block that
declares a line and sets it. The line is a synthesiser like a sequence,
a bass or a lead, which its `like` says, set as a `[sound …]` block sets
one, with a `pan` that is the middle unless it says otherwise; a piece
has up to eight. Its notes are a track under its name, a curve moves
its settings under that name, and it is heard alone or left out by it.
The five machines are not touched: such a line is played beside them,
by what already played a line given an instrument, on a synthesiser of
its own with four notes to itself, so that it may write a chord. What
it feeds the echo goes on the machines' tape, a frame late.

Measured: with the same notes a line is as loud as the machine it is
like, to half a decibel, the lead, the bass and the sequence; and a
piece that declares none renders as it did, to the bit: a hundred and
ninety-eight renders of ten minutes, of every piece and sketch the
renderer reads and of the two styles, before and after. 408 tests pass,
and clippy says nothing. A sketch, `cast`,
has five of them come in one after the other, each in its place: a bass
in the middle, an arpeggio measured 5 dB to the left, a second figure
4 dB to the right, a line of chords and a melody, then a kick and a hat
under them. Heard by the author on 2026-12-03, in one file of fifty
seconds: it holds. Nothing was said of one line against another, nor
of where each stands; and nothing was heard on headphones.

Built on 2026-12-03 after it, what such a line lacked of the mix: its
equaliser, `eq` and `eq_gain`, and its share of the drums' `pump`. Both
are of the machines' mix, which a line of the piece's own does not go
through: it keeps a bell on each side of its own, and asks the machines
how far the kick has the mix ducked in the frame they just made. A line
`like bass` takes all of the pump unless told, as the bass does, and
the two others none; and both hold when an instrument plays the line,
where one of the five given an instrument still takes neither.

Measured: a bell of -9 dB at 220 Hz takes 7.5 to 10 dB from a held
sawtooth there and less than 1 dB three octaves above, as a machine's
does; under a kick on each beat a line like the bass falls as far as
the bass, to 15 per cent, and one told `pump 0` does not move. A
sketch, `cast-mix`, plays four bars of `cast` twice, as they were and
then with the bass and the chords giving way under the kick and the
chords dug by 8 dB around 600 Hz: there the bass measures 5 dB lower
just after a kick, the chords 8 dB lower between 450 and 800 Hz, and
the melody and the arpeggio where they were.

Heard by the author on 2026-12-03, the two one after the other, twice.
With the five lines and the drums: not sure of having heard a
difference. With the bass, the chords and the drums alone: the
difference is heard. Nothing was said of whether it is better, nor of
the pump apart from the equaliser.

Built on 2026-12-03 after that, its slide and its echo of its own
time. A note marked `~` goes to the synthesiser that played the note
before, of the four the line has, and travels there in the seconds of
its `glide`; the others ring as they were. A `delay` gives the line an
echo to itself, kept where the line is played and timed in steps by the
machines' tempo; its repeats go back to the machines, a frame late, to
be heard at the level of their echoes and shut with them. An echo no
longer asked for, where a curve gave it for one section, is run on with
nothing fed to it until what is on its tape has died away: left as it
was, it gave that back when the line next asked for its own time. A
machine's own echo was left so too, and is run on in the same way
since the same day; no piece took it away from a machine with a curve,
and every piece renders as it did. Measured on the lead and on a line
of the piece's own, a note a beat before the end of a bar whose curve
gives the echo: its repeats go on into the empty bar after it, and
when the first bar comes round there is a fourteenth of them left on
the lead, where a stopped echo was silent in the empty bar and gave
its tape back there. Not heard.

Measured: thirty thousandths of a second into a note slid an octave up,
a line like the lead is as far on its way as the lead is, and told
`glide 0` it is on the note at once; the first repeat of a `delay 3`
falls three steps after the note and that of a `delay 6` six, as late
and as loud as the lead's own, to a fifth. Measured too, what was owed
since the lines were built: a sketch of five such lines told `repeat
no` dies away to silence after its last section, and one started
thirty seconds in is, past the second every excerpt rises over, what
the whole render is there, as a piece with none is. A sketch,
`cast-slide`, plays the melody of `cast` over its bass and its drums
twice, struck on the shared echo and then slid on an echo two steps
late: there the melody's echo follows it best 0.45 s behind, three
steps, the first time and 0.30 s behind the second.

Heard by the author on 2026-12-03, the two one after the other, twice:
it holds. Nothing was said of the slide apart from the echo, nor of
one version against the other. The piece that ends and the one started
far in were measured and not heard.

Built on 2026-12-03 after that, a line like the pad: `like pad` gives
a line the pad's usual settings, a chord that swells in and dies
slowly, eight notes to itself where the others have four, and all of
the pump unless told. It is the synthesiser a generated part already
had for a pad, set by the line's own block. The strings were left out:
their sound is not set as a synthesiser's is, and `instrument
ensemble` already gives a line a string machine.

Measured: with the same chords such a line is as loud as the pad, to
a hundredth; and a note of it after a silence is a fifth as loud in
its first tenth of a second as half a second later, where one like the
sequence is nine tenths. A sketch, `cast-pad`, plays four bars of
chords over the bass and the drums of `cast`, on the pad and then on
such a line: there, with the room, the line is 1 dB under the pad, and
what its two sides do not share is 9 dB under what they share, where
the pad's is 4 dB under: it is narrower, as said.

Heard by the author on 2026-12-03, the two one after the other, twice:
it holds. Nothing was said of the line being narrower than the pad, nor
of one against the other.

Built on 2026-12-04 after that, its place for headphones: a line on a
synthesiser of its own is heard from around the listener, where its
`pan` puts it, as one of the five that is moved is, and a curve on its
`pan` carries it round. What it feeds the echo and the rooms is taken
before it is placed, as a machine's is, and its repeats were already
heard from where the machines' echoes are. For loudspeakers nothing is
changed.

Measured: placed, such a line is 0.3 to 0.4 dB under what it is between
the two sides, at the middle, half way to the right and all to the
left; each ear hears it within 0.2 dB of the sequence moved to the same
place; and all to the right the right ear has it 6.6 dB above the left.
A sketch, `cast-head`, plays four bars of two arpeggios, a melody and a
bass on such lines, each in its place, then the same with one arpeggio
carried from the left ear to the right: for headphones the whole is as
loud as it was, to 0.1 dB on each ear. For loudspeakers every piece
and sketch, two minutes of each, and the two styles are the same to the
bit before and after. For headphones so are all those with no such
line; the sketches that have one, of `cast`, of Foundry and the wide
guitars of « Daemon Eleison », are changed, as meant. « Daemon Eleison »
itself, whose guitars are a bank's, is the same to the bit with the
bank; with a bank that lacks them, their stand-ins are synthesisers of
the lines' own, and are now placed.

Heard by the author on 2026-12-04, on headphones, the sketch with the
lines between the two sides and then around the listener, twice: it
holds. Nothing was said of one against the other, nor of the arpeggio
carried round.

Built on 2026-12-04 after that, its recorded voice: a line on a
synthesiser of its own names one with `spoken recording` and is heard
through it by as much as its `vocoder` says, as one of the five is. The
voice comes first in its synthesiser, before what wears it, and starts
again with each section. A line `like pad` then says its chords, where
a machine through a voice has one note at a time. A line given an
instrument is not heard through one.

Measured: through the test's voice a line `like lead` is 2.5 dB under
what it is as written, where the lead is 3.0 dB under; between two
syllables it is 48 dB under what it is on one; and without the file, or
with a `vocoder` of 0, it is as written to the sample. A sketch,
`cast-voice`, plays two bars of chords on a line `like pad` over a bass
and drums, as written and then through the voice of `vocoder-voice`:
alone, the line is 2.3 to 2.7 dB under what it was, and its syllables
stand 15 to 20 dB above the silences between them; with the bass and
the drums the two bars are as loud, to 0.4 dB. Every other piece and
sketch, two minutes of each for loudspeakers, and the two styles, are
the same to the bit before and after.

Heard by the author on 2026-12-04, the two one after the other, twice:
it is all right. Nothing was said of the chords against a single note
through a voice, nor of how loud the one is against the other.

Built on 2026-12-04, of an album: it may declare lines for its pieces,
in `[line …]` blocks beside its motifs, its sounds and its backings. A
backing of the album writes such a line as a piece does, and a piece
retouches one in a block of the same name, where it cannot say `like`
again. A line the album declares is among the twelve of each of its
pieces, written or not.

Measured, and nothing to hear that was not heard: a sketch in three
files, `cast-album` and the two parts `cast-shared-1` and
`cast-shared-2`, the second retouching two of the album's lines. Each
part, a minute of it for loudspeakers and for headphones, is the same
to the bit as the same piece written out whole in one file; and a line
that is declared and never written changes nothing, to the bit. The
fifty-seven pieces and sketches that name an album, a minute of each,
are the same to the bit before and after.

Built on 2026-12-04 beside that, for a piece of dark and hard
synthesiser music that wants many layers: a line like the pad has the
pad's `grind`, its chord driven as one sound, by the same curve and
the same loudspeaker; and a piece declares twelve lines where it
declared eight. Measured: every tracked piece renders as it did, to the bit,
for loudspeakers and for headphones.

Foundry had ten of them then. Beside the three it had, chosen by ear on a
copy of the piece that had neither the riff said to each side nor its
stops emptied: the four lines of « layers-both » and the two pads of
« pads-both », each of three sketches the author chose among on
2026-12-02, heard in the piece and kept on 2026-12-03; and a recorded
guitar muted by the palm on the riff, `chug`, chosen on 2026-12-03
among three, `sketches/foundry-guitar-chug.txt`, `-wall`
and `-both`, the other two heard as sounding good but too messy.
With the guitar « open » was heard as messy, then three ways at one
level: the pad driven as one sound leaves « open » and stays in the
last four bars of « back », where there is no guitar. Joined on
2026-12-04 with the piece as it had become meanwhile, at the author's
word: the two lines far to each side are named `call` and
`answer`, the riff's doubles keeping `left` and `right`; the
two pads are turned down in the riff's stops as the pad is, and the
pure tone and the small square rest there. Measured in « open »: the
stops are 16 to 17 dB under the three bars before them, as they were
without the new lines, and « riff » and « open » together are 0.6 dB
louder than they were.
`check` marks nothing in it but a click at its very start on every
line, which was there before. Heard by the author on 2026-12-04,
« riff » and « open », then « back » and « out », each after the same
bars of the piece without what is joined, at one level: it holds. Not
heard: the joined piece whole, its « hold » and its theme, nor any of
it for headphones.

The drums of a written piece may now be read from a bank: `kit sampled
power` in `[sound drums]`, or in one drum's block, takes them from a
kit of a bank's percussion, each drum a recording at several strengths.
Each drum has a player of its own, so that it keeps its level beside
the others and is driven and worn alone, as a drum of the rhythm box
is; the pump follows its kick, and a closed hat closes its open one.
Without a bank that holds the kit the rhythm box plays, the usual one
or the one named after the kit. Measured on four kits of a general
bank, nothing driven: their strokes peak where the box's do, and they
are within two decibels of one another. A piece that names no such kit
renders as it did, to the bit.

Proposed with it, three sketches of Foundry's riff and its « open » on
a recorded kit, `pieces/sketches/foundry-kit-*.txt`: « power »,
« room » and « electronic », nothing else changed. Measured as Foundry
drives its drums: alone, « power » is as loud as the box, « electronic »
2.5 dB under it and « room » 4 dB under. Heard on 2026-12-04, the three
after the box in one file: « power » first, then a doubt, that it is a
little overdone, between it and « room ». The first file had made
every version as loud by raising the whole mix, which left the drums
of « room » 4 dB lower in theirs. Heard again with the drums as loud:
« power », « room » with its drums at `level 2`, and the kick of the
one under the snare and the cymbals of the other. « room » is kept.
Foundry's drums are `kit sampled room` at `level 2`, the box standing
in without a bank, and our bank takes that kit, 6.5 MB of it. Measured
on our bank alone: the passage is the one heard, to the bit. Not
heard: the whole piece on the kit, nor on headphones. Left: `level 2`
is as far as the level of the drums goes.

A line may now play the rest of a kit: `instrument sampled kit room`
makes each of its notes one of the kit's keys, a drum a key, struck
and left to ring whatever the note's length. Measured on a general
bank's toms: struck hard, `strike 0.8`, they are as loud within a
decibel as the engine's deep tom on the same line. Proposed with it,
two sketches of Foundry's « hold » and its theme with the toms of the
kit « room » in place of the synthesiser's,
`pieces/sketches/foundry-toms-*.txt`: one from the high tom down, one
from the middle down. Heard on 2026-12-04 after the synthesiser's toms:
the first is kept, and Foundry's toms are the kit's, from the high one
down, wherever it had a fill. Not heard: the whole piece with them.

Proposed on 2026-12-04, three sketches of Foundry's riff and its
« open » with the guitar placed, where it stood in the middle with
the bass, the kick and the sequence:
`sketches/foundry-guitar-placed.txt`, one guitar to the
left, across from the small square; `-sides`, two guitars, the
muted one to the left and another recording, the overdrive, to the
right; `-octave`, the muted guitar twice, as written to the left
and an octave over to the right. The same recording on both sides at
once is one guitar in the middle, so none does that. Measured with
the bank: the two guitars of a sketch hold together the power the one
had, and the four passages are as loud to 0.05 dB. A second guitar a
few thousandths of a second late was not made: `late` cannot name a
line the piece declares. Heard by the author on 2026-12-04, the three
after the guitar in the middle, in one file: the two guitars to the
sides are kept, and Foundry has them, `chug` and `chug2`: with the
noise of its build that makes twelve lines, as many as a piece may
declare. Measured there by `check`: the two hold the same power, and the
overdrive, brighter, stands 2.8 dB over the muted guitar on the
measure of loudness, as it did when heard. Heard on 2026-12-06, the
piece whole for loudspeakers: small squeaks to the right, a little
loud. Measured in « open », the overdrive alone holds from 2 to 5 kHz
within 2 dB of what the whole mix has in the right ear. Heard after
that, the end of « riff » and « open » with it as it was, 3 dB lower
and 6 dB lower: it is 6 dB lower, its `level` 0.58 where it was 0.82.
Measured: the right then stands 0.5 dB over the left from 2 to 5 kHz,
where it stood 2.3 dB over, and the passage is 0.2 dB quieter. Nothing
was said of the piece whole beyond that, nor of it for headphones.

Left, of such a line: a `turn` is not told the
steps; `late`, `loose` and `uneven` cannot name it; for headphones one
on an instrument is not placed, as no instrument of a line is, and the
cloud of one stays between the two sides; one like the
pad stands in one place, where the pad spreads its notes over the two
sides, and none is like the strings with their `tone` and their
`phaser`; and
where `check` names the track of a note it calls it « line », and does
not look for a held note of it that falls and comes back. Of the desk:
more than one room.

## A piece that lasts for hours

An hour of loops in one key and one mood never repeats a detail and yet
is known to the ear after ten minutes: the same voices, the same
register, the same fullness. What a long piece needs is a slower level
above the loops, and a way to write it in one file.

Built on 2026-12-02: a section of a piece with loops says a key of its
own, `key a minor`, or its tonic alone, `key a`, under which the mode
drifts again; the loops take the new harmony as they come round and the
drone goes down, is moved once silent and comes back. A section says the
mood it is entered in, `atmosphere`, `intensity` and `density`, the last
two as curves if wanted, and its length in `minutes`. A loop may last an
hour, for a voice heard a few times. See
[`notation.md`](notation.md) § *A long piece*.

Four sketches came with it: `hour-seasons`, an hour as a playlist of one
piece in six moods, `hour-written`, an hour in five written seasons,
`hour-events`, an hour of one texture crossed by rare voices, all three
written before the engine was touched, and `four-hours`, four chapters
on D, A, F and D in ten seasons, written with the new settings. Only
`four-hours` ships in the iPhone player's Pieces list, with its score
unchanged.

A piece may end: `repeat no` in its header, and after its last section
nothing starts again, the drone, the wind, the place and the air go down,
and `render` makes it to the second it has died. And a place far into a
piece is reached quickly: `--near` in `render` and `play` goes through
the piece without sounding it and plays only the last two minutes,
fifty seconds for a place three hours in where going there exactly took
twenty-five minutes.

Heard: `four-hours` has a far plane, four slow loops handed to the pad
of the written pieces, deep in the room with a cloud beside it. The
author found it good on 2026-12-03, from two passages rendered without
it and with it. The drone held from one end of the piece to the other
and became too present over its length: the entry into `hollow` was
rendered with it and without, and the author found it better without on
2026-12-03. One season in each chapter is now without the drone, `wood`,
`street`, `hollow` and `far`, eighty minutes of the four hours; of the
four only `hollow` was heard. The changes of tonic and the length of the
piece have not been judged.

Measured, not heard: tests hold that the loops and the drone reach the
new key, that a key which is the piece's own changes nothing, and that
the render is the same whatever the size of the blocks; short renders of
nine pieces, the two styles and a playlist are identical to the bit
before and after. Of the end: a test holds that a piece which ends falls
without a bump to nothing, and that one which does not is never over;
the end of `four-hours` has not been heard. Of the quick way: a test
holds that it reaches the same frame, section, tonic and turn of every
loop as the exact way, and is as loud there; at three hours ten into
`four-hours` each ten seconds is within half a decibel of the exact
render's. No ear has compared the two. No ear has yet said that a change of tonic by a drone
that leaves and returns is the right one, nor that any of the four
sketches holds its length.

What is left:

- **A change of key is not prepared.** A loop reads the chords it will
  be held over, and not the key that comes: a note started just before
  the change rings on over the new key.
- **The key at the top must still name a scale** when a piece has
  sections; only a section holds a tonic alone.
- **A mood is taken up at once** as a section is entered. A curve moves
  the intensity and the density through a section, and nothing moves an
  atmosphere slowly but the engine's own glide of its shading.
- **A rare voice still comes back on its period**, thinned by `shyness`
  and the tides. Nothing says « three times in the hour, never evenly ».
- **Loops are cast once**: a part keeps its lengths, its register and its
  phrases for the whole piece. A chapter changes who plays, not what a
  part is; a piece has sixty-four loops in all.
- **Nothing brings a phrase back changed** on the generated side: motifs
  are for written lines.
- **A piece that ends is not yet told to the players**: `play` and the
  desktop player go on in silence once it is over, where they could stop
  or move on. In a playlist a piece is still cut by the clock, and
  `repeat no` changes nothing there.
- **Going near a time is not going to it**: `--near` gives the place, the
  key, the mood and the turns of the loops, and not the sound to the bit.
  A chord held for more than two minutes is missing on arrival.

## A live side: the music follows events

Today a piece changes with time alone, section after section, and from
outside only through three dials: atmosphere, intensity and density.

Wanted: that a piece can react to named events while it plays, so that the
music follows what happens: a scene of a game, a chapter being written, a
timer running out.

- A piece declares the events it knows and what each does: go to a
  section, bring a player or a part in or out, move a setting.
- A change waits for a musical moment, the next bar or the end of the
  phrase, so that nothing is heard to switch.
- Whoever hosts the engine sends the events: the player's keys, a game,
  Traceline itself.
- Open question: whether an event names a section of the piece (« fight »)
  or a quality the piece then answers as it can (« tension up »), which is
  what the intensity dial already is.

## A bank of sampled instruments to ship

With the `soundfont` feature a part can be played on a recorded instrument.
The engine ships no bank. The iPhone player can download the general bank;
other callers give the engine a SoundFont to use.

**The aim (decided 2026-11-27): one file of our own, made for this use by
mixing several SoundFonts**, the best instrument of each, cut down to what
this music needs, and rebuildable from nothing.

What exists:

- A recipe, `bank/recipe.txt`, kept with the code: for each source, where
  it is fetched from, its size and SHA-256, its licence and credits, and
  the instruments taken from it and how.
- A tool, the `bank` example, that reads the recipe and the sources and
  writes one SF2 file with the notices that must travel with it. It refuses
  a source that is not the file the recipe means. An instrument taken
  whole plays sample for sample as in its source: Chapel renders
  identically from the general bank and from ours.
- A script, `bank/fetch.sh`, that fetches the sources that are missing and
  runs the tool. The sources are never committed.
- Two cuts: `loudest N` leaves out the recordings made for harder
  strengths, `keys LOW HIGH` those for notes outside a range.
- Three ways of playing a recording otherwise than its bank says,
  `attack`, `release` and `past`, built on 2026-11-30 and told under
  *Music that marches and rises* above. An instrument made that way is a
  second one of the same recordings, kept under a number of its own, and
  the bank holds a recording once however many instruments play it: the
  short strings add nothing to its weight.
- `spelled`, built on 2026-12-02: a take whose bank says by modulators
  how a note is played by its strength and its height has them written
  into its zones, for a player that reads none. The piano is taken so.
- **The selection, settled by ear (2026-11-29).** Twenty-four instruments
  were each heard alone, recorded against the engine's own. Twenty are
  taken from the general bank: every bowed and blown one, the choir, the
  harp, the guitar, the pianos, the marimba and the tubular bells. The
  engine's own was preferred for the celesta and the glockenspiel, and
  neither was wanted for the music box. The vibraphone was not judged and
  stays because Chapel names it. Taken since without being judged, on
  2026-11-30, for the sketches of music that marches: the trumpet, the
  trombone, the tuba, the timpani and the tremolo strings. The short
  strings made of the string section were chosen by ear the same day,
  among three of their kind and not against the engine's own. The bank
  was 132 MB with them, from 130.
- **A second bank laid over the first.** The piano kept in our bank is the
  general bank's. The engine takes any number of banks, each laid over
  those before it: an instrument is played from the last that holds it.
  A detailed instrument therefore lives in a bank of its own,
  `bank/detailed.txt`, that a listener may or may not have, and no piece
  is written differently for it.

- **A general bank prepared for optional download.** The versioned
  package contains the full upstream MIT notice and acknowledgements in
  the SF2 and its companion file. The detailed piano remains a separate
  local build. The [distribution guide](../bank/README.md) records the
  descriptor and verification steps; it does not mark the package as
  published or install it in a player.

What is left:

- **What goes in the second bank.** For now one piano, Salamander. A
  measure made on 2026-11-27 said that, played softly, the general bank's
  piano has almost nothing above 2 kHz (-54 dB) where Salamander has
  -20 dB; by ear, heard alone, the general bank's was the one kept.
  That piano was not the one its bank means. Found on 2026-12-02: the
  general bank opens the piano's filter with the strength of a note and
  joins its three layers by modulators, and what plays our bank reads
  none: the piano was played through a filter shut at 300 Hz, and a
  note struck between 0.78 and 1.125 of the usual strength was twenty
  decibels under one struck harder. The recipe now takes it `spelled`:
  the tool writes into the zones what the modulators say of a note.
  Measured: one note grows steadily with its strength, the layers meet
  within a decibel and a half, and a phrase at a `strike` of 1 is
  within a decibel of the engine's own piano. No shipped piece plays
  this piano, and Chapel renders as it did, to the bit; the piano
  sketches are louder and brighter. Not heard: the choice between the
  two pianos was made on the one with its filter shut, and is to be
  heard again.
- **Cutting a detailed instrument down further.** Salamander is sixteen
  strengths of about 80 MB each; kept up to strength 80 it is still
  780 MB. To be
  measured before it is decided: keeping one strength in two, one channel
  where two bring nothing since the engine places sounds itself, a lower
  sample rate for dark instruments, shorter tails, and the range of notes
  the pieces use.
- A source may disappear from where it is fetched: the recipe should name
  a second place for each, or a copy be kept somewhere of our own.
- Publish the general package and verify the public download before an
  optional client download ships. The client should fetch it only when
  asked and keep the built-in sounds available without it.
- **A recorded instrument and its stand-in share one level**, and they
  are not as loud as one another. In the finale of Solstice the recorded
  choir, at the level the other parts have, measured 13 dB under the
  hollow reed that stands in for it, and could not be heard. Set to be
  heard, it leaves its stand-in too loud. With the bank, the loudest five
  seconds of the finale stand 4.4 to 5.1 dB above what it usually is,
  over five seeds; without it `check` marks the piece, at 8.9 dB. A piece
  still plays without a bank, as it must, but this one is not balanced
  without it. Wanted: that a stand-in can be given a level of its own, or
  that the engine's instruments be set once to the loudness of the
  recorded ones they stand for. Measured, not heard.
- Open questions: which instruments are worth their weight, measured
  against our own synthesis (the struck ones hold up; the bowed and blown
  ones do not); whether the SF3 format, compressed, is worth reading; and
  whether SFZ is, the format detailed instruments are first published
  in. Only SF2 is read: Salamander is taken from a conversion made by
  others, and the recorded electric piano was cut by hand out of an SFZ
  instrument.

## An album from one piece

Nebula is the piece that works best, and the aim was an album around it
in the manner of Oxygène: several parts that share a palette of sounds,
each with a melody of its own, and themes that come back changed.

Built, and heard through once, « rather good »: eight parts, about thirty
minutes with each played twice, in one playlist and in two files, plain
stereo and placed for headphones.

| Part | File | What it is |
| --- | --- | --- |
| I | `nebula-1.txt` | the first theme |
| II | `nebula-2.txt` | the answer: a question, a second theme that sinks, a line that climbs; the first theme is not in it |
| III | `nebula-3.txt` | the clearing: no drum, loops, the first theme in the relative major |
| IV | `nebula-4.txt` | the dance, in threes against four, and a solo |
| V | `nebula-5.txt` | the horizon: two chords going round, a sequence that breathes |
| VI | `nebula-6.txt` | the cradle and the arrival: a cradle song, then the one joyful passage |
| VII | `nebula-7.txt` | the long line: no sequence, no drum, a pipe over a choir |
| VIII | `nebula-8.txt` | the return: every melody over one arpeggio, the first theme last |

Its motifs and its sounds are in `nebula-album.txt`. What was written as
its second part, the first theme alone turned every way, is kept outside
it as `nebula-run.txt`.

The first part walks the album's four chords. Its bass is a line where
the album's keeps to the root, and its strings hold the notes two chords
share where the album moves one shape from root to root. Chosen by ear
on 2026-11-30, on the theme, among three sketches and over the chords as
the album has them: `sketches/nebula-round-walk.txt`, with
`-plain`, `-held` and `-colour` beside it. Two things in the part were
not in the sketches, and are not heard: the same strings under its
sections without a rhythm, and the bass played `varied`, as the ground
it replaces was. Measured over four and a half minutes with seed 1: the
lead, the sequence, the drums and the wind are the same to the bit, and
only the strings and the bass differ. Read from the bass rendered alone:
of four times round, one plays the line as written, one adds a grace
note and a turn, one ties the A that leads to B flat into the note
before, and one ends on E where C sharp is written.

The return of the last part takes the same walk, asked for by the author
on 2026-11-30 after that choice and not heard in its place. Its bass is
as written, as on the sketch; the lead of five oscillators over it and
the held chords before it are not on the sketch. Both parts take `walk`
and `path` from the album. Measured over five and a half minutes of VIII
with seed 1: all of it is the same to the bit up to the first return,
and the lead, the sequence, the drums and the wind to the end. In the
return the strings are 0.9 dB lower and the whole 0.1. After it the
strings and the bass of the sections that were not touched are no longer
the same to the bit: they are within 0.2 dB of what they were, with the
same notes, since an oscillator is not started again with a note and is
where the notes before left it. The seven other parts and the four
sketches render as they did, to the bit.

The fade that follows the return, on the same four chords, takes the
same strings with no bass under them, as the first part's sections
without a rhythm do: asked for by the author on 2026-11-30, and not
heard. It is the last thing the album plays, and its last chord is A
with E at the top of the strings where C sharp was. Measured the same
way: the part is the same to the bit up to the first fade, and the lead,
the sequence, the bass, the drums and the wind to the end; in the fade
the strings are 0.7 to 0.9 dB lower and the whole 0.3; after it the
strings of the sections that were not touched are within 0.4 dB of what
they were.

The run, which is outside the album, has the same fade and takes the
same strings, asked for by the author on 2026-11-30. There nothing leads
to them. The run and the chase before the fade have the album's shape,
and no bass in the piece plays the line the strings follow: the fade is
its one walked section. Heard by the author the same day, on an excerpt
that plays the eight bars before the fade and the fade, as it was and
then as it is, and kept. Measured over four minutes
and eighteen seconds with seed 1: the piece is the same to the bit up to
the first fade, and the lead, the sequence, the bass, the drums and the
wind to the end. In the fade the strings are 0.8 to 1.0 dB lower and the
whole 0.3 to 0.5. After it the strings of the sections that were not
touched, rendered alone, stay 0.5 to 1.1 dB under what they were, eight
bars after eight bars, and the whole within 0.13 dB. The notes are the
same. Why the strings settle lower is not established: their
oscillators are where the notes before left them, and a note two chords
share is one voice dying under another on the same pitch, which add up
or cancel by where each stands.

The drums of the first part say where a phrase ends. Under the theme
they were one bar played sixteen times. Seven bars in eight are still
that bar; the fourth adds a soft stroke of the snare as it ends, and the
eighth turns into the phrase that follows. Two strokes of the snare end
the section before the theme, and one of the bass drum begins the one
after it, where the rhythm stops. Chosen by ear on 2026-11-30 among
three sketches of the theme and over the beat as it was:
`sketches/nebula-beat-turn.txt`, with `-plain`, `-two` and
`-grow` beside it. In the sketch nothing is `varied`; in the part the
lead, the sequence and the bass are, as they were, and the drums leave
them alone. Measured over four and a half minutes with seed 1: without
its drums the part renders as it did, to the bit, and over the theme
the whole is as loud as it was, to a hundredth of a decibel.

The return of the last part, which says it has the first part's rhythm,
takes the same turn, and the bass drum lands on the first beat of the
fade after it: asked for by the author on 2026-11-30. It does not take
the two strokes of the snare before the theme. The section before the
return ends on a beat where nothing sounds, written to be the breath
before the theme, and the drums come in on the theme as they did. Heard
by the author the same day, on an excerpt that plays the end of that
section, the return and the start of the fade three ways: as they were,
with the turn, and with the turn and the two strokes in that beat. Kept
without the strokes. Measured over five and a half minutes of VIII
with seed 1: without its drums the part renders as it did, to the bit;
the drums are the same to the bit up to the fourth bar of the first
return; over the return the whole is as loud as it was, to a hundredth
of a decibel, and over the fade a tenth louder, by the one stroke.

The theme of the first part is played at three strengths. It had one
accent in sixteen bars, every other note as hard as the one before. Now
a phrase leans on its highest note, lets its short note pass softly and
comes to rest softly, but for the fourth, which is left open; the second
time the weight goes to the notes the melody climbs to. Chosen by ear on
2026-11-30 among three sketches of the theme and over the melody played
level: `sketches/nebula-phrase-marked.txt`, with `-plain`,
`-hand` and `-breath` beside it. In the sketch the first time through is
as written. In the part it is `varied`, as it was: a take depends on the
strengths of the notes it is made from, so the takes of the marked lines
are not the ones the part had. Heard by the author on 2026-12-01, on an
excerpt of the part with seed 1, from the two bars before the theme into
the section after it, and kept. That is one take of the eight; the
others were not heard. Measured over four and a
half minutes with seed 1: without its lead the part renders as it did,
to the bit, and over the theme the whole is as loud as it was, to a
hundredth of a decibel. `check` finds no note that a take adds a
semitone from another line.

The return of the last part, which says it is the first theme as the
first part played it, sings it at the same strengths: asked for by the
author on 2026-12-01, and not heard in its place. There the first time
through is as written, as on the sketch the marks were chosen on; the
lead of five oscillators is not on the sketch. Measured over five and a
half minutes of VIII with
seed 1: without its lead the part renders as it did, to the bit; the
lead is the same to the bit up to the first marked note of the first
return; over the return the whole is as loud as it was, to a hundredth
of a decibel. The first part, and the six parts between and the run,
render as they did, to the bit.

The theme is written once, with its marks. A motif can be played
`plain`, without the strengths it is written with: the first part and
the return of the last play the album's four phrases as they are, and
every line that plays them turned over, read backwards, slowed,
quickened for the sequence or cut down says `plain`. Before that word
the album held the four phrases twice, level and marked. Nothing of it
is for an ear: the twenty-six files that read the album, nine pieces and
seventeen sketches, render as they did, to the bit, and so do four
pieces that do not read it.

The theme of the first part began half a bar early for a day, and is
back on the bar. It is four phrases of two bars, sung twice, and every
one of the eight begins on the first beat of a bar, the beat its chord
begins on: the melody, the chords, the bass and the drums all come round
together. Three sketches of where the phrases fall are kept beside the
theme as it is: `sketches/nebula-eight-upbeat.txt`, `-long` and
`-short`, with `-plain`. The author chose `upbeat` by ear on 2026-12-01,
the same melody note for note with each phrase begun on the third beat
of the bar before its chord, and the part played it. Heard there on an
excerpt with seed 1, it left a doubt: perhaps too dense against the
sequence, which is a restless one. The sequence was then made to leave
out the second half of every other bar under the theme, chosen by ear
the same day over the upbeat alone and over the sequence kept whole with
less of it sent into the echo. On 2026-12-02 the return of the last part
was written the same way, in a working copy, and heard on an excerpt
with seed 1. The author doubted the upbeat still, in both parts, and
took it back: the first part is the file it was, its sequence whole, and
the return never changed. What the ear doubted the second time was not
said, and nothing that follows stands for it. Read from the notes of the
sketch: begun half a bar early, fifteen of the melody's notes are
outside the chord under them, where eight are, and the D that leads into
the theme passes a semitone over the C sharp of the bass, octaves apart,
for an eighth note. Measured on the take heard in the first part: the
two notes a phrase begins with fall on the half bar where the sequence,
still on the chord before, runs towards the bar line, and where the
melody on the bar holds a long note.

Under the theme of the first part the sequence answers the melody. It
was the album's pulse, eight eighth notes to a bar, in every bar of the
sixteen. Now, in a bar where the melody moves, with a note shorter than
half a bar, it keeps to the beats: four notes of the pulse where it had
eight, the album's `pace`. In a bar where the melody holds, it plays the
pulse whole. Chosen by ear on 2026-12-02 among three sketches of the
sequence and over the pulse in every bar:
`sketches/nebula-pulse-answer.txt`, with `-rests` and `-led`
beside it and `nebula-eight-plain.txt` as the reference. In the sketches
nothing is `varied`. In the part the whole bars of the pulse are, as
they were, and the bars on the beats are as written: heard by the author
the same day on an excerpt of the part with seed 1, from the two bars
before the theme into the section after it, as it was and then as it
is, and kept. That is one take of the eight; the others were not heard.
Read from the notes of the sketch: 92 notes under the theme where 128
were, 32 of them struck under a note of the melody shorter than half a
bar where 64 were, and none above the note the melody is playing where
two were. Measured over 4.4 minutes: with seeds 1, 2 and 3 the part
without its sequence renders as it did, to the bit; with seed 1 the
theme is a tenth of a decibel quieter on both passes, and on both the
thirty-six notes of the bars on the beats are the written ones. From its
second pass on, the sequence of the section before the theme plays the
notes it played and not the same samples: its oscillators are where the
theme left them. The twenty-nine other files that read the album render
as they did, to the bit, over two minutes with seed 1.

The return of the last part, which says it is the first theme as the
first part played it, takes the same sequence: asked for by the author
on 2026-12-02, heard the same day on an excerpt with seed 1, from the
long note before the return to two bars into the fade, as it was and
then as it is, and kept. There the theme is as written and the lead is
five oscillators wide, as they were. The part is in the natural minor,
so the pace on its chord of A is written out, `pace-a`, as its pulse
there already was. Measured over five and a half minutes: with seeds 1,
2 and 3 the part without its sequence renders as it did, to the bit;
with seed 1 the first sample that differs is the second eighth note of
the return, and the return is 0.14 dB quieter. `check` marks nothing it
did not mark. The notes of the bars on the beats were not read from the
render, as they were for the first part.

The album was rendered again on 2026-12-02 with the first part and the
return of the last as they now are: chords walked, drums that turn at
the end of a phrase, a sequence that answers the theme. The six parts
between have none of the three. The author listened to that render the
same day and found it rather better, and asked for nothing more: the
parts between stay as they are. Which of the two renders was heard, for
loudspeakers or for headphones, and whether to its end, was not said.

The cradle song of the last part is a fourth higher, note for note. The
part sings the four phrases of the sixth part moved up three degrees,
into D minor. Two of them, `rise` and `settle`, have a B, which is not a
note of D minor: moved by degrees it came out as an F where the song a
fourth higher has an E, a short note in the one and a held note in the
other, over a chord of C. That was found on 2026-12-02 by a count of the
figures written in notes that a piece moves, and not by ear. The author
chose the E by ear the same day, on an excerpt of the section with seed
1, as it was and then a fourth higher, and the part writes those two
phrases out. Measured with seed 1: over five and a half minutes of VIII
without its lead, the part renders as it did, to the bit; the whole is
the same to the bit up to the first of the two notes. `check` marks
nothing it did not mark. The eight other times a piece moves a figure
written in notes, all of them in this album, the figure has no note
outside the scale it is moved in.

A second, smaller album was made on 2026-11-29: *Solstice*, three parts
in one playlist of eighteen minutes, on recorded instruments. A widow's
theme on a viola (`solstice-1.txt`), a lion's on a horn (`solstice-2.txt`),
and a finale where the two meet (`solstice-3.txt`). Chosen by ear, one
thing at a time and among sketches: the widow's theme, its rhythm and
the way it leads back in; the two voices; the prayer in the middle of
the first part; her drone; the choirs of the finale and its ending on
the one note the themes share. Its levels are set by measure, and so is
the wind of each part: low and in surges under the widow, bright and
steady over the lion, and in the finale the sweeping one, which goes from
where the one sits to where the other does. The second part and the
finale were written whole: whether the three hold together as an album
is for an ear to say.

What is left:

- **Solstice has no album file.** Each of its parts carries its own copy
  of the two themes and of the sounds, the finale both themes: a theme
  changed is changed in three files, and in the sketches it came from.
- **It is thirty minutes of fifteen.** Each part is played twice because
  each is short; the repeats are varied, not new. Sections to write, by
  sketches chosen by ear, in the shortest parts: I, VI and VII. For VII,
  [two eight-bar sketches](https://github.com/TracelineStudio/traceline-score-music/blob/c3cc3eac0d56b634d95b11770dda4d815e846df8/sketches/nebula-vii.md) are written
  and rendered, not yet judged by ear: A changes the chords under the far
  air, B answers its rests. The original and its two passages stay as they
  are until a sketch is chosen.
- **The other parts still carry one chord shape about.** II, IV, VII,
  the run, and VIII before its return take the album's `round`: root,
  fifth, octave and third, moved whole from chord to chord, over a bass
  on the root. VIII goes from that shape to the walk where its return
  begins, after two held chords in the shape, and the run where its fade
  begins. Whether each takes the walk or a way of its own is for an ear:
  the sketches `nebula-round-held.txt` and `-colour` are kept for it.
- **The other parts still repeat one bar of drums.** II, IV, V, VI, the
  run, and VIII before its return play a grid of one bar for as long as
  a section lasts, and nothing in it says where a phrase ends or that a
  section is about to. The sketches `nebula-beat-two.txt` and `-grow`
  are kept: one changes the inside of the bar, the other the sixteen
  bars as a whole, and either may be laid over the turn.
- **A motif cannot be given strengths where it is played.** `plain` takes
  away the ones it is written with, and nothing puts others in their
  place: a theme marked for the place where it is sung is marked or
  plain elsewhere, and cannot lean on other notes when it is turned
  over. Every other melody of the album is level. The sketches
  `nebula-phrase-hand.txt` and `-breath` are kept: a hand left to
  chance, and notes parted where a player breathes, which may be laid
  over the marks.
- **Every phrase of the theme begins on the first beat of a bar.** In
  the first part and in the return of the last, the melody, the chords,
  the bass and the drums come round together every eight bars. Found by
  reading the notes, not by ear, and beginning the phrases half a bar
  early was tried and taken back, as said above. The sketches
  `nebula-eight-long.txt` and `-short` are kept: the second time through
  the theme a bar longer, its last phrase begun twice, or a bar shorter,
  its second phrase not left to rest. Neither was chosen when the upbeat
  was.
- **Everywhere else the sequence runs under the melody.** Under the
  theme, in the first part and in the return of the last, it answers.
  The other parts, and the last before its return, play their figure in
  every bar whatever is sung over it. Whether any of them takes an
  answer of its own is for an ear. The sketches `nebula-pulse-rests.txt`
  and `-led` are kept: the sequence silent for the second half of every
  other bar, or its figure left in place while only the notes that must
  change do.
- **The strings of a passage depend on what was played before it.**
  Found on 2026-11-30, by measure: after a section of the run was given
  other chords, the strings of the sections that follow, whose notes did
  not change, were 0.5 to 1.1 dB lower for the hundred seconds rendered
  after it. The whole piece moved by a tenth of a decibel. It was not
  heard: the excerpt the fade was heard on stops where the fade does.
  Not understood beyond what is said of the run above.
  It means that a render of the strings cannot be compared to the bit,
  or to the decibel, across a change made earlier in the piece.
- **Generated parts that quote a motif**: loops that play fragments of a
  theme rather than notes of the scale. The loops of the clearing and of
  the long line know nothing of the album they are in. Solstice does it
  by hand: the first three notes of its theme are written far off into
  its sections of loops, and heard on one pass in two.
- **Two voices.** A second lead and a second sequence exist now. A melody
  that answers itself between two registers was sketched for Mirage on
  one instrument and set aside; the album has no counter-melody at all.
- The joyful tune of part VI is not in the finale: it does not go into D
  minor. Whether the finale should turn major for it is open.
- The parts were each judged alone, then the album once through, before
  the last changes to its sounds. It is to be heard through again.
- Mirage, outside the album, was reworked the same way: a hand drum, a
  call ornamented each time, and three new passages. Two of the melodies
  sketched for it are not used. On 2026-12-02 its road was heard to
  sound odd on the chord of F, where the sequence played the ostinato
  moved up a degree: F, C, F and the scale's G sharp, with no line over
  it. Heard beside the figure written for that chord, on one excerpt of
  the second road, the figure was kept; the first road has it too and
  was not heard apart.
  Its harmony turned on four chords, E, F, E and D minor, in every
  section that had any. The same day two passages that leave them were
  sketched, `sketches/mirage-away-a.txt` and `-b.txt`, and heard
  between two turns of the road as it was before that figure: eight bars
  held on F were taken over eight in A minor, and put after the solo,
  before the road comes back. Heard as a sketch only: the piece as a
  whole, with the passage where it now is, is to be heard.

## A loudness that does not depend on chance

Found on 2026-11-28, by measuring every shipped piece for the risk of an
overloaded result.

A piece that mixes loops with written sections is as loud as chance makes
it. Loops are cast with lengths that share no measure, so now and then
several sound together; and a drone's layers swell and fall. The last
section of Mirage, its quietest, measured ten decibels apart from one seed
to another. The pad loops of the album's seventh part reached -9.5 dB for
a few seconds, louder than anything else in the album and into the
limiter.

Built: a drone breathes a third as deep beside written sections, around
the same level. The loops of one part share its level: a note that starts
while others of its part sound is softer by the square root of how many
they then are, in every piece. And the parts that still surged were
turned down by hand: the strings of Cloister, the pad of Shore and of the
long line, the loops of Mirage's first and last sections. Mirage's two
busiest sections were thinned. With the default seed, no shipped piece is
now above -14 dB over its loudest five seconds; Cloister was at -10.

Built too: a finishing stage for a render that is to be published, in the
`finish` module and behind `render --finish`. It measures loudness as
streaming services do, brings the whole to -14 LUFS with one gain, leans
on the loudest passages with a slow compressor, and keeps peaks under
-1 dB with a limiter that sees them coming. `analyze` prints the same two
measures. The album finished as one file needed 2.2 dB and no limiting.
It is not in the engine: a piece played live is as loud as its `level`
makes it.

Looked at on 2026-12-02: the engine's last stage, the soft curve every
piece leaves through. Measured over three minutes of Lantern, Nebula VI,
Attic, Shore and Cloister, rendered with it and without: what it adds
stands 34 to 46 dB under the music, nearly all of it under 6 kHz, it
takes 0.05 to 0.2 dB of level, and the limiter before it never acts on
those five. Heard: the author listened the same day to the 22 seconds of
Nebula VI it touches most, as they are and without the curve, at the
same level, and kept the curve.

Built on 2026-12-02: a second answer to a peak, for music with drums. A
piece turned up past the limiter dipped on every kick: the limiter turns
the whole mix down for a peak and lets go over half a second. Measured on
a piece with a kick on every beat, at `level 1.25`, by comparing it with
the same piece played too quietly for any limiter: the mix moved by
3.2 dB from one sixteenth to the next. `clip`, in a piece's header, has so
many decibels of a peak flattened instead, and the limiter answer only
what passes that; with `clip 3` the same passage moved by 0.5 dB and came
out 1 dB louder, 4.5% of its samples above the knee where the flattening
starts. `render --finish --clip 3` does the same for a loud master, on a
curve rebuilt four times finer than the samples so that the ceiling holds
between them: finished at -9 LUFS, that passage moved by 1.1 dB where it
moved by 2.9, and the fourth part of Blazing Rides finished at -11 LUFS
asked nothing of the limiter where it asked 3 dB. A piece without `clip`
and a render without `--clip` are identical to the bit to what they were:
checked on seven renders, pieces, a seed, the lofi style, a playlist and a
finished one. All of this is measured. Heard once, and kept by the
author on 2026-12-02: one piece with a kick on every beat, at `level 1.25` with
`clip 3`, finished at -9.5 LUFS with `--clip 3`. From how many decibels
a flattened kick sounds crushed has not been heard: the « 3 or 4 » of
the notation is an estimate.

Measured on 2026-12-03, on Foundry, how loud a master this chain gives:
asked for -10 LUFS with the limiter alone it comes out at -10.8, the
limiter down by 4.6 dB; with `--clip 3` at -9.3 for -9, with `--clip 5`
at -8.2 for -8, and with `--clip 6` at -7.3 for -7, the limiter down by
1.3 dB. Two things it does not do: it stops a few tenths short of the
loudness asked, having one try at the gain that makes up for what it
took, and with `--clip 5` and more its highest peak stands 0.1 to
0.2 dB over the ceiling. Tried the same day and not kept, both ahead of
the compressor: the low end made one under 120 Hz, and three bands each
held where a stroke stands out. Foundry's low end is in the middle
already, what its sides do not share standing 26 dB and more under what
they share below 120 Hz, and either stage asked more of the limiter
than the chain without it, 4.4 to 5 dB against 3.1 at -8 LUFS with
`--clip 3`: a piece leaves the engine with its peaks already flattened,
and a filter after that turns them in time and stands them up again.
What shapes the tone of a master belongs before the engine's last
stage, not after it. Measured on the same piece: 40% of its energy is
between 40 and 50 Hz, where its bass, the line under it and its kick
have the same note, and 6% is the bass's `sub` at 20 Hz. Heard on
2026-12-03, the same 35 seconds of the three masters brought to one
level: the author thinks the loudest, at -7.3, holds beside the one at
-10.8. Not heard: the low end, and the two stages that were not kept.
Built the same day, for the two things the chain did not do: a render
is heard through it up to four times before it is written, again while
a try falls a quarter of a decibel or more from the loudness asked, and
a peak found over the ceiling lowers what the next try lets peaks
reach. Measured on Foundry: -8.0 for -8 with `--clip 5` and -7.1 for -7
with `--clip 6`, the highest peak at -1.0 in both, the limiter down by
1.3 and 1.9 dB; with the limiter alone, -10.2 for -10 and the limiter
down by 5.9 dB where it was 4.6, which is what the last half decibel
costs without flattening. A master that asks little is tried once, as
before: Shore and Lantern at -14 come out identical to the bit, Chapel
one thousandth of a decibel louder. Heard on 2026-12-03, the master at
-7.1 whole, then the theme three times at one level, as the engine
gives it, at -8.0 and at -7.1: the melody is on the edge of
saturating, and in the masters only. Measured beside it, what a master
adds to the theme that is not a change of level stands 31 dB under the
sound at -10.2 with the limiter alone, 22 dB under at -8.0 and 19 dB
under at -7.1: the flattening works on the whole mix, and what rides
on a stroke is flattened with it. The author also heard, perhaps, too
much air at the start: the pad named « air » is 17 dB under the whole
where it plays, and what was meant is not known yet.
The author then said what the saturation is like: as if the bass
line's vibration merged into the high end. Measured on the theme, what
a master adds above 1 kHz against what sounds there: 28 dB under at
-10.2, 23 dB under at -9.3 with `--clip 3`, 17 dB under at -8.0 and
14 dB under at -7.1. Tried and of little use: the bass without its
`sub`, and the line under it at half its level as well, bring the last
figure to 15 dB. Tried by calculation and worse: the low end and the
rest flattened apart, each with its share of the ceiling. The author
also had the impression that a master brings the air up: measured, no
band above 4 kHz rises against the middle, and the high end between
two strokes comes up by half a decibel. Heard the same day, the theme
at one level as the engine gives it, at -9.3 and at -8.0: the author
hears the master at -9.3 as clean. That is how loud this chain takes
Foundry: louder asks for the level to be won before the mix, sound by
sound, and not from the whole.
The author then heard where the vibration is: in the cymbals, very
loud. Measured on the theme, the drums hold two thirds of what the mix
has above 5 kHz, their level being set as one for the kick's sake.
Heard the same day, the theme at -8.0 as it is and with the hat, the
open hat and the cymbal at a `level` of 0.6: with them lower the
vibration is gone. The measure of what a master adds above 1 kHz does
not tell the two apart, 17 dB under the sound in both, so it does not
say what the ear hears there. Tried by calculation and of little use:
the drums' peaks held on their own before the mix, by up to 8 dB.
Tried under the same master and no different by that measure: the bass
and the drums 2 dB lower. Heard after that, the theme with its cymbals
lower at -8.0 and at -7.0, at one level: at -7.0 the vibration comes
back. With its cymbals lower, -8 is how loud this chain takes Foundry
clean, where it was -9.3. All of that was heard before Foundry had
its `clip 3`, which is of the same day: what a master of the piece as
it now is gives has not been measured nor heard. Not heard: Foundry
whole with its cymbals lower. The engine's own flattening is done on the
samples, with no finer curve: what it adds above half the sample rate
folds back, which the soft stage of a piece without `clip` does too.

What is left:

- **The surges it found.** Built: the `check` example renders each piece
  for several seeds and marks the ones whose loudest five seconds stand
  more than six decibels above what the piece usually is, on the measure
  of the `levels` module. Run on every shipped piece with three seeds, it
  marks Chapel (10 dB, seed 2), Shore (7.5 dB, seed 2) and the default
  ambient style (8.5 dB, seed 2, up to -9.8 LUFS). It does not yet say
  which part brings a surge, nor look for one in a playlist, which it
  only plays to say how it ends. Nor does it take a bank: a piece
  written for recorded instruments is checked on their stand-ins,
  another orchestra. Solstice was measured with its bank for one seed
  only, by rendering it.
- **Where the surges came from.** Not from loops starting together: over
  six seeds they fell anywhere in a piece. Each came from one part of
  low held notes (Chapel's cellos, Shore's body), and from the
  reverberation, whose sixteen lines grew in length by an even step of
  about 12 ms: fifteen of them held a whole number of periods of E2,
  82 Hz, and the network rang on it. A held E2 came back up to 28 dB
  louder than it was sent, its neighbours 7 to 20. The lengths now grow
  by a ratio, and a test (`no_low_note_fits_most_of_the_lines`) refuses
  an even spacing. Through the whole chain, the return of a held note
  stood up to level with the note itself; its worst is now 3 dB under
  (`how_far_a_held_note_s_return_stands_above_it`, ignored, prints it
  for pad, strings and lead). Before that the return guard had been
  tightened (ceiling 28, one second to follow, floor 0.15), and a
  shorter decay under 220 Hz tried and dropped. Over six seeds only
  Chapel is still marked, at 6.3 dB; the ambient style is at 4.4, Shore
  5.3, Attic 5.4. Both changes alter the reverberation of every piece:
  measured, not yet heard. What is left of the unevenness, some 8 dB
  between one note and the next, is what any reverberation does to a
  note that does not move.
- **A surge is still a matter of the seed.** The same pieces rendered
  from three seeds differ by two to five decibels over their loudest five
  seconds; Chapel reaches -13.5 with one of them. The rule shares a
  part's level among its loops, it does not bound a piece.
  Measured again on 2026-12-03, over six seeds, with the bank: the
  loudest five seconds stand 2.1 to 5.7 dB over the usual in nine of
  the eleven pieces with loops and in the two styles, Chapel at 4.5.
  Solstice's finale is marked at 6.2 dB and is no surge: its loud
  stretch falls between 1:31 and 1:52 for every seed, as written. Shore
  is marked at 6.6 dB for one seed in six, the others at 2.9 to 3.6.
  Its cause was traced, part by part and stage by stage: one loop of
  `body`, alone, at the part's level, holds a B of 246 Hz for 5.6
  seconds far to the left, and the reverberation returns it 17 dB
  louder than the note, where it returns the A beside it 6 dB louder
  and partly against it. The two notes, sent alike, come out 13 dB
  apart. No loops meet there, and the part is even before the
  reverberation: a `squeeze` on it does nothing. The seed says which
  loop gets which note, which is why it is a matter of the seed.
  Tried and dropped on 2026-12-04: the ceiling on the return lowered
  from 14.5 to 8.5 dB. Shore's note then stands 2.9 dB over, but all
  thirty shipped pieces move, the four Blazing Rides by 2.4 to 2.8 dB
  as a whole and up to 4.5 dB over five seconds, and the loudest
  stretch of Daemon Eleison and of Mirage stands further out than
  before. The ceiling follows the whole return and cannot turn one
  ringing note down without the rest. The author kept it as it is.
  Built on 2026-12-05: `room even`, a second room a piece may ask for.
  The usual room gives a held note back 6 to 24 dB louder than it was
  sent, semitone by semitone from C2 to B5, and letting all of its
  lines breathe changes nothing to that. The even room loses next to
  nothing in its lines and is heard through its matrix, so that what
  goes in at a pitch comes out at that pitch: 10.9 to 15.1 dB in the
  low two octaves, 13.0 to 15.2 in the next two, with a tail of six
  seconds as before. Shore with it stands 1.8 to 2.7 dB over its usual
  for six seeds, where it stood 2.1 to 5.2, and about a decibel lower
  as a whole. A piece that does not ask is the same to the bit. Heard
  by the author on Shore's surge, seed 6, one room after the other, and
  kept as a setting. Shore asks for it, with a `level` of 1.1 that puts
  it back where it stood, -23.3 dB over six seeds as before: the
  author's choice after hearing that passage. No other piece asks, and
  the room's tail, made another way, was heard on that passage only:
  not yet on a piece with drums or a piano to the fore.
- The rule changed the sound of every piece with loops, the default
  ambient style among them, by about a decibel at its loudest and half a
  decibel on average. Measured, not yet heard.
- One low note of a pad or of bowed strings is loud by itself: Shore's
  surge was a single note, which sharing a level among several does
  nothing for. The level of those instruments in their low register is
  worth a look. Met again on 2026-11-29 in Solstice: the bowed
  strings standing in for its cellos, from C2 to C4, were its loudest
  five seconds with seed 4, 7.6 dB over the piece and above its drum and
  its two leads. The part was found by rendering each one alone, and
  turned down by hand in the sections where it surged. Measured, not
  heard.
- **The wind does not mean the same level everywhere.** In Mirage a wind
  of 0.5 measured about -43 dB alone, all but silent, where Nebula's
  windy opening is the loudest part of the piece. Not looked into: it may
  be how the level is curved, or a defect. Nor do the four colours mean
  the same level. Alone at a `wind` of 0.5, `breeze` measured 2 dB over
  `classic` and `gusts` 1 dB under; and what counts is where each sits.
  Recorded instruments leave the top of the sound empty: in Solstice
  `breeze` stood about 10 dB further above the music there than `classic`
  at the same level, and the lion's wind was set to four tenths for it.
  In the widow's storm, where the music is all under 250 Hz, `classic`
  stood 13 to 15 dB over it from 1 kHz up and `gusts` 6 to 8 dB less.
  Under a theme, the wind of that album is 20 to 35 dB under the music
  whatever its colour. Measured, not heard.
- The `level` of a piece is set by hand from a measure. The album's eight
  were; a piece added to a playlist is not, until someone does it.
- The loudest sections of the album sit within half a decibel of one
  another, which is level and not loudness: a bright part and a dark one
  at the same level are not heard as equally loud.

## Enveloping sound by default

The aim: breadth by default. Headphones and loudspeakers want different
things, so the default is whatever suits the output.

Built, each step judged by ear: for headphones every machine of a written
piece has a place of its own around the listener, the lead in front and a
shade to the right; for loudspeakers a piece narrower than records of this
music are is widened to their breadth; the player chooses between the two
from what the output is called, and can be overruled. The album exists in
both.

What is left is mostly for the day the engine is in the application:

- **Ask the system, not the name.** The application knows whether the
  output is a pair of headphones, and when it changes while a piece plays;
  the example guesses once, at the start.
- **Objects.** Dolby Atmos is a licensed format and is not something to
  generate here. But the engine already thinks in objects, each voice a
  sound with a place: if it can hand out its voices apart, with where they
  are, the application can give them to the system, which renders them
  for whatever is there. Nothing is built for this, on purpose: there is
  no one to hand them to yet.
- A written piece is about a decibel narrower in stereo since the lead
  came to the middle. If that is missed on loudspeakers, widen the strings
  and the echo, not the two voices.
- A piece chooses where its sequences and its leads stand, with `pan`,
  and nothing else: see *A desk the piece sets*.
- The lofi band is placed as the stereo mix it makes, not player by
  player; a synthesiser of several voices is thick and not wide, being one
  sound in one place.
- The head is a model, not a measured one: left and right are convincing,
  front against back is a hint.
- The `analyze` example measures a spectrum on the sum of the two sides,
  which is wrong for a render placed for headphones: compare ear by ear.

## More atmospheres, and the textures they need

The engine ships seven atmospheres (`neutral`, `noir`, `thriller`, `scifi`,
`forest`, `cave`, `fireside`), made of five textures of place: rain, air,
fire, drips and birdsong. A writer wants more places to sit in, and a
game table wants one for every scene. This is the list to draw from; none
of it is built, and none of it has been judged by ear.

**With the five textures there are.** Each is a new setting of what
exists: modes, density, space, and the levels of the textures.

| Atmosphere | What it is made of |
| --- | --- |
| `rain` | rain at a window: strong rain, a little low air, soft minor, a close room |
| `storm` | a storm coming: rain and strong low air, tense; it wants thunder, below |
| `dawn` | birdsong, clear air, lydian and major, few voices |
| `night` | air alone, very low, dorian, a wide space |
| `mountain` | high whistling air, a great space, few notes |
| `desert` | dry middle air, phrygian, almost no reverberation |
| `crypt`, `dungeon` | rare drips, a rumble at 100 Hz, phrygian, a long reverberation |
| `temple`, `cathedral` | no texture at all, a very long reverberation, bright modes |
| `library`, `study` | a room tone barely heard, calm major: made for writing |
| `winter` | thin high air, bright and rare sounds, an open space |
| `swamp` | drips, rare birds, low air, a troubled minor |
| `camp` | fire and night air: `fireside` out of doors |

**Textures to write.** Each is a generator in `place.rs`, from noise like
the five others, with the places it opens:

- **Running water**: `river`, `stream`, `waterfall`, `fountain`.
- **Waves**, a slow swell: `shore`, `harbour`, and `ship` with the creak
  of its timbers. The most useful of the missing textures.
- **Thunder**: completes `storm`.
- **Insects and night animals**: `summer-night` (crickets), `jungle`
  (insects and dense birdsong), `marsh` (frogs).
- **Wind in a building**, whistling through a gap, a shutter knocking:
  `ruins`, `tower`, `attic`.
- **A machine's hum**, held, with slow beats: `spaceship`, `station`,
  `engine-room`, `server-room`. It would give `scifi`, and the Nebula
  album, a place to be heard in.
- **A journey**, a regular rolling: `train`, `carriage`.
- **Under water**, everything filtered very low, with bubbles:
  `underwater`, `abyss`.
- **Bells and chimes**: `monastery` (a far bell), `garden` (a wind chime).
  These are notes: they belong to an instrument rather than to a texture.

**Moods without a place.** Like `noir` and `thriller`, they set the
harmony and the density only:

- `mystery`, `dread` (slow horror), `melancholy`, `wonder`.
- `serene`, `hopeful`, `solemn` (mourning, ceremony), `tense` (the wait
  before a fight).
- `dream`, and `eerie` on the whole-tone scale.
- `focus`: neutral, steady, no surprise, for writing.

**For the game table.** Places a table asks for, nearly all of them made
of the above: `road` (travel by day), `night-watch`, `ruins`, `dungeon`,
`sanctuary` (a safe place), `throne-room`, `battle-aftermath`, `haunted`,
`faerie`, `underdark`.

In this order: the twelve atmospheres of the table first, which cost no
new texture and triple the choice; then waves and running water, which
open six or seven places between them; then the machine's hum.

Left aside: footsteps on snow, which filtered noise does not imitate.

**Crowds take recordings.** Filtered noise does not imitate a room full
of people either, but `tavern`, `market` and `throne-room` are asked for
at every table, and there are recordings in the public domain. A crowd
would be one more texture of place, played from a long take, looped and
filtered, rather than made from noise.

The source is Freesound, searched with its licence filter on CC0, which
asks for nothing and suits a crate under Apache 2.0. CC BY would do with
its credits joined. Not usable: the BBC archive (personal and educational
use only), Pixabay (its own licence, which does not let the files be
passed on by themselves), anything NC, and mixes made of other people's
sounds, whose licence covers the mix alone.

Candidates, found on 2026-11-28 and **not yet listened to**. The licence
was read on the page of the three marked ✓; the others come from the
filtered search and are to be checked before use. Downloading the
original files takes a Freesound account.

| Place | Take | Length | What its author says of it |
| --- | --- | --- | --- |
| tavern | [Small_Town_Bar_007](https://freesound.org/people/conleec/sounds/212094/) ✓ | 6:11 | a lively small-town bar, poker players; the best rated |
| tavern | [Small_Town_Bar_004](https://freesound.org/people/conleec/sounds/212096/) | 2:46 | the same bar |
| tavern | [Grill_Restaurant_001](https://freesound.org/people/conleec/sounds/212095/) | 8:20 | a calmer room, chatter |
| tavern | [Grill_Restaurant_002](https://freesound.org/people/conleec/sounds/212093/) | 3:38 | the same room |
| market | [Food mkt ambience](https://freesound.org/people/OutofPhaze/sounds/463900/) | 2:14 | a covered food market, indistinct European voices, a fixed take |
| market | [Farmer's market front](https://freesound.org/people/blaukreuz/sounds/212779/) | 1:06 | a great many people in a large hall |
| market | [Christmas Market Hamburg](https://freesound.org/people/Pfannkuchn/sounds/457618/) | 2:33 | people passing and talking, out of doors |
| market | [Street-Market-Gap-France](https://freesound.org/people/Astounded/sounds/483561/) | 14:54 | a street market walked through, at 96 kHz; in French |
| market | [Souq Al Bashorah, Ramallah](https://freesound.org/people/sounds_from_palestine/sounds/819223/) | 2:00 | an evening bazaar, for a market of the East |
| hall | [Crowd in Reverberant Space](https://freesound.org/people/craigsmith/sounds/480728/) ✓ | 1:17 | a very large group, very indistinct, reverberant |
| hall | [Indistinct Crowd in Noisy Environment](https://freesound.org/people/craigsmith/sounds/438367/) | | from the same old film library |
| hall | [Small Crowd Walla](https://freesound.org/people/IENBA/sounds/653920/) ✓ | 0:28 | a small mixed group, made to be indistinct; short, to be looped |

To judge by ear before anything is built: a recorded crowd speaks a
language, and a tavern where English is made out takes the table out of
the scene; a modern bar may give its century away (a till, music); the
two takes from the film library are old and may hiss. The most useful
would be one long fixed take per place.

## More ways to make a sound

Built since this entry was opened: a choice of
waves, a filter with a type, a rise and a keyboard, a slow oscillator, up
to seven voices, a vowel; drive, chorus, echo and reverberation set for
each synthesiser; a pad that plays chords; a second lead and a second
sequence; struck instruments made from their modes (`marimba`, `vibes`,
`kalimba`, `bowl`) and a hand drum; tape wear for a groove. Most of it was
set by measure. What has been heard in a piece and approved: the vowel,
the choir, the wall of voices, the vibraphone, the kalimba, the bowl and
the hand drum.

**A singer on the mouth** (built on 2026-12-03, and one sketch chosen). The
author asked whether a voice could be made that sings as a singing
synthesiser does, and then for one that rises in power as a soprano
does. The engine had most of a voice made from formants already: a
sawtooth for the cords, the filter for the throat, a mouth of three
bands, a slide, a late waver, a breath. Three things were added to a
synthesiser's sound, each off unless a piece asks:

- `vowel a o u`: several vowels, a note each and round again, the mouth
  moving from one to the next in seven hundredths of a second under
  joined notes.
- `singer soprano`, `alto`, `tenor` or `bass`: a mouth of the singer's
  size, whose first band follows a note that rises above it, with the
  two above kept a third higher each at the least. It is what a soprano
  does at the top, and why a bare vowel thins there.
- `drift`: a pitch that wanders up to 14 cents either side and starts
  each note up to 45 cents under, coming up in a few hundredths of a
  second.

Measured, in tests: on an A at 880 Hz sung on « i », whose first band
is at 270, a soprano has more than twice the share of the note itself
that the bare mouth leaves, and is not louder; a voice on « u » and
« i » is dark, bright and dark again on three joined notes. Eight
shipped pieces, six minutes of each, render as they did, to the bit:
Chapel, Shore, Daemon Eleison, Nebula II and VII, the three of
Solstice.

Three sketches play the same eight bars, a line climbing from D5 to D6
and growing by curves on its level, its filter and its waver:
`sketches/voice-soprano-bare.txt`, the mouth as it was,
`voice-soprano.txt`, a soprano with a drift, and
`voice-soprano-vowels.txt`, the same from « u » to « o » to « a ». The
voice alone rises by 14 dB from the first bar to the last in each, the
piece's own fade in counted. **The author chose the third on
2026-12-03**, the soprano from vowel to vowel, as the one to go on
from. Heard that day: its top is bright, and its vowels tell more
between the low notes and the high, but its notes want holding longer,
as the soprano on one vowel holds them. A fourth sketch,
`voice-soprano-mix.txt`, mixes the two: fewer and longer notes, « u »
and « o » in turn low down, and the C and the D at the top held two
bars each on « a ». **The author heard it the same day and said it
was good.** It stays a sketch. Two more play it a fourth lower, from
A4 to A5, after the author asked whether a voice a little lower would
still be a soprano: `voice-low-soprano.txt`, the same singer in the
middle of her voice, and `voice-low-alto.txt`, alike but for an alto's
mouth. **The author heard them the same day and said: rather the
soprano.**

Having heard those, the author said on 2026-12-03 that it was better
and still far from singing, and far from a singing synthesiser. Two
things stand between: the sound is a synthesiser through a vowel and
not a throat, and it has no words; and such a synthesiser plays a
recorded singer back, which a voice made from rules will not equal.
The author chose to start with the throat.

**The `voice` wave** (built on 2026-12-03, heard five times that day
as it was corrected; the last hearing is at the end of this entry). A
seventh wave, the cords of a singer and a whole mouth:

- The cords are a sawtooth passed under a top that follows how hard the
  note is sung, its level as the note, the swell and the piece make
  it: 1600 Hz above the note at no effort, 7 kHz at full effort.
- Its `noise` is a breath in puffs, one a cycle, half as much again at
  no effort.
- Its pitch trembles by up to 5 cents, and its waver goes up to 8 %
  faster or slower and a quarter shallower or deeper, with a mood that
  moves over seconds.
- With a vowel its mouth is five bands one after the other, each as
  wide as a singer's, taken from the formants measured on sopranos,
  altos, tenors and basses. The first is kept a third above the note at
  the least, and rings less once it has been moved; a little of what
  goes in above 6 kHz is added to what comes out, the air of a voice.
- From a note still sounding it goes to the next as a singer does,
  marked as slid or not: the pitch travels there in a few hundredths
  of a second and the waver carries on.
- Its mouth rings near 3 kHz whatever the vowel: one band between the
  third of the five and the fourth, more of it the harder the note is
  sung. Sung
  softly its bands from the third up ring less and it has less air.

Measured, in tests: the same note has a third more of its top sung
hard than sung softly, where a sawtooth has the same; « i »
is brighter than « u » through it and « a » more open in the middle;
it is within a few decibels of the sawtooth it replaces, at the top of
a soprano too. The eight shipped pieces above and the six sketches
already heard render as they did, to the bit.

`sketches/voice-cords.txt` is `voice-low-soprano.txt`, the one
the author would rather have, on this wave: same notes, vowels and
singer, the filter left open and its curve taken away. Measured on the
voice alone, as first built: within 2 dB of the other bar by bar, and
the share of its sound above 3 kHz rose by 4 dB from the first bar to
the last, where the other's does not rise.

**Heard on 2026-12-03: better at the very top, and something of a
flute everywhere else.** Measured on held notes of the voice alone,
each harmonic against the first: the second stood 12 to 40 dB under,
where the sawtooth through three bands has it 1 to 23 dB under, and
the eighth 93 to 152 dB under. A sound with one harmonic is a flute's.
Three causes, each corrected the same day. The first band sat on the
note itself, and a band a note sits on lets that one harmonic through
far above the rest: it is now kept a third above the note, and rings
less once moved. The top of a soft voice stood 300 Hz above its note
and is at 1600. And nothing came out above the last band: a little air
is added. Measured again on the same notes: the second harmonic is 8
to 13 dB under the first, the third 20 to 34, the eighth 53 to 61.

**Heard again as corrected, the same day: still a flute.** Measured
this time against recordings, the same line played by the choir and
by the flute of a general bank, ten harmonics a note. Between 2.5 and
4 kHz the choir stands 15 to 27 dB under its strongest harmonic; the
voice stood 40 to 55 dB under, less than the flute itself has there.
The cause is the vowels and not the cords: sung at full effort the
figures were the same within 2 dB. An « u » or an « o » keeps its first
two bands low, and five bands one after the other then leave next to
nothing above them, as they do in a mouth; a singer has a ring near
3 kHz all the same. The mouth is given one: a wide band on its third,
fed what goes into the mouth and added to what comes out, half of it
at no effort and twice at full effort. Measured again: 24 to 30 dB
under between 2.5 and 3.5 kHz on the first six notes, and the second
harmonic 6 to 13 dB under the first. The shipped pieces and the
sketches already heard still render as they did, to the bit.
**Heard with its ring, the same day: a voice from the long high note
on, still a flute before it.** That note is where the sketch has its
« a », its widest waver and its full strength at once.

**Measured beside singers, the same day.** A note that swells, on
« a » near F5, by four women of a set of recordings of solo singers
(Wilkins, Seetharaman, Wahl and Pardo, 2018, CC BY 4.0; kept outside
the repository, under `target/ambient/voice-sources/`), and by the
voice on the same note with its level raised from 0.2 to 1.3. Each
harmonic against the first, at the quietest and at the loudest second:

- Sung loud, the voice is where they are: its fourth and fifth
  harmonics, near 3 kHz, 21 and 31 dB under the first, theirs 21 to 29
  and 21 to 30.
- Sung softly it is not. Theirs fall to 37 to 43 and 30 to 56 dB
  under, 10 to 20 dB darker than loud; the voice's to 23 and 36, 2 to
  5 dB darker. Its colour hardly follows how hard it sings.
- Above 6 kHz, sung loud, they have 35 to 50 dB under the first and
  the voice 54 to 67.
- Three of the four waver several times wider than the sketch asks
  for, which is 18 cents either side at its widest; the fourth sings
  nearly straight. The width was read roughly, off a pitch tracked
  every hundredth of a second.


**Corrected on that measure, the same day; not heard.** How hard the
voice sings now reaches its mouth: the bands from the third up are an
eighth as sharp at no effort, the ring a fortieth of what it is at
full effort, and the air above 4 kHz forty times less. Measured again
on the same swelling note: near 3 kHz the fourth and fifth harmonics
are 33 and 44 dB under the first sung softly and 20 and 31 sung loud,
13 dB apart where they were 2 to 5; above 6 kHz, sung loud, 42 to 54
dB under. The sketch's waver is two and a half times wider, 52 cents
either side at its widest. The shipped pieces and the sketches already
heard render as they did, to the bit.

**Heard so, the same day: the start still a flute, and the flute is in
the attack of each note.** Measured every 50 ms from where a held note
starts: two singers have the colour of the note from its first
instant, and are within 10 dB of their level after 50 ms; the voice
started with its fourth and fifth harmonics 12 dB lower than it had
them 300 ms later. How hard it sang followed how loud the note had
got to, so each note opened as it rose. A held note is now as hard as
it was asked for from its first instant: its harmonics 2 to 5 stay
within 2 dB over the first 200 ms. The sketch's attack is halved, to
0.04 s. Shipped pieces and heard sketches still render to the bit.

**Heard so, the same day: better, and still something of a flute on
the lowest notes.** Those are the sketch's « u » and « o », from A4 to
D5, and the singers were only measured on « a ».

**Measured on those vowels, the same day; the correction not heard.**
Nine women holding a C5 on « u » and on « o », soft, straight and
loud, fourteen harmonics each, and the voice on the same. Theirs has a
hollow near 2 kHz, 40 to 50 dB under the note, then a peak between 3.1
and 3.7 kHz, 26 to 34 dB under sung loud. The voice had one slope from
1.5 kHz up, 25 dB under at middling strength, and no peak: its ring
was too wide, and the air given it the same day filled the hollow.
The ring is now half as wide, between the third band and the fourth,
and grows as the square of the effort; the air starts at 6 kHz, and
is half what it was at full effort. Measured again on « u »: 32, 37
and 40 dB under at 1.6, 2.1 and 2.6 kHz, then 35 at 3.1 kHz, at
middling strength; 29, 31, 31 then 26 sung loud. On the swelling
« a » the fourth and fifth harmonics sung loud are 32 and 31 dB under,
a little under the singers' 21 to 30.

**Heard so, the same day: still a movement at the start of the low
notes that is a flute's.** Five renders of the first bars, each with
one moving thing taken away (the pitch's travel and scoop, the change
of vowel, the swell, the waver): none convincing. Two singers' notes
taken apart and built again in five steps down to one colour on a
fixed pitch: the author's answer was that the trouble lies in notes
that are linked against notes that start in silence. The sketch with
a silence after each low note: more of a voice, but the line is meant
to be linked.

Measured on nine singers, 586 links of slow scales on « u » and « o »:
from one note to the next the pitch goes from a fifth of the way to
four fifths in 40 ms, 25 to 105 from one link to another, and the
level dips by 1.2 dB. The voice's level did not dip either, but its
pitch was on the next note in 5 ms, its waver started over and it
came up to the note from under again: a note not marked as slid was
struck, under a level that never fell. A flute's fingers do that. A
voice now carries its pitch to any note that follows one still
sounding, and its waver goes on.

**Heard so: better, the links perhaps a little short.** Twice and
three times as long, heard side by side: better, and the author asked
whether a link should follow the length of the notes either side.
Measured on the same singers, 3246 links of slow and fast scales and
arpeggios: it does not. The pitch takes 40 to 50 ms whether the
shorter of the two notes lasts a fifth of a second or more than one,
and the two go together by -0.15. What a published model of sung pitch
has that a straight glide lacks is a pitch that goes past the note and
comes back (Saitou, Unoki and Akagi, 2005, whose listeners counted it
the movement that matters most). The link is now that model's: a
weight on a spring, there in some 60 ms, a seventh of the step past
the note. Measured on the sketch: 35 to 165 ms a link, 50 at the
median. Shipped pieces and heard sketches render as they did, to the
bit. **Heard, the same day, beside the link twice as long: better.**

**The mouth opens by vowel** (the same day). What is
written on sopranos says that going up they bring the first band of
the mouth onto the note by dropping the jaw, that every vowel then
turns towards « a », and that « i », « a » and « u » stay themselves
the longest. The second band of a whole mouth now rises with the
first: by all of its rise on « a » and « o », by two fifths on « u »,
whose round lips hold it down, and it keeps more of its sharpness.
Measured at C5 against the nine singers: the second harmonic is 13 dB
under the first on « u », theirs 11 to 12, and level with it on « o »,
theirs 0 to 3 under; on the swelling « a » near F5 it is 5 dB under,
where it was 10. « e » and « i » are left as they were, unmeasured.
**Heard later the same day, in `voice-cords.txt`: how the vowels are
handled suits the author.**

**Detached notes, placed as a soprano places them** (the same day).
Measured on a recording of 1953 of an aria known for
them, with its orchestra, so roughly: eight high Cs in a row come one
every 195 ms, each sounds about 125 ms, two thirds of its time, with
45 to 65 ms of silence. Nothing of this is in the engine: it is how
the notes are written and how fast the sound lets go.
`sketches/voice-detached.txt` writes a line so, the voice
letting go in 0.012 s; measured on the voice alone its notes sound
114 ms, one every 195, and fall 66 dB between two. One thing the
engine already does that matters here: a voice links any note that
starts while another sounds, so a note meant detached must have
fallen silent. **Heard later the same day: the detached notes suit the
author.**

**Heard with the vowels, the same day: where the line comes round,
from its last high note down to its first low one, not everything can
be linked so abruptly.** The last note was written up to the bar line
and the voice let go over 0.4 s, so the first note of the next pass
found it sounding and was linked to it: an octave down in 60 ms, with
the strength, the vowel and the mouth all changing at once. A singer
ends a phrase there and starts another. The sketch now ends its last
note a quarter of a bar early and lets go in 0.08 s; measured on the
voice alone it is silent, 70 dB down, before the line starts again
and before the high G, so both are struck and neither linked. Nothing
changed in the engine. **Heard, the end of the line and its start
again, linked then with the breath: better.** What this leaves open: a wide
leap written without a silence is still linked in the same 60 ms as a
step, and goes a seventh of the leap past its note.

**How a held note starts, wavers and ends, measured and not heard**
(the same day; nothing changed). The nine women's long notes, 66 to 93
of them a way of singing, beside six notes of the voice held soft,
medium and loud with the sound of `voice-cords.txt`, dry. A median,
then where the middle three fifths of the notes fall. A waver's width
is counted either side of the note.

| | Singers, loud | Singers, soft | Singers, swelling | The voice, soft to loud |
| --- | --- | --- | --- | --- |
| The waver's width, in cents | 96 (81 to 127) | 73 (53 to 130) | 92 (69 to 108) | 17 to 61 |
| Its width early in the note, then late | 87, 97 | 58, 106 | 56, 100 | 15, 17 to 53, 66 |
| Its rate, in Hz | 5.4 (5.0 to 5.7) | 5.0 (4.9 to 5.7) | 4.9 (4.8 to 5.9) | 5.5 |
| The level moving with it, in dB | 1.5 (1.0 to 2.4) | 1.5 (0.9 to 2.2) | 1.5 (1.0 to 2.0) | 0.2 to 0.6 |
| The slow wander of the pitch, in cents | 14 (12 to 19) | 13 (10 to 19) | 14 (10 to 18) | 2 to 5 |
| The pitch unsteady under 50 ms, in cents | 2.7 | 1.9 | 2.1 | 0.9 to 1.3 |
| Where the pitch starts, in cents from the note | 10 (-48 to 67) | 38 (-24 to 107) | 23 (-46 to 71) | -11 to -18 |
| The pitch on its note after, in ms | 105 (0 to 211) | 95 (0 to 185) | 80 (2 to 181) | 0 |
| The level up, from 20 dB under to 3, in ms | 160 (44 to 215) | 198 (30 to 305) | 315 (122 to 428) | 65 to 100 |
| The level down by 20 dB, in ms | 65 (35 to 138) | 140 (60 to 185) | 175 (130 to 205) | about 230 |

What it says. The singers' waver is wide however softly they sing,
three quarters of a tone to a tone from top to bottom, where the sketch
asks the voice for a quarter of that when soft and two thirds when loud; a soft
note's waver nearly doubles as the note goes on, a loud one's is there
from the start. Its rate does not move through a note. Their level goes
up and down with the waver three times more than the voice's, and with
the pitch on some notes, against it on others: it is the harmonics
passing over the bands of the mouth, which the voice has, and a part
of the gap is only its narrower waver. Their pitch wanders three to
five times further than `drift 0.5` takes the voice, and is twice as
unsteady from one instant to the next. A singer starts a note from
either side, as often above as under and by up to a quarter tone, and
is on it in a tenth of a second; the voice always starts some
15 cents under. Sung with no waver, the same singers wander 6 cents and
are unsteady by 0.6: the waver and the unsteadiness come together. The
voice comes up twice as fast as they do, which is the attack the
author's ear halved against the flute, and is not to be undone by this
measure. Where the pitch goes as a note ends was measured and is not
kept: the voice shows the same figure on a loud note, so it is the
waver cut at any point of its turn.

What is written agrees on the waver: 5 to 6 turns a second, 50 to 100
cents either side for singers of opera, women the widest, and a singer
changes its width far more than its rate; a voice made too regular,
with less of the unsteadiness from one turn of the cords to the next
than a singer has, is the one heard as made. Teachers name three ways
of starting a note, on a breath, on closed cords, and balanced between
the two, and the same three of ending one; the voice has one of each.

Where each would live. In the piece, today: the width of the waver
(`vibrato`), how late it comes, the attack and how fast a
note lets go. In the engine, and not there: a waver that widens
through a soft note; a start from above as well as under; more wander
and more unsteadiness than `drift` gives, tied to the waver; a start
on a breath.

The first, tried: `voice-cords.txt` with its waver from 0.036 to 0.047
of the pitch, where it had 0.008 to 0.03, which measured on held notes
is the singers' 73 to 96 cents. A `drift` of 1 in place of 0.5 was
measured beside it and left out: the pitch wanders one cent further.
**Heard the same day, after the voice as it was, in one file: better.**
`voice-cords.txt` has that waver since. The rules the voice takes from
singing are now gathered in one comment above its cords in
`machines.rs`, each with the constant that owns it; a render is the
same to the bit.

**The waver along one breath, measured and not heard** (the same
day; nothing changed). The author asked whether the waver quickens as
the breath runs out. On the nine women's slow scales and arpeggios,
232 phrases of 8 to 9 s each on one breath, 1206 notes that waver: the
same note sung early and late in one phrase, 195 pairs, wavers 0.01 Hz
slower sung loud and 0.02 faster sung softly, each within what chance
gives, 0.1 Hz, and as wide to within 5 cents. By thirds of a phrase the
rate goes from 5.4 to 5.5 Hz sung loud and 5.3 to 5.5 sung softly,
less than one singer differs from the next; the waver is widest in the
middle, 108 cents against 94, where the line is highest and 10 dB
louder. The last note of a phrase wavers as the others do. So the
width follows the pitch and the strength, and neither it nor the rate
follows where the breath is. What this does not say: these breaths
are short and easy, and a singer truly out of breath was not
measured.

**A pitch as unsteady as a singer's** (2026-12-04). The
author still heard something of a flute, less than before the breath.
The held notes were measured again, the pitch split by how fast it
moves, since the first measure of its wander let a tenth of the waver
through. In cents, a median over the notes:

| | Under 2 turns a second | 2 to 4 | 8 to 15 | A turn of the waver: its length, its width |
| --- | --- | --- | --- | --- |
| Singers, loud | 10.2 | 8.9 | 6.8 | uneven by 5%, 13% |
| Singers, soft | 9.1 | 8.9 | 4.8 | 5%, 15% |
| Singers, no waver | 4.3 | 3.9 | 1.8 | |
| The voice as it was, soft | 3.3 | 3.6 | 1.8 | 3%, 8% |
| The voice as it was, no waver | 2.0 | 1.0 | 1.1 | |
| The voice now, loud | 11.5 | 11.6 | 2.9 | 4%, 15% |
| The voice now, soft | 11.1 | 9.2 | 2.4 | 4%, 13% |
| The voice now, no waver | 5.1 | 3.7 | 1.4 | |

A voice's pitch now sways as well as wanders, two to four times a
second, and both are wider under a waver, as the singers' are: one who
sings with no waver is twice as steady. The depth of its waver is
less even from one moment to the next, 0.35 where it was 0.25. All of
it is the voice's alone and follows the part's `drift`: any other
sound that drifts is what it was, and the shipped pieces and two
sketches whose drifting sound is not a voice render the same to the
bit. Every sketch on the `voice` wave changes. What is still short:
from 8 to 15 turns a second the singers move twice as much under a
waver, which is most likely their waver not being a pure curve; the
voice's is one. **Heard the same day in `voice-cords.txt`, after the
voice as it was, in one file: better.**

Heard again, the author found it neither out of tune nor unsure, and
asked for a little less: the sway is a fifth narrower, and measured on
C5 and G4 the pitch now moves by 8 cents under 2 turns a second and 7
from 2 to 4, a little under the singers.

**The top of a voice moves with its waver** (the same day).
What moves with the waver of a held note was measured, harmonic by
harmonic, in dB either side and with or against the pitch, on C5 sung
loud. The level as a whole was already the singers', 0.6 to 1.5 dB,
and so was the first harmonic, 1 dB up with the pitch: the first
measure of it, which said three times less, took in every rate and
compared notes a fifth apart. What lies between 2.5 and 4 kHz moves by
2 dB in the singers, up with the pitch on every vowel, and by 0.3 to
0.8 in the voice: the cords now give more above four times the note
as the waver takes the pitch up, less as it comes down, and it moves
by 1.8 to 2.1. Only the voice changes; the shipped pieces and a sketch
whose sound is not a voice render the same to the bit. What this
leaves: the singers' second, third and fourth harmonics move by 3 to 4
dB, the voice's by 1 to 2, now with the pitch and now against it in
both, as each passes a band of the mouth, so their bands are sharper
than the voice's, which the ear had blunted against the flute. Sung
softly, what was measured up there is breath, in them as in the voice.
And at C5 the voice's « a » has its second harmonic 10 dB over the
first, where the singers have it 4 to 7 under: the table of the mouth
drawn from recordings is where that goes. **Heard the same day in
`voice-cords.txt`, with the narrower sway, after the voice as it was,
in one file: better.**

Heard once more: the waver held on the high notes is perhaps a little
too much. That width is the piece's: the sketch asked for 0.047 of the
pitch at the top, the singers' 96 cents sung loud near C5, and now
asks for 0.04, about 82. Nothing changed in the engine. **Heard:
perhaps still too much; the end sounds like a siren of two tones.**

Measured on the voice alone, on the two long high notes: a waver of 70
to 73 cents either side, the level moving by half a decibel, and the
first harmonic going up by 1.3 dB as the second goes down by 2 to 3,
turn for turn. That was taken for the two tones and is not: on the
singers' slow scales and arpeggios sung loud, on « a » between 600 and
750 Hz, the first goes up by 1.5 dB as the second goes down by 4.4,
just so, and the second stands 6 dB under the first as the voice's
does. What the same measure does say: above 750 Hz the singers' waver
is 59 to 74 cents, where under 600 Hz it is 87 to 98, on few notes,
five or six a vowel. So the voice is as they are up there by every
figure taken, and what makes two tones of it is not found by measure.
Left to the ear: the same ending without the echo, then in half the
room, since an echo and a long room lay the top of a wide waver over
its bottom. **Heard: without the echo, and without it in half the
room, both better, and no longer quite a siren; the waver is perhaps
too fast as the held note ends.** The sketch has no echo now and keeps
its room, and its waver turns 5.2 times a second where it turned 5.6:
the singers' is 5.0 sung softly and 5.4 sung loud, and the voice's
goes up to a twelfth faster or slower as its mood moves. **Heard:
still too fast.** Measured turn by turn on the last note, the voice
alone: 4.8 to 5.4 turns a second, 5.1 at the median, under the
singers' 5.4 sung loud; and from 5.0 to 5.4 over its last second, as
its width fell from 80 cents to 57, by the chance of its mood. The
singers' waver is no faster as a note ends than as it starts, by 0.1
Hz. The sketch now asks for 4.8, the slowest of the singers measured.
**Heard, after 5.2, in one file: better; and heard again, the author
thinks it is still the engine's.** Measured turn by turn on the held
notes, how the pace of a waver changes within one:

| | Singers, loud | Singers, soft | The voice as it was | The voice now |
| --- | --- | --- | --- | --- |
| From one turn to the next | 4.6% | 5.4% | 2.7 to 3.2% | 2.8 to 3.1% |
| Runs of four turns, the fastest from the slowest | 7% | 13% | 5% | 6 to 7% |
| The last four turns against the middle: pace | +4.8% | +8.8% | +1.7% | -1.6 to +1.6% |
| The last four turns against the middle: width | +5% | +9% | -5% | -5 to -2% |
| A faster turn is a narrower one, where -1 is always | -0.20 | -0.11 | -0.87 to -0.89 | -0.26 to -0.27 |

The voice's waver changed pace no more than the singers', less if
anything. What it had and they have not: one mood made it faster and
shallower together, so that every quicker turn was a narrower one, a
waver that tightens; on the last second of the sketch it went from 5.0
to 5.4 turns a second as it fell from 80 cents to 57. The depth of the
waver now moves by a chance of its own, at the same moments as its
pace. Only the voice changes. What the measure also says and the
engine does not do: the singers' waver quickens by 5 to 9% over the
last four turns of a note and widens as much, which is what a study
of the 1990s found; the ear has just found a quicker end too fast, on
a waver that narrowed, so it is left. **Heard, the end of the sketch
before and after in one file: better.**

**The mouth's first two bands, drawn from the recordings** (the same
day). The first eight harmonics of the nine women were
measured on their held notes, scales and arpeggios, by vowel, by pitch
from G4 to G5 and by strength, 3 to 37 notes a case, and the voice's
on the same notes. The second harmonic against the first, in dB, sung
loud; sung softly they are within 3 dB of this:

| | G4 | C5 | E5 | G5 |
| --- | --- | --- | --- | --- |
| « a », singers | +5 | 0 | -5 | -6 |
| « a », the voice as it was | +18 | +10 | -2 | -4 |
| « a », the voice now | +6 | 0 | -3 | -9 |
| « o », singers | -2 | -5 | -11 | -16 |
| « o », the voice as it was | -1 | +2 | -1 | -4 |
| « o », the voice now | -2 | -5 | -10 | -9 |
| « u », singers | -9 | -10 | -11 | -23 |
| « u », the voice as it was | +1 | -9 | -9 | -8 |
| « u », the voice now | -8 | -10 | -10 | -9 |
| « e », singers | -6 | -17 | -18 | -15 |
| « e », the voice | -11 | -9 | -7 | -3 |
| « i », singers | -20 | -25 | -24 | |
| « i », the voice | -12 | -9 | -8 | -5 |

A model of the mouth as the engine shapes it gives the engine's
second harmonic to within 3 dB, and was used to try bands against the
singers'. A soprano's « a » has its first band at 680 Hz, half as
sharp, where the tables put it at 800; her « o » has 540 and 920 for
450 and 800, the second a third as sharp; her « u » keeps its places
with a second band a quarter as sharp. And the second band no longer
rises with the first on « o » and « u », and by a fifth of its rise on
« a »: with all of it, as what is written on sopranos had it, « a » and
« o » were one sound from E5 up, to the decibel. Shipped pieces and a
sketch whose sound is not a voice render the same to the bit; every
sketch on the `voice` wave changes, and the two vowels the author
found right on 2026-12-03 are not what they were.

What this leaves. From G5 up the voice's three vowels are one, 8 or 9
dB under the first, where the singers' « o » and « u » are 16 and 23
under: a singer puts the first band of a closed vowel on the note
itself, and sharp, and the voice keeps it a third above and blunt,
which is what took the flute out of it for the ear. « e » and « i »
are far from the singers' for the same reason, 8 to 16 dB at C5, and
are left: no band tried a third above the note comes near. And on
« a » sung loud at C5 the singers have 10 dB more than the voice on
the sixth and seventh harmonics, near 3 kHz.

**Heard the same day in `voice-cords.txt`, after the voice as it was,
in one file: better.**

**A ring that follows how open the vowel is** (2026-12-05).
The ring of the mouth was the same on every vowel. On the same
measure, sung loud at C5, the sixth and seventh harmonics against the
first, in dB: the singers' « a » -13 and -15, « e » -15 and -22,
« i » -21 and -24, « o » -20 and -23, « u » -28 and -26; the voice's
-23 and -27 on « a », -26 and -29 on « e », and -22 to -31 on the
three others. The ring is now as many times stronger as the first
band of the vowel times its second is over 355 000, which is 2.2
times on « a », 2 on « e », 1.6 on « i », 1.4 on « o » and two
thirds on « u »: a mouth lets the more of its top out the more open
it is. The voice now has -16 and -20 on « a », -17 and -24 on « e »,
-22 and -23 on « i », -20 and -27 on « o », -26 and -35 on « u ».
Sung softly nothing moves: the ring is next to nothing there, and
what is measured is breath. Only the voice changes; shipped pieces
and a sketch whose sound is not a voice render the same to the bit.
**Heard the same day in `voice-cords.txt`, after the voice as it was,
in one file: better.**

**The closed vowels at the top, looked for and left** (2026-12-05;
nothing changed). From G5 up the voice's « o » and « u » have their
second harmonic 9 dB under the first, the singers' 16 and 23. Tried in
the model of the mouth: no place and no sharpness of the first band
gives « u » both the singers' 10 and 11 dB at C5 and E5 and their 23
at G5, so they change what they do between the two; and letting the
second band of « o » come nearer the first takes G5 to 13 under and E5
to 14, where they have 11. What they do at G5 rests on four notes of
« u » and six of « o ». The set's scales and arpeggios sung with an
ordinary waver, and those sung with none, were unpacked and measured
to have more: they hold no note held long enough above C5, and at G4
and C5 they give what the first measure gave, to within 3 dB. So
there is no rule here that the recordings can carry, and the mouth is
left as it is. What would say more: recordings of a soprano alone
holding closed vowels from E5 to A5.

**One more thing free in the model, and a second singer** (the same
day; measured, nothing heard, nothing changed). The search was run
again with the distance kept between the first two bands left free
for one vowel, where the mouth keeps 1.25 for all. For « u », a first
band 1.2 above the note and a second at 950 to 1000 Hz allowed as
near as 1.05 give 9, 9, 19 and 23 dB under at G4, C5, E5 and G5,
where the singers have 9, 10, 11 and 23: the worst gap goes from 14
dB to 8. For « o », a second band at 950 allowed as near as 1.05
gives 3, 4, 16 and 17 against their 2, 5, 11 and 16: from 7 dB to 5.
So what is missing is one number by vowel, how near the second band
may come to the first, and it buys G5 at the price of 5 to 8 dB at
E5. The other set on the disk, one woman holding nine vowels on each
note up to G5, was measured on its plain takes, the vowels taken in
the order its sheet gives: at G5 her « o » is 14 under and her « u »
19, near the nine singers' 16 and 23; at E5 her « o » is 1 over and
her « u » 8 under, further still from what the freed model gives
there. Two sources now agree on G5, and both say the change comes
between E5 and G5, quicker than bands that follow the note can make
it. An open set of a soprano holding closed vowels above E5 was
looked for and not found: what is published on it is measures of the
mouth, not recordings.

**The closed vowels at the top, corrected and heard** (the same
day). Built from that: on « o » and « u » the second band may come
to 1.05 of the first where the others keep 1.25 (`nears`), and on
« u » the first band is kept 1.2 above the note where the others
keep 1.3 (`over`). First with both from the lowest note, and the
second band of « u » at 850 Hz: measured on a render with no room,
« u » 23 dB under at G5 and « o » 17, the singers' 23 and 16, and at
E5 23 and 17 where theirs are 11. Heard, « u » then « o » on C5, E5,
G5 and A5, against the voice as it was: the author keeps it for
both. Then asked whether E5 could be put right: both now come in
with the note, nothing at E5 and under, all of it at G5 (`high`),
and the second band of « u » is back at 700 Hz, which measures the
same. Measured: « u » 10, 10, 23 and 23 dB under at C5, E5, G5 and
A5, the singers' 10, 11 and 23; « o » 5, 10, 16 and 16, theirs 5, 11
and 16; F5 between the two, 14 and 12. Heard in this second form
against the first, on the same four notes: it suits, and is kept.
Not heard: F5, where the colour changes within a minor third, and
any voice other than a soprano, which takes the rule too. What is
not measured: the singers at A5 and above, and how they pass from E5
to G5.

**How a note begins, measured and heard** (2026-12-06). On
`sketches/voice-night.txt`, the first half of an aria of 1791
on « a », the low start was heard as a flute's. Heard in turn on its
first twelve bars: each syllable let go before the next, better;
sung harder, since softer it had 9 dB less near 3 kHz than singers
singing loud, kept; the waver from the first instant of a note, as a
singer of 1953 has it on these quick notes where ours were straight,
kept, and still a little of a flute. Its held colour is not the
cause: from A4 to F5 its first two harmonics are within 3 dB of nine
singers' loud « a », and it has more above them than they do, not
less. Then the start of a note, measured on 35 loud held notes of
theirs: the body, under 1.5 kHz, is there in 0.11 s and the top, 2.5
to 4 kHz, in 0.21 s, 16 dB under 20 ms in; ours had both in 25 ms.
An `attack` of 0.08, which gives their 0.11 s: heard, not kept. The
top coming after the body (`TOP_STARTS`, `TOP_COMES`), 14 dB under
20 ms in and there in 0.15 s: heard against a top there at once,
better, and kept, with a little of a flute left on the first notes.
Measured there: each syllable let go before the next started dark
again, 6 dB less from 2.5 to 4 kHz than the same note held. The top
now goes only with a silence as long as a breath (`TOP_GOES`), and
the second and third notes have what a held one has; the sketch
starts at once (`rise 0`), where its first notes were 5 to 7 dB
under the next. Not heard yet in this form. This goes back on part
of what was settled before,
that a note has its colour from its first instant: what stays is
that the colour does not follow the level of a note as it grows.
Not measured: how a syllable that follows another begins, since only
notes from silence could be found; not heard: the other sketches of
the voice, which take the rule too.

**The very top, measured and corrected** (2026-12-06). On the same
sketch the notes above a high C were heard as not right at all.
Measured on the voice alone: the octave above an F6 is 9 dB over the
note itself, level with it on a D6, where a soprano recorded in 1953
has it 8 and 9 dB under. The ring near 3 kHz was tried first, taken
away up there: 1 dB, and left as it was. The first band of the mouth,
kept a third above the note, now comes nearly onto it from 1000 Hz
to 1320 (`OVER_TOP`): 12, 17 and 11 dB under at D6, E6 and F6, and a
high C at 8 under where it was 5. The author keeps it; whether after
hearing the two endings side by side is not known here. What the
measure rests on: five notes of one recording with its orchestra, no
E6 and nothing above F6. Heard after that, the large leaps down of
the last run, written linked, squeal as an accordion does: a voice
here carries its pitch over a sixth or an octave as it does over a
step, and the links were measured on steps and thirds. The sketch
detaches them; how a singer takes a large leap is not measured.
Detached, they squealed still. Measured: a silence of half a step
does not unlink two notes, the pitch slid all the same, and with the
waver there at once each detached note of 0.1 s bent by half a
semitone, where the singer's eight high Cs stay within a quarter.
The sketch gives a whole step of silence where a leap is not to
slide, and its detached notes a line of their own with a waver that
waits. The author keeps it.

**The waver by way of singing** (the same day; measured, nothing
changed). Asked: must an ordinary waver be told from that of a voice
at full strength. In the nine women's scales and arpeggios, by the
way asked of them: with an ordinary waver, 199 notes, 5.5 Hz and 99
cents; loud, 547 notes, 5.4 Hz and 99 cents; soft, 659 notes, 5.4 Hz
and 84 cents; belted, 74 notes that waver at all in 19 phrases, 5.7
Hz and 40 cents. The same note found early and late in one phrase
keeps its pace and its width in all four. So strength does not make
another waver: the pace is the same, and a soft voice is narrower by
a sixth, where its own notes run from 58 to 113. The belted voice
is another matter, and not one of waver: it mostly holds straight,
and its « a » at G4 has its third harmonic 16 dB over the first where
the loud voice has 7, with 14 dB more between 2.5 and 4 kHz. That is
another way of using the cords and the mouth, which a piece does not
ask for today; its waver is what `vibrato` already says, small or
none.

**The breath before a phrase, measured, then heard written by hand**
(the same day). What is written on speech says a breath is longer and
deeper before a longer sentence. Measured in the 272 silences between
two phrases of the set's 119 sung excerpts, twenty singers: a breath
is found in 128, lasts 0.20 s (0.15 to 0.28), starts 0.11 s after the
phrase and ends 0.11 s before the note, 27 dB under the phrase that
follows. Its length hardly follows the phrase to come (0.20) and a
little more the one before (0.32); its level does not either (0.18).
What this does not say: only a breath 8 dB over the room is found, so
the level is that of the loudest, and nothing was checked by ear to
be a breath; the phrases are 4 to 9 s long, none short.
`sketches/voice-breath.txt` first had them written by hand as
a line of noise through a mouth, 0.2 s, ended 0.1 s before the note.
Heard 20 dB under the phrase: too discreet. Heard 12 dB under: the
author would rather keep the first.

**`inhale`, built and not heard** (the same day). A `voice` wave
whose sound says `inhale` has its breaths placed once the piece is
read, one before every note that follows 0.4 s of silence or more, in
each section and each version of a track; the playhead says them and
the voice draws them, through a mouth of its own open as on « a »,
as loud whatever the level of the sound. Measured on the sketch, they
fall where the ones written by hand did, within a hundredth of a
second, at the same level and within 3 dB of them in each band up to
6 kHz; a piece without the setting renders to the same bytes. A line
a piece declares for itself breathes too, through the first note of
its own synthesiser: the sketch's voice moved to such a line draws
its breaths at the same moments and the same level, measured, and
the sketch itself renders to the same bytes. A line an instrument
plays draws none. What is left: a breath is placed by its section's
tempo, not by one that moves; the last pass of a piece that ends
draws one before a phrase that does not come; and the first note of
a piece has none unless a rest is written before it.

Left out of the link: the same model has the pitch lean
the other way just before a note changes, which needs the next note
known before it starts.

One thing measured and corrected later the same day, below: at C5 the
voice's « o » was its « u », to the decibel. Both have their first band under the note,
both are moved to the same place above it, and their second bands
follow. The singers' second harmonic is 11 to 12 dB under the first
on « u » and 0 to 3 on « o ». Five bands from a book do not say where
a singer puts them on a high note; the recordings do.

Left, first: the low notes. Measure the singers on « u » and « o » at
those pitches beside the voice, as was done on « a », and correct what
that shows. Then: a table of the mouth drawn from the recordings, for
every vowel, pitch and strength, in place of five bands from a book;
the cords are still a sawtooth under a top, not a pulse with a time
shut and a time open; nothing says a consonant; and the vowels go
round in an order, where words would be written under the notes.

**A crack where a sung note began over the one before** (2026-12-02).
Heard by the author as cracks in a sketch whose lead has a vowel. A
synthesiser's mouth is given a level for each note, and that level was
laid over what came out of its three bands: the note before, still
ringing there, moved with it in one sample. Measured on a lead of three
sawtooths on « o », notes joined, at 16 bits: steps of up to 14743
from one sample to the next where a note began, and none above 1218
anywhere else. The level is now given to the sound as it goes into the
bands: the same line has no step above 714, and a held note is what it
was. Only a synthesiser's mouth is tuned to its notes; the strings'
keeps one level, and had no such step. Of the pieces shipped, rendered
whole before and after: `nebula-2`, whose lead sings « a », differs by
38 dB under itself, its lead alone going from five steps above a tenth
of full scale to none; the three of `solstice`, the four of
`blazing-rides` and `nebula-7`, whose strings have a vowel, differ by
the last bit of the arithmetic, 124 dB under or more; every other piece
is the same to the bit. Heard by the author the same day, the measured
line before and then after in one file, and found good. `nebula-2` has
not been heard on its own since the change.

What is left, by what each would open:

| Source | What it gives | What it opens |
| --- | --- | --- |
| Grains of something other than a sound's own last seconds: a recording, a render | textures whose matter is not played by the piece | what the cloud below cannot be made of |

Since 2026-12-02 a line may be given a recording from outside, under
*Electronic music with a beat*, and a cloud beside it is then made of
what the line plays of that recording. Grains of a recording that no
line plays are still what this row asks for.

- **A shimmer reverberation.** Built, heard once and corrected, not
  heard since: `shimmer`, a setting of the piece, sends the
  reverberation's tail back through it an octave higher. The first
  version let what climbed reach 9 kHz and go round again: by ear, a
  thin held note in the very top, loud to the point of hurting. What
  climbs now stops near 3 kHz. Measured on a dark lead, it brings three
  quarters more energy above 700 Hz for a fifth more in all, and two
  and a half times above 4 kHz where the first brought six and a half.
  Left: it is one amount for the whole
  piece, no curve moves it and no machine has its own share of it; the
  octave is made of grains of 85 ms, whose flutter may be heard on a
  pure held note.
- **Where a track sits.** Built, and heard once on its sketches
  (2026-11-29): `late`, a line for each track that drags, and `loose`,
  by which a note falls later still by chance, both in shares of a
  step. A piece without them renders as it did, to the bit, checked on
  twelve renders. Four sketches, `pieces/sketches/feel-*.txt`, sit one
  groove four ways. The loosest, `feel-loose`, was found very good:
  snare and bass late, every track a little loose and the hat the most.
  The others were not judged. Heard then on two shipped pieces against
  themselves, and kept in both: Shore's small rhythm sits as that
  sketch does, and the hand drum of Mirage is loose, no track late.
  Built since, and heard once on its sketches: `uneven`, by which a note is
  struck harder or softer than it is written, by chance, by up to a share of
  its strength; drawn apart from what is loose, so that a track made uneven
  falls where it fell, and a piece without it renders as it did, to the bit,
  checked on eighteen renders. Three sketches, `pieces/sketches/touch-*.txt`,
  on the keys of `fm-keys-tine`, where a harder strike is a brighter one:
  light, a hand, and too much on purpose. The middle one, `touch-hand`, was
  found good: a fifth for every track, a third for the hat and a tenth for the
  kick. The two others were not judged, and no shipped piece is uneven yet.
  Left: a note is never moved early; what is uneven leans on no beat more than
  another, as a player does on the first of a bar; a section cannot sit
  differently from another; the band of a groove keeps the engine's own
  lateness.
- **Pumping.** Built and found right by ear (2026-11-29): `pump` in `[sound drums]` brings the
  bass, the strings and the pad down under each kick, by up to 14 dB,
  and back in a sixth of a second. Built since, on 2026-12-01, under
  *Music that is dark and hard*: a synthesiser's own `pump`, the share
  of it that it takes. Left: the time it takes to come back is fixed
  and does not follow the tempo; the band of a groove is not pumped. A
  slow oscillator counted in steps brings a sequence or a lead down on
  every beat, a `rise` of its level: see *Electronic music with a beat*.
- **Drums.** A rhythm box, a recorded kit and a hand drum. Two
  variants of the box were built, `kit deep`, long and low, and `kit
  dry`. Heard under the same groove (2026-11-29), the plain box was
  preferred to both: it stays the default, and the two others stay as
  they are, set by measure, until a piece wants one. Two more, `kit
  hard` and `kit gated`, were built and heard on 2026-12-02, and both
  stay: see *Electronic music with a beat*.
- Gamelan and the other tuned percussion are tables to add to the module
  of the struck instruments.
- A written piece with no band has no tape to be heard through, and the
  flutter of a tape, faster than its wow, is not made.
- A vowel cannot be moved by a curve.
- Our held sounds, flute, strings, reed and pad, measured eight to
  fourteen decibels duller above 2 kHz than a recorded bank, with half
  its movement. The new sources were not measured against it again.
- **Folding back.** The oscillators are rounded so that their own
  harmonics do not fold back from above what the sample rate can carry.
  What is driven is not guarded: the drive of a synthesiser and of the
  drums, the wear of a groove's tape and the engine's last soft stage
  each bend the sound at the rate it is played at, and bending makes
  harmonics that may pass that limit and come back as tones that belong
  to no note. Not measured (2026-11-29): to be looked for on a high lead
  driven hard, at 48 kHz against 96, before anything is built for it.

- **A tuning.** Built, and heard once on its sketches (2026-11-29),
  where `pythagorean` was found very good; the two others were not
  judged. Cloister was put in it the same day, and is kept as it was in
  `sketches/cloister-equal.txt`, to be heard beside. Heard then
  on two more pieces against themselves: Shore was found good in it and
  keeps it; Nebula VII was preferred as it was, on the keyboard's steps,
  and stays there, though each of its four chords has a pure fifth in
  it: what the count of pure intervals promises is not what an ear
  takes. Mirage was heard in three and took `just`, the first piece to:
  it narrows the wide step of its scale, as that music is sung, and
  leaves the fifth of its D minor 22 cents narrow; it is kept as it was
  in `sketches/mirage-equal.txt`. `tuning`, a line of the piece,
  puts the twelve notes on ratios
  built on one note: `just`, `pythagorean`, `septimal`. Whatever makes
  its own sound follows it; a
  piece without the line renders as it did, to the bit, checked on
  eleven renders. Four sketches, `pieces/sketches/tuning-*.txt`, play
  one slow piece in each, with two chords far from the tonic so that the
  price is heard with the gain. For an ear to say: which of them, if
  any, a piece wants, and whether the narrow fifths far from the tonic
  are sour or only dark. Left: sampled instruments stay on the
  keyboard's steps; the tuning does not follow the chords, as a choir's
  does; no tuning written as ratios in the piece, which the gamelan
  below would want.

- **FM.** Built, and its keys heard once (2026-11-29): `wave fm`, a pure tone
  bent by another, with its `ratio`, its `index` and its `bark`; any
  synthesiser of a piece may be one, the pad for chords. A note struck harder
  is brighter, and the brightness falls as the filter closes. A piece without
  it renders as it did, to the bit, checked on fourteen renders. Measured:
  nothing folds back, a high note being bent less, down to a pure tone; in the
  sketch of the keys a chord loses five decibels and two fifths of its
  brightness in a second. Three sketches, `pieces/sketches/fm-*.txt`: keys,
  bells, and a pluck with a bass. The keys were found good by ear, and a tine
  asked for them. Built since, and found good by ear too: `tine`, a second
  tone struck with the note and bent fourteen times faster, as the electric
  pianos of the time had over their body; measured, it rings thirteen times
  above the note at the strike and is gone a second and a half on. The sketch
  `fm-keys-tine` is the keys with it, at 0.4 on the chords and 0.5 on the
  line. The bells and the pluck were heard after, and found good: all four
  sketches are kept, and no shipped piece has the wave yet. A piece is being
  written for it, under a working title (2026-11-29):
  `sketches/veranda.txt`, with what it is made of in
  `veranda-album.txt`. Its ground, keys, bass and a recorded kit, sat and
  struck as `feel-loose` and `touch-hand` are, was found good by ear. Of four
  melodies proposed over it, the sparest, « the sigh », was preferred; of
  three for its bridge, « the echo », the song said twice as fast, after « the
  answer » had first been taken. The others are gone. The piece as a whole was
  then heard and found good, with the order of its sections and the one where
  the round is all but taken away under the song at half its pace. It is still
  a sketch: it has a working title, and is not among the shipped pieces. Heard
  in it afterwards: long notes of the line that took a little strength back
  before their end, as if the key were pressed again. Found by measure, on one
  note of six seconds alone: such a note rings down to a pure tone, and a pure
  tone cancels and comes back against a copy of itself that moves, which the
  two oscillators of a detune, the chorus, the echo and above all the room
  each made. The line now has one oscillator, no chorus, and little of the
  echo and the room: it came back by up to 4 dB and comes back by half of one.
  Heard since, on headphones: the notes no longer come back, and the piece as
  a whole was found much better for it. A chord does not show it. What is not
  settled is the room itself, whose moving lengths do this to any pure tone
  that dies in it. Left: the tine's ratio and its dying are the engine's; no
  tone bends itself; the level of a held note falls only if its filter closes
  onto it; the band of a groove still plays the recording.

- **A table of shapes.** Built, and heard once on its sketches
  (2026-11-30), where the three tables were kept: `wave table`,
  one cycle read from a row of eight shapes that are kin, at a place,
  `scan`, that a curve or the slow oscillator moves, `lfo scan`. Any
  synthesiser of a piece may be one, the pad for chords: it is what was
  left of the weakness measured, held sounds too still, since the
  harmonics now move with no filter. Three tables, `table`: `formant`,
  a peak that climbs the harmonics; `drawbars`, an organ's stops pulled
  out one by one; `fold`, a pure tone folded over on itself. A piece
  without it renders as it did, to the bit, checked on twenty-two
  renders. Measured: every shape is as loud as a sawtooth, and the mix
  of two under it by less than a decibel; a high note is read from a
  copy with fewer harmonics and nothing folds back; a note that slides
  across the line between two copies does not jump. Three sketches,
  `pieces/sketches/table-*.txt`, the same chords and the same line on
  each table. Their line first came back by 3 to 8 dB by `check`, of
  the echo and the room, and was put in the still room: 0.4 to 1.6.
  Heard since in two pieces, each against itself as it was in one file
  at one level, and kept (2026-11-30): the pad of Halo on `formant`,
  where the slow oscillator and the curve that moved its filter now
  move the place, up to 0.6 and no further, the top of that table
  being brighter than the filter ever let through; and the pad of
  Distance on `drawbars`, still one oscillator a note. They are the
  only two shipped pieces with a pad. The chords of both albums are on
  the string machine, which has one shape and no table.

  Measured on those two, pad alone, against what they were: the levels
  are the same to 0.3 dB; the colour of a held chord of Halo travels
  1.3 octaves where it did 0.85, and of Distance 0.66 where it did
  0.5. In the whole of Distance nothing measures, its pad being 15 dB
  under the rest; and on the organ that pad lost 22 dB above 2 kHz.
  The slow oscillator turns without regard for the chords, so a chord
  was caught wherever the sweep happened to be. Built for that
  (2026-11-30): `travel`, a setting of a sound, by which each
  note carries the place as it opens and brings it back as it closes,
  over `rising` and `closing`. A piece without it renders as it did,
  to the bit, checked on twenty-four renders. Proposed as two sketches
  of each piece. In the first the pad had it: measured, a chord of Halo is brightest
  within its first second and falls from there, chord after chord,
  and travels 1.1 octaves; the pad of Distance, its filter at 4500 Hz,
  has 10 of its 22 dB back above 2 kHz. The second was the same with
  the line made one oscillator in the still room: by `check` its longest
  note comes back by 2.2 dB on loudspeakers and 1.4 on headphones in
  Halo, where it did by 7.3 and 10.6, and by 0.1 in Distance, where it
  did by 3.4 and 3.8. Heard, each piece as it was and then as each
  sketch in one file at one level, and the second kept for both: the
  two shipped pieces are put so, render as those sketches did, to the
  bit, and the sketches are gone.

  Left: the tables are the engine's, a piece cannot draw one nor take
  one from a recording; the place is one for all the oscillators of a
  note, and how hard a note is struck does not move it.

- **A cloud of grains.** Built, heard, corrected and heard again
  (2026-11-30): `cloud`, a setting of a synthesiser's sound,
  lays beside it its own last four seconds played back as grains,
  about eight at once, each leaning a little to one side, spread where
  the strings are. `grain` is how long one
  lasts, `scatter` how far back it may be taken from, `glitter` the
  share played an octave up, and `freeze` holds the memory, so that a
  chord goes on after its notes have ended. All five follow curves. A
  piece without it renders as it did, to the bit, checked on
  twenty-four renders; a cloud is run only while its sound asks for
  it, and which grain starts when is a seeded chance of its own.
  Measured: a full cloud is about as loud each side as a full chorus;
  one fed for two seconds is silent four seconds on, and held it is
  still there; the grains that glitter are at twice the pitch. The
  memory was first held by shares that summed to one, and a chord held
  little by little came out 7 dB under itself: the shares now keep
  its power, and it is held as loud whether at once or over seconds.
  Three sketches, `pieces/sketches/cloud-*.txt`: a haze beside a pad;
  a glitter above it; and a chord frozen under a line, where the cloud
  alone holds level for a minute, 4 dB under the pad it was taken
  from. For an ear to say: whether it is a haze or a smear, whether
  the glitter is sparks or a buzz, and whether a frozen chord is
  heard to go round every four seconds.

  The first version had four grains at once, each on a side of its
  own, of a sixth of a second in the sketches. By ear, in all three:
  an irritating vibration in two phases. Measured, the balance of the
  two sides wobbled three to twelve times a second by 1.4 to 1.6 dB
  where the pad alone does by 0.4, and by 3 dB once frozen; on a pure
  tone it stepped by 4 dB every fiftieth of a second. Grains of a held
  tone are that tone many times over, each at its own point in its
  cycle, and their sum rises and falls as one gives way to the next:
  few of them, far apart, made that a flutter from ear to ear. There
  are now eight at once, none far from the middle, a grain is a
  quarter of a second unless told and may last a second, and the
  sketches use half a second: the balance wobbles by 0.4 to 0.5 dB in
  the haze, as the pad alone, by 0.7 in the glitter and once frozen,
  and steps by 1.1 dB on a pure tone, which a test holds under 1.5.
  What is left of it is slow, under three times a second, where two
  oscillators a little apart already move a pad. Heard again on the
  three sketches: a small oscillation is left, no longer unpleasant.
  It is not put there: it is what grains of a held note do, and a
  longer `grain` slows it. Not said yet: which of the three is worth
  a piece.

  A piece made of it and of the table wave, under the working title
  Tidewater, `sketches/tidewater.txt`. A round of four chords
  in a just tuning on D, all four of them pure in it, on a pad whose
  place in its table travels; over the round's last bar the cloud's
  memory is held, and for the next eight the pad is silent and the
  line is said again over D minor as grains. Proposed as two grounds
  with no line and three lines over the first ground, and chosen by
  ear (2026-12-01): the ground with an organ on `drawbars`, a cloud
  that glitters and a pluck on `fold`, over the voice on `formant`;
  and the line that is a call and its rest, heard over the other
  ground. The two were put together and a close added; the five
  sketches are gone. Measured: `check` marks nothing, the line comes
  back by 0.4 dB; the cloud alone, brought up while it is held, is a
  decibel under the pad it replaces; a quarter of the bass is above
  90 Hz. Heard whole since (2026-12-02), the line over the ground that
  was chosen, the held chord and the close, and found good. It is
  kept as a sketch until it has a title of its own.

  Built since, and heard once on its sketches (2026-12-02): a line
  given an instrument,
  recorded or not, has a cloud of its own, made of what that
  instrument plays, set by the same five settings of its sound and
  following the same curves. Pieces that ask for none render as they
  did, to the bit, checked on twenty-six renders, two of them with
  the bank. Two sketches, `sketches/cloud-viola.txt` and
  `cloud-harp.txt`: a viola with a haze, then its last notes held
  alone; and a harp whose last chord is held as grains under a viola.
  Measured with the bank: the viola's cloud alone, brought up, is
  under a decibel from the viola it was taken from; the harp's holds
  level for half a minute. Met on the way and left: `sampled piano`
  on a line is all but silent with the general bank alone, thirty
  decibels under a harp or a celesta, cloud or no cloud, at the
  strength a line is usually struck; at a `strike` of 2 it sounds.
  Measured since (2026-12-02): with the detailed bank over the
  general one, as a piece is meant to be played, that line sounds, 5
  dB under the harp; and named `piano`, the engine's own, it sounds
  with a bank or without, 7 dB under the harp. So it is the general
  bank's piano that has nothing at soft strengths, and nothing of the
  engine's. The cause was found the same day and the piano is taken
  otherwise since: see *What goes in the second bank*. The two
  sketches were heard with the bank and found good.
  Not heard in a piece.

  Left: a cloud is made of its own sound and of nothing else; the
  strings, the drums and a generated part have none; grains are not
  played slower nor backwards, and how many sound at once cannot be
  set.

- **A piano from a table of its partials.** Built on 2026-11-30 as a
  trial, heard in a piece, and since 2026-12-02 the engine's own piano.
  `tools/piano-model` measures the piano of the detailed bank note by
  note, finds the laws under what it
  measured, some three thousand numbers, and writes them out as a
  table; `--piano` hands that table to `play` or `render`, and a part that
  asks for a sampled piano is then played from it by the engine itself,
  in place of the bank's: no feature, any sample rate, and none of the
  recording. The table of the sketch kept is shipped in `assets/piano`,
  with the credit of the piano it was measured on, and is the instrument
  a piece names `piano`: it stands in for a sampled piano where no bank
  has one, as the recorded electric piano did until then. No shipped
  piece asks for a piano, and every one renders as it did, to the bit.
  By ear, the sketch the table writes down is the one kept of those
  played from the laws, each heard after the one before it. On the
  workbench and on one phrase, the first of them were heard to hold
  beside the recording, to ring on as its notes do, and not to be too
  bright. In the engine, on two minutes of `sketches/piano.txt`, two of
  them were heard to hold beside the same piece on the bank's piano,
  the second on its two sides: the right side is the left's tones, each
  as much louder there and as far ahead in its swing as the recording
  has it. In the next, each string above the low ones says for itself
  how bright it is above its first partials: the one before held 5 dB
  too much between 4 and 8 kHz on those strings, against the recording.
  In the one after (2026-12-01), the strings from A4 up tell their
  first partials for themselves, strength by strength: in the one
  before, a note up there was 2 to 5 dB too soft at the medium
  strengths, and its high notes were heard to die a little too soon.
  It was heard on a run of high notes beside the recording, and on the
  upper hand of that piece after the bank's piano. Its last note, C8,
  was then heard to stay far from the recording, which up there is a
  thud more than a tone. In the one kept last (2026-12-01), each of
  those strings has its own blow, where the blow was one line along the
  keyboard: heard on the three highest notes of that run beside the
  recording. Measured, the engine plays the table note for note within
  0.1 dB of what the workbench works out from it once the blow is past,
  within 0.4 dB while it lasts, and 0.6 dB under the bank's piano in
  the middle of the moments of that piece. Against that piano each octave of the
  sound is within 5 dB: 4 to 5 over under 125 Hz, within 3 from there
  up. Its two sides share as little as the bank's, 1.5 dB under what
  they share for 0.9 there. Above a firm blow the bank keeps nothing,
  and the piano played that blow made louder: the recording has six
  layers more, and at the hardest a string's first partials start 7 dB
  louder than at the firm blow and its high ones 15 to 28. Three of
  those layers were measured, and each string now says, as a curve along
  its partials, what a step of strength above the firm blow adds, the
  blow with it. Heard on fifteen notes struck hard, after the recording
  and after the firm blow made louder, it is the one the author kept
  (2026-12-02). Measured on those notes it sits 5.8 dB from the
  recording, as the piano does at the medium strengths, where the firm
  blow sat 8.6 and 4.2 dB under it. Up to a firm blow the table is what
  it was, number for number, and the four pieces for a piano that were
  heard render the same files, to the byte; the first piano sketch,
  which strikes a little above it, is 0.2 dB louder. The bank's piano
  has no such forte: a piece struck hard now differs more with a bank
  and without. Its level was set again that day, by measure and not by
  ear: note for note, on eleven keys at four strengths, the bank's piano
  was 2.6 dB louder, which the piece the level was first set on had
  hidden, the table holding its long low notes longer. It is now 2 dB
  higher: the four pieces written for a piano are as loud from the table
  as from the bank, within 0.4 dB, where they were 1.6 to 2.3 under, and
  `sketches/piano.txt` is 2.2 dB louder from the table than from the
  bank. Every render of the piano is 2 dB louder for it and nothing else.
  A lofi band may play its keys on it: `instrument piano` in the
  `[lofi keys]` block, built on 2026-12-02. The band then plays the notes
  it played, at the same times, on the piano in place of the recorded
  electric piano; without the line it is the electric piano, and the
  fourteen pieces and sketches that have a band render as they did, to
  the bit. The piano's level beside the electric piano's, and how hard a
  note of the band strikes it, were set by measure on « Attic » and not
  by ear: struck in proportion to the band's strengths, its firm chords
  stood 8.5 dB above the piece where the electric piano's stand 5.4, so
  the strike is kept to the middle of the keyboard. Two sketches of
  « Attic » on the piano, `sketches/attic-keys-piano.txt` and `-plain`,
  with the chorus and without, were put to the author the same day
  beside the piece, which keeps its electric piano. No shipped piece has
  a band on the piano. The tape's wobble does not reach the piano, and
  it stays in equal temperament.
  The strings under A2 were then told above their first partials as
  those above them are: measured, their eighth to twenty-third partials
  started 4 to 10 dB too loud. Heard on eight low notes after the
  recording and after the piano as it was, the author found them better
  so and kept it (2026-12-02), and heard the lowest note, A0, stay
  different from the recording: measured, it holds 7 to 9 dB too little
  between 1250 and 2500 Hz. Each of those strings was then asked again
  what the recording holds, span by span, where the measure finds few
  of its high partials: that brings A0 to within 3 dB there. Heard after
  it on eight of the lowest notes, the author found it better and kept
  it (2026-12-02), and heard a vibration that does not belong as a note
  ends, one that sings a little. What was first written here of it,
  that a low note let go stops falling, was wrong: a measure taken at
  the cut end of a file. Measured again, partials dip and come back
  while a note is held that do not move in the recording, the fifth of
  A1 by 22 dB: a partial that falls in two stages is told as two tones,
  which a law for the whole piano set a fraction of a hertz apart, and
  apart they cancel as the first falls to the second. The two now sit
  apart only where a string was measured to beat. Heard on six notes
  held three seconds, after the recording and after the piano as it
  was, the author kept it (2026-12-02). It stills more than the
  recording in places: the sixth partial of A1 swings 10 dB there and 2
  here. And on the very low notes it was heard to die a little too
  soon: measured it is as loud as before all through a note, within
  0.3 dB, and nothing was changed for that. Every key changes for it.
  Left: a partial too faint to be kept at the firm blow is
  not brought in for a hard one, and a hard note falls as the firm one
  does; the sound of a key let go is not
  there; some of its notes fall and come back, as often as those of the
  recording do and not always the same ones; from G#5 to G6, measured,
  a note is still 3 to 5 dB under the recording between one second and
  two. Given three short pieces written for a piano alone and rendered
  on this one, a song in the middle of the keyboard, a chorale low down
  and a tune at the top (`sketches/piano-song.txt`, `piano-chorale.txt`,
  `piano-high.txt`), and the first bars of the song on the electric
  piano, on this one and on the bank's at one loudness, the author said
  that it holds (2026-12-02): which of those files were heard was not
  said. That is what made it the stand-in. Measured on those three, it
  is 1.6 to 2.3 dB under the bank's piano, and each octave of the sound
  is within 4 dB of it but for 5 dB more between 4 and 8 kHz in the
  song. As the stand-in it was not heard: by measure it is, to the bit,
  what the same table gives when it is handed over. A written line that
  asks for a sampled piano and names no stand-in still falls on its own
  synthesiser, as every line does: it says `or piano` to have this one.

- **A held note that comes back.** Heard (2026-11-29) on the line of
  Veranda and on those of the widow and the lion in Solstice: a long
  note takes a little strength back before its end, as if it were
  played again. Measured on one note alone, held eight seconds. Without
  a bank the lines of Solstice are two sawtooths 7 cents apart behind a
  dark filter, and they beat: the note rises and falls by more than 3
  dB about every second. The room, at 1.3, makes it move by nearly 2 dB
  by itself; the `swell` of those lines is not the cause. With the bank
  the recorded viola moves by one or two decibels, of its own vibrato
  and the room. Nothing misbehaves: two tones nearly alike cancel and
  return, and the detune is what gives a synthesiser its body. But
  under a dark filter or on a pure tone the whole note beats, where on
  a bright one each harmonic beats at its own pace and none is missed.

  Tried in the engine, and taken out: a setting that stood the two
  oscillators of a detune apart, one to a side. Measured, it ended the
  beating in plain stereo with no echo and no room, from 3.3 dB to 0.2,
  and changed nothing on headphones, 3.2 dB: a sound placed around the
  head reaches both ears, and both oscillators with it. The room mixes
  them again in either case. What ends it everywhere is in the sound:
  no detune on a line that is dark or pure, which then does not move at
  all, and a room kept low under it. Veranda's line was corrected so,
  and heard; Solstice is as it was.

  Built since, since the engine cannot prevent it: `check` finds it.
  For each line of a piece that holds a note of two seconds or more, it
  plays the longest alone with the piece's sounds, for loudspeakers and
  for headphones, and says by how many decibels the note falls and
  rises again. A note that dies or swells measures nothing; Veranda's
  line measures 0.3 dB. Run on the shipped pieces (2026-11-29), it
  marks eighteen lines in fifteen of them, above 2 dB: the six of
  Solstice, at 6 to 7; and lines of Nebula, III, V, VI, VII, VIII and
  the run, of Halo, Mirage, Swell, Distance and Shapes, up to 14 dB on
  the square of Nebula VI and the triangle of Nebula VII, the waves
  nearest a pure tone. No bass is marked. These pieces were approved by
  ear with that beating in them, and a measure does not undo it: a mark
  is something to listen for, and fails the command only when asked.
  For an ear to say, piece by piece, where it is the body of the line
  and where it is a note played twice.

  `check` played a line on a recorded instrument as what stands in for
  it, having no bank, so what it said of the lines of Solstice was said
  of their synthesisers. It takes one now (2026-12-02), `--soundfont`
  and `--piano` as the player and the renderer take them, and every
  render it makes is then made with it. Measured so, on the general
  bank: the widow's two lines come back by 1.7 dB where their
  synthesisers do by 0.8 to 1.5; the lion's two, whose first is a
  recorded horn, by 4.1 and 4.4, where theirs do by under 1, and are
  marked.

  Looked into (2026-12-03), on the lion's longest note, an E of five
  seconds, set alone as `check` sets it. It is the recording, and
  nothing the engine adds. With no room at all the note still comes
  back by 3.0 dB, of the 4.1; the room that holds still adds the
  rest. Its `echo`, its `swell` and its `vibrato` change nothing: a
  line played by an instrument takes no echo and no swell, the render
  is the same to the bit with them and without, and without the
  vibrato it measures the same. Held twelve seconds, dry, the horn
  takes two seconds to come to its level, wavering on the way, by 4
  dB on a C a sixth above, and from there it goes round: the same
  rise and fall of one to two decibels every three seconds or so, the
  loop of the recording and the player's breath in it. A C measures
  6.3 dB and a G above it 4.3, dry. So the mark is a recorded horn
  being one, which `check` cannot tell from a note played again, and
  no setting of the piece takes it away. The lion was found good by
  ear with the bank, and the mark undoes nothing. Not heard for this:
  whether an ear takes the loop's three seconds for the instrument or
  for a machine.

  The two columns, loudspeakers and headphones, say the same to a
  tenth of a decibel with a bank, on every line tried and on the eight
  ways that note was set. The two renders are not the same sound, so
  the tool does render both. But a line played by an instrument is
  not placed for headphones as its synthesiser is, which the notation
  says among its limits: the line itself is the same in both, and what
  differs around it does not change how far it falls and rises.
  Nothing is amiss in the tool. Why a synthesiser's line does measure
  differently on headphones was not looked into.

  The room, which the engine can do something about. Its lengths move,
  so that a long tail does not ring like metal, and what it gives back
  of a note drifts in and out of step with the note. Tried with its
  lengths held still: the longest note of the widow, eight seconds,
  came back by 4 to 6 dB through the room alone and comes back by less
  than one. Built (2026-11-30): a second room, whose lengths do not
  move, and `still`, a setting of a synthesiser's sound that says how
  much of its share of the room goes there. It was first a line for
  the whole piece, and was made each sound's so that a line can have
  it and the rest keep the room they had. A piece without it renders
  as it did, to the bit, checked on twenty-two renders, and the second
  room is not run until a sound asks for it.

  Proposed for Solstice, measured: three sketches of each of its three
  parts, `pieces/sketches/solstice-N-*`. With one
  oscillator to a line, `still`, the lion comes back by 1 to 1.6 dB
  where it did by 6; the widow still by 4 to 6, and the finale by 3 to
  6, of the room. With the room at 0.7 as well, `still-near`, the
  widow by 2.5 to 3.8. With the lines as deep as they were, in the
  still room, `still-room`: the lion under 1, the widow 1 to 1.5, the
  finale 1.3 to 2.7 on a note of eleven seconds. For an ear to say:
  which of them, and whether the tails of a still room ring. Left: the
  strings, the drums, the generated parts and the drone are not sent
  there.

  What is left in the finale, 2.7 dB on loudspeakers, was looked into
  and is not the engine's to take away. Tried and taken out: a second
  tape echo, so that the repeats of a still line came back through the
  still room. Measured, it changed nothing, 3.0 dB, and made the lion
  worse. The echo is itself the cause of about a decibel: each repeat,
  as it arrives, adds to the held note or takes from it. Without any
  echo the note still moves by 1.6 to 2 dB on loudspeakers, a room of
  seven seconds ringing up before it settles, and by under 1 on
  headphones; its vibrato changes nothing. On a note of eleven seconds
  sent that deep, two decibels is near what a room and an echo do by
  being there, and the mark `check` puts at 2 dB is not a fault there.
  Less echo on the lines was tried as well, at a quarter of what they
  had: half a decibel less on the widow and the finale, nothing on the
  lion, and lines that answer themselves less. The author kept the
  sketches `still-room` as they are, with their echo, and had the three
  shipped parts of Solstice put so (2026-11-30): one oscillator to each
  of their two lines, and those lines in the still room. The parts
  render as the sketches did, to the bit, and the sketches are gone;
  what the parts were is in the history. `check` now gives their lines
  0.1 to 1.5 dB, and 2.7 for the long note of the finale, where it gave
  6 to 7. Heard since (2026-11-30), on headphones: part one from where
  the widow sings, on its synthesisers and then with the bank, its
  lines on the recorded viola, and found good. The author then said of
  Solstice as a whole that it is much better than it was. Not heard
  side by side with the parts as they were.

What is left of granular is in the table above: other matter than a
sound's own.

## A guide to the effects of electronic music

Asked for on 2026-12-02. Nothing of it is written.

[`theory.md`](theory.md) gives the ideas the engine rests on. It does not
say what an effect is to the ear: whoever writes a piece knows that a
synthesiser has a `drive`, an echo and a share of the pump, and not which
of them makes the sound of a record they have in mind. The names are the
way in. One says « the pump of French house » or « a dub echo » long
before one says a setting.

Wanted, a document beside the theory, with an entry for each effect:

- **What it is and how it is known by ear**, in a few lines: what is done
  to the sound, and what one hears that tells it from its neighbours.
- **An example to play.** A short piece or a passage that has the effect
  and little else, heard without it and then with it in one file at one
  level, and the exact command that plays it. Where the engine cannot
  make the effect, the entry says so and names the entry of this roadmap
  that would open it: the guide is then also a list of what is missing,
  read from the side of the ear.
- **Who made it theirs.** The artists who made the effect a signature, or
  who brought it to everyone's ears, each with a record and, where it
  helps, the moment in it: the echo of dub, the drums shut by a gate in
  the 1980s, the pump of a compressor that follows the kick, the filter
  that opens over a loop, the voice tuned until it steps, the slice said
  again, the tape that wavers.
- **When to use it, and when not.** What the effect is good for and on
  which part, how much of it is enough, what it costs the rest of the
  piece, and what it does not go with: an echo that fills the gaps a
  melody needs, a pump under music that has no beat. Where the engine
  has the effect, the settings to start from, in the words of the
  notation.

Two things it must keep true. An example is a sound made by this engine,
and what it shows is only measured until the author has heard it: the
guide says which, as this file does. And a name, a record and a date are
checked against a source before they are written, never set down from
memory: an effect credited to the wrong record is worse than no credit.

Open questions: which effects come first, those the engine already has
or those the sketches under *Electronic music with a beat* ran into;
whether the examples are pieces of their own or passages of shipped
ones; and whether the guide is written in both languages, as the
notation is.

## Marking a moment while listening, to say what is wrong with it

The engine is judged by ear, and the ear's verdicts come back as a
sentence with no place in it: « some notes of the slide are held back »,
« a gap when the wind dies ». Whoever reads it, a person or an AI model,
has to guess where. The player should let the listener mark the moment
and say what is wrong there, and hand back something that can be pasted
as it is.

Built in the command-line player: `m` puts a marker without stopping the
music, with a note or one added after it, and each is written to a file of
notes with the time, the section and the bar.

The desktop player now has Mark and m without a pause, and Shift+M to
mark, pause and focus a comment. Local notes retain precise piece frames,
section and bar where available, seed, sample rate, placement, volume and
engine, score and album fingerprints. Copy includes the comment, context
and an excerpt command; Replay explicitly starts five seconds earlier,
bounded by the beginning. Notes stay separate from scores; failed writes
retain comments in memory with independent warnings across scores. Retry
save handles recoverable writes; Save recovery writes only unsaved changes
to a separate file when protected notes need recovery. Clipboard copying
alone never authorizes closing. Normal window close awaits accepted saves;
read warnings without edits do not block it. Window recovery also covers
edits the worker could not accept. A failed retry leaves an unchanged backup
credited. A project-owned macOS delegate routes Menu Quit, Command-Q and
Dock Quit through the same note-safety decision. Failed saving keeps the
window open with Cancel Quit, retry and recovery; cancellation returns to
editing. Already saved or backed-up notes permit the original native
request, preserving clean system exits. Only unsafe attempts are cancelled
so normal events keep running before a fresh, approved termination.
Native AppKit checks covered these routes, including the Quit Application
Apple event at the player-side Dock boundary, without operating the Dock
menu or attempting logout. The native cases also covered pending saves,
repeated Quit, cancelled recovery, protected ledgers and worker disconnect.

Changed versions warn without moving old markers. Reviewed native checks
covered capture, notes, separate scores, copied excerpt commands, an
engine-only version warning and early and late replay with positive and
zero volume. Separate baseline and current callback recordings were
identical to the bit. An event-only comparison found one startup Xrun in
the baseline, before marking, and none in three current launches; it does
not establish the cause or identify the earlier aggregate diagnostic.
The author listened to the retained native marker journey and reported no
unwanted click or interruption. This is a verdict on the callback
recording, not in-room output or physical device-loss recovery.

A copy can be pasted whole into a shell, which runs every line it is
given: each line that is only there to be read is written `: 'text'`,
which runs without doing anything, and the command comes last. Between
those quotes a control character becomes a space, and a quote, a
backslash or an exclamation mark a character that looks like it, since
shells do not read them alike. The path of the score stays exact, between
single or double quotes, and a path that neither can hold unchanged gets
no command: that is every path on Windows.

Before this, a title, a section name or a comment was run as a line of
its own: a marker whose fields held `$(touch x)` and the like, pasted
into zsh 5.9, bash 3.2 and bash 5.3, left those files behind. The same
marker copied now left nothing but the folder the command makes, with and
without bracketed paste, in a UTF-8 locale. In tcsh 6.21, a section named
`!!` brought back the line before it and had a title run, until the
exclamation mark was taken out; tcsh cannot run the command. A script
made these pastes on a pseudo-terminal; none was made by hand in a
terminal window. A unit test gives the same marker to `sh`. For fish and
PowerShell the lines follow the quoting rules of their documentation;
neither was run. Nothing was run on Windows, and nothing is claimed for
`cmd.exe`, which has no quotes of this kind. One case is known not to
hold: bash 3.2 started without a UTF-8 locale takes accented letters for
editing keys, and a title made of them still had a line run. No mark that
can be read prevents that.

The rest of this list remains exploratory: the key for « good here »,
what is sounding, output hardware identity, automatic excerpts and grouped
clipboard copies.

- **A key marks the moment** without stopping the music, and opens a line
  to type the comment on. A second key marks « good here », so that what
  must not be touched is known too.
- **The mark holds what the listener cannot say**: the piece, the seed,
  the time, the section and the bar, the tracks and parts sounding and
  their levels, the key, headphones or loudspeakers, whether a playlist
  was fading, and the commit of the engine, since the same time is not
  the same sound after a change.
- **It aims a few seconds before the key**: one reacts after hearing.
- **An excerpt** of ten to fifteen seconds around it is written beside
  it, to be measured; its path is in the mark.
- **The mark is plain text that stands alone**, and is copied to the
  clipboard when the comment is entered. Several marks of one listening
  are copied together, in order. Each ends with the command that plays
  that passage again exactly:

  ```text
  Nebula, seed 1, 1:42 — section « theme », bar 5
  Sounding: lead (slide to a5), sequence, strings, bass
  Output: headphones, binaural
  Comment: the note the slide arrives on is held back
  Replay: play --piece pieces/nebula-1.txt --seed 1 --from 1:35
  ```

It asks two things of the engine. To say at any moment what is sounding:
`Playhead::sounding` does for written tracks, and the loops and the band
have nothing like it. And to start at a given time: built, as `--from`
of the player and of the renderer. A marker made while a piece is heard
in its own order now ends with the `--from` that plays the passage
again, from five seconds before it; one made after a move to a section,
or while staying in one, has no time that would find it again.

The desktop player keeps its own local notes and offers the same excerpt
workflow. It does not edit scores or automatically export audio.

## Asking a piece what it plays, in place of a debugger

Found on 2026-12-02, by going over from memory what other tools for
writing music as text give their users to find a fault. Nothing below is
built, and none of it was checked against those tools as they are today.

Almost none of them has a debugger that stops on a line: sound cannot be
paused and looked at. What they give instead is of four kinds. The notes
a piece will play between two times, listed without playing it, which is
possible wherever the music is a pure function of time. A trace of each
note as it starts, written while the music plays. The text itself shown
with what is sounding marked in it. And the sound drawn: a wave, a
spectrum, the notes as bars along time.

Some of it is here already, under other names. `check` reads a piece and
says where to listen. `play` says as it starts what plays each part, and
`--from`, `--solo` and `--mute` reach one passage or one sound. A marker
holds the time, the section and the bar. And the output is a pure
function of the seed, so any moment of a piece can be asked for again and
found the same.

Wanted, if finding a fault by these means proves too slow:

- **The notes between two times, as text.** A command that lists what a
  piece starts from one time to another, track by track, with the bar,
  the pitch, the length and the level, for a given seed, without
  rendering. It is what a verdict such as « a note comes in too early »
  is read against, by a person or by an AI model.
- **The same for what is not written.** The loops and the band decide
  their notes as they go, and nothing says which: the entry on marking a
  moment already asks them for what `Playhead::sounding` gives written
  tracks. A list of their notes is the same question asked ahead of
  time.
- **A trace while playing**, as an option of the player: each note
  written as it starts, so that what was heard is found on a line.

Left aside: stopping on a line and stepping through, which has no
meaning for sound, and the drawings, which belong to the editor if they
belong anywhere.

Open questions: whether the list is a word of `check` or a tool of its
own; whether it can be had without rendering for the generated parts, or
only by running the composing side with no sound; and whether a trace can
be written from the player without breaking the rule that rendering never
allocates, locks or blocks.

## A tool that is installed, and a crate that can leave

Found on 2026-11-29, by reading the crate against what a tool for making
records is asked for.

The command-line player, the renderer and the three tools beside them
are examples of the crate: each is run through `cargo`, from a checkout,
by someone who builds Rust. The separate desktop player now has a macOS
source-build installer; it is not a prebuilt distribution of these tools.
The crate itself lives on a branch of its own, more than a hundred commits
from the main one and never merged into it, so nothing
of it is in a release. And it carries the licence of the workspace it
grew in.

Wanted:

- **One command, installed.** The player, the renderer, `check`,
  `analyze` and `bank` as the words of one program, which a musician
  installs without building anything.
- **The branch brought into the main one**, with its tests run as the
  last entry asks. Until then every other change to the repository moves
  away from it.
- **A crate that can leave, under Apache 2.0.** It depends on nothing of
  Traceline, which was kept so on purpose. What is left to settle is
  what travels with it: the recorded electric piano is under CC BY 4.0
  and asks for a credit wherever credits are shown, the drum kit is CC0,
  and the texts of the licences a bank must carry are not yet joined, as
  the entry on the bank says.

## A piece that sounds tomorrow as it does today

Found on 2026-11-29, the same way.

Nothing tells a piece that was found right by ear from what the engine
now plays under its name. The engine changes under many pieces at once:
the two repairs of the reverberation altered every shipped piece, the
rule that shares a part's level among its loops every piece that has
loops, and each is noted above as « measured, not yet heard ». The rule
that has a loop read the chords ahead changed notes in Solstice, Nebula
III and Mirage, and was heard in each. It changed Shore as well, past
the two minutes it was read over: that was found a day later, when the
music was rendered again to be published, and is not heard. The tests
say that the engine does what it is meant to. None says that Nebula is
still the Nebula that was approved.

A render is a pure function of the piece, the seed and the engine, so a
change of sound can be seen without an ear, though not judged.

The optional [sound comparison recipe](../../../tools/sound-compare/README.md)
now does this for the first three minutes of Nebula VII, Shore and
Foundry. It records both revisions and score inputs, compares samples
exactly on one setup and makes matched excerpts for the strongest
measured difference. A separate listening file starts with no verdict.
The report is not a CI check and does not change how anything plays.

The same tool has a quick offline mode for changes meant to preserve
sound. It compares 15 seconds of Morning window with its companion,
generated ambient and Market arcade. This is a measurement, not a
listening verdict or coverage of the shipped catalog.

Still wanted:

- **Extend the trace to each shipped piece**, so a change to the engine
  can say which pieces moved, and by how much, before the change is
  kept. Whoever makes it then says whether it was meant.
- **What was heard and what was only measured, in one place.** The
  verdicts of an ear are scattered through this file. A piece should
  carry which state of it was approved, so that « measured, not yet
  heard » is a list to listen through and not a phrase to search for.

Open questions: whether the trace is exact, which any change of
arithmetic breaks, or a measure by band and by section, which says how
far a piece moved; and whether a piece should name the engine it was
written for, as its `format` line names its notation, so that an old
piece can be told from one written since.

## Tests that run without being asked

The crate has about two hundred tests and none is run by the repository's
continuous integration: wiring them was put off on purpose while the crate
took shape. They run when someone runs them.

It has cost once already. A piece gained three sections and the test that
reads every shipped piece still expected five; only the piece's own test
had been run before the change was pushed, and the branch carried a
failing test until another session noticed.

Wanted: the crate's tests, with and without its features, and its lints,
run on every change. To be decided with it: whether the tests that render
several minutes of sound, which take a minute between them, run every
time or only before a release.
