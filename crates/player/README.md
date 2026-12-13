# Traceline Score player

An old-school desktop window for playing local Traceline Score files.
The charcoal panel, green display and square controls have no animation or
flicker. This is a player, not a score editor.

## Score filenames

The macOS app declares `.tlscore` as a Traceline Score and registers as a
viewer. In Finder, open one `.tlscore` with the app even if it is not
running. The score is ready for **Play**; opening it never starts sound.
A score whose notation expands beyond the Finder parsing limit shows a
line-numbered error without replacing the open score. The installer does
not set a default app or register `.tlambient` or `.txt`. Other desktop
platforms have no file association.

Save new scores as `.tlscore` in your text editor. Scores are plain UTF-8
text with the `format 1` notation. **Open…**
accepts `.tlscore`, `.tlambient`, score `.txt` and other suffixes without a
filter. Keep existing names: renaming or moving a score separates it from
its saved listening notes. The player does not create, copy or save scores.
**Save recovery…** saves listening notes, not music, as `.txt`. Playlists,
companion albums, styles and bank recipes also stay `.txt`.

To edit a score, use your text editor's **Open** or **Open With**. The
player keeps the original path and reads the open score again each time
it is saved, as described under *Working on a score*.

## Install on macOS

From the project root, run:

```sh
crates/player/install-macos.sh
```

This builds a release application and installs it as
`~/Applications/Traceline Ambient.app`, keeping the old filename so a
reinstall replaces the existing app. Open it in Finder, or from any
folder with:

```sh
open "$HOME/Applications/Traceline Ambient.app"
```

The app embeds its sounds and needs neither the source folder nor Rust
once installed. Scores remain separate: keep the scores you want to open,
including their album files where applicable. No SoundFont bank is needed.

The command requires Xcode and an installed Rust 1.100.0 through rustup.
It does not install or update either. To use another installed Rust 1.100
or later, prefix it with `RUSTUP_TOOLCHAIN=stable` (or a toolchain name).
It compiles shaders at launch, so Xcode's optional Metal Toolchain
component is not required. The first release build can take several
minutes. Build output stays in `target/player-install/`.

Run the command again to rebuild and replace this app; quit it first.
An unsuccessful build leaves the installed app untouched. The command
refuses to replace an unrelated application or a symbolic link at that
name. It uses no sudo, adds no dependencies and installs nothing
system-wide. To uninstall, move this app to the Trash. This is a local
build, not a signed and notarized distribution for other Macs.

The macOS build also compiles the project's small AppKit Quit delegate
with Xcode's clang. It defers application termination through the same
note-safety decision as window close and forwards other delegate messages
to GPUI. No GPUI source or system delegate outside this app is changed.

## Run from source

The app needs Rust 1.100 or later. The engine still needs only Rust 1.91;
its default dependencies have not changed. GPUI and its platform crates
come from one pinned upstream revision in `Cargo.toml`. They are a large
first build. The workspace's default member remains the engine.

The workspace selects the installed `stable` toolchain. If that is older
than Rust 1.100, install a current toolchain or select an already installed
one explicitly, for example `cargo +1.100.0 run -p traceline-player`.

On macOS, install Xcode and its Metal Toolchain component for the default
build. If shader compilation reports that the component is missing, it
can be installed with `xcodebuild -downloadComponent MetalToolchain`.
Alternatively, compile the shaders at launch without that component:

```sh
cargo +1.100.0 run -p traceline-player --locked \
  --features gpui_platform/runtime_shaders
```

Use an installed Rust 1.100 or later in place of `+1.100.0`. The native
Mac prototype check used this runtime-shader debug build. The installer
also builds with runtime shaders; its release bundle has been launched
outside the source folder on macOS. The default precompiled-shader build
has not been checked there.

On Debian or Ubuntu, install the native build dependencies first:

```sh
sudo apt install build-essential pkg-config libasound2-dev \
  libfontconfig1-dev libwayland-dev libxkbcommon-dev libxkbcommon-x11-dev
```

Linux also needs a working Vulkan driver and a desktop file chooser portal
(for example, `xdg-desktop-portal` and `xdg-desktop-portal-gtk`). The portal
must be running in the same desktop session. The app reports a failed
picker without changing the loaded score.

From the project root:

```sh
cargo run -p traceline-player
```

A score named after `--` is opened as **Open…** would open it, and not
played:

```sh
python3 tools/score-pack.py
cargo run -p traceline-player -- target/ambient/score-pack/sketches/landing.txt
```

1. Choose **Open…** and select a text score, for example
   `target/ambient/score-pack/pieces/nebula-7.txt`. Opening never starts playback.
2. Choose **Play** to start at the beginning on the default sound output.
   The engine's built-in sounds need no SoundFont bank.
3. Click or drag the segmented **Volume** control. It starts at 50% and
   changes in 5% steps; the engine smooths changes.
4. Choose **Mark** or press **m** while playing to capture the current
   moment without pausing or moving focus. Press **Shift+M** to mark,
   pause and type a comment immediately.
5. Choose **Note** beside a marker to edit its comment. The letter **m**
   stays text there. Enter, Tab or Escape finishes editing; comments save
   as you type. **Play** resumes a paused stream without restarting it.
6. Choose **Copy** to copy the marker, comment, context and a command for
   a 15-second excerpt in a fresh folder under `target/ambient`. The command
   uses a POSIX shell, and the whole copy can be pasted into one: only the
   command acts. **Replay** explicitly starts five seconds before that
   marker, bounded by the beginning. It uses the current Volume.
7. Choose **Stop** to fade out. **Play** then starts from the beginning.

The window sets Volume before the first sample, for both Play and Replay. At 0%
playback starts silent, including a mute requested between device startup and
its first callback. Paused playback resumes from silence toward the current
Volume, without moving the piece position. Later volume changes still glide.
Replay prepares the engine on the playback worker, not in the window or audio
callback; the display says **Preparing replay…** until it is ready.

Opening a valid replacement fades out the old score and leaves the new
one ready. A cancelled picker, unreadable file or parser error leaves the
old score and any playback intact. Parser errors retain their line
numbers. A device error leaves the score loaded so Play can try again.
File reading, parsing, device startup and the stop fade run on a worker,
not the window thread or the audio callback. The display follows audio
frames, not a window timer. A generated score has no section to show.

## Working on a score

The player is not an editor, and it is made to sit beside one. Three
things serve whoever changes a score and listens to what the change did,
and a fourth says where to listen.

**A saved score is read again.** The player looks at the open score and
the album it names ten times a second. A saved version takes the place of
the one playing without a break in the sound, and the piece keeps its
place; the display counts the versions read. A text that is wrong shows
the parser's error with its line, and the last version that could be read
goes on playing. A change to the parts, the drone or the key cannot be
taken while the piece plays, since loops are cast once: the message says
so, and the saved version is taken at the next Stop. Markers made before a
save show the version warning, as they do for any changed source.

**Loop** has one switch per section. Choosing one goes to that section,
on its next step, and stays in it; choosing it again lets the piece move
on at the end of the pass. Chosen before Play, the piece starts there.
Replay goes to a time and lets go of the loop. A generated score has no
section and no Loop row.

**Heard** has one switch per sound the score gives something to play:
the machines it writes for, the generated parts by their names, `drone`,
the players of a lofi band (`keys`, `bass`, `drums`) and `place`. A switch takes its sound out of what is heard or
brings it back. **Solo**, at the head of the row, is for hearing one
track quickly: while it is on, a sound asked for is heard alone, another
takes its place, and turning Solo off brings everything back in one
click. **Shift+click**, or **Shift+Enter** on the focused switch, does
the same for one sound without Solo, and asked again brings everything
back. The names are the engine's, the same as the command-line player's
`solo`; the three drums go together, and so do a bass or drums the
score writes and those of its band. A track added to the text gets its switch at the next save.
Opening another score starts from everything heard and no loop, and
leaves Solo as it was.

**Where to listen** is in the display, under the title, and is read again
with each saved version. It is what `check` reads in the harmony of what
is written, for which nothing is rendered: a chord that starts over a bass
note it does not have, with its section and bar, and a note that a take of
a line played `varied` adds a semitone from a note another track plays
with it for four steps or more. Where chords start over a bass and each
has its note, it says so and how many were looked at. A score that writes
neither says nothing. These are places to listen and not faults: a bass
under a chord that lacks it is also how another chord is written. What
`check` measures by rendering, the level and a held note that comes back,
is not shown.

Use **Tab** or **Shift+Tab** to move the outlined focus between Open,
Play, Stop, Mark, Volume, the Loop and Heard switches and each marker's
Note, Copy and Replay buttons;
**Enter** or **Space** activates the focused button.
At Volume, **Left/Down** and **Right/Up** adjust it; **Home/End** choose 0%
and 100%. **Ctrl+O** (or **Cmd+O**) opens a score.

Markers appear chronologically under the controls. They retain the piece's
unrounded audio-frame position, section and bar where available, seed,
sample rate, stereo placement, Volume and fingerprints of the engine,
score and companion album. Changing a source version shows a warning
without moving old markers. Replay uses the loaded score, so a changed
version does not promise the old sound. Neither opening a score nor
selecting a comment starts playback.

A copied marker is made to be pasted whole, into a message or into a
shell, and a shell runs every line it is given. The title and the section
names come from the score, which may be someone else's. So each line that
is only there to be read is written `: 'text'`, which a shell runs without
doing anything, and the command comes last:

```text
: 'Nebula VII'
: '01:42.250 · theme · bar 5'
: 'm: the slideʼs last note is held back'
: 'frames=4908000 rate=48000 seed=1 placement=stereo volume=35%'
: 'engine=…'
: 'sources=…'

mkdir -p target/ambient && … --piece '/scores/nebula-7.txt' …
```

These lines are read and never used, so they are not the text to the
letter. Shells do not agree on how a quote is written between quotes, nor
on what a backslash does there; PowerShell takes the curled single quotes
for straight ones, and csh puts an earlier line in place of `!!` even
between quotes. So a quote becomes `ʼ`, a backslash `∖` and an
exclamation mark `ǃ`, which mean nothing to any of them. A control
character becomes a space, because a terminal acts on it as it is pasted,
before the shell reads any quote.

The path of the score has to stay exact. It is written between single
quotes, or between double quotes when it holds a single one. A path that
neither can hold unchanged gets a line that says so in place of the
command: one that holds a control character, an exclamation mark or a
backslash, and so every path on Windows, where `cmd.exe` knows none of
these quotes. A marker without a comment has an empty line there. **Copy
unsaved** and **Save recovery…** write each marker the same way.

Pasting was checked in zsh, bash and tcsh; only the first two can run the
command, which needs a POSIX shell. For fish and PowerShell the lines
follow the quoting rules their documentation gives, and neither was run.
Nothing is claimed for `cmd.exe`, which has no quotes of this kind. One
case is known not to hold: an old bash started without a UTF-8 locale,
seen with bash 3.2, takes accented letters for editing keys, so no text
with accents can be pasted safely there, a marker included.

Notes stay local, separate from score files, in the original data folder
(`~/Library/Application Support/Traceline Ambient` on macOS,
`$XDG_DATA_HOME/traceline-ambient` or `~/.local/share/traceline-ambient` on
Linux, `%LOCALAPPDATA%/Traceline Ambient` on Windows). The opened score filename
and its containing folder separate notes, including links with different
companion albums. A write error leaves the comment in memory. Warnings remain
visible even after opening another score. **Retry save** retries only unsaved
notes whose files can safely be replaced. Otherwise, **Copy unsaved** copies
only changed notes, but the clipboard is not a saved backup. **Save recovery…**
writes those changes and their context to a new file you choose, without
replacing an existing file. Restore or merge the protected notes file before
reopening. Closing the window waits for accepted saves. If any fail, retry or
save a recovery file before closing again. A failed retry keeps an existing
recovery credited until its notes change. If the worker stops before
accepting an edit, the window retains its full context and can save the
recovery file without the worker. Read warnings alone do not block close
or offer an empty copy. On macOS, Menu Quit, Command-Q and Dock Quit use
the same safety decision. Failed saving leaves the window open with
**Cancel Quit**, **Retry save** when possible and **Save recovery…**.
Cancel Quit returns to editing without stopping the worker. Successful
saving or recovery of the current notes completes the pending Quit; a
newer edit requires a new save or recovery. When the current notes are
already saved or backed up, the original native request proceeds, including
logout, restart and shutdown. Only unsafe requests are cancelled to keep
normal events running, then retried after approval. Native checks exercised
Menu Quit, Command-Q, window close and the standard Quit Application Apple
event. That incoming event covers the player-side Dock route; no literal
Dock menu gesture was tested.
Force Quit, process kills and power loss cannot run this protection.
Unreadable or externally changed files are never silently overwritten. The
`TRACELINE_PLAYER_DATA` environment variable selects an isolated data folder for
checks or recovery. Nothing is uploaded automatically.

This prototype does not edit scores, play playlists, show a timeline or
export audio automatically. The macOS install command
above packages the player separately.
Running the unbundled app on macOS can leave
`traceline-player.plist` in `~/Library/Preferences`; the app does not save
scores there. The system title bar follows the Mac's appearance, so it
can stay light above the charcoal panel.

Native Linux and macOS prototype journeys have been checked. The Mac
check opened Nebula VII without autoplay, played, stopped, restarted,
changed volume by click, key and drag, kept playing after an invalid
file, and closed cleanly. Events were posted inside the app; selecting a
file by hand in the system dialog and its appearance were not checked.
The later marker journey covered Mac resizing and recovery from an
injected output-open failure. Physical device-loss recovery and hand
selection in the system picker remain unchecked. The listening result is
recorded below. Windows is unverified. A source backend is not a tested
port.

## Check

```sh
cargo test -p traceline-player
cargo clippy -p traceline-player --all-targets --no-deps -- -D warnings
```

The unit tests use shipped scores. They check that a saved score is read
again, that a wrong one keeps the last good version with the parser's
line, that a loop on a section a save removed is let go, and that the
choice of sounds survives a save, and that the harmony reading follows the
saved text. They check failed-open preservation,
replacement without autoplay, elapsed-time formatting, precise marker
context, local note retention, score separation, album changes, copied
context and recovery after write failure. They also preserve an unreadable
notes file rather than silently replacing it. On Unix, they give `sh` a
copied marker whose title, section and comment hold shell syntax and
control characters, and check that only its command ran, with the path
it was given.
The ignored playback probe requires a usable default output:

```sh
cargo test -p traceline-player real_output_ -- --ignored --nocapture
```

For a native window check, open Nebula VII, play, cancel the picker, open
an invalid score, adjust volume, resize the window, stop and play again.
Check that errors do not replace the playing score, elapsed time and
section follow the music, and focus and error text remain readable at the
minimum window size. Check the unavailable-output error and retry after
restoring the output. Close the window while playing to check shutdown.

For the working journey, start the player on a copy of a written score,
play, and choose a section under Loop: check that the section comes round
and that choosing it again lets the piece move on. Take a sound out and
bring it back, then leave one alone with Shift+click. Change a note in a
text editor and save: the change should be heard without a break, and the
count of versions read should rise. Save a wrong line: the error names its
line and the music goes on. The Loop and Heard switches were checked on
macOS by clicks posted to a debug build with a score loaded and nothing
playing: the switches showed the choice and kept it. The same build was
seen to show a bass off its chord in a small score, and to say the bass
was on its chords once a corrected text was saved. Nothing was heard in
those two checks. The author then tried the journey on Landing and on
Lantern and found it good, and on 2026-12-02 tried the Solo switch on
Lantern and found it good too.

For callback readings during the same journey:

```sh
TRACELINE_PLAYER_DIAGNOSTICS=1 cargo run -p traceline-player
```

Readings on standard error give callback count, callbacks over budget,
device glitch count and worst callback load. Compare an idle window with
resizing and volume changes. These readings do not establish that the
sound is right: listen for interruptions too. An isolated null output can
check timing and controls but proves nothing about physical speakers.

For the marker journey, play Nebula VII and press m without interrupting
playback. Press Shift+M and type a comment containing m, including an
accented character or pasted text. Check that no extra marker appears,
then resume explicitly. Edit, copy, close and reopen; check that comments
survive and that Chapel has separate notes. Paste a copy whole into a
terminal: only the excerpt command should run. Change a copy of the companion
album and reopen it: old times stay put with a version warning. In an
isolated data folder, deny writes and verify that the comment stays
visible with Retry save, including after opening another score. Restore
writes and retry before quitting. Immediately Copy and reopen Note after
editing: both must use the latest text. Close with work still queued and
check the reopened notes. With a damaged or externally changed notes file,
check changed notes in Copy unsaved and save a recovery file instead of a
dead retry. Replace the clipboard, close, and verify that the recovery file
still exists. Opening damaged notes without editing must not block close.
Exercise window close separately from Menu Quit, Command-Q and the incoming
Quit Application Apple event on macOS. The last checks the player-side Dock
Quit route without operating the Dock menu. With failed saves, cancel Quit
and continue typing; then retry Quit and complete saving or recovery.
Verify the note after process exit.
Repeat Quit and close requests while saving is pending. A native delegate
probe should permit the original clean request without queuing a deferred
Quit. Leave the app running after that query, then edit and query again:
the earlier clean permission must not survive. No system logout or restart
is needed for this check. Native AppKit journeys and real-file cases
covered these checks, with controlled chooser responses and worker
scheduling faults. The portable gate tests alone are not AppKit proof.

Replay one marker before five seconds and one after: check the clamped start and
the piece-relative clock after replay. At 0%, check both the ordinary start and
replay for silence from the first sample, recording output from the first
callback rather than only checking displayed Volume. Request mute during
preparation and between the gain handoff and first callback too. Pause at a
positive Volume, choose 0%, and verify that resuming emits no old-gain tail.
Check the prepared replay frame exactly, and verify that paused position stays
fixed over several buffers. With Volume low, listen for interruptions while
marking, typing, copying and resizing. A null-output probe exercises production
controls but is not listening proof. The reviewed native marker journey
covered these controls and the muted first buffers. The author heard no
unwanted click or interruption in its retained callback recording. This was
not an in-room recording or a physical device-loss check.
