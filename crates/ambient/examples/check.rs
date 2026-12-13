//! Checks how even pieces are in level: renders each one for several
//! seeds and says whether some stretch of it stands far above the rest.
//! Then it says where to listen in each: a held note that comes back,
//! the harmony of what is written, a track that comes round again, how
//! long the piece rings after its last note, and how loud each of its
//! lines is in each of its sections, with the clicks of each.
//!
//! ```text
//! cargo run -p traceline-score --release --example check -- \
//!     target/ambient/score-pack/pieces/*.txt
//! ```
//!
//! With no file it checks the two styles the engine composes by itself.
//! `--seeds 5` renders more seeds than three, `--minutes 6` longer than
//! four, and `--surge 5` is stricter than six: a piece is marked when its
//! loudest stretch of five seconds stands more than that many decibels
//! above what the piece usually is, for any seed. The command then ends
//! with an error, so it can stand guard in a script.
//!
//! It also says whether a held note of one of the piece's lines comes
//! back: falls and rises again while it is held, which is heard as the
//! note played a second time. Two tones nearly alike do that, the
//! oscillators of a `detune` under a dark filter or on a pure tone, or a
//! note and the copy a chorus, an echo or a room gives of it. The engine
//! cannot prevent it, since it is what the sounds asked for do; this
//! finds it. For each line that holds a note of two seconds or more
//! (`--held 3` for longer ones only), its longest note is played alone
//! with the piece's sounds, for loudspeakers and for headphones, and the
//! line is marked when the note comes back by more than two decibels.
//! The cure is in the line's sound: no `detune`, no `chorus`, less
//! `echo` and `reverb`.
//!
//! A piece that asks for recorded instruments is checked as it is heard
//! only with the bank it is played with: `--soundfont FILE.sf2`, with
//! the `soundfont` feature, once for each bank as `play` and `render`
//! take them, and `--piano FILE` for a measured piano. Every render
//! here is then made with it, the held notes among them. Without one,
//! a sampled instrument is heard as what stands in for it, and what is
//! said of its line is said of that.
//!
//! A mark on a held note is something to listen for, not a fault: the
//! beating of a detune is also what gives a line its body, and pieces
//! were approved by ear with it. So it does not make the command fail,
//! unless `--back 2` says how many decibels are too many: then a piece
//! written to hold still is guarded against it.
//!
//! Last, it reads the harmony of what is written, which costs nothing:
//! nothing is rendered for it. It says where a chord starts over a bass
//! note it does not have, in the sections that write both chords and a
//! bass. And it says what the takes of a line played `varied` add a
//! semitone from a note another track plays with it, for a beat or more
//! (`--added 2` for two steps or more): the upper note a minor second or
//! a minor ninth above the lower. A take is the engine's, a passing note
//! of the piece's key slipped between the written ones, so this is where
//! a piece plays what nobody wrote.
//!
//! Neither is a fault. A bass under a chord that lacks it is how another
//! chord is written, and a passing note is meant to pass: both are
//! places to listen. A take is one pass among several, so stay on its
//! section to hear it, with `--loop NAME --solo lead,strings` on the
//! `play` example. With `--on-chord` a bass off its chord makes the
//! command fail, for a piece written to keep its bass on its chords.
//!
//! It reads how the tracks come round, too. A track shorter than its
//! section starts again until the section ends, which is how a pattern
//! of one bar is written. Two of the ways it does are said. One is a
//! track whose length does not divide its section's, so that its last
//! pass is cut short. The other is a track that comes round once every
//! other track of its section has started its last note, and plays:
//! from that bar on, nothing new is heard but what it says again. A kick
//! written four bars long in a section of eight did that under the last
//! chord of an album, and its three strokes were heard a second time as
//! the chord died. A hat of one bar that goes on through the last bar of
//! its section does it as well, and is written to: each row says how
//! long the track is beside its section, which is what tells one from
//! the other. The other tracks are counted where they start their last
//! note and not where it ends, since a chord held to the end hides
//! nothing of what comes back under it. Loops, the band and the drone
//! are cast and not written: they are not read.
//!
//! And it says how each piece ends. A written piece is played through
//! once, by the default seed, and a playlist that ends, named with
//! `--playlist FILE`, to its end. For each it says where the last thing
//! written starts, a note, a chord or a drum stroke, how long is left
//! from there to the end, and how long the sound rings: the seconds
//! until it is forty decibels under the loudness of the whole and stays
//! there (`--died 30` for thirty). A `-` is a sound that never is. A
//! piece alone is cut at its end, and with a wind or a bed of air under
//! it seldom falls that far by itself; a playlist that ends takes its
//! last piece down to silence, so that for an album the number is the
//! ending as it is heard, fade and all. It is a number and no mark, and
//! never fails the command: how long an ending should ring is for an
//! ear to say, of one piece at a time. Like the rest, it is heard on the
//! stand-ins of the sampled instruments.
//!
//! Before the last, it says how loud each generated part is where its
//! compressor sits: all the loops of the part together, before a
//! `squeeze` and before the mix, over `--minutes` of the default seed.
//! The numbers are decibels under the engine's full level, which is what
//! a `squeeze` counts its threshold in and what nothing else here says:
//! the highest the part reached, what it is while it sounds, and for a
//! part that has a `squeeze`, the most it was turned down. They are
//! numbers and no marks, and never fail the command.
//!
//! Last of all it hears each line of a written piece alone, section by
//! section. The piece is played through once by the default seed, as it
//! is for its ending: once whole, and once for each of its sounds with
//! the others silenced, as `--solo` on the `render` example plays one.
//! Each render is cut into the sections played. Where one starts is
//! read from the piece as that seed plays it, each step as long as the
//! tempo makes it there, so a tempo that moves and an order that offers
//! a choice are followed; a piece that loops is played to the end of
//! its order, once. A table gives the loudness of the whole and of each
//! line in each section, in LUFS, in the order they are played. It is
//! one render for each line, which is what makes this the slow part of
//! the tool. Three things are marked under the table.
//!
//! The melody that falls. The line that carries the melody is `lead`,
//! or the one `--melody NAME` names. It is marked where it is more than
//! four decibels quieter than in the section before, both writing notes
//! for it. The whole is not marked: a verse may be quieter than its
//! refrain. What was heard was a verse that fell away after the refrain,
//! and what was wrong was the melody, five and a half decibels lower
//! there, with the bass left above it. `--fall 3` says how many
//! decibels are too many, and then a melody that falls makes the
//! command fail.
//!
//! The line that is written and not heard. A line that starts a note in
//! a section and is more than twenty decibels under the loudest line
//! there is marked, with that line: a piano sat so for a whole refrain.
//! `--under 15` says how many decibels are too many, and then makes the
//! command fail. The drums and the band's piano are not marked this
//! way: a stroke is over before the four tenths of a second loudness is
//! measured on, and its number says little of how well it is heard.
//!
//! The click: a step from one sample to the next of a hundredth of full
//! scale or more, and two and a half times the largest step within four
//! hundredths of a second either side of it. A level laid at once over
//! a note still ringing does that, and is heard as a crack. A wave made
//! of jumps, a square or a sawtooth, has its own jumps beside each, and
//! is not one. Each line says how many it has and when the first are;
//! the drums and the band's piano are not looked at, a stroke being
//! such a jump by design. `--no-clicks` makes a click fail the command.
//!
//! The first two are places to listen and no faults: a line may be
//! written as a colour behind the rest, and a melody may be meant to
//! step back. A click is seldom meant, but a recording cut into pieces
//! and played by a line may have them where it is cut. What is cast and
//! not written, the loops, the players of the band and the drone, has
//! its level said and nothing more, since nothing says in which section
//! it plays. And
//! a line alone is that line and its share of the echo and the room,
//! not what is left of it under the others.
//!
//! This is where a bank matters most. A bank's instrument is not as
//! loud as what stands in for it, a piano least of all, so that a line
//! lost in the mix with the bank may sit well without it. Under each
//! table the lines heard as a stand-in are named, with what they ask
//! for: what is said of them is said of the stand-in. To know what a
//! listener with the bank hears, name the bank.
//!
//! A piece with loops is cast again for every seed, which is why one
//! render says little: the stretch that swells may be in the next one.
//! Each row gives the piece at its worst seed, and where to listen:
//!
//! ```text
//! cargo run -p traceline-score --release --example render -- \
//!     --piece target/ambient/score-pack/pieces/cloister.txt --seed 2 --minutes 4
//! ```

use std::process::ExitCode;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use traceline_score::finish::Meter;
use traceline_score::levels::Levels;
use traceline_score::levels::{comes_back, falls, rings, under, Clicks, RUNG_OUT};
use traceline_score::{
    AmbientConfig, AmbientEngine, Ending, Heard, Held, PartLevel, Passage, Piece, Playlist,
    PlaylistRun, Round, SoundBank, Spatial, Style,
};

/// An engine for a piece, or for a style left to it, with the bank of
/// recorded instruments if one was named.
fn engine(config: AmbientConfig, piece: Option<Piece>, bank: Option<&SoundBank>) -> AmbientEngine {
    match (piece, bank) {
        (piece, Some(bank)) => AmbientEngine::with_bank(config, piece, bank),
        (Some(piece), None) => AmbientEngine::with_piece(config, piece),
        (None, None) => AmbientEngine::new(config),
    }
}

/// What is checked: a written piece, or a style left to the engine.
struct Subject {
    name: String,
    piece: Option<Piece>,
    style: Style,
}

fn measure(subject: &Subject, seed: u64, minutes: f64, bank: Option<&SoundBank>) -> Option<Levels> {
    let config = AmbientConfig {
        seed,
        style: subject.style,
        ..AmbientConfig::default()
    };
    let mut engine = engine(config, subject.piece.clone(), bank);
    let rate = engine.sample_rate();
    let mut meter = Meter::new(f64::from(rate));
    let mut peak = 0.0f32;
    let mut left = (minutes * 60.0 * f64::from(rate)) as usize;
    let mut block = vec![0.0f32; 2 * 4096];
    while left > 0 {
        let frames = left.min(4096);
        let out = &mut block[..2 * frames];
        engine.render(out);
        meter.hear(out);
        peak = out.iter().fold(peak, |peak, sample| peak.max(sample.abs()));
        left -= frames;
    }
    Levels::of(&meter, peak)
}

/// How far a held note comes back, in decibels, heard as `spatial` says.
fn returning(held: &Held, spatial: Spatial, bank: Option<&SoundBank>) -> f64 {
    let config = AmbientConfig {
        spatial,
        ..AmbientConfig::default()
    };
    let mut engine = engine(config, Some(held.piece.clone()), bank);
    let rate = engine.sample_rate();
    let frames = ((held.starts + held.seconds + 0.5) * f64::from(rate)) as usize;
    let mut sound = vec![0.0f32; 2 * frames];
    for block in sound.chunks_mut(2 * 4096) {
        engine.render(block);
    }
    // Past its rise, and short of where it is let go.
    comes_back(
        &sound,
        rate,
        held.starts + 0.4,
        held.starts + held.seconds - 0.1,
    )
}

/// What fills a buffer with the next stretch of a render.
type Source<'a> = Box<dyn FnMut(&mut [f32]) + 'a>;

/// What is played to its end: a written piece, once through, or a
/// playlist that ends.
enum Through<'a> {
    Piece(&'a Piece),
    Playlist(&'a Playlist),
}

/// Where the last thing written starts in what is played through, and
/// how long it rings from there, in seconds: until the sound is `died`
/// decibels under the whole for good. The second is `None` when it is
/// still above that at its end, where a piece alone is cut. The render
/// is the one the renderer writes when it is told nothing: the default
/// seed, for loudspeakers. `None` for what has no end, or writes no note.
fn ringing(
    through: &Through,
    died: f64,
    bank: Option<&SoundBank>,
) -> Option<(Ending, Option<f64>)> {
    let config = AmbientConfig::default();
    let ending = match through {
        Through::Piece(piece) => piece.ending(1, config.seed),
        Through::Playlist(playlist) => playlist.ending(config),
    }?;
    let mut render: Source<'_> = match through {
        Through::Piece(piece) => {
            let mut engine = engine(config, Some((*piece).clone()), bank);
            Box::new(move |out| engine.render(out))
        }
        Through::Playlist(playlist) => {
            let mut run = PlaylistRun::new(playlist, config, bank);
            Box::new(move |out| run.render(out))
        }
    };
    let rate = f64::from(config.sample_rate);
    let mut meter = Meter::new(rate);
    let mut left = (ending.lasts * rate) as usize;
    let mut block = vec![0.0f32; 2 * 4096];
    while left > 0 {
        let frames = left.min(4096);
        let out = &mut block[..2 * frames];
        render(out);
        meter.hear(out);
        left -= frames;
    }
    // Nothing more is rendered: the meter is left on the last moment of
    // the piece, and what is still sounding there is not heard to die.
    let seconds = rings(&meter, ending.starts, died);
    Some((ending, seconds))
}

/// How loud each generated part of a piece is where a `squeeze` sits,
/// over so many minutes of the default seed.
fn parts(piece: &Piece, minutes: f64, bank: Option<&SoundBank>) -> Vec<PartLevel> {
    let mut engine = engine(AmbientConfig::default(), Some(piece.clone()), bank);
    engine.measure_parts();
    let mut left = (minutes * 60.0 * f64::from(engine.sample_rate())) as usize;
    let mut block = vec![0.0f32; 2 * 4096];
    while left > 0 {
        let frames = left.min(4096);
        engine.render(&mut block[..2 * frames]);
        left -= frames;
    }
    engine.part_levels()
}

/// What one sound of a piece measures, played through once: how loud it
/// is in each section played, in LUFS, and when it clicks, in seconds.
#[derive(Clone, Default)]
struct Alone {
    levels: Vec<f64>,
    clicks: Vec<f64>,
}

/// Plays a piece through once with only the sounds `heard` names, and
/// measures it over each of `passages`, the sections as that render
/// plays them. The render is the one the renderer writes when it is told
/// nothing but which sounds to keep: the default seed, for loudspeakers.
fn alone(piece: &Piece, passages: &[Passage], heard: Heard, bank: Option<&SoundBank>) -> Alone {
    let config = AmbientConfig::default();
    let mut engine = engine(config, Some(piece.clone()), bank);
    engine.set_heard(heard);
    let rate = f64::from(engine.sample_rate());
    let lasts = passages
        .last()
        .map_or(0.0, |last| last.starts + last.seconds);
    let (mut meter, mut clicks) = (Meter::new(rate), Clicks::new(rate));
    let mut left = (lasts * rate) as usize;
    let mut block = vec![0.0f32; 2 * 4096];
    while left > 0 {
        let frames = left.min(4096);
        let out = &mut block[..2 * frames];
        engine.render(out);
        meter.hear(out);
        clicks.hear(out);
        left -= frames;
    }
    Alone {
        levels: passages
            .iter()
            .map(|passage| meter.between(passage.starts, passage.starts + passage.seconds))
            .collect(),
        clicks: clicks.found().to_vec(),
    }
}

/// A moment of a piece as it is said: `1:04`.
fn clock(seconds: f64) -> String {
    format!("{}:{:02}", seconds as u64 / 60, seconds as u64 % 60)
}

/// The sounds made of strokes. A stroke is a jump by design, so a click
/// is not looked for in them; and it is over in a moment, so that its
/// loudness, measured over four tenths of a second, says little of how
/// well it is heard: they are not marked as far under another line.
const STRUCK: [&str; 2] = ["drums", "keys"];

/// A section shorter than this, in seconds, is too short for the level
/// of a line in it to be said.
const TOO_SHORT: f64 = 1.0;

/// A length in bars as it is said: `4`, or `1.5`.
fn bars(bars: f64) -> String {
    let said = format!("{bars:.2}");
    said.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn main() -> ExitCode {
    let (mut seeds, mut minutes, mut surge) = (3u64, 4.0f64, 6.0f64);
    // Whether a held note that comes back fails the command: only when
    // the caller says how much is too much.
    let (mut least, mut back, mut guarded) = (2.0f64, 2.0f64, false);
    // How long a note a take adds must sound against another to be
    // said, in steps: a beat. And whether a bass off its chord fails the
    // command.
    let (mut added, mut on_chord) = (4usize, false);
    // How far under the whole a sound is taken to have died.
    let mut died = RUNG_OUT;
    // The line that carries the melody, how far it may fall from one
    // section to the next, and how far a line may stand under the
    // loudest of its section, in decibels. Neither fails the command
    // unless the caller says how much is too much; nor does a click,
    // unless the caller wants none.
    let mut melody = String::from("lead");
    let (mut fall, mut fall_guarded) = (4.0f64, false);
    let (mut below, mut below_guarded) = (20.0f64, false);
    let mut no_clicks = false;
    let mut files = Vec::new();
    let mut lists = Vec::new();
    // The recorded instruments the pieces ask for, if a bank is named:
    // without one, each is heard as what stands in for it.
    let mut bank: Option<SoundBank> = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--soundfont" || arg == "--piano" {
            let Some(file) = args.next() else {
                eprintln!("{arg} wants a file");
                return ExitCode::from(2);
            };
            let read = if arg == "--piano" {
                SoundBank::open_measured_piano(&file)
            } else {
                SoundBank::open(&file).map_err(|error| error.to_string())
            };
            match read {
                // A second bank is laid over the first, as the player
                // and the renderer lay it: its instruments are played in
                // place of the first's.
                Ok(read) => {
                    bank = Some(match bank.take() {
                        Some(under) => under.improved_by(read),
                        None => read,
                    });
                }
                Err(error) => {
                    eprintln!("{error}");
                    return ExitCode::from(2);
                }
            }
            continue;
        }
        if arg == "--melody" {
            let Some(name) = args.next() else {
                eprintln!("--melody wants the name of a line, as in --melody lead2");
                return ExitCode::from(2);
            };
            melody = name.to_lowercase();
            continue;
        }
        if arg == "--playlist" {
            let Some(file) = args.next() else {
                eprintln!("--playlist wants a playlist file");
                return ExitCode::from(2);
            };
            match Playlist::open(&file) {
                Ok(playlist) => lists.push((file, playlist)),
                Err(error) => {
                    eprintln!("{error}");
                    return ExitCode::from(2);
                }
            }
            continue;
        }
        let mut number = |what: &str| -> Option<f64> {
            let value = args.next().and_then(|value| value.parse().ok());
            if value.is_none() {
                eprintln!("{arg} wants {what}");
            }
            value
        };
        let read = match arg.as_str() {
            "--seeds" => number("a number of seeds").map(|n| seeds = n.max(1.0) as u64),
            "--minutes" => number("minutes").map(|n| minutes = n),
            "--surge" => number("decibels").map(|n| surge = n),
            "--held" => number("seconds").map(|n| least = n),
            "--back" => number("decibels").map(|n| {
                back = n;
                guarded = true;
            }),
            "--added" => number("steps").map(|n| added = n.max(1.0) as usize),
            "--died" => number("decibels").map(|n| died = n),
            "--fall" => number("decibels").map(|n| {
                fall = n;
                fall_guarded = true;
            }),
            "--under" => number("decibels").map(|n| {
                below = n;
                below_guarded = true;
            }),
            "--on-chord" => {
                on_chord = true;
                Some(())
            }
            "--no-clicks" => {
                no_clicks = true;
                Some(())
            }
            flag if flag.starts_with("--") => {
                eprintln!(
                    "usage: check [--seeds N] [--minutes M] [--surge DB] [--held S] [--back DB] [--added STEPS] [--on-chord] [--died DB] [--melody LINE] [--fall DB] [--under DB] [--no-clicks] [--soundfont FILE.sf2]... [--piano FILE] [--playlist FILE]... [PIECE ...]"
                );
                None
            }
            _ => {
                files.push(arg.clone());
                Some(())
            }
        };
        if read.is_none() {
            return ExitCode::from(2);
        }
    }

    // What the pieces named here share, each named by an « album »
    // line: such a file holds motifs, sounds and backings and is no
    // piece, and `pieces/*.txt` names it with the rest.
    let shared: Vec<std::path::PathBuf> = files
        .iter()
        .flat_map(|file| Piece::sources(file).into_iter().skip(1))
        .collect();
    let mut subjects = Vec::new();
    for file in &files {
        if shared
            .iter()
            .any(|album| album == std::path::Path::new(file))
        {
            eprintln!("{file}: not a piece, passed over");
            continue;
        }
        match Piece::open(file) {
            Ok(piece) => subjects.push(Subject {
                name: piece.title().to_string(),
                piece: Some(piece),
                style: Style::Ambient,
            }),
            // The same file named without its parts has motifs and
            // sounds and no section. It is passed over; any other fault
            // stops.
            Err(error) if error.line == 0 && error.message.contains("has no section") => {
                eprintln!("{file}: not a piece, passed over");
            }
            Err(error) => {
                eprintln!("{file}: {error}");
                return ExitCode::from(2);
            }
        }
    }
    if files.is_empty() && lists.is_empty() {
        for (name, style) in [("ambient", Style::Ambient), ("lofi", Style::Lofi)] {
            subjects.push(Subject {
                name: format!("the {name} style"),
                piece: None,
                style,
            });
        }
    }

    // Every render is its own job, taken in turn by as many threads as
    // the machine has cores.
    let jobs: Vec<(usize, u64)> = (0..subjects.len())
        .flat_map(|subject| (1..=seeds).map(move |seed| (subject, seed)))
        .collect();
    let next = AtomicUsize::new(0);
    let measured = Mutex::new(vec![Vec::<(u64, Levels)>::new(); subjects.len()]);
    let threads = std::thread::available_parallelism().map_or(4, usize::from);
    std::thread::scope(|scope| {
        for _ in 0..threads.min(jobs.len()) {
            scope.spawn(|| {
                while let Some((subject, seed)) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
                    if let Some(levels) =
                        measure(&subjects[*subject], *seed, minutes, bank.as_ref())
                    {
                        measured.lock().unwrap()[*subject].push((*seed, levels));
                    }
                }
            });
        }
    });
    let measured = measured.into_inner().unwrap();

    if !subjects.is_empty() {
        println!(
            "{seeds} seeds, {minutes} minutes each; marked above {surge} dB. Loudness in LUFS.\n"
        );
        println!(
            "{:<24} {:>8} {:>8} {:>8} {:>7} {:>6}  worst seed, where",
            "piece", "whole", "usual", "loudest", "surge", "peak"
        );
    }
    let mut marked = 0;
    for (subject, mut renders) in subjects.iter().zip(measured) {
        if renders.is_empty() {
            println!("{:<24} silent", subject.name);
            continue;
        }
        renders.sort_by_key(|(seed, _)| *seed);
        let mean = |of: fn(&Levels) -> f64| {
            renders.iter().map(|(_, levels)| of(levels)).sum::<f64>() / renders.len() as f64
        };
        let (seed, worst) = renders
            .iter()
            .max_by(|a, b| a.1.surge().total_cmp(&b.1.surge()))
            .expect("a render");
        let peak = renders.iter().map(|(_, l)| l.peak).fold(f64::MIN, f64::max);
        let mark = if worst.surge() > surge {
            marked += 1;
            "  <<"
        } else {
            ""
        };
        println!(
            "{:<24} {:>8.1} {:>8.1} {:>8.1} {:>7.1} {:>6.1}  seed {seed} at {}:{:02}{mark}",
            subject.name,
            mean(|levels| levels.loudness),
            mean(|levels| levels.usual),
            worst.loudest,
            worst.surge(),
            peak,
            worst.at as u64 / 60,
            worst.at as u64 % 60,
        );
    }
    if marked > 0 {
        println!("\n{marked} marked: a stretch stands more than {surge} dB above the piece.");
    }

    // The held notes: the longest of each line, alone, heard both ways.
    let mut returned = 0;
    let mut said = false;
    for subject in &subjects {
        let Some(piece) = &subject.piece else {
            continue;
        };
        for held in piece.held(least) {
            if !said {
                said = true;
                println!(
                    "\nHeld notes of {least} s or more, alone; marked when one comes back by more than {back} dB.\n"
                );
                println!(
                    "{:<24} {:<10} {:>6} {:>9} {:>11}",
                    "piece", "line", "held", "speakers", "headphones"
                );
            }
            let speakers = returning(&held, Spatial::Stereo, bank.as_ref());
            let headphones = returning(&held, Spatial::Binaural, bank.as_ref());
            let mark = if speakers.max(headphones) > back {
                returned += 1;
                "  <<"
            } else {
                ""
            };
            println!(
                "{:<24} {:<10} {:>5.1}s {:>8.1}  {:>10.1}{mark}",
                subject.name, held.line, held.seconds, speakers, headphones
            );
        }
    }
    if returned > 0 {
        println!(
            "\n{returned} marked: a held note falls and comes back, as if played again. Listen for it; see the top of this tool."
        );
    }

    // The harmony, read from what is written: nothing is rendered.
    let (mut off, mut starts, mut adds) = (Vec::new(), 0, Vec::new());
    for subject in &subjects {
        let Some(piece) = &subject.piece else {
            continue;
        };
        let (found, looked) = piece.bass_off_chord();
        starts += looked;
        off.extend(found.into_iter().map(|found| (&subject.name, found)));
        let found = piece.added_by_takes(added);
        adds.extend(found.into_iter().map(|found| (&subject.name, found)));
    }
    if starts > 0 && off.is_empty() {
        println!(
            "\nThe bass is on the chord at each of the {starts} places a chord starts over it."
        );
    }
    if !off.is_empty() {
        println!("\nThe bass off its chord, of {starts} places a chord starts over it:\n");
        println!(
            "{:<24} {:<12} {:>4}  {:<5} {:<24} {:>5}",
            "piece", "section", "bar", "bass", "chord", "times"
        );
        for (name, found) in &off {
            println!(
                "{:<24} {:<12} {:>4}  {:<5} {:<24} {:>5}",
                name, found.section, found.bar, found.bass, found.chord, found.times
            );
        }
        println!(
            "\n{} marked: a chord starts over a bass note it does not have. It may be meant, as another chord: listen for it.",
            off.len()
        );
    }
    if !adds.is_empty() {
        println!(
            "\nNotes a take adds a semitone from a note that sounds with it, for {added} steps or more:\n"
        );
        println!(
            "{:<24} {:<12} {:>4}  {:<10} {:<24} {:>7}  takes",
            "piece", "section", "bar", "line", "adds", "for"
        );
        for (name, found) in &adds {
            let side = if found.above { "over" } else { "under" };
            println!(
                "{:<24} {:<12} {:>4}  {:<10} {:<24} {:>6.2}s  {} of {}",
                name,
                found.section,
                found.bar,
                found.line,
                format!(
                    "{} {side} {} {}",
                    found.note, found.against.0, found.against.1
                ),
                found.seconds,
                found.takes.0,
                found.takes.1
            );
        }
        println!(
            "\n{} marked: a take plays what the line does not write. It is one pass among several: stay on the section to hear it.",
            adds.len()
        );
    }

    // The tracks that come round again, read from what is written too.
    let rounds: Vec<_> = subjects
        .iter()
        .filter_map(|subject| Some((&subject.name, subject.piece.as_ref()?.comes_round())))
        .flat_map(|(name, found)| found.into_iter().map(move |found| (name, found)))
        .collect();
    let cut = |how: &Round| matches!(how, Round::Cut { .. });
    if rounds.iter().any(|(_, found)| cut(&found.how)) {
        println!("\nTracks whose length does not divide their section's:\n");
        println!(
            "{:<24} {:<12} {:<10} {:>6} {:>4}  {:<16} {:>5}",
            "piece", "section", "track", "bars", "of", "last pass", "plays"
        );
        for (name, found) in &rounds {
            let Round::Cut { bars: kept } = found.how else {
                continue;
            };
            println!(
                "{:<24} {:<12} {:<10} {:>6} {:>4}  {:<16} {:>5}",
                name,
                found.section,
                found.track,
                bars(found.bars),
                found.of,
                format!("bar {}, for {}", found.bar, bars(kept)),
                found.plays
            );
        }
        println!(
            "\n{} marked: the last pass of a track is cut short by the end of its section. It may be meant, as a figure that turns against the bar: listen to that bar.",
            rounds.iter().filter(|(_, found)| cut(&found.how)).count()
        );
    }
    if rounds.iter().any(|(_, found)| !cut(&found.how)) {
        println!(
            "\nTracks that come round once every other track of their section has started its last note:\n"
        );
        println!(
            "{:<24} {:<12} {:<10} {:>6} {:>4}  {:<16} {:>5}",
            "piece", "section", "track", "bars", "of", "comes round", "plays"
        );
        for (name, found) in rounds.iter().filter(|(_, found)| !cut(&found.how)) {
            println!(
                "{:<24} {:<12} {:<10} {:>6} {:>4}  {:<16} {:>5}",
                name,
                found.section,
                found.track,
                bars(found.bars),
                found.of,
                format!("on bar {}", found.bar),
                found.plays
            );
        }
        println!(
            "\n{} marked: from that bar on, nothing new is heard but what the track says again. A pattern of a bar is written to; a track written short of its section by mistake is heard a second time. Listen to the end of the section.",
            rounds.iter().filter(|(_, found)| !cut(&found.how)).count()
        );
    }

    // How each ends: played through, and followed until it has died.
    let through: Vec<(&str, Through)> = subjects
        .iter()
        .filter_map(|subject| {
            Some((
                subject.name.as_str(),
                Through::Piece(subject.piece.as_ref()?),
            ))
        })
        .chain(lists.iter().map(|(file, playlist)| {
            let name = match playlist.title() {
                "" => file.as_str(),
                title => title,
            };
            (name, Through::Playlist(playlist))
        }))
        .collect();
    let next = AtomicUsize::new(0);
    let rung = Mutex::new(vec![None; through.len()]);
    std::thread::scope(|scope| {
        for _ in 0..threads.min(through.len()) {
            scope.spawn(|| loop {
                let at = next.fetch_add(1, Ordering::Relaxed);
                let Some((_, played)) = through.get(at) else {
                    break;
                };
                let found = ringing(played, died, bank.as_ref());
                rung.lock().unwrap()[at] = found;
            });
        }
    });
    let rung = rung.into_inner().unwrap();
    if rung.iter().any(Option::is_some) {
        println!(
            "\nPlayed through once, and a playlist to its end: from the last thing each writes, how long to its end, and how long it rings, until the sound is {died} dB under the whole for good.\n"
        );
        println!(
            "{:<24} {:>7}  {:<30} {:>10} {:>7}",
            "piece", "lasts", "last note", "to its end", "rings"
        );
        for ((name, played), found) in through.iter().zip(&rung) {
            let Some((ending, seconds)) = found else {
                continue;
            };
            println!(
                "{:<24} {:>4}:{:02}  {:<30} {:>9.1}s {:>7}{}",
                name,
                ending.lasts as u64 / 60,
                ending.lasts as u64 % 60,
                format!("{}, bar {} of {}", ending.track, ending.bar, ending.section),
                ending.lasts - ending.starts,
                seconds.map_or("-".to_string(), |seconds| format!("{seconds:.1}s")),
                if matches!(played, Through::Playlist(_)) {
                    "  (playlist)"
                } else {
                    ""
                },
            );
        }
        println!(
            "\nA « - » is a sound still above that at its end: a piece alone is cut there, where a playlist that ends takes its last piece down to silence. These are numbers and no marks: how long an ending should ring is for an ear to say."
        );
    }

    // The generated parts, each where its compressor sits: one render
    // of each piece that has some.
    let cast: Vec<(&str, &Piece)> = subjects
        .iter()
        .filter_map(|subject| Some((subject.name.as_str(), subject.piece.as_ref()?)))
        .filter(|(_, piece)| !piece.parts().is_empty())
        .collect();
    let next = AtomicUsize::new(0);
    let levels = Mutex::new(vec![Vec::new(); cast.len()]);
    std::thread::scope(|scope| {
        for _ in 0..threads.min(cast.len()) {
            scope.spawn(|| loop {
                let at = next.fetch_add(1, Ordering::Relaxed);
                let Some((_, piece)) = cast.get(at) else {
                    break;
                };
                let found = parts(piece, minutes, bank.as_ref());
                levels.lock().unwrap()[at] = found;
            });
        }
    });
    if !cast.is_empty() {
        println!(
            "\nEach generated part where a `squeeze` sits, all its loops together, over {minutes} minutes of the default seed. In decibels under the engine's full level, as a `squeeze` counts its threshold: the highest the part reached, and what it is while it sounds. « taken » is the most a part's `squeeze` turned it down."
        );
    }
    for ((name, piece), levels) in cast.iter().zip(levels.into_inner().unwrap()) {
        let named = piece.parts();
        let wide = named.iter().map(|(part, _)| part.len());
        let wide = wide.max().unwrap_or(0).max(12);
        println!(
            "\n{name}\n\n{:<wide$} {:>8} {:>7} {:>7}",
            "part", "loudest", "usual", "taken"
        );
        let said = |level: f64| {
            if level.is_finite() {
                format!("{level:.1}")
            } else {
                ".".to_string()
            }
        };
        for ((part, _), level) in named.iter().zip(levels) {
            println!(
                "{part:<wide$} {:>8} {:>7} {:>7}",
                said(level.loudest),
                said(level.usual),
                level.taken.map_or_else(String::new, said)
            );
        }
        let rate = AmbientConfig::default().sample_rate;
        let stood: Vec<String> = piece
            .players(bank.as_ref(), rate)
            .into_iter()
            .filter(|(part, asks, heard)| {
                asks != heard && named.iter().any(|(name, _)| name == part)
            })
            .map(|(part, asks, heard)| format!("{part} ({asks}, as {heard})"))
            .collect();
        if !stood.is_empty() {
            println!(
                "\n  Heard as what stands in for them, and measured as that: {}.",
                stood.join(", ")
            );
        }
    }
    if !cast.is_empty() {
        println!(
            "\nThese are numbers and no marks. A `squeeze` set a few decibels under a part's loudest evens its loudest notes only; one set near its usual level evens all of it. A stand-in is not as loud as the recorded instrument: set a threshold on what a listener with the bank hears."
        );
    }

    // Each line alone, section by section: one render of the piece
    // played through for the whole of it, and one for each of its sounds.
    let written: Vec<(&str, &Piece, Vec<Passage>, Vec<String>)> = subjects
        .iter()
        .filter_map(|subject| {
            let piece = subject.piece.as_ref()?;
            let passages = piece.played(1, AmbientConfig::default().seed);
            // The place is the atmosphere's, and no line of the piece.
            let lines: Vec<String> = Heard::used(piece)
                .into_iter()
                .filter(|name| name != "place")
                .collect();
            (!passages.is_empty()).then_some((subject.name.as_str(), piece, passages, lines))
        })
        .collect();
    // The whole comes first, then the lines in the order a listener
    // finds them.
    let jobs: Vec<(usize, Option<usize>)> = written
        .iter()
        .enumerate()
        .flat_map(|(piece, (.., lines))| {
            std::iter::once((piece, None))
                .chain((0..lines.len()).map(move |line| (piece, Some(line))))
        })
        .collect();
    let next = AtomicUsize::new(0);
    let heard = Mutex::new(vec![Alone::default(); jobs.len()]);
    std::thread::scope(|scope| {
        for _ in 0..threads.min(jobs.len()) {
            scope.spawn(|| loop {
                let at = next.fetch_add(1, Ordering::Relaxed);
                let Some((piece, line)) = jobs.get(at) else {
                    break;
                };
                let (_, piece, passages, lines) = &written[*piece];
                let sounds = match line {
                    Some(line) => Heard::only(Some(piece), &[lines[*line].as_str()])
                        .expect("a sound of the piece"),
                    None => Heard::ALL,
                };
                let found = alone(piece, passages, sounds, bank.as_ref());
                heard.lock().unwrap()[at] = found;
            });
        }
    });
    let mut heard = heard.into_inner().unwrap().into_iter();
    let (mut fallen, mut unheard, mut clicked) = (0, 0, 0);
    if !written.is_empty() {
        println!(
            "\nEach line alone, section by section, as the piece is played through once. Loudness in LUFS; a « . » is a line that gives no sound there. Marked: `{melody}` more than {fall} dB under what it was in the section before; a line more than {below} dB under the loudest of a section it plays in; a click on a line that is not struck."
        );
    }
    for (name, piece, passages, lines) in &written {
        let whole = heard.next().expect("the whole");
        let alone: Vec<Alone> = lines
            .iter()
            .map(|_| heard.next().expect("a line"))
            .collect();
        let wide: Vec<usize> = lines.iter().map(|line| line.len().max(6) + 2).collect();
        let longest = passages.iter().map(|passage| passage.section.len());
        let named = longest.max().unwrap_or(0).max(12);
        println!("\n{name}\n");
        print!("{:<named$} {:>5} {:>7}", "section", "at", "whole");
        for (line, wide) in lines.iter().zip(&wide) {
            print!("{line:>wide$}");
        }
        println!();
        let said = |level: f64| {
            if level.is_finite() {
                format!("{level:.1}")
            } else {
                ".".to_string()
            }
        };
        for (at, passage) in passages.iter().enumerate() {
            print!(
                "{:<named$} {:>5} {:>7}",
                passage.section,
                clock(passage.starts),
                said(whole.levels[at])
            );
            for (alone, wide) in alone.iter().zip(&wide) {
                print!("{:>wide$}", said(alone.levels[at]));
            }
            println!();
        }
        // Whether a line plays in a section: it starts something written
        // there, and the section is long enough to be measured. What is
        // cast and not written, the loops, the band's players and the
        // drone, is never known to: its level is said and nothing more.
        let plays = |line: usize, at: usize| {
            passages[at].seconds >= TOO_SHORT
                && passages[at].plays.iter().any(|sound| *sound == lines[line])
        };
        let mut marks = Vec::new();
        // The melody, from each section to the next.
        if let Some(line) = lines.iter().position(|line| *line == melody) {
            let levels: Vec<Option<f64>> = (0..passages.len())
                .map(|at| plays(line, at).then_some(alone[line].levels[at]))
                .collect();
            for (before, fell) in falls(&levels).into_iter().enumerate() {
                let Some(fell) = fell.filter(|fell| *fell > fall) else {
                    continue;
                };
                fallen += 1;
                let passage = &passages[before + 1];
                marks.push(format!(
                    "{} at {}: {melody} falls {fell:.1} dB from {}",
                    passage.section,
                    clock(passage.starts),
                    passages[before].section
                ));
            }
        }
        // The lines of each section, against the loudest there.
        for (at, passage) in passages.iter().enumerate() {
            let levels: Vec<Option<f64>> = (0..lines.len())
                .map(|line| {
                    let level = alone[line].levels[at];
                    (plays(line, at) || level.is_finite()).then_some(level)
                })
                .collect();
            for (line, found) in under(&levels).into_iter().enumerate() {
                let judged = plays(line, at) && !STRUCK.contains(&lines[line].as_str());
                let Some((by, loudest)) = found.filter(|(by, _)| judged && *by > below) else {
                    continue;
                };
                unheard += 1;
                marks.push(if by.is_finite() {
                    format!(
                        "{} at {}: {} is {by:.1} dB under {}",
                        passage.section,
                        clock(passage.starts),
                        lines[line],
                        lines[loudest]
                    )
                } else {
                    format!(
                        "{} at {}: {} plays and gives no sound",
                        passage.section,
                        clock(passage.starts),
                        lines[line]
                    )
                });
            }
        }
        // The clicks, by line.
        for (line, alone) in lines.iter().zip(&alone) {
            if alone.clicks.is_empty() || STRUCK.contains(&line.as_str()) {
                continue;
            }
            clicked += alone.clicks.len();
            let first: Vec<String> = alone
                .clicks
                .iter()
                .take(5)
                .map(|at| format!("{}:{:05.2}", *at as u64 / 60, at % 60.0))
                .collect();
            marks.push(format!(
                "{line} clicks {} time{}, {}at {}",
                alone.clicks.len(),
                if alone.clicks.len() == 1 { "" } else { "s" },
                if alone.clicks.len() > first.len() {
                    "first "
                } else {
                    ""
                },
                first.join(", ")
            ));
        }
        if !marks.is_empty() {
            println!();
        }
        for mark in marks {
            println!("  {mark}  <<");
        }
        // A line that asks for a recorded instrument and is heard as
        // something else was measured as that.
        let rate = AmbientConfig::default().sample_rate;
        let stood: Vec<String> = piece
            .players(bank.as_ref(), rate)
            .into_iter()
            .filter(|(_, asks, heard)| asks != heard)
            .map(|(line, asks, heard)| format!("{line} ({asks}, as {heard})"))
            .collect();
        if !stood.is_empty() {
            println!(
                "\n  Heard as what stands in for them, and measured as that: {}.",
                stood.join(", ")
            );
        }
    }
    if fallen > 0 {
        println!(
            "\n{fallen} marked: the melody is quieter than it was in the section before. A verse may be quieter than its refrain; a melody that falls further than the rest is heard to fall away. Listen across that change of section."
        );
    }
    if unheard > 0 {
        println!(
            "\n{unheard} marked: a line is far under the loudest of its section. It may be meant, as a colour behind the rest: listen for it there, with `--solo` on the `play` example to know what to listen for."
        );
    }
    if clicked > 0 {
        println!(
            "\n{clicked} marked: a line jumps in one sample by far more than it moves anywhere near, which is heard as a click. Listen to the line alone at that moment, with `--from` and `--solo` on the `render` example."
        );
    }
    if marked > 0
        || (guarded && returned > 0)
        || (on_chord && !off.is_empty())
        || (fall_guarded && fallen > 0)
        || (below_guarded && unheard > 0)
        || (no_clicks && clicked > 0)
    {
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
