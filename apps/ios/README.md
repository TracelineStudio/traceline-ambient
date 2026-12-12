# iPhone player prototype

The iOS 17 and later prototype plays the shipped scores from
`crates/ambient/pieces/` with the same Rust engine as the desktop player.
It opens stopped on Attic. The library lists Nebula and Solstice under
Albums, and Blazing Rides, Four hours and both Infinitary piano loops
under Pieces. Four hours and the two piano loops each play from their
own score, not a bundled recording. The fixed loop repeats eight bars;
the generative loop repeats a 16-bar arrangement with changing chords.
Both piano loops play until stopped.
Open a whole work to see its parts in order, then tap Play to begin at
part one. Opening a different whole work does not start it. Tap an
individual score in the library or a work's detail to play it alone.
When switching, the old selection fades out first and the latest tap
wins if the output is still usable. A tap resumes a paused solo score
and leaves a playing solo score alone.
Going back leaves playback alone. Pause holds the position and Stop
clears it. A whole work crossfades into its next part and returns to
Stopped at 0:00 after the final fade, ready to play from part one again.

The library labels an album independently of what it plays. Each whole
work uses its authored playlist, including Blazing Rides, which is not
an album. An `album` line in a score only reads shared notation. Shared
notation and sketches are not listed as scores; sketches are not bundled.

Open one `.tlscore` from Files, or tap **Open…** in the player to choose
`.tlscore`, `.tlambient` or a score `.txt`. Only `.tlscore` is registered
as a document type. An opened score appears stopped; tap **Play** to start
it. A cancelled picker or unreadable score leaves playback alone. A file
that needs shared notation names its companion in the error; choose a
self-contained score instead. External scores may be up to 1 MiB
(1,048,576 bytes). An oversized score shows an error without replacing
playback. A score can also exceed the parsing limit when motifs, copied
sections, takes or repeats expand it, even below 1 MiB. The error names
where to simplify it. The player reads the granted file in place and
keeps the parsed score in memory, not in the bundled list or a library.

Open **Settings** from the toolbar, then tap **Sample credits** to see
the sources and licences for the built-in sounds. The player does not
open external playlists or ZIP albums and has no network account or
external sound bank. Scores asking for sampled instruments use the engine's
built-in stand-ins, not the sound of the published recordings.

## Build on an Apple silicon Mac

Install Xcode with an iOS Simulator runtime, the repository's Rust toolchain,
and XcodeGen. From the repository root:

```sh
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
apps/ios/build.sh
open apps/ios/TracelineAmbient.xcodeproj
```

The script makes an XCFramework with separate arm64 iPhone and Simulator
static libraries, the C header and a Clang module map. It generates the
project and credit text from tracked sources. When a score ships, add its
filename stem and title to `Player/Score.swift`. The build preserves the
`pieces/` and `playlists/` directories in the bundle so the Rust parser
can resolve the original relative paths. Run `apps/ios/build.sh` again
when catalog resources change; building in Xcode alone uses the staged
copies. Both layers target iOS 17.0.
Open the `TracelineAmbient` scheme on an iPhone Simulator. The project is
unsigned and does not change an Apple account. To link device code without
installing it, run:

```sh
xcodebuild -project apps/ios/TracelineAmbient.xcodeproj \
  -scheme TracelineAmbient -destination 'generic/platform=iOS' \
  -configuration Release -derivedDataPath target/ios-device \
  build CODE_SIGNING_ALLOWED=NO
```

Check that the linked bundle reports the release version, not a generator
or build-setting default:

```sh
bundle=target/ios-device/Build/Products/Release-iphoneos/TracelineAmbient.app
version=$(plutil -extract CFBundleShortVersionString raw "$bundle/Info.plist")
printf 'iPhone bundle version: %s\n' "$version"
test "$version" = 0.1.0
```

## Install on a paired iPhone

On the Mac that already has the signing assets and the paired iPhone, run
from the repository root:

```sh
apps/ios/install.sh --device '<iPhone hardware UDID>' \
  --profile '/path/to/existing-profile.mobileprovision'
```

Use the iPhone's hardware identifier from Xcode's Devices and Simulators
window, not its name. Connect and unlock the iPhone with Developer Mode
already enabled. Along with the build tools above, installation needs
Python 3 and Xcode's `devicectl`.

The profile must be an unexpired iOS development profile for
`org.traceline.ambient.prototype` (or a wildcard covering it) and already
include the iPhone. The installer uses a valid local Apple Development
identity whose certificate is in that profile. It builds Release, locally
signs and verifies a temporary copy, then installs only on the specified
phone. It does not launch the app, pair the phone, register it, create or
fetch a profile, or change the Apple account.

To verify that the device build works without a profile, keychain access,
or a connected phone, run:

```sh
apps/ios/install.sh --dry-run
```

This builds but does not sign or install. The unsigned app is left at
`target/ios-install/Build/Products/Release-iphoneos/TracelineAmbient.app`.

## App icon

`artwork/long-loop.svg` is the editable source for both appearances. Change
its root class from `light` to `dark` to preview the dark artwork on
transparency. Leave the 1024-unit canvas square: iOS supplies the corner
mask and the dark background.

To regenerate the two PNGs on macOS, use `rsvg-convert` from librsvg and
`sips` to attach the system sRGB profile. Run from the repository root:

```sh
art=apps/ios/artwork/long-loop.svg
icons=apps/ios/Player/Assets.xcassets/AppIcon.appiconset
profile='/System/Library/ColorSync/Profiles/sRGB Profile.icc'
rsvg-convert "$art" -o "$icons/LongLoop.png"
sed 's/class="light"/class="dark"/' "$art" | \
  rsvg-convert -o "$icons/LongLoop-dark.png"
sips --embedProfile "$profile" "$icons/LongLoop.png" "$icons/LongLoop-dark.png"
sips -g pixelWidth -g pixelHeight -g hasAlpha -g profile "$icons"/*.png
```

Both files must be 1024 × 1024 in sRGB. Any is opaque and is also the
fallback on iOS 17; Dark keeps its alpha channel. iOS generates Tinted
and Clear from the supplied artwork. Run `apps/ios/build.sh` to regenerate
the project; Xcode compiles `AppIcon` from the asset catalog.

## Audio boundary

The source node always requests two non-interleaved Float32 planes at 48 kHz.
The main mixer adapts them to the output route. The Objective-C block enters
an atomic gate and calls Rust with the caller's planes. Rust uses fixed-size
scratch space to split the engine's interleaved samples. The callback has
exclusive access to the active deck. A worker prepares and warms the next
part in a bounded slot, and collects retired engines in a separate slot.
The deck starts each fade at the authored frame without replacing the
AVAudioEngine graph. A missed handoff stops with an error. The control
thread closes callback entry and drains the one in-flight call before a
graph can hand the player back or destroy it.

Swift owns score loading, session activation, Now Playing, and remote
Play and Pause. The Rust worker prepares the next part off the callback. On Pause, Stop, or a score switch,
it lets the short fade drain through the downstream path before closing
the graph. A natural ending drains the authored fade instead. A Play
request during a manual drain waits, then keeps the session if its route
can still be used.
After an interruption, automatic playback needs system permission and an
output that has not lost its external route. A removed output pauses playback;
a media-services reset discards the graph and waits for Play. Rust's
`playback` and `soundfont` features are not enabled.

## Checks and limits

- `cargo test -p traceline-ambient-ios -- --nocapture` compares every
  shipped score with direct Rust output at the same seed and sample rate.
  It checks both channels across changing block sizes, the short
  transport ramps, and the authored membership of each whole work. Set
  `AMBIENT_IOS_BUNDLE` to an unsigned app bundle to check its resources
  rather than the sources. The full stereo comparison (all three works
  against the offline runner) renders minutes of audio and runs separately:

  ```sh
  cargo test -p traceline-ambient-ios authored_works_match_offline_pcm_and_finish_at_the_authored_frame -- --ignored --nocapture
  ```
- To run the transport, grouped library, whole-work and credits journeys,
  use Product > Test
  on an arm64 iPhone Simulator, or run the command below. The Debug test
  build observes real mixer PCM after a score tap or Play, and correlates
  quiet PCM with each source fade. The loop journey checks that each
  Infinitary piano score keeps playing past its first cycle. The
  whole-work journey takes the full runtime of Blazing Rides. The probe
  is not part of the Release build.

  ```sh
  xcodebuild -project apps/ios/TracelineAmbient.xcodeproj \
    -scheme TracelineAmbient \
    -destination 'platform=iOS Simulator,id=<simulator-udid>' \
    -derivedDataPath target/ios-simulator -parallel-testing-enabled NO test
  ```

- A Simulator run and unsigned device link do not establish device readiness.
  A signed iPhone run must check offline playback, 30 minutes screen-locked,
  Lock Screen controls, interruption and route recovery, render timing and
  missed callbacks, and what the pieces sound like. A 256-frame block at
  48 kHz has a 5.3 ms render budget, not 5.3 ms of output latency. Measure
  the thinned download and install sizes only when an export is available.
