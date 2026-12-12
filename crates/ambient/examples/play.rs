//! Plays a piece on the default sound output, with the mood under your
//! fingers.
//!
//! ```text
//! cargo run -p traceline-ambient --release --features playback \
//!     --example play -- --seed 7 --atmosphere noir --intensity 0.6
//! ```
//!
//! While it plays, type a line and press Enter:
//!
//! - an atmosphere's name (`neutral`, `noir`, `thriller`, `scifi`,
//!   `forest`, `cave`, `fireside`, `tavern`, `action`) changes the mood and its place;
//! - a texture and a level (`rain 0.5`, `air 0.3`, `fire 0`, `drips 1`,
//!   `birds 0.6`) sets one texture of the place, and `pitch 200` moves
//!   the band of air, in hertz;
//! - a number from 0 to 1 sets the intensity;
//! - `d` and a number (`d 0.8`) sets the density, from sparse to full;
//! - `v` and a number (`v 0.5`) sets the volume;
//! - `m` puts a marker where the music is, and `m the lead is too loud`
//!   one with a note; `+ and it comes in late` adds to the last marker,
//!   so that `m` can be typed at the moment and the words after it;
//! - an empty line stops.
//!
//! To work on one place or one sound of a piece, rather than hear it
//! through:
//!
//! - `from theme` goes to a section at once, and `from 1:35` to a time:
//!   the first is a move within the piece as it plays, the second is the
//!   piece exactly as it is at that time, which takes a moment to work
//!   out (about a second for every half minute gone over);
//! - `loop` plays the section the music is in again and again, `loop
//!   theme` goes to one and stays there, `loop off` moves on, and so does
//!   going to a time;
//! - `solo lead` leaves the lead alone, `solo lead bass` those two;
//!   `mute drums` takes the drums out of what is heard; `all` brings
//!   everything back; `solo` by itself lists the names: the machines, the
//!   generated parts as the piece calls them, `drone`, the players of
//!   the band (`keys`, `bass`, `drums`) or `band` for the three, `place`;
//! - `where` says where the music is: the time, the section and the bar.
//!
//! The same from the start, as flags: `--from theme` or `--from 1:35`,
//! `--loop theme`, `--solo lead,bass`, `--mute drums`. `--near 190:00`
//! goes near a time quickly, for a piece of hours: the same place in the
//! piece, without the sound being the same to the bit. With a file that is
//! read again each time it is saved, `--loop` is how a section is written:
//! it goes round while it is changed.
//!
//! Markers are written as they are made to a file of notes, one per piece
//! or playlist under `target/ambient/notes/`, or to `--notes FILE`: where
//! in the piece, in which section and how far into it, and what was said.
//! Each time the player starts it adds a heading to the file and leaves
//! what was there.
//!
//! A piece given with `--piece FILE` is read again whenever the file is
//! saved, without a break in the sound: change a note, save, listen. If the
//! new text is wrong the error is shown and the piece carries on as it was.
//!
//! Other flags: `--soundfont FILE.sf2` for the sampled instruments a piece
//! asks for (with the `soundfont` feature; given again, the second bank is
//! laid over the first and its instruments are played in its place),
//! `--piano FILE` for a piano measured and written down as a table by
//! `tools/piano-model`, which then plays a sampled piano in place of the
//! bank's, or of the engine's own where there is no bank (it needs no
//! feature), `--recording NAME=FILE.wav` for a recording from outside that
//! a piece calls by that name (16-bit PCM; it needs no feature, and may be
//! given as many times as there are recordings; a line whose recording is
//! not given is silent, which is said as the piece starts; a recorded
//! voice that shapes a line is given the same way, and without it the
//! line sounds as written, which is said too),
//! `--style ambient|lofi|folk|pulse` for the generated style (`--lofi` still
//! selects lofi), `--piece FILE` to play a
//! written piece (see `pieces/nebula-1.txt`), `--binaural` for headphones, `--volume V`, and
//! `--seconds S` to stop by itself instead of listening to the keyboard.
//!
//! The sound is placed around the listener when the output is headphones
//! and left in plain stereo otherwise, going by what the output is called.
//! `--binaural` and `--stereo` say which, when the guess is wrong.
//!
//! `--playlist FILE` plays a playlist: pieces that follow one another
//! without a seam, each for its minutes. `n` and `p` move to the next and
//! the previous entry, `go NAME` to any of them, at any moment: the change
//! is a fade as slow as the playlist says.
//!
//! `--finish` plays through what a published render is given (see
//! `render --finish`): the loudness streaming services play at, or
//! `--loudness -16`, no peak above -1 decibel, a gentle compressor. The
//! music is first rendered in silence to hear how loud it is, a playlist
//! that ends in whole, which takes a moment. That measure is kept while
//! the piece plays: a change to its file is heard at the gain found
//! first, louder or quieter as it was made.

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant, SystemTime};
use traceline_ambient::finish::{measure, Finish};
use traceline_ambient::{
    AmbientConfig, AmbientEngine, Atmosphere, Heard, Piece, Player, Playlist, PlaylistRun,
    SoundBank, Spatial, Style,
};

/// How often the piece's file is looked at.
const LOOK_EVERY: Duration = Duration::from_millis(250);

/// Seconds over which a piece gone straight to a time takes over from
/// the one playing.
const TAKEN_UP_SECONDS: f64 = 0.4;

/// A piece's file, and when it was last seen to change.
struct Watch {
    path: PathBuf,
    seen: Option<SystemTime>,
    /// The piece as it was when it started: what its loops were cast from.
    started: Piece,
    /// The sections of the piece as it plays now, and their seconds.
    sections: Vec<(String, f64)>,
    /// The piece as it plays now: what an engine is built from to go
    /// straight to a time.
    current: Piece,
}

fn sections_of(piece: &Piece) -> Vec<(String, f64)> {
    piece
        .sections()
        .into_iter()
        .map(|(name, seconds)| (name.to_string(), seconds))
        .collect()
}

/// When the piece was last saved: the latest of its own file and of the
/// album it names, so that a theme changed in the album is heard too.
fn modified(path: &Path) -> Option<SystemTime> {
    Piece::sources(path)
        .iter()
        .filter_map(|file| {
            std::fs::metadata(file)
                .and_then(|file| file.modified())
                .ok()
        })
        .max()
}

impl Watch {
    fn new(path: PathBuf, started: Piece) -> Self {
        let seen = modified(&path);
        Self {
            path,
            seen,
            sections: sections_of(&started),
            current: started.clone(),
            started,
        }
    }

    /// Reads the piece again if its file has been saved since last time,
    /// and hands it to the player. A text that is wrong is reported and
    /// the piece carries on as it was.
    fn reload(&mut self, player: &Player) {
        let now = modified(&self.path);
        if now.is_none() || now == self.seen {
            return;
        }
        // An editor may still be writing: a file that cannot be read yet
        // is tried again at the next look.
        if std::fs::read_to_string(&self.path).is_err() {
            return;
        }
        self.seen = now;
        let name = self.path.display();
        match Piece::open(&self.path) {
            Ok(piece) if !piece.keeps_loops_of(&self.started) => println!(
                "  {name}: the parts, the drone or the key changed, and loops are cast once: \
                 play it again to hear that\n  still playing the last good version"
            ),
            Ok(piece) => {
                self.sections = sections_of(&piece);
                self.current = piece.clone();
                player.replace_piece(piece);
                println!("  reloaded {name}");
            }
            Err(error) => println!("  {name}: {error}\n  still playing the last good version"),
        }
    }
}

/// A playlist being played: which entry is on, and since when.
struct Tour {
    playlist: Playlist,
    /// What an entry is played with, where it does not say otherwise.
    base: AmbientConfig,
    bank: Option<SoundBank>,
    index: usize,
    since: Instant,
    /// How many times each entry has come round.
    passes: Vec<u64>,
    /// Whether the entry playing took over from another.
    came_in: bool,
}

impl Tour {
    /// Fades to an entry, and returns the atmosphere it is played in.
    /// The engine is built here, on this thread: the audio thread only
    /// takes it when it is ready.
    fn go(&mut self, index: usize, player: &Player) -> Atmosphere {
        // Other music each time an entry comes round, unless it names its
        // seed or the playlist asks that nothing vary.
        let base = self.playlist.on_pass(self.base, self.passes[index]);
        self.passes[index] += 1;
        let mood = self.playlist.config(index, base);
        let engine = self.playlist.entering(index, base, self.bank.as_ref());
        let fade = self.playlist.fade_seconds(index);
        player.fade_to(engine, mood, fade);
        self.index = index;
        self.came_in = true;
        self.since = Instant::now();
        let (name, minutes, _) = self.playlist.entries()[index];
        println!("  → {name}, over {fade:.0} s, for {minutes:.1} min");
        mood.atmosphere
    }

    /// Moves on when the entry playing has had its minutes, and disposes
    /// of the engine the last change replaced.
    fn tick(&mut self, player: &Player) -> Option<Atmosphere> {
        player.collect();
        let due = self.since.elapsed().as_secs_f64() >= self.playlist.seconds(self.index);
        if !due || player.is_fading() {
            return None;
        }
        let next = self.playlist.after(self.index)?;
        Some(self.go(next, player))
    }

    /// Brings the sound down as a playlist that ends reaches its end,
    /// and says whether it is over. `volume` is what the listener set.
    fn over(&self, player: &Player, volume: f32) -> bool {
        let Some(end) = self.playlist.ends_in(self.index, self.came_in) else {
            return false;
        };
        let left = end - self.since.elapsed().as_secs_f64();
        let fade = self.playlist.fade_seconds(self.index).min(end);
        if left < fade {
            let along = (left / fade).clamp(0.0, 1.0) as f32;
            player.set_volume(volume * (0.5 - 0.5 * (std::f32::consts::PI * along).cos()));
        }
        left <= 0.0
    }

    /// What a typed line asks of the playlist, if anything: the entry to
    /// go to.
    fn asked(&self, command: &str) -> Option<usize> {
        match command {
            "n" | "next" => Some(
                self.playlist
                    .after(self.index)
                    .unwrap_or((self.index + 1) % self.playlist.len()),
            ),
            "p" | "prev" | "back" => Some(self.playlist.before(self.index)),
            _ => match command.strip_prefix("go ") {
                Some(wanted) => self.playlist.find(wanted.trim()),
                // A name alone, unless it is also a number: a number
                // alone is the intensity.
                None => self
                    .playlist
                    .find(command)
                    .filter(|_| command.parse::<f64>().is_err()),
            },
        }
    }
}

/// Minutes and seconds, as a listener reads them.
fn clock(seconds: f64) -> String {
    let whole = seconds.max(0.0) as u64;
    format!("{}:{:02}", whole / 60, whole % 60)
}

/// A time as a listener writes it: seconds, or minutes and seconds.
fn time(text: &str) -> Option<f64> {
    let seconds = match text.split_once(':') {
        Some((minutes, seconds)) => {
            let seconds: f64 = seconds.parse().ok().filter(|s| (0.0..60.0).contains(s))?;
            60.0 * f64::from(minutes.parse::<u32>().ok()?) + seconds
        }
        None => text.parse().ok()?,
    };
    (seconds.is_finite() && seconds >= 0.0).then_some(seconds)
}

/// Where a listener asks the music to be.
#[derive(Clone, Copy, PartialEq)]
enum Where {
    /// A section, by its place among the piece's: gone to at once.
    Section(usize),
    /// A time in the piece, in seconds: the piece as it is then.
    Time(f64),
}

/// What « from » is followed by: a section's name, or else a time.
fn place_asked(sections: &[(String, f64)], text: &str) -> Result<Where, String> {
    if let Some(section) = sections.iter().position(|(name, _)| name == text) {
        return Ok(Where::Section(section));
    }
    time(text).map(Where::Time).ok_or_else(|| {
        let names: Vec<&str> = sections.iter().map(|(name, _)| name.as_str()).collect();
        if names.is_empty() {
            format!("« {text} » is not a time: write seconds, or minutes and seconds as in 1:35")
        } else {
            format!(
                "« {text} » is not a section of this piece ({}) nor a time such as 1:35",
                names.join(", ")
            )
        }
    })
}

/// The names a listener gave, between spaces or commas.
fn names_in(text: &str) -> Vec<&str> {
    text.split(|c: char| c == ',' || c.is_whitespace())
        .filter(|name| !name.is_empty())
        .collect()
}

/// Where the music is, in words: the time in the piece and, for a written
/// one, the section and the bar.
fn place_in_words(player: &Player, sections: &[(String, f64)]) -> String {
    let played = player.piece_frames() as f64 / f64::from(player.sample_rate());
    match player.place() {
        Some((section, step)) => match sections.get(section) {
            Some((name, _)) => format!("{}, section {name}, bar {}", clock(played), step / 16 + 1),
            None => clock(played),
        },
        None => clock(played),
    }
}

/// What is asked of a piece before it starts: where it starts, what is
/// heard of it, and whether it stays in its section.
#[derive(Clone, Copy)]
struct Opening {
    seconds: Option<f64>,
    /// Gone to quickly, and so nearly: see `AmbientEngine::start_near`.
    near: bool,
    section: Option<usize>,
    stays: bool,
    heard: Heard,
}

impl Opening {
    fn set(&self, engine: &mut AmbientEngine) {
        engine.set_heard(self.heard);
        match self.seconds {
            Some(seconds) if self.near => engine.start_near(seconds),
            Some(seconds) => engine.start_from(seconds),
            None => {}
        }
        if let Some(section) = self.section {
            engine.go_to(section);
        }
        engine.stay(self.stays);
    }
}

/// The listener's markers: where the file is, and how many were made.
struct Notes {
    path: PathBuf,
    file: Option<File>,
    heading: String,
    count: usize,
}

impl Notes {
    fn new(path: PathBuf, heading: String) -> Self {
        Self {
            path,
            file: None,
            heading,
            count: 0,
        }
    }

    /// Adds a line to the file, which is made, with its heading, by the
    /// first marker: a listening without a remark leaves nothing behind.
    fn write(&mut self, line: &str) {
        if self.file.is_none() {
            if let Some(folder) = self.path.parent() {
                let _ = std::fs::create_dir_all(folder);
            }
            let opened = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&self.path);
            match opened {
                Ok(mut file) => {
                    let _ = writeln!(file, "\n## {}\n", self.heading);
                    self.file = Some(file);
                }
                Err(error) => {
                    println!("  {}: {error}", self.path.display());
                    return;
                }
            }
        }
        if let Some(file) = &mut self.file {
            let written = writeln!(file, "{line}").and_then(|()| file.flush());
            if let Err(error) = written {
                println!("  {}: {error}", self.path.display());
            }
        }
    }

    fn mark(&mut self, place: &str, note: &str) {
        self.count += 1;
        let line = if note.is_empty() {
            format!("- **{}.** {place}", self.count)
        } else {
            format!("- **{}.** {place} — {note}", self.count)
        };
        self.write(&line);
        println!("  marker {}: {place}", self.count);
    }

    fn add(&mut self, note: &str) {
        if self.count == 0 {
            println!("  no marker yet: m puts one");
        } else if !note.is_empty() {
            self.write(&format!("  {note}"));
            println!("  added to marker {}", self.count);
        }
    }
}

fn names() -> String {
    let names: Vec<&str> = Atmosphere::NAMED.iter().map(|(name, _)| *name).collect();
    names.join(", ")
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut config = AmbientConfig::default();
    let mut volume = 1.0f32;
    let mut seconds: Option<f64> = None;
    let mut bank: Option<SoundBank> = None;
    // The table of a measured piano, if one was given.
    let mut piano_table: Option<String> = None;
    let mut piece: Option<Piece> = None;
    let mut piece_path: Option<PathBuf> = None;
    let mut playlist: Option<Playlist> = None;
    // How the sound is placed, if the listener says: otherwise it is
    // chosen from what the output is.
    let mut placement: Option<Spatial> = None;
    let mut finishing: Option<Finish> = None;
    let mut notes_path: Option<PathBuf> = None;
    // The file the music is read from, for the name of its notes.
    let mut source: Option<PathBuf> = None;
    // Where to start, the section to stay in, and what to hear, as they
    // were typed: they are read against the piece once it is known.
    let mut from: Option<String> = None;
    let mut near: Option<String> = None;
    let mut looped: Option<String> = None;
    let mut solo: Option<String> = None;
    let mut mute: Option<String> = None;

    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        // Asked for by name, either way, the listener's word is final.
        if flag == "--binaural" {
            placement = Some(Spatial::Binaural);
            continue;
        }
        if flag == "--stereo" {
            placement = Some(Spatial::Stereo);
            continue;
        }
        if flag == "--finish" {
            finishing.get_or_insert_with(Finish::default);
            continue;
        }
        if flag == "--lofi" {
            config.style = Style::Lofi;
            continue;
        }
        let value = args.next().unwrap_or_default();
        let ok = match flag.as_str() {
            "--style" => Style::named(&value).map(|v| config.style = v).is_some(),
            "--seed" => value.parse().map(|v| config.seed = v).is_ok(),
            "--soundfont" => {
                // A second bank is laid over the first: its instruments
                // are played in place of the first's.
                let read = SoundBank::open(&value)?;
                bank = Some(match bank.take() {
                    Some(under) => under.improved_by(read),
                    None => read,
                });
                true
            }
            "--piano" => {
                // A measured piano is laid over the bank, wherever it
                // comes among the banks: it plays the piano in place of
                // theirs.
                let read = SoundBank::open_measured_piano(&value)?;
                bank = Some(match bank.take() {
                    Some(under) => under.improved_by(read),
                    None => read,
                });
                piano_table = Some(value.clone());
                true
            }
            "--recording" => {
                // A recording from outside, under the name a piece calls
                // it by: laid over the bank as the others are.
                let (name, file) = value.split_once('=').ok_or(
                    "--recording wants a name and a file, as in --recording break=FILE.wav",
                )?;
                let read = SoundBank::open_recording(name, file)?;
                bank = Some(match bank.take() {
                    Some(under) => under.improved_by(read),
                    None => read,
                });
                true
            }
            "--playlist" => {
                playlist = Some(Playlist::open(&value)?);
                source = Some(PathBuf::from(&value));
                true
            }
            "--intensity" => value.parse().map(|v| config.intensity = v).is_ok(),
            "--density" => value.parse().map(|v| config.density = v).is_ok(),
            "--piece" => {
                let read = Piece::open(&value).map_err(|error| format!("{value}: {error}"))?;
                piece = Some(read);
                piece_path = Some(PathBuf::from(&value));
                source.get_or_insert_with(|| PathBuf::from(&value));
                true
            }
            "--atmosphere" => Atmosphere::named(&value)
                .map(|v| config.atmosphere = v)
                .is_some(),
            "--loudness" => value
                .parse()
                .map(|v| finishing.get_or_insert_with(Finish::default).loudness = v)
                .is_ok(),
            "--notes" => {
                notes_path = Some(PathBuf::from(&value));
                !value.is_empty()
            }
            "--volume" => value.parse().map(|v| volume = v).is_ok(),
            "--seconds" => value.parse().map(|v| seconds = Some(v)).is_ok(),
            "--from" => {
                from = Some(value.clone());
                !value.is_empty()
            }
            "--near" => {
                near = Some(value.clone());
                !value.is_empty()
            }
            "--loop" => {
                looped = Some(value.clone());
                !value.is_empty()
            }
            "--solo" => {
                solo = Some(value.clone());
                !value.is_empty()
            }
            "--mute" => {
                mute = Some(value.clone());
                !value.is_empty()
            }
            _ => false,
        };
        if !ok {
            eprintln!(
                "usage: play [--seed N] [--style ambient|lofi|folk|pulse] [--lofi] [--piece FILE] [--soundfont FILE.sf2]... [--piano FILE] [--recording NAME=FILE.wav]... [--playlist FILE] [--binaural | --stereo] [--atmosphere NAME] \
                 [--intensity 0..1] [--density 0..1] [--volume 0..1] [--finish] [--loudness LUFS] [--notes FILE] [--seconds S] \
                 [--from SECTION|TIME] [--near TIME] [--loop SECTION] [--solo NAMES] [--mute NAMES]\n\
                 atmospheres: {}",
                names()
            );
            std::process::exit(2);
        }
    }

    // Placed around the listener if the output is worn on the ears, plain
    // stereo if it is loudspeakers: the same sound does not suit both.
    let output = Player::output();
    config.spatial = match (placement, &output) {
        (Some(asked), _) => asked,
        (None, Some((_, true))) => Spatial::Binaural,
        (None, _) => Spatial::Stereo,
    };
    match (&output, placement, config.spatial) {
        (Some((name, _)), None, Spatial::Binaural) => println!(
            "output: {name}, taken for headphones: the sound is placed around you (--stereo for plain stereo)"
        ),
        (Some((name, _)), None, Spatial::Stereo) => println!(
            "output: {name}, taken for loudspeakers: plain stereo (--binaural if these are headphones)"
        ),
        (Some((name, _)), Some(_), _) => println!("output: {name}"),
        (None, _, _) => {}
    }

    if let Some(piece) = &piece {
        println!("« {} »", piece.title());
        for (name, seconds) in piece.sections() {
            println!("  {name}: {seconds:.0} s");
        }
        for (name, loops) in piece.parts() {
            println!(
                "  {name}: {loops} loop{}",
                if loops == 1 { "" } else { "s" }
            );
        }
        // The loops of a generated piece are cast once, when it starts: a
        // change to its file is heard by playing it again.
        if piece.is_groove() {
            println!("  a groove: keys, bass, drums and a melody");
        }
        if piece.is_generated() {
            piece_path = None;
            println!("a generated piece is read once: play it again to hear a change");
        }
    }
    if let Some(playlist) = &playlist {
        println!("« {} »", playlist.title());
        for (number, (name, minutes, fade)) in playlist.entries().into_iter().enumerate() {
            println!(
                "  {}. {name}: {minutes} min, comes in over {fade:.0} s",
                number + 1
            );
        }
        // A playlist plays its own pieces: one given beside it is not
        // played, and nothing is watched.
        piece = None;
        piece_path = None;
    }
    // Where the piece starts and what is heard of it. A playlist plays
    // its pieces through: these are for working on one.
    let working = from.is_some() || looped.is_some() || solo.is_some() || mute.is_some();
    if working && playlist.is_some() {
        return Err("--from, --loop, --solo and --mute are for a piece, not for a playlist".into());
    }
    let opening_sections = piece.as_ref().map(sections_of).unwrap_or_default();
    let mut opening = Opening {
        seconds: None,
        near: false,
        section: None,
        stays: false,
        heard: Heard::ALL,
    };
    if let Some(text) = &from {
        match place_asked(&opening_sections, text).map_err(|error| format!("--from: {error}"))? {
            Where::Section(section) => opening.section = Some(section),
            Where::Time(seconds) => opening.seconds = Some(seconds),
        }
    }
    if let Some(text) = &near {
        match place_asked(&opening_sections, text).map_err(|error| format!("--near: {error}"))? {
            Where::Time(seconds) => (opening.seconds, opening.near) = (Some(seconds), true),
            Where::Section(_) => {
                return Err(format!("--near {text}: a time is expected, such as 190:00").into())
            }
        }
    }
    if let Some(text) = &looped {
        match place_asked(&opening_sections, text) {
            Ok(Where::Section(section)) => {
                opening.section = Some(section);
                opening.stays = true;
            }
            _ => {
                let names: Vec<&str> = opening_sections.iter().map(|(n, _)| n.as_str()).collect();
                return Err(format!(
                    "--loop: « {text} » is not a section of this piece ({})",
                    names.join(", ")
                )
                .into());
            }
        }
    }
    if let Some(text) = &solo {
        opening.heard = Heard::only(piece.as_ref(), &names_in(text))
            .map_err(|error| format!("--solo: {error}"))?;
    }
    if let Some(text) = &mute {
        let out = Heard::only(piece.as_ref(), &names_in(text))
            .map_err(|error| format!("--mute: {error}"))?;
        opening.heard = opening.heard.without(out);
    }
    if let Some(seconds) = opening.seconds {
        println!("working out the piece as it is at {}…", clock(seconds));
    }
    // How loud the music is, heard in silence before it is played: what
    // finishing places itself from.
    let finished = finishing.map(|settings| {
        let cast = AmbientConfig {
            sample_rate: 48_000,
            ..config
        };
        let rate = f64::from(cast.sample_rate);
        let frames = |seconds: f64| (seconds * rate) as u64;
        let measured = match &playlist {
            Some(playlist) => {
                let seconds = playlist.whole_seconds().unwrap_or(600.0);
                println!(
                    "measuring {:.0} minutes of the playlist before playing…",
                    seconds / 60.0
                );
                let mut run = PlaylistRun::new(playlist, cast, bank.as_ref());
                measure(rate, frames(seconds), |out| run.render(out))
            }
            None => {
                // Once through a written piece, within one to ten minutes.
                let written: f64 = piece
                    .iter()
                    .flat_map(Piece::sections)
                    .map(|(_, seconds)| seconds)
                    .sum();
                let seconds = if written > 0.0 {
                    written.clamp(60.0, 600.0)
                } else {
                    180.0
                };
                let mut engine = match (piece.clone(), &bank) {
                    (piece, Some(bank)) => AmbientEngine::with_bank(cast, piece, bank),
                    (Some(piece), None) => AmbientEngine::with_piece(cast, piece),
                    (None, None) => AmbientEngine::new(cast),
                };
                measure(rate, frames(seconds), |out| engine.render(out))
            }
        };
        let gain = settings.loudness - measured;
        println!(
            "finishing: {measured:.1} LUFS as it is, {gain:+.1} dB to play at {:.1}",
            settings.loudness
        );
        (settings, measured, gain)
    });
    let started = piece.clone();
    let listed = bank.clone();
    let player = match (&playlist, piece, bank) {
        (Some(playlist), _, bank) => {
            Player::start_engine(config, |cast| playlist.engine(0, cast, bank.as_ref()))?
        }
        (None, piece, bank) => Player::start_engine(config, |cast| {
            let mut engine = match (piece, &bank) {
                (piece, Some(bank)) => AmbientEngine::with_bank(cast, piece, bank),
                (Some(piece), None) => AmbientEngine::with_piece(cast, piece),
                (None, None) => AmbientEngine::new(cast),
            };
            opening.set(&mut engine);
            engine
        })?,
    };
    if let Some((settings, measured, gain)) = &finished {
        if measured.is_finite() {
            player.set_finish(Some((settings, *measured, *gain)));
        }
    }
    let mut tour = playlist.map(|playlist| Tour {
        // Every entry is cast for the output's own sample rate.
        base: AmbientConfig {
            sample_rate: player.sample_rate(),
            ..config
        },
        // The first entry is on its first pass already.
        passes: (0..playlist.len())
            .map(|index| u64::from(index == 0))
            .collect(),
        came_in: false,
        playlist,
        bank: listed.clone(),
        index: 0,
        since: Instant::now(),
    });
    // Who plays what, now that the bank and the sample rate are known: a
    // sampled instrument that cannot be played here has a stand-in, and
    // the listener should know which.
    if let Some(piece) = &started {
        let players = piece.players(listed.as_ref(), player.sample_rate());
        // A recording that was not given leaves its line silent: nothing
        // of the engine's stands in for a sound from outside.
        let silent: Vec<(&str, String)> = piece
            .recordings()
            .into_iter()
            .filter(|(_, name)| !listed.as_ref().is_some_and(|bank| bank.has_recording(name)))
            .collect();
        let is_silent = |part: &str| silent.iter().any(|(line, _)| *line == part);
        for (part, asked, playing) in &players {
            if is_silent(part) {
                continue;
            }
            if asked == playing {
                println!("  {part} plays {playing}");
            } else {
                println!("  {part} asks for {asked}: played by {playing} instead");
            }
        }
        for (line, name) in &silent {
            println!(
                "  {line} asks for the recording « {name} », which was not given: it is silent. Pass its file with --recording {name}=FILE.wav"
            );
        }
        // A voice that was not given leaves its line as it is written.
        for (line, name) in piece.voices() {
            if listed
                .as_ref()
                .is_some_and(|bank| bank.has_recording(&name))
            {
                println!("  {line} is shaped by the voice « {name} »");
            } else {
                println!(
                    "  {line} asks for the voice « {name} », which was not given: it sounds as written. Pass its file with --recording {name}=FILE.wav"
                );
            }
        }
        if let Some(table) = &piano_table {
            println!("  a piano is played from the measured one: {table}");
        }
        let stood_in = players
            .iter()
            .any(|(part, asked, playing)| asked != playing && !is_silent(part));
        if stood_in && listed.is_none() {
            println!(
                "  no SoundFont given: pass one with --soundfont FILE.sf2 to hear the sampled instruments"
            );
        } else if stood_in {
            println!(
                "  this SoundFont cannot play them here: it lacks them, or the sample rate is out of its range"
            );
        }
    }
    player.set_volume(volume);
    // Where the listener's markers go: beside the other things made while
    // working on a piece, under the name of what is played.
    let heading = match (&tour, &started) {
        (Some(tour), _) => format!("« {} », a playlist", tour.playlist.title()),
        (None, Some(piece)) => format!("« {} », seed {}", piece.title(), config.seed),
        (None, None) => format!("seed {}", config.seed),
    };
    let heading = match &finished {
        Some((settings, ..)) => format!("{heading}, finished at {:.0} LUFS", settings.loudness),
        None => heading,
    };
    let mut notes = Notes::new(
        notes_path.unwrap_or_else(|| {
            let name = source.as_deref().and_then(Path::file_stem).map_or_else(
                || format!("seed-{}", config.seed).into(),
                |stem| stem.to_owned(),
            );
            Path::new("target/ambient/notes")
                .join(name)
                .with_extension("md")
        }),
        heading,
    );
    let fixed_sections = started.as_ref().map(sections_of).unwrap_or_default();
    // The piece when its file is not watched: a generated one, read once.
    let fixed_piece = started.clone();
    let mut watch = piece_path
        .zip(started)
        .map(|(path, started)| Watch::new(path, started));
    if let Some(watch) = &watch {
        println!(
            "watching {}: save it to hear the change",
            watch.path.display()
        );
    }
    println!(
        "seed {}, {:?}, intensity {}, {} Hz",
        config.seed,
        config.spatial,
        config.intensity,
        player.sample_rate()
    );

    match seconds {
        Some(seconds) => {
            let until = Instant::now() + Duration::from_secs_f64(seconds);
            loop {
                let left = until.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    break;
                }
                std::thread::sleep(left.min(LOOK_EVERY));
                if let Some(watch) = &mut watch {
                    watch.reload(&player);
                }
                if let Some(tour) = &mut tour {
                    tour.tick(&player);
                    if tour.over(&player, volume) {
                        println!("  the playlist is over");
                        break;
                    }
                }
            }
        }
        None => {
            println!(
                "atmosphere ({}), intensity (0..1), d DENSITY, rain|air|fire|drips|birds LEVEL, \
                 pitch HZ, v VOLUME; q or an empty line stops",
                names()
            );
            println!(
                "m puts a marker, m WORDS one with a note, + WORDS adds to the last: kept in {}",
                notes.path.display()
            );
            if tour.is_some() {
                println!("playlist: n next, p previous, go NAME or go NUMBER, or an entry's name");
            } else {
                println!(
                    "to work on it: from SECTION|TIME, loop [SECTION|off], solo|mute NAMES, all, where"
                );
            }
            // What the dials are at, for an engine built to go straight
            // to a time, and whether the piece has been heard in its own
            // order since it started: a time then says where a moment is.
            let (mut intensity, mut density) = (config.intensity, config.density);
            let mut in_order = opening.section.is_none() && !opening.stays;
            let mut atmosphere = match &tour {
                Some(tour) => tour.playlist.config(0, config).atmosphere,
                None => config.atmosphere,
            };
            // The keyboard is read on a thread of its own, so that this one
            // can look at the piece's file between two lines.
            let (lines, typed) = mpsc::channel::<String>();
            std::thread::spawn(move || {
                let mut line = String::new();
                loop {
                    line.clear();
                    let read = std::io::stdin().read_line(&mut line);
                    // The end of the input stops the player, as an empty
                    // line does.
                    let ended = !matches!(read, Ok(count) if count > 0);
                    let sent = lines.send(if ended { String::new() } else { line.clone() });
                    if ended || sent.is_err() {
                        break;
                    }
                }
            });
            loop {
                let line = match typed.recv_timeout(LOOK_EVERY) {
                    Ok(line) => line,
                    Err(mpsc::RecvTimeoutError::Timeout) => {
                        if let Some(watch) = &mut watch {
                            watch.reload(&player);
                        }
                        // The entry playing has had its minutes: on to
                        // the next, in the mood it asks for.
                        if let Some(mood) = tour.as_mut().and_then(|tour| tour.tick(&player)) {
                            atmosphere = mood;
                        }
                        if tour.as_ref().is_some_and(|tour| tour.over(&player, volume)) {
                            println!("  the playlist is over");
                            break;
                        }
                        continue;
                    }
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                };
                let command = line.trim();
                if matches!(command, "" | "q" | "quit" | "exit") {
                    break;
                }
                if let Some(note) = command.strip_prefix('+') {
                    notes.add(note.trim());
                    continue;
                }
                let marked = match command.split_once(char::is_whitespace) {
                    _ if command == "m" => Some(""),
                    Some(("m", note)) if note.trim().parse::<f32>().is_err() => Some(note.trim()),
                    _ => None,
                };
                if let Some(note) = marked {
                    let played = player.frames_played() as f64 / f64::from(player.sample_rate());
                    let place = match &tour {
                        Some(tour) => {
                            let (name, ..) = tour.playlist.entries()[tour.index];
                            format!(
                                "{name} at {} (entry {}, pass {}; {} since the start)",
                                clock(tour.since.elapsed().as_secs_f64()),
                                tour.index + 1,
                                tour.passes[tour.index],
                                clock(played)
                            )
                        }
                        None => {
                            let sections = watch
                                .as_ref()
                                .map_or(&fixed_sections, |watch| &watch.sections);
                            let place = place_in_words(&player, sections);
                            // One reacts after hearing: the passage to
                            // play again starts a little before the key.
                            let rate = f64::from(player.sample_rate());
                            let before = (player.piece_frames() as f64 / rate - 5.0).max(0.0);
                            if in_order {
                                format!("{place} (again with --from {})", clock(before))
                            } else {
                                place
                            }
                        }
                    };
                    notes.mark(&place, note);
                    continue;
                }
                // Working on a piece: one place of it, one sound of it.
                let (word, rest) = command
                    .split_once(char::is_whitespace)
                    .map_or((command, ""), |(word, rest)| (word, rest.trim()));
                let works =
                    matches!(word, "where" | "from" | "loop" | "solo" | "mute") || command == "all";
                if tour.is_none() && works {
                    let sections = watch
                        .as_ref()
                        .map_or(&fixed_sections, |watch| &watch.sections);
                    let piece = watch
                        .as_ref()
                        .map(|watch| &watch.current)
                        .or(fixed_piece.as_ref());
                    let section_now = player
                        .place()
                        .and_then(|(section, _)| sections.get(section))
                        .map(|(name, _)| name.as_str());
                    match (word, rest) {
                        ("where", _) => println!("  {}", place_in_words(&player, sections)),
                        ("all", _) => {
                            player.set_heard(Heard::ALL);
                            println!("  everything is heard");
                        }
                        ("solo" | "mute", "") => {
                            println!("  sounds: {}", Heard::names(piece).join(", "));
                        }
                        ("solo" | "mute", names) => match Heard::only(piece, &names_in(names)) {
                            Ok(named) if word == "solo" => {
                                player.set_heard(named);
                                println!("  alone: {}", names_in(names).join(", "));
                            }
                            Ok(named) => {
                                player.set_heard(player.heard().without(named));
                                println!("  left out: {}", names_in(names).join(", "));
                            }
                            Err(error) => println!("  {error}"),
                        },
                        ("loop", _) if section_now.is_none() => {
                            println!("  this piece has no sections to stay in");
                        }
                        ("loop", "") => {
                            in_order = false;
                            player.stay(true);
                            println!(
                                "  staying in {}: loop off moves on",
                                section_now.unwrap_or("")
                            );
                        }
                        ("loop", "off") => {
                            player.stay(false);
                            println!("  moving on after this pass");
                        }
                        ("loop", name) => match place_asked(sections, name) {
                            Ok(Where::Section(section)) => {
                                in_order = false;
                                player.go_to(section);
                                player.stay(true);
                                println!("  → {name}, and staying there: loop off moves on");
                            }
                            _ => println!("  « {name} » is not a section of this piece"),
                        },
                        (_, asked) => match place_asked(sections, asked) {
                            Ok(Where::Section(section)) => {
                                in_order = false;
                                player.go_to(section);
                                println!("  → {asked}");
                            }
                            Ok(Where::Time(seconds)) => {
                                println!("  working out the piece as it is at {}…", clock(seconds));
                                // The piece again from its start, in the
                                // mood this one is in, run unheard up to
                                // there and then taken up.
                                let mood = AmbientConfig {
                                    sample_rate: player.sample_rate(),
                                    atmosphere,
                                    intensity,
                                    density,
                                    ..config
                                };
                                let mut engine = match (piece.cloned(), &listed) {
                                    (piece, Some(bank)) => {
                                        AmbientEngine::with_bank(mood, piece, bank)
                                    }
                                    (Some(piece), None) => AmbientEngine::with_piece(mood, piece),
                                    (None, None) => AmbientEngine::new(mood),
                                };
                                // The piece as it is then stays
                                // nowhere: it moves on in its order.
                                Opening {
                                    seconds: Some(seconds),
                                    near: false,
                                    section: None,
                                    stays: false,
                                    heard: player.heard(),
                                }
                                .set(&mut engine);
                                player.fade_to(engine, mood, TAKEN_UP_SECONDS);
                                in_order = true;
                                println!("  → {}", clock(seconds));
                            }
                            Err(error) => println!("  {error}"),
                        },
                    }
                    continue;
                }
                if let Some(tour) = &mut tour {
                    if let Some(index) = tour.asked(command) {
                        atmosphere = tour.go(index, &player);
                        continue;
                    }
                }
                let mut words = command.split_whitespace();
                let texture = words
                    .next()
                    .zip(words.next().and_then(|word| word.parse::<f32>().ok()))
                    .filter(|(name, _)| !matches!(*name, "v" | "d"));
                if let Some(named) = Atmosphere::named(command) {
                    atmosphere = named;
                    player.set_atmosphere(atmosphere);
                    println!("  atmosphere: {command}");
                } else if let Some((name, level)) = texture {
                    let place = &mut atmosphere.place;
                    match name {
                        "rain" => place.rain = level,
                        "air" => place.air = level,
                        "pitch" => place.air_pitch = level,
                        "fire" => place.fire = level,
                        "drips" => place.drips = level,
                        "birds" => place.birds = level,
                        _ => {
                            println!("  not understood: {command}");
                            continue;
                        }
                    }
                    player.set_atmosphere(atmosphere);
                    println!("  {name}: {level}");
                } else if let Some(Ok(asked)) = command
                    .strip_prefix('d')
                    .map(|rest| rest.trim().parse::<f32>())
                {
                    density = asked.clamp(0.0, 1.0);
                    player.set_density(density);
                    println!("  density: {density}");
                } else if let Ok(asked) = command.parse::<f32>() {
                    intensity = asked.clamp(0.0, 1.0);
                    player.set_intensity(intensity);
                    println!("  intensity: {intensity}");
                } else if let Some(Ok(volume)) = command
                    .strip_prefix('v')
                    .map(|rest| rest.trim().parse::<f32>())
                {
                    player.set_volume(volume);
                    println!("  volume: {}", volume.clamp(0.0, 1.0));
                } else {
                    println!("  not understood: {command}");
                }
            }
        }
    }

    let (frames, failed) = (player.frames_played(), player.has_failed());
    let (glitches, report) = (player.glitches(), player.last_report());
    let (load, first_glitch) = (player.load(), player.first_glitch_at());
    let buffer = player.buffer_frames();
    player.stop();
    println!("{frames} frames played, {glitches} glitches, buffer of {buffer} frames");
    // The mean is what the music costs; the worst is one moment, and on a
    // busy machine mostly the machine's doing.
    println!(
        "audio thread: {:.1}% of its time on average, under {:.0}% for 99 callbacks in 100, \
         {:.0}% at worst; {} of {} came late",
        load.mean * 100.0,
        load.usual * 100.0,
        load.worst * 100.0,
        load.late,
        load.callbacks
    );
    if let Some(at) = first_glitch {
        println!("first glitch reported after {at} frames");
    }
    if let Some(report) = report {
        println!("last report from the sound system: {report}");
    }
    if failed {
        return Err("the sound output stopped".into());
    }
    Ok(())
}
