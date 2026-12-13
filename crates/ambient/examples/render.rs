//! Renders a stretch of a piece to a WAV file, to listen to it: 32-bit
//! float, or 16-bit with `--bits 16`, which every player reads.
//!
//! ```text
//! cargo run -p traceline-score --release --example render -- \
//!     --seed 7 --minutes 5 --out target/ambient/ambient-7.wav
//! ```
//!
//! Add `--style ambient|lofi|folk|pulse` for the generated style (`--lofi` still
//! selects lofi), `--piece FILE` for a written piece, `--binaural` for the headphone placement, `--atmosphere noir` (or
//! thriller, scifi, forest, cave, fireside, tavern, action) and `--intensity 0.8` for the mood, and
//! `--density 0.2` (sparse) to `--density 0.9` (full).
//!
//! `--from 1:35` starts the render at that time in the piece, which is
//! then exactly what it is there: with `--minutes 0.25`, the fifteen
//! seconds around a moment marked while listening. `--near 190:00` goes
//! there quickly instead, for a piece of hours: the same place in the
//! piece, but not the same sound to the bit. `--solo lead,bass`
//! renders those sounds alone and `--mute drums` the piece without them,
//! by the names the player's `solo` lists: one sound of a piece in a file
//! of its own, to be measured or mixed elsewhere.
//!
//! `--stems FOLDER` renders a piece in tracks: the piece to `--out` as
//! ever, and each of its sounds to a file named after it in that folder,
//! with its own share of the echo and of the reverberation. The tracks
//! are made together, each turned down, bent and widened as the whole
//! is, so that laid one over the other at the same level they are the
//! piece; the last line printed says how near. A sound rendered with
//! `--solo` is not that: it goes alone through the limiter and the
//! widening. Keep the 32 bits for tracks to be mixed elsewhere.
//!
//! ```text
//! cargo run -p traceline-score --release --example render -- \
//!     --piece target/ambient/score-pack/pieces/lantern.txt \
//!     --stems target/ambient/lantern-stems --out target/ambient/lantern.wav
//! ```
//!
//! `--soundfont FILE.sf2` gives the sampled instruments a piece asks for,
//! with the `soundfont` feature, and `--piano FILE` a piano measured and
//! written down as a table by `tools/piano-model`, which then plays a
//! sampled piano in place of the bank's, or of the engine's own where
//! there is no bank. `--recording NAME=FILE.wav` gives a recording
//! from outside that a piece calls by that name, 16-bit PCM, as many
//! times as there are recordings; a line whose recording is not given is
//! silent. A recorded voice that shapes a line, which a piece names with
//! `spoken recording NAME`, is given the same way; without it the line
//! sounds as written.
//!
//! `--playlist FILE` renders a playlist instead. One that ends, its last
//! entry counted in passes and `repeat no`, is rendered whole and to its
//! end unless `--minutes` says otherwise: an album, in one file.
//!
//! ```text
//! cargo run -p traceline-score --release --example render -- \
//!     --playlist target/ambient/score-pack/playlists/nebula.txt --bits 16 \
//!     --out target/ambient/nebula.wav
//! ```
//!
//! `--finish` gives the render what a record is given before it is
//! published: the loudness streaming services play at (-14 LUFS, or
//! `--loudness -16`), no peak above `--ceiling -1` decibels, and a gentle
//! compressor (`--glue 0` to `1`, 0.5 unless said). The piece is rendered
//! three times for it. A whole playlist finished this way keeps its quiet
//! parts quieter than its loud ones. `--clip 3` flattens up to that many
//! decibels of a peak instead of turning the whole mix down for it: for
//! music with drums finished loud, which otherwise dips on every drum.

use std::fs::File;
use std::io::{BufWriter, Write};
use traceline_score::finish::{finish, Finish};
use traceline_score::{
    AmbientConfig, AmbientEngine, Atmosphere, Heard, Piece, Playlist, PlaylistRun, SoundBank,
    Spatial, Style, Tracks,
};

/// What fills a buffer with the next stretch of a render.
type Source<'a> = Box<dyn FnMut(&mut [f32]) + 'a>;

/// A time as it is written: seconds, or minutes and seconds.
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

/// The sounds named in a list, between commas, for the piece rendered.
fn sounds(piece: Option<&Piece>, flag: &str, list: &str) -> Heard {
    let names: Vec<&str> = list.split(',').filter(|name| !name.is_empty()).collect();
    Heard::only(piece, &names).unwrap_or_else(|error| {
        eprintln!("{flag}: {error}");
        std::process::exit(1);
    })
}

/// The noise that rounding to 16 bits is hidden in: two draws of a small
/// generator, whose difference is spread like a triangle.
struct Dither(u64);

impl Dither {
    fn new() -> Self {
        Self(0x2545_F491_4F6C_DD1D)
    }

    fn draw(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }

    /// Writes samples as they are for 32 bits, rounded for 16.
    fn write(&mut self, file: &mut impl Write, samples: &[f32], bits: u16) -> std::io::Result<()> {
        for sample in samples {
            if bits == 32 {
                file.write_all(&sample.to_le_bytes())?;
            } else {
                let rounded = (sample * 32767.0 + self.draw() - self.draw()).round();
                file.write_all(&(rounded.clamp(-32768.0, 32767.0) as i16).to_le_bytes())?;
            }
        }
        Ok(())
    }
}

/// Starts a stereo WAV file that will hold `data_bytes` of samples.
fn begin(
    path: &str,
    sample_rate: u32,
    bits: u16,
    data_bytes: u32,
) -> std::io::Result<BufWriter<File>> {
    let mut file = BufWriter::new(File::create(path)?);
    file.write_all(b"RIFF")?;
    file.write_all(&(36 + data_bytes).to_le_bytes())?;
    file.write_all(b"WAVEfmt ")?;
    file.write_all(&16u32.to_le_bytes())?;
    // IEEE float, or whole numbers for 16 bits.
    file.write_all(&(if bits == 32 { 3u16 } else { 1u16 }).to_le_bytes())?;
    file.write_all(&2u16.to_le_bytes())?; // stereo
    file.write_all(&sample_rate.to_le_bytes())?;
    file.write_all(&(sample_rate * 2 * u32::from(bits / 8)).to_le_bytes())?;
    file.write_all(&(2 * bits / 8).to_le_bytes())?;
    file.write_all(&bits.to_le_bytes())?;
    file.write_all(b"data")?;
    file.write_all(&data_bytes.to_le_bytes())?;
    Ok(file)
}

/// Renders a piece and each of its sounds at once: the piece through
/// `write`, as any render, and one file for each sound in `folder`,
/// named after it. Says how far the files, added up, are from the piece.
fn in_tracks(
    tracks: &mut Tracks,
    folder: &str,
    frames: u64,
    (sample_rate, bits, data_bytes): (u32, u16, u32),
    write: &mut impl FnMut(&[f32]) -> std::io::Result<()>,
) -> std::io::Result<()> {
    std::fs::create_dir_all(folder)?;
    let mut files = Vec::new();
    for name in tracks.names() {
        let path = format!("{folder}/{name}.wav");
        files.push((
            begin(&path, sample_rate, bits, data_bytes)?,
            Dither::new(),
            path,
        ));
    }
    let mut whole = [0.0f32; 2048];
    let mut alone = vec![vec![0.0f32; whole.len()]; files.len()];
    let (mut apart, mut energy) = (0.0f64, 0.0f64);
    let mut remaining = frames;
    while remaining > 0 {
        let count = remaining.min(whole.len() as u64 / 2) as usize;
        let samples = &mut whole[..count * 2];
        tracks.render(samples, &mut alone);
        for (at, sample) in samples.iter().enumerate() {
            let sum: f32 = alone.iter().map(|track| track[at]).sum();
            apart += f64::from(sum - sample).powi(2);
            energy += f64::from(*sample).powi(2);
        }
        write(samples)?;
        for ((file, dither, _), track) in files.iter_mut().zip(&alone) {
            dither.write(file, &track[..count * 2], bits)?;
        }
        remaining -= count as u64;
    }
    for (file, _, path) in &mut files {
        file.flush()?;
        println!("{path}");
    }
    if energy > 0.0 && apart > 0.0 {
        println!(
            "added up, the tracks are the piece to {:.1} dB under it",
            10.0 * (energy / apart).log10()
        );
    } else {
        println!("added up, the tracks are the piece");
    }
    Ok(())
}

/// How long a piece that ends is heard for, from where the engine stands:
/// the seconds until it is over and a whole second has gone by with
/// nothing above a ten-thousandth of full scale, two minutes after its
/// end at most. The engine is played that far.
fn dies_after(engine: &mut AmbientEngine) -> f64 {
    let rate = engine.sample_rate() as usize;
    let mut second = vec![0.0f32; 2 * rate];
    let (mut seconds, mut since) = (0u32, 0u32);
    loop {
        let over = engine.over();
        engine.render(&mut second);
        seconds += 1;
        if over {
            since += 1;
            if since > 120 || second.iter().all(|sample| sample.abs() < 1e-4) {
                return f64::from(seconds);
            }
        }
    }
}

fn main() -> std::io::Result<()> {
    let mut seed = 1u64;
    let mut minutes: Option<f64> = None;
    let mut bits = 32u16;
    let mut sample_rate = 48_000u32;
    let mut out = String::from("ambient.wav");

    let mut spatial = Spatial::Stereo;
    let mut style = Style::Ambient;
    let mut atmosphere = Atmosphere::NEUTRAL;
    let mut intensity = 0.5f32;
    let mut density = 0.5f32;
    let mut piece: Option<Piece> = None;
    let mut bank: Option<SoundBank> = None;
    let mut playlist: Option<Playlist> = None;
    let mut finishing: Option<Finish> = None;
    let mut from = 0.0f64;
    let mut near: Option<f64> = None;
    // The sounds to hear alone and those to leave out, as they are
    // written: they are read against the piece once all flags are.
    let mut solo: Option<String> = None;
    let mut mute: Option<String> = None;
    // The folder that takes one file for each sound, if asked.
    let mut stems: Option<String> = None;

    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        if flag == "--binaural" {
            spatial = Spatial::Binaural;
            continue;
        }
        if flag == "--lofi" {
            style = Style::Lofi;
            continue;
        }
        if flag == "--finish" {
            finishing.get_or_insert_with(Finish::default);
            continue;
        }
        let value = args.next().unwrap_or_default();
        let finishing = &mut finishing;
        let mut finish_with = |set: fn(&mut Finish, f64)| {
            value
                .parse()
                .map(|v| set(finishing.get_or_insert_with(Finish::default), v))
                .is_ok()
        };
        let ok = match flag.as_str() {
            "--style" => Style::named(&value).map(|v| style = v).is_some(),
            "--seed" => value.parse().map(|v| seed = v).is_ok(),
            "--playlist" => match Playlist::open(&value) {
                Ok(read) => {
                    playlist = Some(read);
                    true
                }
                Err(error) => {
                    eprintln!("{error}");
                    std::process::exit(1);
                }
            },
            "--soundfont" => match SoundBank::open(&value) {
                // A second bank is laid over the first: its instruments
                // are played in place of the first's.
                Ok(read) => {
                    bank = Some(match bank.take() {
                        Some(under) => under.improved_by(read),
                        None => read,
                    });
                    true
                }
                Err(error) => {
                    eprintln!("{error}");
                    std::process::exit(1);
                }
            },
            "--recording" => {
                // A recording from outside, under the name a piece calls
                // it by: laid over the bank as the others are.
                let read = value
                    .split_once('=')
                    .ok_or_else(|| {
                        "--recording wants a name and a file, as in --recording break=FILE.wav"
                            .to_string()
                    })
                    .and_then(|(name, file)| SoundBank::open_recording(name, file));
                match read {
                    Ok(read) => {
                        bank = Some(match bank.take() {
                            Some(under) => under.improved_by(read),
                            None => read,
                        });
                        true
                    }
                    Err(error) => {
                        eprintln!("{error}");
                        std::process::exit(1);
                    }
                }
            }
            "--piano" => match SoundBank::open_measured_piano(&value) {
                // A measured piano is laid over the bank, wherever it
                // comes among the banks: it plays the piano in place of
                // theirs.
                Ok(read) => {
                    bank = Some(match bank.take() {
                        Some(under) => under.improved_by(read),
                        None => read,
                    });
                    true
                }
                Err(error) => {
                    eprintln!("{error}");
                    std::process::exit(1);
                }
            },
            "--minutes" => value.parse().map(|v| minutes = Some(v)).is_ok(),
            "--bits" => match value.as_str() {
                "16" => {
                    bits = 16;
                    true
                }
                "32" => true,
                _ => false,
            },
            "--loudness" => finish_with(|finish, v| finish.loudness = v),
            "--ceiling" => finish_with(|finish, v| finish.ceiling = v),
            "--glue" => finish_with(|finish, v| finish.glue = v),
            "--clip" => finish_with(|finish, v| finish.clip = v),
            "--rate" => value.parse().map(|v| sample_rate = v).is_ok(),
            "--intensity" => value.parse().map(|v| intensity = v).is_ok(),
            "--density" => value.parse().map(|v| density = v).is_ok(),
            "--piece" => match Piece::open(&value) {
                Ok(read) => {
                    piece = Some(read);
                    true
                }
                Err(error) => {
                    eprintln!("{value}: {error}");
                    std::process::exit(1);
                }
            },
            "--atmosphere" => Atmosphere::named(&value).map(|v| atmosphere = v).is_some(),
            "--out" => {
                out = value.clone();
                !value.is_empty()
            }
            "--from" => time(&value).map(|seconds| from = seconds).is_some(),
            "--near" => time(&value).map(|seconds| near = Some(seconds)).is_some(),
            "--solo" => {
                solo = Some(value.clone());
                !value.is_empty()
            }
            "--mute" => {
                mute = Some(value.clone());
                !value.is_empty()
            }
            "--stems" => {
                stems = Some(value.clone());
                !value.is_empty()
            }
            _ => false,
        };
        if !ok {
            let names: Vec<&str> = Atmosphere::NAMED.iter().map(|(name, _)| *name).collect();
            eprintln!(
                "usage: render [--seed N] [--minutes M] [--rate HZ] [--binaural] [--style ambient|lofi|folk|pulse] [--lofi] [--piece FILE] [--soundfont FILE.sf2]... [--piano FILE] [--recording NAME=FILE.wav]... [--playlist FILE] \
                 [--atmosphere {}] [--intensity 0..1] [--density 0..1] \
                 [--from TIME] [--near TIME] [--solo NAMES] [--mute NAMES] [--stems FOLDER] \
                 [--finish] [--loudness LUFS] [--ceiling DB] [--glue 0..1] [--clip DB] [--bits 16|32] [--out FILE]",
                names.join("|")
            );
            std::process::exit(2);
        }
    }

    let config = AmbientConfig {
        seed,
        style,
        sample_rate,
        spatial,
        atmosphere,
        intensity,
        density,
    };
    // A playlist is rendered through: a place to start from and a choice
    // of sounds are for one piece.
    if playlist.is_some() && (from > 0.0 || near.is_some() || solo.is_some() || mute.is_some()) {
        eprintln!("--from, --near, --solo and --mute are for a piece, not for a playlist");
        std::process::exit(2);
    }
    // The tracks are those of one piece as it is, before it is finished:
    // finishing is done to the whole, and by whoever mixes the tracks.
    if stems.is_some()
        && (piece.is_none()
            || playlist.is_some()
            || finishing.is_some()
            || solo.is_some()
            || mute.is_some())
    {
        eprintln!("--stems is for a piece, without --playlist, --finish, --solo or --mute");
        std::process::exit(2);
    }
    let mut heard = Heard::ALL;
    if let Some(list) = &solo {
        heard = sounds(piece.as_ref(), "--solo", list);
    }
    if let Some(list) = &mute {
        heard = heard.without(sounds(piece.as_ref(), "--mute", list));
    }
    // What is rendered: a playlist, moving from entry to entry by the
    // clock, or one piece. Finishing hears it more than once, so this
    // starts it again from its first frame each time it is asked.
    let bare = || -> AmbientEngine {
        let mut engine = match (piece.clone(), &bank) {
            (piece, Some(bank)) => AmbientEngine::with_bank(config, piece, bank),
            (Some(piece), None) => AmbientEngine::with_piece(config, piece),
            (None, None) => AmbientEngine::new(config),
        };
        engine.set_heard(heard);
        engine
    };
    let one = || -> AmbientEngine {
        let mut engine = bare();
        match near {
            Some(near) => engine.start_near(near),
            None => engine.start_from(from),
        }
        engine
    };
    let open = || -> (u32, Source<'_>) {
        if let Some(playlist) = &playlist {
            let mut run = PlaylistRun::new(playlist, config, bank.as_ref());
            return (run.sample_rate(), Box::new(move |out| run.render(out)));
        }
        let mut engine = one();
        (
            engine.sample_rate(),
            Box::new(move |out| engine.render(out)),
        )
    };
    let sample_rate = open().0;
    // A playlist that ends is rendered to its end, with a moment of
    // silence after it, and so is a piece that ends, which is first
    // played through unheard to find where its sound has died; anything
    // else for the minutes asked, or three.
    let ends = playlist.is_none() && piece.as_ref().is_some_and(Piece::ends);
    let whole = match &playlist {
        Some(playlist) => playlist.whole_seconds(),
        None if ends && minutes.is_none() => {
            // Where its last step falls is found without sounding it,
            // and only its last minutes are played to hear it die.
            let end = bare().ends_after().unwrap_or(0.0);
            let begins = near.unwrap_or(from);
            let mut engine = bare();
            engine.start_near(end.max(begins));
            let reached = engine.frames_rendered() as f64 / f64::from(engine.sample_rate());
            Some(reached + dies_after(&mut engine) - begins)
        }
        None => None,
    };
    let minutes = match (minutes, whole) {
        (Some(minutes), _) => minutes,
        (None, Some(whole)) => (whole + 1.5) / 60.0,
        (None, None) => 3.0,
    };
    let frames = (minutes * 60.0 * f64::from(sample_rate)) as u64;
    let sample_bytes = u64::from(bits / 8);
    let data_bytes = u32::try_from(frames * 2 * sample_bytes).map_err(|_| {
        std::io::Error::new(std::io::ErrorKind::InvalidInput, "too long for a WAV file")
    })?;

    let mut file = begin(&out, sample_rate, bits, data_bytes)?;

    let (mut peak, mut energy) = (0.0f32, 0.0f64);
    let mut dither = Dither::new();
    let mut write = |samples: &[f32]| -> std::io::Result<()> {
        for sample in samples {
            peak = peak.max(sample.abs());
            energy += f64::from(sample * sample);
        }
        dither.write(&mut file, samples, bits)
    };
    let finished = match (&finishing, &stems) {
        (Some(settings), _) => Some(finish(
            settings,
            f64::from(sample_rate),
            frames,
            || open().1,
            &mut write,
        )?),
        (None, Some(folder)) => {
            let names = piece.as_ref().map(Heard::used).unwrap_or_default();
            let names: Vec<&str> = names.iter().map(String::as_str).collect();
            let mut tracks = Tracks::new(piece.as_ref(), &names, &bare).unwrap_or_else(|error| {
                eprintln!("--stems: {error}");
                std::process::exit(1);
            });
            tracks.each(|engine| match near {
                Some(near) => engine.start_near(near),
                None => engine.start_from(from),
            });
            in_tracks(
                &mut tracks,
                folder,
                frames,
                (sample_rate, bits, data_bytes),
                &mut write,
            )?;
            None
        }
        (None, None) => {
            let mut render = open().1;
            let mut block = [0.0f32; 2048];
            let mut remaining = frames;
            while remaining > 0 {
                let count = remaining.min(block.len() as u64 / 2) as usize;
                let samples = &mut block[..count * 2];
                render(samples);
                write(samples)?;
                remaining -= count as u64;
            }
            None
        }
    };
    file.flush()?;

    let rms = (energy / (frames * 2) as f64).sqrt();
    let seconds = frames / u64::from(sample_rate);
    println!(
        "{out}: seed {seed}, {}:{:02} at {sample_rate} Hz, {bits} bits, peak {peak:.3}, rms {rms:.3}",
        seconds / 60,
        seconds % 60
    );
    if let Some(finished) = finished {
        println!(
            "finished: {:.1} LUFS (from {:.1}, gain {:+.1} dB), true peak {:.1} dB, limiter down to {:.1} dB",
            finished.after, finished.before, finished.gain, finished.peak, -finished.limited
        );
    }
    Ok(())
}
