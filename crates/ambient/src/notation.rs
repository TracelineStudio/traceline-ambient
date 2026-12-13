//! The notation: the text a written piece is read from.
//!
//! It is meant to be written by hand or by a language model, read aloud
//! without a manual, and refused with a line number when it is wrong.
//!
//! The full reference, with every setting, limit and known gap, is in
//! `docs/notation.md` (and `docs/notation.fr.md` in French). In short:
//!
//! ```text
//! # A comment.
//! format 1              # the version of this notation
//! title Example
//! tempo 96              # beats per minute; a section may give its own
//! wind-profile breeze   # classic (default), breeze, gusts or whistle
//! loop theme            # where to go back to after the last section
//!
//! [sound lead]          # optional: how a machine is set
//! cutoff 1800
//! glide 0.08
//!
//! [intro]               # a section, played in the order written
//! bars 4
//! wind 0.8              # 0 to 1
//! strings: [d3 a3 d4 f4]:32 [bb2 f3 bb3 d4]:32
//!
//! [theme]
//! bars 8
//! echo 3                # the tape echo's time, in steps
//! sequence: d4 a4 d5 a4 f4 a4 d5 a4
//! bass: d2:6 - - d2:4 a2:4
//! lead: a4:4 ~d5:4 c5:2! a4:2 g4:4 | f4:6 g4:2 a4:8
//! kick:  x... .... x... ....
//! snare: .... x... .... x...
//! hat:   x.x. x.x. x.x. X.x.
//! ```
//!
//! **Time.** A step is a sixteenth note; a bar has sixteen. `name:4` lasts
//! four steps, a bare `name` one, and `name:1/2` half of one: a step is cut
//! in 2, 3, 4, 6 or 12. `-` is a rest. A `|` is optional and checked: what
//! stands before it must fill whole bars. A track shorter than its section
//! repeats; a track may also continue on several lines.
//!
//! **Notes** are a letter, an optional `#` or `b`, and an octave: `a4` is
//! 440 Hz, `c4` middle C, `bb3` the B flat below it. `!` after a note
//! accents it, `?` softens it, and `~` before a note slides the pitch into
//! it from the note before.
//!
//! **Curves.** In a section, `sequence.cutoff: 300 > 900` moves that
//! setting from 300 to 900 over the section, and `wind: 0.9 > 0.2` moves
//! the wind. Any setting of a sound may be moved this way.
//!
//! **The arpeggiator.** `arp: 1! 3 4 5 3` is a motif of ranks in the chord
//! the strings hold (or a `chords` track), 1 being its lowest note;
//! `arp.octave 1` moves it up and `arp.vary 0.15` lets it wander.
//! `arp.turn 0.3` turns it over now and then, and `arp.fill: 0.2 > 1` lets it
//! fill in through the section.
//!
//! **Not repeating.** `play intro main*2 main|rest` sets the order of the
//! sections, with repeats and choices, and an `or:` line under a track
//! gives another version of it, one of which is picked for each pass.
//!
//! **Tracks.** `sequence`, `bass` and `lead` take notes; `strings` takes
//! chords, notes between brackets; `kick`, `snare` and `hat` take a grid,
//! one character a step: `x` a hit, `X` an accent, `o` a soft one, `.` a
//! rest. Spaces in a grid are ignored.

use crate::atmosphere::Atmosphere;
use crate::conductor::{Harmony, Notes, Scale};
use crate::groove::Drum;
use crate::groove::{
    stacked, Entrances, Keyboard, PhraseEnd, Player, Rules, Tape, Weighted, MOST_PHRASE_BARS,
    PLAYERS, SEVENTH,
};
use crate::instrument::{Instrument, Label};
use crate::piece::{
    note_name, Aim, Arp, Bite, Curve, DrumKit, Home, Layer, Lfo, LfoShape, Like, Line, Machine,
    Mark, Named, Pass, Patch, Piece, Played, Section, Setting, Singer, Sits, Slot, Sounds, Table,
    Track, Vowel, Wave, What, WindProfile, BAR, CHORD, LINES, VOWELS_MOST,
};
use crate::rng::Rng;
use crate::score::{Contour, DroneLayer, Figure, Part, Score};
use crate::tuning::Tuning;
use crate::variation::{self, Ground, Tone, TAKES};
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

/// Why a piece could not be read, and on which line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PieceError {
    /// The line of the text, counted from 1; `0` for the piece as a whole.
    pub line: usize,
    pub message: String,
}

impl fmt::Display for PieceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.line == 0 {
            write!(f, "{}", self.message)
        } else {
            write!(f, "line {}: {}", self.line, self.message)
        }
    }
}

impl std::error::Error for PieceError {}

type Read<T> = Result<T, String>;

/// The version of the notation this code reads. A file says which one it
/// was written for with a `format` line; one that says nothing is taken to
/// be this one.
pub(crate) const FORMAT: u32 = 1;

const NORMAL: f32 = 0.6;
const ACCENT: f32 = 0.9;
const SOFT: f32 = 0.38;

/// The longest a section may be, in bars: a guard against a slip of the
/// finger, not a musical limit.
const MOST_BARS: usize = 4_096;

/// The highest rank an arpeggiator's motif may name: about six octaves of
/// a triad.
const MOST_RANK: usize = 24;

/// The most times in a row the play line may repeat a section.
const MOST_TIMES: usize = 64;

// Document opens charge both source material and the owned items it expands into.
const DOCUMENT_ITEMS: usize = 262_144;
const COMPLEX_DOCUMENT: &str =
    "the score is too complex to open as a document: simplify it or split it into smaller scores";

struct ParseBudget(Option<usize>);

impl ParseBudget {
    fn charge(&mut self, cost: impl FnOnce() -> usize) -> Read<()> {
        if let Some(left) = &mut self.0 {
            *left = left.checked_sub(cost()).ok_or(COMPLEX_DOCUMENT)?;
        }
        Ok(())
    }
}

/// The furthest one line moves a section from where it is written, in
/// semitones: two octaves.
const MOST_MOVED: i32 = 24;

/// The slowest and the fastest a piece or a section may be, in beats per
/// minute, whether its tempo is said once or moves.
const TEMPOS: (f32, f32) = (20.0, 300.0);

/// A note name as a MIDI note: `a4` is 69.
fn note(name: &str) -> Read<i32> {
    let wrong = || {
        format!("« {name} » is not a note: write a letter, an optional # or b, and an octave, as in f#3")
    };
    let mut chars = name.chars();
    let letter = chars.next().ok_or_else(wrong)?.to_ascii_lowercase();
    let mut class = match letter {
        'c' => 0,
        'd' => 2,
        'e' => 4,
        'f' => 5,
        'g' => 7,
        'a' => 9,
        'b' => 11,
        _ => return Err(wrong()),
    };
    let mut rest = chars.as_str();
    if let Some(after) = rest.strip_prefix('#') {
        class += 1;
        rest = after;
    } else if let Some(after) = rest.strip_prefix('b') {
        class -= 1;
        rest = after;
    }
    let octave: i32 = rest.parse().map_err(|_| wrong())?;
    let midi = 12 * (octave + 1) + class;
    if (12..=120).contains(&midi) {
        Ok(midi)
    } else {
        Err(format!("« {name} » is outside the range c0 to c9"))
    }
}

fn number<T: std::str::FromStr>(text: &str, what: &str) -> Read<T> {
    text.parse()
        .map_err(|_| format!("« {text} » is not {what}"))
}

/// Splits a line of notes into its tokens: whitespace separates them,
/// except between brackets.
fn tokens(text: &str) -> Read<Vec<&str>> {
    let mut found = Vec::new();
    let mut start = None;
    let mut bracket = false;
    for (at, character) in text.char_indices() {
        match character {
            '[' if bracket => return Err("a [ inside a chord".into()),
            '[' => bracket = true,
            ']' if !bracket => return Err("a ] with no [ before it".into()),
            ']' => bracket = false,
            _ => {}
        }
        if character.is_whitespace() && !bracket {
            if let Some(from) = start.take() {
                found.push(&text[from..at]);
            }
        } else if start.is_none() {
            start = Some(at);
        }
    }
    if bracket {
        return Err("a chord is never closed: a ] is missing".into());
    }
    if let Some(from) = start {
        found.push(&text[from..]);
    }
    Ok(found)
}

/// The pitch of a motif's note: a note of the keyboard, or a degree of the
/// piece's scale. Degree `0` is the tonic in the octave of middle C, `7`
/// the tonic above; `alter` raises or lowers it by semitones.
#[derive(Debug, Clone, Copy, PartialEq)]
enum MotifPitch {
    Note(i32),
    Degree { degree: i32, alter: i32 },
}

/// How finely a step can be cut: a length is a whole number of these
/// parts of one. Twelve, so that a half, a third, a quarter and a sixth
/// of a step are all whole.
const CUT: usize = 12;
/// The steps of a beat, which a group written in a drum grid fills.
const BEAT: usize = BAR / 4;

/// A group being written in a drum grid, between its braces.
#[derive(Default)]
struct Group {
    /// Its places: a stroke of some strength, or a silence.
    strokes: Vec<Option<f32>>,
    /// The place from which its strokes rise or fall, if they do, and
    /// whether they rise.
    leaning: Option<(usize, bool)>,
}

/// Gives the strokes of a roll the strengths of a rise, from a soft one
/// to an accented one, or of a fall, from an accented one to a soft one:
/// evenly, stroke after stroke, whatever each was written. The places
/// left silent stay silent.
fn lean(strokes: &mut [Option<f32>], rising: bool) -> Read<()> {
    let count = strokes.iter().flatten().count();
    if count < 2 {
        return Err(format!(
            "a roll rises or falls over two strokes or more, as in {{<xxxx}}: after its sign this one has {count}"
        ));
    }
    let (from, to) = if rising {
        (SOFT, ACCENT)
    } else {
        (ACCENT, SOFT)
    };
    for (index, stroke) in strokes.iter_mut().flatten().enumerate() {
        let along = index as f32 / (count - 1) as f32;
        *stroke = from * (1.0 - along) + to * along;
    }
    Ok(())
}

/// The length of a note as it is written: steps, and parts of a step.
/// Kept in twelfths of a step, the finest a step is cut.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Length(usize);

impl Length {
    /// A length written after a colon: a whole number of steps, or a
    /// fraction of them, as in `4`, `1/2` or `4/3`.
    fn written(text: &str) -> Read<Self> {
        let wrong = || {
            format!(
                "« {text} » is not a length: write a number of steps, as in 4, or a part of them, as in 1/2 for half a step or 4/3 for a third of four; a step is cut in 2, 3, 4, 6 or 12"
            )
        };
        let (steps, cut) = match text.split_once('/') {
            None => (text, 1),
            Some((steps, cut)) => (
                steps,
                cut.parse()
                    .ok()
                    .filter(|cut| [2, 3, 4, 6, 12].contains(cut))
                    .ok_or_else(wrong)?,
            ),
        };
        let steps: usize = steps.parse().map_err(|_| wrong())?;
        // No piece is that long, and nothing here may overflow.
        if steps > 1_000_000 {
            return Err(wrong());
        }
        Ok(Self(steps * CUT / cut))
    }

    /// So many whole steps.
    fn steps(steps: usize) -> Self {
        Self(steps * CUT)
    }

    /// How finely a step must be cut for this length to be a whole
    /// number of its parts: 1 for whole steps.
    fn cut(self) -> usize {
        CUT / gcd(CUT, self.0)
    }

    /// The length counted in parts of a step cut `fine` times, which
    /// must be fine enough for it.
    fn parts(self, fine: usize) -> usize {
        self.0 * fine / CUT
    }

    /// The length in whole steps, if it is one.
    fn whole(self) -> Option<usize> {
        self.0.is_multiple_of(CUT).then_some(self.0 / CUT)
    }

    /// As it would be written, and read aloud: `3`, `1/2`, `2 1/3`.
    fn said(self) -> String {
        let (steps, rest) = (self.0 / CUT, self.0 % CUT);
        let part = format!("{}/{}", rest / gcd(CUT, rest), CUT / gcd(CUT, rest));
        match (steps, rest) {
            (steps, 0) => steps.to_string(),
            (0, _) => part,
            (steps, _) => format!("{steps} {part}"),
        }
    }
}

fn gcd(a: usize, b: usize) -> usize {
    if b == 0 {
        a
    } else {
        gcd(b, a % b)
    }
}

/// One note of a motif, or a silence when it has no pitch.
#[derive(Debug, Clone, Copy, PartialEq)]
struct MotifNote {
    pitch: Option<MotifPitch>,
    steps: Length,
    velocity: f32,
    slide: bool,
}

/// The motifs a piece has named so far, and the key it is in: what a
/// track needs to know to play one.
#[derive(Default)]
struct Motifs {
    /// Each with its name and the line it starts on.
    named: Vec<(String, usize, Vec<MotifNote>)>,
    key: Option<(i32, Scale)>,
}

/// The words that follow a motif's name in a track and change how it is
/// played. A motif cannot be called by one of them.
const TRANSFORMS: [&str; 12] = [
    "up", "down", "slower", "faster", "mirror", "reversed", "first", "last", "plain", "varied",
    "busy", "in",
];

/// A motif a track asked for `varied`: where it sits in the version being
/// written, and what it is made of, so that the takes can be worked out
/// once the section's chords are known.
#[derive(Debug, Clone)]
struct Varied {
    line: usize,
    /// Its marks in the version: where they start, and how many.
    marks: (usize, usize),
    /// The step it starts on.
    at: usize,
    /// Its notes after the other words changed it, in degrees.
    notes: Vec<MotifNote>,
    amount: f32,
    /// Which way it strays: toward 1 by adding notes, toward 0 by taking
    /// them away.
    busy: f32,
    /// The scale it is played in, if the track says another than the
    /// key's.
    scale: Option<Scale>,
    layer: Layer,
}

/// The tonic of a key in the octave of middle C, as a MIDI note.
fn tonic_of(key: (i32, Scale)) -> i32 {
    60 + key.0.rem_euclid(12)
}

/// The MIDI note of a degree of the key: degree `0` is the tonic in the
/// octave of middle C, and a scale's own number of notes is an octave.
fn note_of_degree(key: (i32, Scale), degree: i32, alter: i32) -> i32 {
    let steps = key.1.steps();
    let notes = steps.len() as i32;
    tonic_of(key) + 12 * degree.div_euclid(notes) + steps[degree.rem_euclid(notes) as usize] + alter
}

/// A MIDI note as a degree of the key. A note outside the scale is the
/// nearest degree, raised or lowered: the one a semitone under it if
/// there is one, as a sharp is usually meant, else the one above.
fn degree_of_note(key: (i32, Scale), note: i32) -> (i32, i32) {
    let steps = key.1.steps();
    let notes = steps.len() as i32;
    let above = note - tonic_of(key);
    for alter in [0, 1, -1, 2, -2] {
        let from = above - alter;
        let (octave, class) = (from.div_euclid(12), from.rem_euclid(12));
        if let Some(index) = steps.iter().position(|step| *step == class) {
            return (notes * octave + index as i32, alter);
        }
    }
    // No scale here leaves a note further than that from one of its own.
    (notes * above.div_euclid(12), above.rem_euclid(12))
}

/// Whether a chord is written as a degree of the key rather than note by
/// note: a number, with or without the marks a motif gives a degree.
fn on_degree(written: &str) -> bool {
    written.starts_with(|first: char| first.is_ascii_digit())
}

/// A chord written as a degree of the key, as in `2:32`: the chord the
/// band builds there, root, third, fifth and seventh. The loops and an
/// arpeggiator read those four notes; the band is given the degree, and
/// says for itself where the notes sit and whether there is a ninth.
fn chord_on_degree(written: &str, kind: Kind, key: Option<(i32, Scale)>) -> Read<What> {
    let spelled = "write the chord's notes between brackets, as in [d3 a3 f4]:16";
    if kind == Kind::Chords {
        return Err(format!(
            "« {written} » is a degree of the key, which the chords track takes and the strings do not: for the strings, {spelled}"
        ));
    }
    if !written.bytes().all(|digit| digit.is_ascii_digit()) {
        return Err(format!(
            "« {written} »: a chord on a degree is its number alone, from 1 to 7, as in 2:16; the scale says its notes"
        ));
    }
    let degree = written
        .parse::<usize>()
        .ok()
        .filter(|degree| (1..=7).contains(degree))
        .ok_or_else(|| {
            format!("« {written} » is not a degree of the key: they go from 1, the tonic, to 7")
        })?;
    let Some((root, scale)) = key else {
        return Err(format!(
            "« {written} » is a degree of the key, and the piece names none: add a line such as « key d dorian » at the top, or {spelled}"
        ));
    };
    let Ok(scale) = <[i32; 7]>::try_from(scale.steps()) else {
        return Err(format!(
            "a chord on a degree is every other note of a scale of seven, and the key of the piece has fewer: {spelled}"
        ));
    };
    let harmony = Harmony {
        root: root.rem_euclid(12),
        scale,
    };
    let mut notes = [0; CHORD];
    notes[..SEVENTH].copy_from_slice(&stacked(&harmony, degree - 1)[..SEVENTH]);
    Ok(What::Chord {
        notes,
        count: SEVENTH,
        degree: Some(degree - 1),
    })
}

/// What a token of notes says beside its pitch: the pitch as written, its
/// length, its strength, and whether it is slid into.
fn timed(token: &str) -> Read<(&str, Length, f32, bool)> {
    let (token, velocity) = match token.strip_suffix('!') {
        Some(accented) => (accented, ACCENT),
        None => match token.strip_suffix('?') {
            Some(soft) => (soft, SOFT),
            None => (token, NORMAL),
        },
    };
    let (token, slide) = match token.strip_prefix('~') {
        Some(slid) => (slid, true),
        None => (token, false),
    };
    let (body, steps) = match token.rsplit_once(':') {
        Some((body, steps)) => (body, Length::written(steps)?),
        None => (token, Length::steps(1)),
    };
    // A mark written before the duration is the commonest slip.
    if let Some(bare) = body.strip_suffix(['!', '?']) {
        let mark = &body[bare.len()..];
        return Err(format!(
            "« {token} »: the {mark} goes after the duration, as in {bare}:{}{mark}",
            steps.said()
        ));
    }
    if steps.0 == 0 {
        return Err(format!(
            "« {token} » lasts no time: give it at least one step, or a part of one as in 1/2"
        ));
    }
    Ok((body, steps, velocity, slide))
}

/// A degree of the scale as a motif writes it: a number from 1, the
/// tonic, to 7; then `+` or `-` to raise or lower it a semitone; then a
/// `'` for each octave up or a `,` for each octave down.
fn degree_written(body: &str) -> Option<(i32, i32)> {
    let digits = body.chars().take_while(char::is_ascii_digit).count();
    let number: i32 = body[..digits]
        .parse()
        .ok()
        .filter(|n| (1..=7).contains(n))?;
    let mut rest = &body[digits..];
    let mut alter = 0;
    if let Some(after) = rest.strip_prefix('+') {
        (alter, rest) = (1, after);
    } else if let Some(after) = rest.strip_prefix('-') {
        (alter, rest) = (-1, after);
    }
    let mut octaves = 0;
    for mark in rest.chars() {
        match mark {
            '\'' => octaves += 1,
            ',' => octaves -= 1,
            _ => return None,
        }
    }
    Some((number - 1 + 7 * octaves, alter))
}

/// Adds what one line says to a motif.
fn motif_line(notes: &mut Vec<MotifNote>, length: &mut usize, text: &str) -> Read<()> {
    for token in tokens(text)? {
        if token == "|" {
            if !length.is_multiple_of(BAR * CUT) {
                return Err(format!(
                    "the bar before this | has {} steps, not {BAR}",
                    Length(*length % (BAR * CUT)).said()
                ));
            }
            continue;
        }
        let (body, steps, velocity, slide) = timed(token)?;
        let pitch = if body == "-" {
            None
        } else if let Some((degree, alter)) = degree_written(body) {
            Some(MotifPitch::Degree { degree, alter })
        } else if body.starts_with(|c: char| c.is_ascii_digit()) {
            return Err(format!(
                "« {body} » is not a degree: write a number from 1, the tonic, to 7, then + or - to raise or lower it, then ' or , for an octave up or down, as in 5 or 7+ or 1'"
            ));
        } else {
            Some(MotifPitch::Note(note(body)?))
        };
        if slide && pitch.is_none() {
            return Err("a ~ slides into a note, not into a silence".into());
        }
        notes.push(MotifNote {
            pitch,
            steps,
            velocity,
            slide,
        });
        *length += steps.0;
    }
    Ok(())
}

impl Motifs {
    fn find(&self, name: &str) -> Option<&[MotifNote]> {
        self.named
            .iter()
            .find(|(known, _, _)| known == name)
            .map(|(_, _, notes)| notes.as_slice())
    }

    /// A motif's notes, changed by the words that follow its name. With
    /// `in_degrees` they are brought to degrees of the scale whatever the
    /// words are, which is what a variation works on, and what another
    /// scale is played from: it says why, for a piece that names no key.
    fn changed(
        &self,
        name: &str,
        written: &[MotifNote],
        changes: &[&str],
        in_degrees: Option<&str>,
        limited: bool,
    ) -> Read<Vec<MotifNote>> {
        let mut notes = written.to_vec();
        let no_key = |why: &str| {
            format!(
                "« {name} » {why}, and the piece does not say its key: add a line such as « key d minor » at the top, before the motif is used"
            )
        };
        // Whether the motif must be thought of in degrees of the scale.
        let written_in_degrees = notes
            .iter()
            .any(|note| matches!(note.pitch, Some(MotifPitch::Degree { .. })));
        let moved = changes
            .iter()
            .any(|word| matches!(*word, "up" | "down" | "mirror"));
        if written_in_degrees || moved || in_degrees.is_some() {
            let key = self.key.ok_or_else(|| {
                no_key(if written_in_degrees {
                    "is written in degrees of the scale"
                } else if moved {
                    "is moved by degrees of the scale"
                } else {
                    in_degrees.unwrap_or("is thought of in degrees of the scale")
                })
            })?;
            // A degree is written as if a scale had seven notes; this one
            // may have fewer, and its octave is then fewer degrees.
            let size = key.1.steps().len() as i32;
            for note in &mut notes {
                match note.pitch {
                    Some(MotifPitch::Note(midi)) => {
                        let (degree, alter) = degree_of_note(key, midi);
                        note.pitch = Some(MotifPitch::Degree { degree, alter });
                    }
                    Some(MotifPitch::Degree { degree, alter }) => {
                        let (octave, step) = (degree.div_euclid(7), degree.rem_euclid(7));
                        if step >= size {
                            let scale = Scale::NAMED
                                .iter()
                                .find(|(_, scale)| *scale == key.1)
                                .map_or("this scale", |(name, _)| *name);
                            return Err(format!(
                                "« {name} » uses degree {}, and {scale} has only {size} notes",
                                step + 1
                            ));
                        }
                        note.pitch = Some(MotifPitch::Degree {
                            degree: size * octave + step,
                            alter,
                        });
                    }
                    None => {}
                }
            }
        }
        let mut words = changes.iter();
        while let Some(word) = words.next() {
            let mut count = |what: &str| -> Read<usize> {
                words
                    .next()
                    .and_then(|word| word.parse::<usize>().ok())
                    .filter(|count| (1..=64).contains(count))
                    .ok_or_else(|| {
                        format!("« {word} » is followed by {what}, as in « {name} {word} 3 »")
                    })
            };
            match *word {
                "up" | "down" => {
                    let by = count("a number of degrees of the scale")? as i32;
                    let by = if *word == "up" { by } else { -by };
                    for note in &mut notes {
                        if let Some(MotifPitch::Degree { degree, .. }) = &mut note.pitch {
                            *degree += by;
                        }
                    }
                }
                "mirror" => {
                    // Around its first note: what went up goes down.
                    let first = notes.iter().find_map(|note| match note.pitch {
                        Some(MotifPitch::Degree { degree, .. }) => Some(degree),
                        _ => None,
                    });
                    if let Some(first) = first {
                        for note in &mut notes {
                            if let Some(MotifPitch::Degree { degree, alter }) = &mut note.pitch {
                                *degree = 2 * first - *degree;
                                *alter = -*alter;
                            }
                        }
                    }
                }
                "reversed" => {
                    notes.reverse();
                    // A slide belongs to the note it leads into: read
                    // backwards it would lead out of it, and is dropped.
                    for note in &mut notes {
                        note.slide = false;
                    }
                }
                "slower" => {
                    for note in &mut notes {
                        if limited {
                            note.steps.0 = note.steps.0.checked_mul(2).ok_or(COMPLEX_DOCUMENT)?;
                        } else {
                            note.steps.0 *= 2;
                        }
                    }
                }
                "faster" => {
                    // Half a step exists, and half of that: what does
                    // not is a part of a step finer than its twelfth.
                    if notes.iter().any(|note| note.steps.0 % 2 == 1) {
                        return Err(format!(
                            "« {name} » cannot be played faster: half of one of its notes would be finer than a step can be cut, which is in 2, 3, 4, 6 or 12"
                        ));
                    }
                    for note in &mut notes {
                        note.steps.0 /= 2;
                    }
                }
                "first" | "last" => {
                    let wanted = count("a number of notes")?;
                    let sounding: Vec<usize> = notes
                        .iter()
                        .enumerate()
                        .filter(|(_, note)| note.pitch.is_some())
                        .map(|(index, _)| index)
                        .collect();
                    if wanted > sounding.len() {
                        return Err(format!(
                            "« {name} » has {} notes: {wanted} cannot be taken from it",
                            sounding.len()
                        ));
                    }
                    notes = if *word == "first" {
                        notes[..=sounding[wanted - 1]].to_vec()
                    } else {
                        notes[sounding[sounding.len() - wanted]..].to_vec()
                    };
                }
                "plain" => {
                    // Without the strengths it is written with. A motif is
                    // marked for the place where it is sung as it is;
                    // turned over, read backwards or played by another
                    // sound, the same accents fall on other notes.
                    for note in &mut notes {
                        note.velocity = NORMAL;
                    }
                }
                other => return Err(format!("« {other} » does not change a motif")),
            }
        }
        Ok(notes)
    }

    /// Notes of a motif brought to notes of the keyboard: its degrees are
    /// those of the key, or of `scale` on the key's tonic if the track
    /// plays it in another.
    fn sounded(
        &self,
        name: &str,
        notes: Vec<MotifNote>,
        scale: Option<Scale>,
    ) -> Read<Vec<(Option<i32>, MotifNote)>> {
        let no_key = |why: &str| {
            format!(
                "« {name} » {why}, and the piece does not say its key: add a line such as « key d minor » at the top, before the motif is used"
            )
        };
        let mut played = Vec::with_capacity(notes.len());
        for note in notes {
            let midi = match note.pitch {
                None => None,
                Some(MotifPitch::Note(midi)) => Some(midi),
                Some(MotifPitch::Degree { degree, alter }) => {
                    let key = self
                        .key
                        .ok_or_else(|| no_key("is written in degrees of the scale"))?;
                    Some(note_of_degree(
                        (key.0, scale.unwrap_or(key.1)),
                        degree,
                        alter,
                    ))
                }
            };
            if midi.is_some_and(|midi| !(12..=120).contains(&midi)) {
                return Err(format!(
                    "« {name} » played this way goes outside the range c0 to c9"
                ));
            }
            played.push((midi, note));
        }
        Ok(played)
    }
}

/// The kind of thing a track holds.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Notes(Layer),
    /// Chords the strings play.
    Chords,
    /// What the pad plays: chords, or notes one at a time.
    Stack,
    /// Chords nothing plays: the harmony an arpeggiator reads.
    Harmony,
    /// An arpeggiator's motif, written as ranks in the chord.
    Ranks,
    Grid(Drum),
    /// The pedal of whatever has one: the spans it is held down for.
    Pedal,
    /// What was just heard, said again: the spans it is said for.
    Again,
}

fn kind(name: &str) -> Option<Kind> {
    Some(match name {
        "sequence" => Kind::Notes(Layer::Sequence),
        "bass" => Kind::Notes(Layer::Bass),
        "lead" => Kind::Notes(Layer::Lead),
        "sequence2" => Kind::Notes(Layer::Sequence2),
        "lead2" => Kind::Notes(Layer::Lead2),
        "strings" => Kind::Chords,
        "pad" => Kind::Stack,
        "chords" => Kind::Harmony,
        "arp" => Kind::Ranks,
        "pedal" => Kind::Pedal,
        "again" => Kind::Again,
        "kick" => Kind::Grid(Drum::Kick),
        "snare" => Kind::Grid(Drum::Snare),
        "hat" => Kind::Grid(Drum::Hat),
        "clap" => Kind::Grid(Drum::Clap),
        "open" => Kind::Grid(Drum::Open),
        "crash" => Kind::Grid(Drum::Crash),
        _ => return None,
    })
}

/// The most a track may be late, and the most it may be loose, as shares
/// of a step. With the widest swing they stay short of the next step.
const MOST_LATE: f64 = 0.4;
const MOST_LOOSE: f64 = 0.3;

/// The most a track may be uneven: the share of its written strength a
/// note may gain or lose. At a half, a soft note may all but vanish and
/// a plain one reach an accent.
const MOST_UNEVEN: f64 = 0.5;

/// The place among the tracks of the one a `late` or `loose` line names.
fn sits_of(name: &str) -> Read<usize> {
    match kind(name) {
        Some(Kind::Notes(layer)) => Ok(Sits::of_layer(layer)),
        Some(Kind::Stack) => Ok(Sits::PAD),
        Some(Kind::Grid(drum)) => Ok(Sits::of_drum(drum)),
        Some(Kind::Chords) => Err(
            "the strings change chord on the step, at one strength: they cannot be late, loose or uneven. The tracks that can are sequence, sequence2, bass, lead, lead2, pad, kick, snare, hat, clap, open and crash".into(),
        ),
        _ => Err(format!(
            "« {name} » is not a track that can be late, loose or uneven: write sequence, sequence2, bass, lead, lead2, pad, kick, snare, hat, clap, open or crash"
        )),
    }
}

/// A `late` line: a track and how late its notes fall.
fn late_of(value: &str, sits: &mut [Sits; Sits::TRACKS]) -> Read<()> {
    let Some((name, amount)) = value.split_once(char::is_whitespace) else {
        return Err(format!(
            "« late {value} » does not say which track or by how much: write both, as in « late snare 0.12 »"
        ));
    };
    let track = sits_of(name)?;
    sits[track].late = range(amount.trim(), "how late a track is", 0.0, MOST_LATE)?.0;
    Ok(())
}

/// A `loose` line: how loose every track is, or the one it names.
fn loose_of(value: &str, sits: &mut [Sits; Sits::TRACKS]) -> Read<()> {
    match value.split_once(char::is_whitespace) {
        Some((name, amount)) => {
            let track = sits_of(name)?;
            sits[track].loose = range(amount.trim(), "how loose a track is", 0.0, MOST_LOOSE)?.0;
        }
        None => {
            let loose = range(value, "how loose the piece is", 0.0, MOST_LOOSE)?.0;
            for track in sits.iter_mut() {
                track.loose = loose;
            }
        }
    }
    Ok(())
}

/// An `uneven` line: how uneven every track is in strength, or the one
/// it names.
fn uneven_of(value: &str, sits: &mut [Sits; Sits::TRACKS]) -> Read<()> {
    match value.split_once(char::is_whitespace) {
        Some((name, amount)) => {
            let track = sits_of(name)?;
            sits[track].uneven = range(amount.trim(), "how uneven a track is", 0.0, MOST_UNEVEN)?.0;
        }
        None => {
            let uneven = range(value, "how uneven the piece is", 0.0, MOST_UNEVEN)?.0;
            for track in sits.iter_mut() {
                track.uneven = uneven;
            }
        }
    }
    Ok(())
}

/// A track being written, possibly over several lines.
#[derive(Clone)]
struct Draft {
    name: String,
    kind: Kind,
    /// Taken with a whole section by a `like` line: the first line the
    /// section writes for it replaces it rather than adds to it.
    taken: bool,
    /// The version being written.
    marks: Vec<Mark>,
    length: usize,
    /// How finely the track is counted: in steps while this is 1, in so
    /// many parts of a step once a note of it is shorter than one or
    /// falls between two. Everything the track has, the versions before
    /// this one too, is counted alike.
    fine: usize,
    /// The versions written before it, each closed by an `or:` line.
    earlier: Vec<Track>,
    /// The motifs asked for `varied` in the version being written, and in
    /// each of the earlier ones.
    varied: Vec<Varied>,
    earlier_varied: Vec<Vec<Varied>>,
    /// Whether a line of single notes has written a chord, and the line
    /// of the file that first did: a chord asks for an instrument, and
    /// the piece is told where if it gives none.
    chords: bool,
    chord_line: Option<usize>,
}

impl Draft {
    fn mark_cost(&self) -> usize {
        self.marks.len()
            + self
                .earlier
                .iter()
                .map(|track| track.marks.len() + 1)
                .sum::<usize>()
            + 1
    }

    fn variations(&self) -> impl Iterator<Item = &Varied> {
        self.varied
            .iter()
            .chain(self.earlier_varied.iter().flatten())
    }

    fn copy_cost(&self) -> usize {
        1 + self.name.len().div_ceil(8)
            + self.mark_cost()
            + self
                .variations()
                .map(|motif| motif.notes.len() + 1)
                .sum::<usize>()
    }

    /// Notes the line of the file just written, if it brought the
    /// track its first chord.
    fn written_on(&mut self, line: usize) {
        if self.chords && self.chord_line.is_none() {
            self.chord_line = Some(line);
        }
    }

    /// Counts the track at least `fine` times finer than a step, and
    /// everything written in it so far with it.
    fn refine(&mut self, fine: usize) {
        let fine = fine * self.fine / gcd(fine, self.fine);
        let finer = fine / self.fine;
        if finer == 1 {
            return;
        }
        self.fine = fine;
        self.length *= finer;
        let earlier = self.earlier.iter_mut();
        for track in earlier {
            track.length *= finer;
        }
        let marks = self.marks.iter_mut();
        let earlier = self.earlier.iter_mut().flat_map(|track| &mut track.marks);
        for mark in marks.chain(earlier) {
            mark.at *= finer;
            mark.steps *= finer;
        }
        let varied = self.varied.iter_mut();
        for motif in varied.chain(self.earlier_varied.iter_mut().flatten()) {
            motif.at *= finer;
        }
    }

    /// Counts the track no finer than what is written in it asks: a
    /// track taken from a section counted finer, or one whose fine notes
    /// were written over, is in whole steps again.
    fn coarsen(&mut self) {
        let tracks = self.earlier.iter().map(|track| track.length);
        let marks = self.marks.iter();
        let earlier = self.earlier.iter().flat_map(|track| &track.marks);
        let marks = marks.chain(earlier).flat_map(|mark| [mark.at, mark.steps]);
        let varied = self.varied.iter();
        let varied = varied.chain(self.earlier_varied.iter().flatten());
        let coarser = tracks
            .chain(marks)
            .chain(varied.map(|motif| motif.at))
            .fold(gcd(self.fine, self.length), gcd);
        if coarser <= 1 {
            return;
        }
        self.fine /= coarser;
        self.length /= coarser;
        for track in &mut self.earlier {
            track.length /= coarser;
        }
        let marks = self.marks.iter_mut();
        let earlier = self.earlier.iter_mut().flat_map(|track| &mut track.marks);
        for mark in marks.chain(earlier) {
            mark.at /= coarser;
            mark.steps /= coarser;
        }
        let varied = self.varied.iter_mut();
        for motif in varied.chain(self.earlier_varied.iter_mut().flatten()) {
            motif.at /= coarser;
        }
    }

    /// A length as the track counts it, the track counted finer first if
    /// the length asks for it.
    fn counted(&mut self, length: Length) -> usize {
        self.refine(length.cut());
        length.parts(self.fine)
    }

    /// A stretch of the track as it would be written: in steps and parts
    /// of a step.
    fn said(&self, length: usize) -> String {
        Length(length * CUT / self.fine).said()
    }

    /// Adds a group to a drum grid: strokes that share a beat between
    /// them, however many they are. Three are three to a beat, eight a
    /// beat of strokes half a step long. `None` is a place left silent.
    fn group(&mut self, drum: Drum, strokes: &[Option<f32>]) -> Read<()> {
        let count = strokes.len();
        let beat = BEAT * CUT;
        if count == 0 || !beat.is_multiple_of(count) {
            return Err(format!(
                "a group between braces fills a beat with its strokes, 2, 3, 4, 6, 8, 12, 16, 24 or 48 of them, as in {{xxx}} for three to a beat: this one has {count}"
            ));
        }
        let each = self.counted(Length(beat / count));
        for velocity in strokes {
            if let Some(velocity) = *velocity {
                self.marks.push(Mark {
                    at: self.length,
                    steps: each,
                    velocity,
                    what: What::Drum { drum },
                });
            }
            self.length += each;
        }
        Ok(())
    }

    /// Adds what one line says to the track. `motifs` are those the piece
    /// has named so far, which a track of notes may play.
    fn write(
        &mut self,
        text: &str,
        motifs: &Motifs,
        budget: &mut ParseBudget,
        line: usize,
    ) -> Read<()> {
        if let Kind::Grid(drum) = self.kind {
            budget.charge(|| text.len())?;
            let mut group: Option<Group> = None;
            for character in text.chars().filter(|c| !c.is_whitespace()) {
                let velocity = match character {
                    '|' if group.is_none() => continue,
                    '|' => {
                        return Err(
                            "a bar line has no place inside a group: close the group first, as in {xxx} |"
                                .into(),
                        )
                    }
                    '{' if group.is_none() => {
                        group = Some(Group::default());
                        continue;
                    }
                    '{' => {
                        return Err(
                            "a group is not written inside another: close the first with }, as in {xxx}{xxx}"
                                .into(),
                        )
                    }
                    '}' => {
                        let mut closed = group.take().ok_or(
                            "« } » closes a group that no « { » opened: a group is written {xxx}",
                        )?;
                        if let Some((from, rising)) = closed.leaning {
                            lean(&mut closed.strokes[from..], rising)?;
                        }
                        self.group(drum, &closed.strokes)?;
                        continue;
                    }
                    // A roll that rises or falls: the sign stands in a
                    // group, before the strokes it leans on.
                    '<' | '>' => match &mut group {
                        Some(open) if open.leaning.is_none() => {
                            open.leaning = Some((open.strokes.len(), character == '<'));
                            continue;
                        }
                        Some(_) => {
                            return Err(
                                "a group rises or falls once: one < or one > says it, as in {<xxxx}"
                                    .into(),
                            )
                        }
                        None => {
                            return Err(format!(
                                "« {character} » has no place outside a group: a roll that rises is written {{<xxxx}}, and one that falls {{>xxxx}}"
                            ))
                        }
                    },
                    'x' => Some(NORMAL),
                    'X' => Some(ACCENT),
                    'o' => Some(SOFT),
                    '.' | '-' => None,
                    other => {
                        return Err(format!(
                            "« {other} » has no place in a drum grid: use x, X, o and ., and braces around the strokes that share a beat, as in {{xxx}}"
                        ))
                    }
                };
                if let Some(open) = &mut group {
                    open.strokes.push(velocity);
                    continue;
                }
                // A grid is a character a step, however fine a track
                // taken with it was counted.
                if let Some(velocity) = velocity {
                    self.marks.push(Mark {
                        at: self.length,
                        steps: self.fine,
                        velocity,
                        what: What::Drum { drum },
                    });
                }
                self.length += self.fine;
            }
            if group.is_some() {
                return Err(
                    "a group opened with { is not closed on its line: write its strokes and a }, as in {xxx}"
                        .into(),
                );
            }
            return Ok(());
        }
        let written = tokens(text)?;
        let mut at = 0;
        while at < written.len() {
            let token = written[at];
            at += 1;
            if token == "|" {
                let bar = BAR * self.fine;
                if !self.length.is_multiple_of(bar) {
                    return Err(format!(
                        "the bar before this | has {} steps, not {BAR}",
                        self.said(self.length % bar)
                    ));
                }
                continue;
            }
            // A motif, by its name, and the words that change it.
            if let (Kind::Notes(layer), Some(written_notes)) = (self.kind, motifs.find(token)) {
                // The transformed notes can be retained for later takes as well as played now.
                budget.charge(|| written_notes.len().saturating_mul(3))?;
                let from = at;
                while at < written.len()
                    && (TRANSFORMS.contains(&written[at])
                        || (at > from && written[at].parse::<usize>().is_ok())
                        || (at > from && matches!(written[at - 1], "varied" | "busy" | "in")))
                {
                    at += 1;
                }
                // « varied » and its amount are not the motif's own: they
                // say how freely this track plays it.
                let mut changes = written[from..at].to_vec();
                let amount = match changes.iter().position(|word| *word == "varied") {
                    None => 0.0,
                    Some(place) => {
                        let amount = changes
                            .get(place + 1)
                            .and_then(|word| word.parse::<f32>().ok())
                            .filter(|amount| (0.0..=1.0).contains(amount))
                            .ok_or_else(|| {
                                format!(
                                    "« varied » is followed by how far from the motif to stray, from 0 to 1, as in « {token} varied 0.3 »"
                                )
                            })?;
                        changes.drain(place..place + 2);
                        if changes.contains(&"varied") {
                            return Err(format!(
                                "« {token} » is varied once: one « varied » says it all"
                            ));
                        }
                        amount
                    }
                };
                // « busy » says which way a varied motif strays.
                let busy = match changes.iter().position(|word| *word == "busy") {
                    None => variation::EVEN_HANDED,
                    Some(place) => {
                        let busy = changes
                            .get(place + 1)
                            .and_then(|word| word.parse::<f32>().ok())
                            .filter(|busy| (0.0..=1.0).contains(busy))
                            .ok_or_else(|| {
                                format!(
                                    "« busy » is followed by how readily notes are added, from 0 to 1, as in « {token} varied 0.3 busy 0.8 »"
                                )
                            })?;
                        changes.drain(place..place + 2);
                        if amount == 0.0 {
                            return Err(format!(
                                "« busy » says how « {token} » is varied: write « varied » and its amount before it"
                            ));
                        }
                        busy
                    }
                };
                // « in » says the scale this track plays the motif in, on
                // the piece's own tonic: its degrees are the same, the
                // notes are that scale's. It is how a figure is put on a
                // chord that is not of the key.
                let scale = match changes.iter().position(|word| *word == "in") {
                    None => None,
                    Some(place) => {
                        let scale = changes
                            .get(place + 1)
                            .and_then(|word| Scale::named(word))
                            .ok_or_else(|| {
                                format!(
                                    "« in » is followed by the scale to play the motif in, as in « {token} in harmonic-minor »; the scales are {}",
                                    scales()
                                )
                            })?;
                        changes.drain(place..place + 2);
                        if changes.contains(&"in") {
                            return Err(format!(
                                "« {token} » is played in one scale: one « in » says it all"
                            ));
                        }
                        Some(scale)
                    }
                };
                let in_degrees = if scale.is_some() {
                    Some("is played in another scale")
                } else if amount > 0.0 {
                    Some("is varied within the scale")
                } else {
                    None
                };
                let limited = budget.0.is_some();
                let notes = motifs.changed(token, written_notes, &changes, in_degrees, limited)?;
                if limited {
                    // A later transform can shorten a motif before it reaches the track.
                    let left = (MOST_BARS * BAR * CUT)
                        .saturating_sub(self.length.saturating_mul(CUT / self.fine));
                    notes.iter().try_fold(left, |left, note| {
                        left.checked_sub(note.steps.0).ok_or_else(|| {
                            format!("« {token} » makes this track longer than {MOST_BARS} bars: shorten the motif or split the section")
                        })
                    })?;
                }
                // A degree is the same note of both scales only if they
                // have as many: the fifth of five notes is not a fifth.
                if let (Some(scale), Some(key)) = (scale, motifs.key) {
                    let (here, home) = (scale.steps().len(), key.1.steps().len());
                    if here != home {
                        return Err(format!(
                            "« {token} » cannot be played in a scale of {here} notes: the key has {home}, and a degree of the one is not that degree of the other"
                        ));
                    }
                }
                if amount > 0.0 {
                    // A variation moves a note by a step and cuts it in
                    // steps: it has nothing to say of a part of one.
                    if notes.iter().any(|note| note.steps.whole().is_none()) {
                        return Err(format!(
                            "« {token} » cannot be varied as it is played here: one of its notes does not last a whole number of steps, and a variation moves and cuts notes by the step. Leave out « varied », or play it in whole steps"
                        ));
                    }
                    let sounding = notes.iter().filter(|note| note.pitch.is_some()).count();
                    self.varied.push(Varied {
                        line,
                        marks: (self.marks.len(), sounding),
                        at: self.length,
                        notes: notes.clone(),
                        amount,
                        busy,
                        scale,
                        layer,
                    });
                }
                for (midi, note) in motifs.sounded(token, notes, scale)? {
                    let steps = self.counted(note.steps);
                    if let Some(midi) = midi {
                        self.marks.push(Mark {
                            at: self.length,
                            steps,
                            velocity: note.velocity,
                            what: What::Note {
                                layer,
                                note: midi,
                                slide: note.slide,
                            },
                        });
                    }
                    self.length += steps;
                }
                continue;
            }
            let (body, steps, velocity, slide) = timed(token)?;
            if slide && (body == "-" || !matches!(self.kind, Kind::Notes(_) | Kind::Ranks)) {
                return Err(
                    "a ~ slides into a note: it goes before a note of the sequence, bass, lead or arp"
                        .into(),
                );
            }
            let what = match (self.kind, body) {
                (Kind::Chords | Kind::Harmony, "-") => Some(What::Chord {
                    notes: [0; CHORD],
                    count: 0,
                    degree: None,
                }),
                (_, "-") => None,
                (Kind::Ranks, rank) => {
                    let rank: usize = rank.parse().ok().filter(|rank| (1..=MOST_RANK).contains(rank)).ok_or_else(|| {
                        format!(
                            "« {rank} » is not a rank: an arp is written with numbers from 1 to {MOST_RANK}, 1 being the lowest note of the chord"
                        )
                    })?;
                    Some(What::Rank {
                        rank: rank - 1,
                        slide,
                    })
                }
                (kind @ (Kind::Chords | Kind::Harmony), chord) if on_degree(chord) => {
                    Some(chord_on_degree(chord, kind, motifs.key)?)
                }
                (kind @ (Kind::Chords | Kind::Harmony), chord) => {
                    let inside = chord
                        .strip_prefix('[')
                        .and_then(|rest| rest.strip_suffix(']'))
                        .ok_or_else(|| {
                            // The harmony may also be said by its degree.
                            let or_degree = if kind == Kind::Harmony {
                                ", or its degree in the key, as in 2:16"
                            } else {
                                ""
                            };
                            format!("« {chord} » is not a chord: write its notes between brackets, as in [d3 a3 f4]:16{or_degree}")
                        })?;
                    let mut notes = [0; CHORD];
                    let mut count = 0;
                    for name in inside.split_whitespace() {
                        if count == CHORD {
                            return Err(format!("a chord holds {CHORD} notes at most"));
                        }
                        notes[count] = note(name)?;
                        count += 1;
                    }
                    if count == 0 {
                        return Err("an empty chord: write - for a silence".into());
                    }
                    Some(What::Chord {
                        notes,
                        count,
                        degree: None,
                    })
                }
                (Kind::Stack, written) => {
                    let mut notes = [0; CHORD];
                    let mut count = 0;
                    match written.strip_prefix('[') {
                        // One note alone.
                        None => {
                            notes[0] = note(written)?;
                            count = 1;
                        }
                        Some(rest) => {
                            let inside = rest.strip_suffix(']').ok_or_else(|| {
                                format!("« {written} » is not a chord: write its notes between brackets, as in [d3 a3 f4]:16")
                            })?;
                            for name in inside.split_whitespace() {
                                if count == CHORD {
                                    return Err(format!("a chord holds {CHORD} notes at most"));
                                }
                                notes[count] = note(name)?;
                                count += 1;
                            }
                            if count == 0 {
                                return Err("an empty chord: write - for a silence".into());
                            }
                        }
                    }
                    Some(What::Stack { notes, count })
                }
                // A chord on a line is its notes struck together, each a
                // note of the line like any other: what plays the line
                // must hold several at once, which is seen to once the
                // piece has said what does.
                (Kind::Notes(layer), chord) if chord.starts_with('[') => {
                    let inside = chord
                        .strip_prefix('[')
                        .and_then(|rest| rest.strip_suffix(']'))
                        .ok_or_else(|| {
                            format!("« {chord} » is not a chord: write its notes between brackets, as in [d3 a3 f4]:16")
                        })?;
                    if slide {
                        return Err(
                            "a ~ slides into one note: it cannot stand before a chord".into()
                        );
                    }
                    let steps = self.counted(steps);
                    let from = self.marks.len();
                    for name in inside.split_whitespace() {
                        if self.marks.len() - from == CHORD {
                            return Err(format!("a chord holds {CHORD} notes at most"));
                        }
                        let note = note(name)?;
                        let twice = self.marks[from..]
                            .iter()
                            .any(|mark| matches!(mark.what, What::Note { note: other, .. } if other == note));
                        if twice {
                            return Err(format!(
                                "« {name} » is written twice in « {chord} »: a key is struck once in a chord"
                            ));
                        }
                        self.marks.push(Mark {
                            at: self.length,
                            steps,
                            velocity,
                            what: What::Note {
                                layer,
                                note,
                                slide: false,
                            },
                        });
                    }
                    match self.marks.len() - from {
                        0 => return Err("an empty chord: write - for a silence".into()),
                        1 => {}
                        _ => self.chords = true,
                    }
                    self.length += steps;
                    continue;
                }
                (Kind::Notes(layer), name) => Some(What::Note {
                    layer,
                    note: note(name).map_err(|error| {
                        // A word that is no note was meant as a motif.
                        if name.len() > 3 && name.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '_') {
                            format!("« {name} » is neither a note nor a motif of the piece: a motif is named above the section that plays it, as in [motif {name}]")
                        } else {
                            error
                        }
                    })?,
                    slide,
                }),
                (Kind::Grid(_), _) => None,
                // The pedal is down or it is up: « ped » and how long,
                // and a rest while it is up, which is read above.
                (Kind::Pedal, "ped") if velocity == NORMAL => Some(What::Pedal),
                (Kind::Pedal, "ped") => {
                    return Err(
                        "the pedal is down or up, at no strength: write ped and how long it is held, as in ped:16, without ! or ?"
                            .into(),
                    )
                }
                (Kind::Pedal, other) => {
                    return Err(format!(
                        "« {other} » has no place on the pedal: write ped and how long it is held down, as in ped:16, and - while it is up, as in -:4"
                    ))
                }
                // What was just heard is said again or it is not: « x »
                // and how long the slice is.
                (Kind::Again, "x") if velocity == NORMAL => Some(What::Again),
                (Kind::Again, "x") => {
                    return Err(
                        "what is said again is said as it was, at no strength: write x and how long the slice is, as in x:2, without ! or ?"
                            .into(),
                    )
                }
                (Kind::Again, other) => {
                    return Err(format!(
                        "« {other} » has no place on the again track: write x and how many steps of what was just heard are said again, as in x:2, and - where the piece plays on, as in -:8"
                    ))
                }
            };
            let steps = self.counted(steps);
            if let Some(what) = what {
                budget.charge(|| 1)?;
                self.marks.push(Mark {
                    at: self.length,
                    steps,
                    velocity,
                    what,
                });
            }
            self.length += steps;
        }
        Ok(())
    }
}

/// A section being written, or a backing: what a section would hold,
/// named to be taken and never played itself.
#[derive(Clone)]
struct SectionDraft {
    name: String,
    line: usize,
    backing: bool,
    /// Whether anything has been written in it yet: a `like` line comes
    /// first.
    begun: bool,
    /// The curves taken by a `like` line, which the section may still
    /// replace.
    taken_curves: Vec<Aim>,
    bars: Option<usize>,
    duration_line: Option<usize>,
    tempo: Option<f64>,
    wind: f32,
    echo: f64,
    tracks: Vec<Draft>,
    /// The track written last, which an `or:` line gives another version
    /// of.
    last_track: Option<usize>,
    curves: Vec<Curve>,
    arp_octave: i32,
    arp_vary: f32,
    arp_fill: Vec<f32>,
    arp_turn: f32,
    /// The parts the section asks for, and the line that says so.
    parts: Option<(usize, String)>,
    /// The drone's level, and the line that says so.
    drone: Option<(usize, f32)>,
    /// The band's players, and the line that says so.
    band: Option<(usize, [f32; PLAYERS])>,
    /// How many semitones higher than it is written the section sounds:
    /// what a `like` line brought, and what its own `higher` or `lower`
    /// line adds to that.
    moved: i32,
    /// The line of that `higher` or `lower`: a section says it once.
    moved_at: Option<usize>,
    /// Its length in minutes, where it says that and not its bars.
    minutes: Option<f64>,
    /// The key of its own, and the line that says so.
    key: Option<(usize, Home)>,
    /// The mood it is entered in, where it says.
    atmosphere: Option<Atmosphere>,
    intensity: Option<f32>,
    density: Option<f32>,
}

impl SectionDraft {
    fn copy_cost(&self) -> usize {
        1 + self.name.len().div_ceil(8)
            + self.tracks.iter().map(Draft::copy_cost).sum::<usize>()
            + self
                .curves
                .iter()
                .map(|curve| curve.points.len() + 1)
                .sum::<usize>()
            + self.arp_fill.len()
            + self.taken_curves.len()
            + self
                .parts
                .as_ref()
                .map_or(0, |(_, parts)| parts.len().div_ceil(8))
    }

    /// The key its degrees are read in: its own if it names a scale, the
    /// piece's if it says nothing, and none where it holds a tonic alone.
    fn degrees_in(&self, piece: Option<(i32, Scale)>) -> Option<(i32, Scale)> {
        match self.key {
            Some((_, home)) => home.scale.map(|scale| (home.root, scale)),
            None => piece,
        }
    }
}

/// A name with an optional level after a colon, as in `bass:0.8`.
fn levelled(word: &str) -> Read<(&str, f32)> {
    let Some((name, level)) = word.split_once(':') else {
        return Ok((word, 1.0));
    };
    let level: f32 = number(level, "a level")?;
    if !(0.0..=2.0).contains(&level) {
        return Err(format!("« {word} »: a level in a section goes from 0 to 2"));
    }
    Ok((name, level))
}

/// The players a section asks of the band: their names, each with a level
/// if it wants one, or `all`, or `none`.
fn band_of(value: &str) -> Read<[f32; PLAYERS]> {
    let mut band = [0.0; PLAYERS];
    for word in value.split_whitespace() {
        let (name, level) = levelled(word)?;
        match name {
            "none" => {}
            "all" => band.fill(level),
            _ => {
                let player = Player::NAMED
                    .iter()
                    .find(|(known, _)| *known == name)
                    .ok_or_else(|| {
                        format!(
                            "« {name} » is not a player of the band: they are keys, bass, hats, drums and melody; « all » and « none » are understood too"
                        )
                    })?
                    .1;
                band[player as usize] = level;
            }
        }
    }
    Ok(band)
}

/// What a section says of the generated parts, and on which lines.
struct Asked {
    parts: Option<(usize, String)>,
    drone_line: Option<usize>,
}

/// The scales a piece may name, as an error lists them.
fn scales() -> String {
    let scales: Vec<&str> = Scale::NAMED.iter().map(|(name, _)| *name).collect();
    scales.join(", ")
}

/// A key: a note name without an octave, and a scale.
fn key_of(value: &str) -> Read<(i32, Scale)> {
    let wrong = || {
        format!(
            "« {value} » is not a key: write a note and a scale, as in « key d minor »; the scales are {}",
            scales()
        )
    };
    let (root, scale) = value.split_once(char::is_whitespace).ok_or_else(wrong)?;
    // The note's own octave does not matter: only which of the twelve it is.
    let root = note(&format!("{root}4")).map_err(|_| wrong())?;
    let scale = Scale::named(scale.trim()).ok_or_else(wrong)?;
    Ok((root.rem_euclid(12), scale))
}

/// A key as a section says its own: a note and a scale, or the note
/// alone, which holds the tonic and leaves the mode to drift.
fn home_of(value: &str) -> Read<Home> {
    if value.split_whitespace().count() > 1 {
        let (root, scale) = key_of(value)?;
        return Ok(Home {
            root,
            scale: Some(scale),
        });
    }
    let root = note(&format!("{value}4")).map_err(|_| {
        format!(
            "« {value} » is not a key: write a note and a scale, as in « key a minor », or the note alone, as in « key a », to hold the tonic and let the mode drift"
        )
    })?;
    Ok(Home {
        root: root.rem_euclid(12),
        scale: None,
    })
}

/// A tuning: its name, and the note it is built on unless the piece has
/// a key to take it from.
fn tuning_of(value: &str, key: Option<(i32, Scale)>) -> Read<Tuning> {
    let names = || Tuning::names().collect::<Vec<_>>().join(", ");
    let mut words = value.split_whitespace();
    let name = words.next().unwrap_or_default();
    let tonic = match (words.next(), words.next()) {
        (Some(written), None) => Some(
            note(&format!("{written}4"))
                .map_err(|_| {
                    format!(
                        "« {written} » is not a note to build a tuning on: write one without its octave, as in « tuning {name} d »"
                    )
                })?
                .rem_euclid(12),
        ),
        (None, _) => key.map(|(root, _)| root),
        _ => {
            return Err(format!(
                "« {value} » is too much for a tuning: write its name and the note it is built on, as in « tuning just d »"
            ))
        }
    };
    if Tuning::named(name, 0).is_none() {
        return Err(format!(
            "« {name} » is not a tuning: the tunings are {}",
            names()
        ));
    }
    // The equal tuning is the same on every note.
    let tonic = match tonic {
        Some(tonic) => tonic,
        None if name == "equal" => 0,
        None => {
            return Err(format!(
                "« tuning {name} » does not say which note it is built on: write it, as in « tuning {name} d », or give the piece a key"
            ))
        }
    };
    Ok(Tuning::named(name, tonic).expect("the name was found above"))
}

/// How a piece finds the text of the album it names.
type Album<'a> = &'a dyn Fn(&str) -> Result<String, String>;

/// The album a piece names, and the line that names it: an `album` line
/// before the first block.
fn album_named(text: &str) -> Option<(usize, &str)> {
    for (index, raw) in text.lines().enumerate() {
        let content = raw.trim();
        if content.starts_with('[') {
            return None;
        }
        let mut words = content
            .split_whitespace()
            .take_while(|word| !word.starts_with('#'));
        if words.next() == Some("album") {
            return words.next().map(|name| (index + 1, name));
        }
    }
    None
}

enum Block {
    Top,
    Sound(String),
    Section,
    /// A motif being named: its lines are notes.
    Motif,
    /// A part of a generated piece.
    Part,
    /// The drone of a generated piece.
    Drone,
    /// A block of a groove's rules.
    Groove(GrooveBlock),
}

#[derive(Clone, Copy, PartialEq)]
enum GrooveBlock {
    Pulse,
    Chords,
    Keys,
    Bass,
    Melody,
    Tape,
}

/// A groove being written: each rule as far as the file has given it.
#[derive(Default)]
struct RulesDraft {
    /// The line the groove starts on, for what is found wrong at the end.
    line: usize,
    tempo: Option<(f64, f64)>,
    swing: Option<(f64, f64)>,
    entrances: [Option<f64>; 4],
    phrase_bars: Option<usize>,
    phrase_end: Option<PhraseEnd>,
    phrase_returns: Option<f64>,
    ninths: Option<f64>,
    openings: Option<Weighted<usize>>,
    chord_bars: Option<Weighted<usize>>,
    chord_moves: [Option<Weighted<usize>>; 7],
    key_places: Option<[i32; 5]>,
    keyboard: Option<Keyboard>,
    comping: Vec<Vec<usize>>,
    arpeggios: Vec<[usize; 8]>,
    bass_place: Option<i32>,
    melody_register: Option<(i32, i32)>,
    melody_steps: Option<Vec<usize>>,
    melody_answers: Option<f64>,
    melody_answer_level: Option<f32>,
    /// The tape's settings, in the order of [`TAPE_SETTINGS`].
    tape: [Option<f32>; 6],
}

/// The settings of a `[lofi tape]` block: each one's name, its lowest and
/// highest value, and what it is called when it is missing.
const TAPE_SETTINGS: [(&str, f64, f64, &str); 6] = [
    ("wow", 0.0, 4.0, "how far the tape wobbles"),
    ("saturation", 0.0, 1.0, "how hard the tape is driven"),
    ("hiss", 0.0, 1.0, "how much the tape hisses"),
    ("crackle", 0.0, 3.0, "how much the record crackles"),
    ("tone", 1000.0, 16000.0, "where the tape dulls"),
    ("chorus", 0.0, 1.0, "how much chorus the keys are given"),
];

/// A degree of the scale as the file counts it, from 1 for the tonic.
fn degree(text: &str) -> Read<usize> {
    let degree: usize = number(text, "a degree of the scale")?;
    if !(1..=7).contains(&degree) {
        return Err(format!(
            "« {text} »: the degrees of the scale go from 1, the tonic, to 7"
        ));
    }
    Ok(degree - 1)
}

/// A list of choices, each written `choice:weight`.
fn weighted(value: &str, choice: impl Fn(&str) -> Read<usize>) -> Read<Weighted<usize>> {
    let mut choices = Vec::new();
    for word in value.split_whitespace() {
        let (what, weight) = word.split_once(':').ok_or_else(|| {
            format!("« {word} »: each choice is written with its weight, as in 2:3")
        })?;
        let weight: f64 = number(weight, "a weight")?;
        if !(weight > 0.0 && weight <= 1000.0) {
            return Err(format!("« {word} »: a weight is above 0"));
        }
        choices.push((choice(what)?, weight));
    }
    if choices.is_empty() {
        return Err("at least one choice is needed, written with its weight, as in 2:3".into());
    }
    Ok(choices)
}

/// A bar written as a grid of sixteen: the steps marked `x`.
fn bar_steps(value: &str) -> Read<Vec<usize>> {
    let grid: Vec<char> = value.chars().filter(|c| !c.is_whitespace()).collect();
    if grid.len() != BAR {
        return Err(format!(
            "a bar is a grid of {BAR} steps, x for a step that may be played and . for the others: this one has {}",
            grid.len()
        ));
    }
    let mut steps = Vec::new();
    for (step, character) in grid.into_iter().enumerate() {
        match character {
            'x' | 'X' => steps.push(step),
            '.' | '-' => {}
            other => return Err(format!("« {other} » has no place in a grid: use x and .")),
        }
    }
    Ok(steps)
}

fn chance(value: &str, what: &str) -> Read<f64> {
    Ok(range(value, what, 0.0, 1.0)?.0)
}

fn set_groove(rules: &mut RulesDraft, block: GrooveBlock, key: &str, value: &str) -> Read<()> {
    let unknown =
        |expected: &str| Err(format!("« {key} » means nothing here: expected {expected}"));
    match block {
        GrooveBlock::Pulse => match key {
            "tempo" => rules.tempo = Some(range(value, "a tempo", 20.0, 300.0)?),
            "swing" => rules.swing = Some(range(value, "a swing", 0.0, 0.5)?),
            "bass" => rules.entrances[0] = Some(chance(value, "an entrance")?),
            "hats" => rules.entrances[1] = Some(chance(value, "an entrance")?),
            "drums" => rules.entrances[2] = Some(chance(value, "an entrance")?),
            "melody" => rules.entrances[3] = Some(chance(value, "an entrance")?),
            _ => return unknown("tempo, swing, or the entrance of bass, hats, drums or melody"),
        },
        GrooveBlock::Chords => match key {
            "phrase" => {
                let (bars, end) = match value.split_once(char::is_whitespace) {
                    Some((bars, end)) => (bars, end.trim()),
                    None => (value, ""),
                };
                let bars: usize = number(bars, "a number of bars")?;
                if !(1..=MOST_PHRASE_BARS).contains(&bars) {
                    return Err(format!(
                        "a phrase lasts between 1 and {MOST_PHRASE_BARS} bars"
                    ));
                }
                // The line says both: a piece that writes « phrase 8 »
                // and no more plays its last chord to its end, whatever
                // the style it takes the rest from does.
                rules.phrase_end = Some(match end {
                    "" => PhraseEnd::Over,
                    "cut" => PhraseEnd::Cut,
                    other => {
                        return Err(format!(
                            "« {other} » has no place after the bars of a phrase: write « cut » there, as in phrase 8 cut, to cut the last chord where the phrase ends, or nothing, and that chord is played to its end"
                        ))
                    }
                });
                rules.phrase_bars = Some(bars);
            }
            "returns" => rules.phrase_returns = Some(chance(value, "a chance")?),
            "ninths" => rules.ninths = Some(chance(value, "a chance")?),
            "open" => rules.openings = Some(weighted(value, degree)?),
            "lasts" => {
                rules.chord_bars = Some(weighted(value, |bars| {
                    let bars: usize = number(bars, "a number of bars")?;
                    if !(1..=16).contains(&bars) {
                        return Err("a chord lasts between 1 and 16 bars".into());
                    }
                    Ok(bars)
                })?);
            }
            "from" => {
                let (from, to) = value
                    .split_once(" to ")
                    .ok_or("a move is written « from 2 to 5:4 1:0.5 »: the degree left, then where the next chord may go, each with its weight")?;
                rules.chord_moves[degree(from.trim())?] = Some(weighted(to, degree)?);
            }
            _ => return unknown("phrase, returns, ninths, open, lasts or from"),
        },
        GrooveBlock::Keys => match key {
            "places" => {
                let notes: Vec<i32> = value
                    .split_whitespace()
                    .map(note)
                    .collect::<Read<Vec<i32>>>()?;
                let places: [i32; 5] = notes.try_into().map_err(|_| {
                    "the keys have five places, lowest first, for the root, the third, the fifth, the seventh and the ninth, as in g3 c#4 f4 a4 c#5"
                })?;
                if places.windows(2).any(|pair| pair[0] >= pair[1]) {
                    return Err("the places of the keys are written lowest first".into());
                }
                rules.key_places = Some(places);
            }
            "strike" => {
                let steps = bar_steps(value)?;
                if steps.is_empty() {
                    return Err("a way of striking marks at least one step with an x".into());
                }
                if rules.comping.len() == 32 {
                    return Err("the keys have 32 ways of striking at most".into());
                }
                rules.comping.push(steps);
            }
            "walk" => {
                let mut order = Vec::new();
                for word in value.split_whitespace() {
                    let rank: usize = number(word, "a note of the chord")?;
                    if !(1..=5).contains(&rank) {
                        return Err(format!(
                            "« {word} »: a walk names the chord's notes from 1, the lowest, to 5"
                        ));
                    }
                    order.push(rank - 1);
                }
                let order: [usize; 8] = order.try_into().map_err(|_| {
                    "a walk is eight notes, one every two steps of the bar, as in 1 2 3 4 3 2 3 4"
                })?;
                if rules.arpeggios.len() == 32 {
                    return Err("the keys have 32 walks at most".into());
                }
                rules.arpeggios.push(order);
            }
            "instrument" => {
                rules.keyboard = Some(match value {
                    "keys" => Keyboard::Electric,
                    "piano" => Keyboard::Piano,
                    other => {
                        return Err(format!(
                            "« {other} » does not play the keys of the band: they are played on « keys », the recorded electric piano, or on « piano », the engine's own, as in « instrument piano »"
                        ))
                    }
                });
            }
            _ => return unknown("places, strike, walk or instrument"),
        },
        GrooveBlock::Bass => match key {
            "place" => rules.bass_place = Some(note(value)?),
            _ => return unknown("place"),
        },
        GrooveBlock::Melody => match key {
            "register" => {
                let (low, high) = value
                    .split_once(char::is_whitespace)
                    .ok_or("a register is two notes, the lowest and the highest, as in d4 b5")?;
                let (low, high) = (note(low.trim())?, note(high.trim())?);
                if high - low < 11 {
                    return Err(
                        "the melody's register spans at least an octave, so that every note of the scale falls in it"
                            .into(),
                    );
                }
                rules.melody_register = Some((low, high));
            }
            "steps" => {
                let steps = bar_steps(value)?;
                // A motif has up to four notes, each on a step of its own.
                if steps.len() < 4 {
                    return Err(
                        "the melody needs at least four steps to choose from: its motif has up to four notes"
                            .into(),
                    );
                }
                rules.melody_steps = Some(steps);
            }
            "answers" => rules.melody_answers = Some(chance(value, "a chance")?),
            "answer" => rules.melody_answer_level = Some(chance(value, "a level")? as f32),
            _ => return unknown("register, steps, answers or answer"),
        },
        GrooveBlock::Tape => {
            let Some(index) = TAPE_SETTINGS.iter().position(|(name, ..)| *name == key) else {
                return unknown("wow, saturation, hiss, crackle, tone or chorus");
            };
            let (name, low, high, _) = TAPE_SETTINGS[index];
            rules.tape[index] = Some(range(value, name, low, high)?.0 as f32);
        }
    }
    Ok(())
}

/// Completes a groove. What the file leaves out is taken from `shipped`,
/// the style the engine ships with; without it everything must be there,
/// which is how the shipped style itself is read.
fn finish_rules(draft: RulesDraft, shipped: Option<&Rules>) -> Result<Rules, PieceError> {
    let line = draft.line;
    let missing = |what: &str| PieceError {
        line,
        message: format!("the groove does not say {what}"),
    };
    macro_rules! rule {
        ($given:expr, $field:ident, $what:expr) => {
            match ($given, shipped) {
                (Some(given), _) => given,
                (None, Some(shipped)) => shipped.$field.clone(),
                (None, None) => return Err(missing($what)),
            }
        };
    }
    let entrance = |index: usize, shipped_value: fn(&Entrances) -> f64, what: &str| match (
        draft.entrances[index],
        shipped,
    ) {
        (Some(given), _) => Ok(given),
        (None, Some(shipped)) => Ok(shipped_value(&shipped.entrances)),
        (None, None) => Err(missing(what)),
    };
    let entrances = Entrances {
        bass: entrance(0, |e| e.bass, "when the bass comes in")?,
        hats: entrance(1, |e| e.hats, "when the hats come in")?,
        drums: entrance(2, |e| e.drums, "when the drums come in")?,
        melody: entrance(3, |e| e.melody, "when the melody comes in")?,
    };
    let mut chord_moves: [Weighted<usize>; 7] = Default::default();
    for (from, (moves, given)) in chord_moves.iter_mut().zip(draft.chord_moves).enumerate() {
        *moves = match (given, shipped) {
            (Some(given), _) => given,
            (None, Some(shipped)) => shipped.chord_moves[from].clone(),
            (None, None) => {
                return Err(missing(&format!(
                    "where a chord on degree {} may go",
                    from + 1
                )))
            }
        };
    }
    let comping = match (draft.comping.is_empty(), shipped) {
        (false, _) => draft.comping,
        (true, Some(shipped)) => shipped.comping.clone(),
        (true, None) => return Err(missing("how the keys strike a chord")),
    };
    let arpeggios = match (draft.arpeggios.is_empty(), shipped) {
        (false, _) => draft.arpeggios,
        (true, Some(shipped)) => shipped.arpeggios.clone(),
        (true, None) => return Err(missing("how the keys walk through a chord")),
    };
    let rules = Rules {
        tempo: rule!(draft.tempo, tempo, "its tempo"),
        swing: rule!(draft.swing, swing, "its swing"),
        phrase_bars: rule!(draft.phrase_bars, phrase_bars, "how long a phrase is"),
        phrase_end: rule!(draft.phrase_end, phrase_end, "how long a phrase is"),
        phrase_returns: rule!(
            draft.phrase_returns,
            phrase_returns,
            "how often a phrase returns"
        ),
        openings: rule!(draft.openings, openings, "which chords open a phrase"),
        chord_bars: rule!(draft.chord_bars, chord_bars, "how long a chord lasts"),
        chord_moves,
        ninths: rule!(draft.ninths, ninths, "how often a chord keeps its ninth"),
        comping,
        arpeggios,
        key_places: rule!(draft.key_places, key_places, "where the keys sit"),
        // A groove that does not say is played on the electric piano,
        // as every groove was before it could say.
        keyboard: draft
            .keyboard
            .or(shipped.map(|shipped| shipped.keyboard))
            .unwrap_or_default(),
        bass_place: rule!(draft.bass_place, bass_place, "where the bass sits"),
        melody_register: rule!(
            draft.melody_register,
            melody_register,
            "the melody's register"
        ),
        melody_answers: rule!(
            draft.melody_answers,
            melody_answers,
            "how often the melody answers"
        ),
        melody_answer_level: rule!(
            draft.melody_answer_level,
            melody_answer_level,
            "how loud the melody's answer is"
        ),
        melody_steps: rule!(
            draft.melody_steps,
            melody_steps,
            "where the melody may fall"
        ),
        entrances,
        tape: {
            let shipped = shipped.map(|shipped| {
                let tape = shipped.tape;
                [
                    tape.wow,
                    tape.saturation,
                    tape.hiss,
                    tape.crackle,
                    tape.tone,
                    tape.chorus,
                ]
            });
            let mut values = [0.0f32; 6];
            for (index, value) in values.iter_mut().enumerate() {
                *value = match (draft.tape[index], shipped) {
                    (Some(given), _) => given,
                    (None, Some(shipped)) => shipped[index],
                    (None, None) => return Err(missing(TAPE_SETTINGS[index].3)),
                };
            }
            let [wow, saturation, hiss, crackle, tone, chorus] = values;
            Tape {
                wow,
                saturation,
                hiss,
                crackle,
                tone,
                chorus,
            }
        },
    };
    if rules
        .chord_bars
        .iter()
        .any(|(bars, _)| *bars > rules.phrase_bars)
    {
        return Err(PieceError {
            line,
            message: format!(
                "a chord may last longer than the phrase of {} bars: shorten it in « lasts », or lengthen the phrase",
                rules.phrase_bars
            ),
        });
    }
    Ok(rules)
}

/// A part being written.
struct PartDraft {
    name: String,
    line: usize,
    loops: Option<usize>,
    register: Option<(i32, i32)>,
    notes: Notes,
    level: f64,
    shyness: f64,
    loop_seconds: Option<(f64, f64)>,
    hold_seconds: Option<(f64, f64)>,
    attack_seconds: (f64, f64),
    release_seconds: (f64, f64),
    /// The fewest and most notes of a phrase; `None` for single notes.
    phrase: Option<(usize, usize)>,
    contour: Contour,
    spacing_seconds: Option<(f64, f64)>,
    grid: usize,
    instrument: Instrument,
    stand_in: Option<Instrument>,
    brightness: f32,
    breath: f32,
    vibrato: Option<(f32, Option<f32>)>,
    squeeze: Option<(f32, f32, f32)>,
    touch: f32,
}

/// The most loops one part, and a whole generated piece, may call for.
/// The longest a loop may be, in seconds: an hour, for a voice heard a
/// few times in a long piece.
const MOST_LOOP_SECONDS: f64 = 3_600.0;
const MOST_LOOPS: usize = 32;
const MOST_LOOPS_IN_ALL: usize = 64;

/// A range written as two numbers, the smaller first; one number alone
/// is a range of that single value.
fn range(value: &str, what: &str, low: f64, high: f64) -> Read<(f64, f64)> {
    let mut numbers = value.split_whitespace();
    let first: f64 = number(numbers.next().unwrap_or(""), what)?;
    let second: f64 = match numbers.next() {
        Some(text) => number(text, what)?,
        None => first,
    };
    if numbers.next().is_some() {
        return Err(format!("{what} is one number or two, the smaller first"));
    }
    if first > second {
        return Err(format!("« {value} »: the smaller number comes first"));
    }
    if first < low || second > high {
        return Err(format!("{what} stays between {low} and {high}"));
    }
    Ok((first, second))
}

fn set_part(part: &mut PartDraft, key: &str, value: &str) -> Read<()> {
    match key {
        "loops" => {
            let loops: usize = number(value, "a number of loops")?;
            if !(1..=MOST_LOOPS).contains(&loops) {
                return Err(format!("a part has between 1 and {MOST_LOOPS} loops"));
            }
            part.loops = Some(loops);
        }
        "register" => {
            let (low, high) = value
                .split_once(char::is_whitespace)
                .ok_or("a register is two notes, the lowest and the highest, as in c3 c6")?;
            let (low, high) = (note(low.trim())?, note(high.trim())?);
            if high - low < 12 {
                return Err(
                    "a register spans at least an octave, so that every note of the scale falls in it"
                        .into(),
                );
            }
            part.register = Some((low, high));
        }
        "notes" => {
            part.notes = match value {
                "consonant" => Notes::Consonant,
                "colour" => Notes::Colour,
                _ => {
                    return Err(format!(
                        "« {value} »: a part plays the consonant notes of the scale, or its two colour notes"
                    ))
                }
            }
        }
        "level" => part.level = range(value, "a level", 0.0, 1.0)?.0,
        "shyness" => part.shyness = range(value, "a shyness", -1.0, 2.0)?.0,
        "loop" => part.loop_seconds = Some(range(value, "a loop length in seconds", 1.0, MOST_LOOP_SECONDS)?),
        "hold" => part.hold_seconds = Some(range(value, "a hold in seconds", 0.05, 120.0)?),
        "attack" => part.attack_seconds = range(value, "an attack in seconds", 0.005, 30.0)?,
        "release" => part.release_seconds = range(value, "a release in seconds", 0.02, 60.0)?,
        "spacing" => {
            part.spacing_seconds = Some(range(value, "a spacing in seconds", 0.05, 30.0)?);
        }
        "instrument" => {
            // A sampled instrument may name what plays in its place when
            // there is no bank: « sampled cello or ensemble ».
            let (value, stand_in) = match value.split_once(" or ") {
                Some((value, stand_in)) => (value.trim(), Some(stand_in.trim())),
                None => (value, None),
            };
            part.stand_in = match stand_in {
                None => None,
                Some(name) => Some(
                    Instrument::named(name)
                        .filter(|own| !matches!(own, Instrument::Sampled(_)))
                        .filter(|_| value.starts_with("sampled "))
                        .ok_or_else(|| {
                            format!(
                                "« or {name} »: after a sampled instrument, « or » names the engine's own that plays when there is no bank, as in « sampled cello or strings »"
                            )
                        })?,
                ),
            };
            part.instrument = Instrument::named(value).ok_or_else(|| {
                let known: Vec<&str> = Instrument::NAMED.iter().map(|(name, _)| *name).collect();
                format!(
                    "« {value} » is not an instrument: a part plays {}, or « sampled » and the name or the number of a sampled instrument, as in « sampled cello »",
                    known.join(", ")
                )
            })?;
        }
        "brightness" => part.brightness = range(value, "a brightness", 0.0, 2.0)?.0 as f32,
        "breath" => part.breath = range(value, "a breath", 0.0, 2.0)?.0 as f32,
        "vibrato" => {
            let mut words = value.split_whitespace();
            let cents: f32 = number(words.next().unwrap_or(""), "a depth in cents")?;
            let hertz = match words.next() {
                None => None,
                Some(hertz) => Some(number::<f32>(hertz, "a rate in hertz")?),
            };
            if !(0.0..=50.0).contains(&cents) || hertz.is_some_and(|hz| !(0.5..=12.0).contains(&hz))
            {
                return Err(
                    "a vibrato is a depth from 0 to 50 cents, and if wanted a rate from 0.5 to 12 hertz, as in « vibrato 8 5.5 »"
                        .into(),
                );
            }
            part.vibrato = Some((cents, hertz));
        }
        "grid" => {
            let grid: usize = number(value, "a number of steps")?;
            if !(1..=64).contains(&grid) {
                return Err(
                    "a grid is between 1 and 64 steps: 4 puts every note on a beat, 2 on a half beat"
                        .into(),
                );
            }
            part.grid = grid;
        }
        "figure" => {
            let mut words = value.split_whitespace();
            match words.next() {
                Some("note") => part.phrase = None,
                Some("phrase") => {
                    let rest: Vec<&str> = words.collect();
                    let notes = range(&rest.join(" "), "a number of notes", 2.0, 8.0)?;
                    part.phrase = Some((notes.0 as usize, notes.1 as usize));
                }
                _ => {
                    return Err(
                        "a figure is « note », or « phrase » and how many notes, as in phrase 3 4"
                            .into(),
                    )
                }
            }
        }
        "touch" => part.touch = range(value, "a touch", 0.0, 0.9)?.0 as f32,
        "squeeze" => {
            let mut numbers = value.split_whitespace().map(|text| text.parse::<f32>().ok());
            let within = |number: Option<f32>, low: f32, high: f32| {
                number.filter(|number| (low..=high).contains(number))
            };
            let decibels = within(numbers.next().flatten(), -60.0, 0.0);
            let ratio = within(numbers.next().flatten(), 1.0, 20.0);
            let back = numbers.next().map_or(Some(0.0), |back| within(back, 0.0, 24.0));
            let (Some(decibels), Some(ratio), Some(back), None) =
                (decibels, ratio, back, numbers.next())
            else {
                return Err(format!(
                    "« {value} »: a squeeze is the level the part is evened above, from -60 to 0 decibels, how many times less it passes it, from 1 to 20, and if wanted the decibels it is given back, from 0 to 24, as in « squeeze -30 3 » or « squeeze -30 3 2 »"
                ));
            };
            part.squeeze = Some((decibels, ratio, back));
        }
        "contour" => {
            part.contour = match value {
                "wander" => Contour::Wander,
                "arpeggio" => Contour::Arpeggio,
                _ => return Err(format!("« {value} »: a contour is wander or arpeggio")),
            }
        }
        _ => {
            return Err(format!(
                "« {key} » means nothing in a part: expected loops, register, notes, level, shyness, loop, hold, attack, release, figure, contour, spacing, grid, instrument, brightness, breath, vibrato, squeeze or touch"
            ))
        }
    }
    Ok(())
}

fn finish_part(draft: PartDraft) -> Result<Part, PieceError> {
    let fail = |message: String| PieceError {
        line: draft.line,
        message,
    };
    let missing = |what: &str, example: &str| {
        fail(format!(
            "part « {} » does not say {what}: add a line such as « {example} »",
            draft.name
        ))
    };
    let figure = match draft.phrase {
        None => Figure::Note,
        Some(notes) => Figure::Phrase {
            notes,
            spacing_seconds: draft.spacing_seconds.ok_or_else(|| {
                missing(
                    "how far apart the notes of its phrase are",
                    "spacing 1.4 2.8",
                )
            })?,
            contour: draft.contour,
        },
    };
    let part = Part {
        loops: draft
            .loops
            .ok_or_else(|| missing("how many loops it has", "loops 4"))?,
        figure,
        register: draft
            .register
            .ok_or_else(|| missing("where it plays", "register c3 c6"))?,
        notes: draft.notes,
        level: draft.level,
        shyness: draft.shyness,
        loop_seconds: draft
            .loop_seconds
            .ok_or_else(|| missing("how long its loops are", "loop 22 41"))?,
        hold_seconds: draft
            .hold_seconds
            .ok_or_else(|| missing("how long its notes are held", "hold 2.5 6"))?,
        attack_seconds: draft.attack_seconds,
        release_seconds: draft.release_seconds,
        grid: draft.grid,
        instrument: draft.instrument,
        stand_in: draft.stand_in,
        brightness: draft.brightness,
        breath: draft.breath,
        vibrato: draft.vibrato,
        squeeze: draft.squeeze,
        touch: draft.touch,
        name: draft.name.clone(),
    };
    // A loop must outlast its own music, or it starts on top of itself.
    if part.longest_music() > part.loop_seconds.0 {
        return Err(fail(format!(
            "part « {} »: its music can last {:.1} s, counting the time a note takes to die away, but its loop may be as short as {} s: lengthen the loop, or shorten the hold or the release",
            part.name,
            part.longest_music(),
            part.loop_seconds.0
        )));
    }
    Ok(part)
}

fn drone_layer(value: &str) -> Read<DroneLayer> {
    let words: Vec<&str> = value.split_whitespace().collect();
    let [interval, detune, level] = words[..] else {
        return Err(
            "a layer is three numbers: semitones from the root, a detune in cents, and a level, as in « layer -12 2 0.1 »"
                .into(),
        );
    };
    let interval: i32 = number(interval, "a number of semitones")?;
    let detune_cents: f64 = number(detune, "a detune in cents")?;
    let level: f32 = number(level, "a level")?;
    if !(-36..=36).contains(&interval) {
        return Err("a layer sits within three octaves of the root".into());
    }
    if !(0.0..=30.0).contains(&detune_cents) {
        return Err("a detune stays between 0 and 30 cents".into());
    }
    if !(0.0..=1.0).contains(&level) {
        return Err("a level goes from 0 to 1".into());
    }
    Ok(DroneLayer {
        interval,
        detune_cents,
        level,
    })
}

/// The range a setting of a sound must stay in; unbounded for a name that
/// is no setting.
#[cfg(test)]
fn sound_range(name: &str) -> (f32, f32) {
    Setting::named(name).map_or((f32::MIN, f32::MAX), Setting::range)
}

/// A value for a setting, checked against the setting's range.
fn setting_value(setting: Setting, name: &str, value: &str) -> Read<f32> {
    let value: f32 = number(value, "a number")?;
    let (low, high) = setting.range();
    if (low..=high).contains(&value) {
        Ok(value)
    } else {
        Err(format!("{name} must be between {low} and {high}"))
    }
}

/// The instrument a line is given in place of its synthesiser, as a
/// sound block names it: « sampled cello », « sampled cello or vibes »,
/// « kalimba », « recording break », or « synthesiser » to give the line
/// back to its own.
fn line_instrument(machine: &str, value: &str) -> Read<Option<Played>> {
    if value == "synthesiser" {
        return Ok(None);
    }
    // A recording from outside is called by a word of the piece's own.
    // Its file is given to whoever plays the piece, and is not written
    // here: the piece is read without it.
    if let Some(name) = value
        .strip_prefix("recording")
        .filter(|rest| rest.is_empty() || rest.starts_with(char::is_whitespace))
    {
        let name = name.trim();
        let label = Label::new(name).ok_or_else(|| {
            format!(
                "« {name} » cannot name a recording: after « recording », one word of letters without accents, digits and dashes, {} at most, as in « recording break ». Its file is given to the tool, « --recording break=FILE.wav », and nothing stands in for it",
                Label::MOST
            )
        })?;
        return Ok(Some(Played {
            instrument: Instrument::Recording(label),
            stand_in: None,
        }));
    }
    // What can take a written note: the instruments that are players of
    // their own. The six a loop makes for itself cannot, and a line that
    // named a synthesiser would be naming what it already is.
    let takes_a_line = |instrument: &Instrument| {
        matches!(
            instrument,
            Instrument::Sampled(_)
                | Instrument::Struck(_)
                | Instrument::Keys
                | Instrument::Piano
                | Instrument::Ensemble
        )
    };
    let (asked, stand_in) = match value.split_once(" or ") {
        Some((asked, stand_in)) => (asked.trim(), Some(stand_in.trim())),
        None => (value, None),
    };
    let instrument = Instrument::named(asked).filter(takes_a_line).ok_or_else(|| {
        format!(
            "« {asked} » cannot play the {machine}: a line is given « sampled » and the name or the number of a sampled instrument, as in « sampled cello », or marimba, vibes, kalimba, bowl, a tom, a snare, a cymbal or a hat, keys, piano or ensemble, « recording » and the name of a recording, as in « recording break », or « synthesiser » to keep its own"
        )
    })?;
    let stand_in = match stand_in {
        None => None,
        Some(name) => Some(
            Instrument::named(name)
                .filter(takes_a_line)
                .filter(|own| !matches!(own, Instrument::Sampled(_)))
                .filter(|_| matches!(instrument, Instrument::Sampled(_)))
                .ok_or_else(|| {
                    format!(
                        "« or {name} »: after a sampled instrument, « or » names what plays the {machine} when there is no bank, marimba, vibes, kalimba, bowl, a tom, a snare, a cymbal or a hat, keys, piano or ensemble, as in « sampled cello or vibes »; without it the {machine} plays on its own synthesiser"
                    )
                })?,
        ),
    };
    Ok(Some(Played {
        instrument,
        stand_in,
    }))
}

/// The settings of a line of single notes, by the name a piece gives
/// it: one of the five, or a line the piece declares for itself.
fn line_patch<'a>(sounds: &'a mut Sounds, machine: &str) -> Option<&'a mut Patch> {
    let layer = Layer::ALL
        .into_iter()
        .find(|layer| layer.name() == machine)
        .or_else(|| sounds.line(machine))?;
    sounds.patch_mut(layer)
}

/// The settings of a synthesiser: a line of single notes, or the pad.
fn synth_patch<'a>(sounds: &'a mut Sounds, machine: &str) -> Option<&'a mut Patch> {
    if machine == "pad" {
        Some(&mut sounds.pad)
    } else {
        line_patch(sounds, machine)
    }
}

/// Declares a line of the piece's own, from the name its `[line …]`
/// block gives it: a lead until the block says what it is like, in the
/// middle, and one more track the sections may write.
fn declare_line(sounds: &mut Sounds, name: &str) -> Read<()> {
    let taken = kind(name).is_some()
        || Machine::named(name).is_some()
        || matches!(
            name,
            "wind"
                | "tempo"
                | "dull"
                | "thin"
                | "room"
                | "echoes"
                | "drone"
                | "keys"
                | "band"
                | "place"
        );
    if taken {
        return Err(format!(
            "« {name} » is already the name of a track, a machine or a sound of the engine's: a line of the piece's own takes another, as in [line hook]"
        ));
    }
    let label = Label::new(name)
        .filter(|_| !name.starts_with(|first: char| first.is_ascii_digit()))
        .ok_or_else(|| {
            format!(
                "« {name} » cannot name a line: write one word of letters without accents, digits and dashes, {} at most, that does not start with a digit, as in [line hook]",
                Label::MOST
            )
        })?;
    if sounds.line(name).is_some() {
        return Err(format!("there are two lines called « {name} »"));
    }
    let Some(free) = sounds.named.iter_mut().find(|line| line.is_none()) else {
        return Err(format!(
            "a piece declares {} lines of its own at most, and « {name} » is one more",
            Layer::NAMED
        ));
    };
    *free = Some(Named {
        name: label,
        like: Like::Lead,
        patch: Patch {
            pan: 0.0,
            ..Sounds::default().lead
        },
    });
    Ok(())
}

/// What a `like` line of a `[line …]` block says: which of the
/// synthesisers the line is made as. It takes that machine's usual
/// settings, which is why it comes before any other of the block.
fn make_like(sounds: &mut Sounds, name: &str, value: &str) -> Read<()> {
    let usual = Sounds::default();
    let (like, patch) = match value {
        "sequence" => (Like::Sequence, usual.sequence),
        "bass" => (Like::Bass, usual.bass),
        "lead" => (Like::Lead, usual.lead),
        "pad" => (Like::Pad, usual.pad),
        _ => {
            return Err(format!(
                "« {value} » is not what a line can be like: write « like sequence », « like bass », « like lead » or « like pad », the synthesisers a line is made as. For the string machine, give the line « instrument ensemble »"
            ))
        }
    };
    let Some(Some(line)) = sounds
        .named
        .iter_mut()
        .find(|line| line.is_some_and(|line| line.name.as_str() == name))
    else {
        return Ok(());
    };
    let fresh = Patch {
        pan: 0.0,
        ..Sounds::default().lead
    };
    if line.patch != fresh || line.like != Like::Lead {
        return Err(format!(
            "« like » comes first in [line {name}], and once: it gives the line the usual settings of the synthesiser it names, which the lines after it then change"
        ));
    }
    line.like = like;
    line.patch = Patch { pan: 0.0, ..patch };
    Ok(())
}

fn set_sound(sounds: &mut Sounds, machine: &str, name: &str, value: &str) -> Read<()> {
    // What plays a line in place of its synthesiser is a choice too, and
    // so is what plays the strings' chords in place of the string machine.
    if name == "instrument" {
        if machine == "strings" {
            sounds.strings_played = line_instrument(machine, value)?;
            return Ok(());
        }
        let patch = match line_patch(sounds, machine) {
            Some(patch) => patch,
            None => {
                return Err(format!(
                    "the {machine} has no setting called « instrument »: only a line of single notes is given one, the sequence, the bass, the lead, sequence2 or lead2, and the strings for their chords"
                ))
            }
        };
        patch.played = line_instrument(machine, value)?;
        return Ok(());
    }
    // A recorded voice that shapes the line is called by a word of the
    // piece's own, as a recording a line plays is, and its file is given
    // to whoever plays the piece: the piece is read without it.
    if name == "spoken" {
        let patch = match line_patch(sounds, machine) {
            Some(patch) => patch,
            None => {
                return Err(format!(
                    "the {machine} has no setting called « spoken »: a recorded voice shapes a line and nothing else, the sequence, the bass, the lead, sequence2, lead2 or one the piece declares for itself"
                ))
            }
        };
        if value == "off" {
            patch.spoken = None;
            return Ok(());
        }
        let label = value
            .strip_prefix("recording")
            .filter(|rest| rest.starts_with(char::is_whitespace))
            .and_then(|rest| Label::new(rest.trim()))
            .ok_or_else(|| {
                format!(
                    "« {value} » does not name a voice: write « spoken recording » and one word of letters without accents, digits and dashes, {} at most, as in « spoken recording lala », or « spoken off ». Its file is given to the tool, « --recording lala=FILE.wav », and without it the line sounds as written",
                    Label::MOST
                )
            })?;
        patch.spoken = Some(label);
        return Ok(());
    }
    // What only a line of single notes has: how hard it is played, which
    // goes with the instrument that plays it, how long its notes are,
    // and where they start in a recording it is given.
    let of_a_line = match name {
        "strike" => Some("is struck apart from its level"),
        "length" => Some("says how much of a note sounds"),
        "from" => Some("starts its notes inside a recording"),
        "slices" => Some("cuts a recording into slices"),
        "vocoder" => Some("is heard through a recorded voice"),
        "bands" => Some("has bands for a recorded voice to shape"),
        "follow" => Some("follows a recorded voice"),
        "consonants" => Some("lets the consonants of a recorded voice through"),
        _ => None,
    };
    // The strings are struck too, where an instrument plays their chords.
    let struck = machine == "strings" && name == "strike";
    if let Some(what) = of_a_line.filter(|_| !struck && line_patch(sounds, machine).is_none()) {
        return Err(format!(
            "the {machine} has no setting called « {name} »: only a line of single notes {what}, the sequence, the bass, the lead, sequence2 or lead2"
        ));
    }
    // So is what its filter lets through.
    if name == "filter" {
        let patch = match synth_patch(sounds, machine) {
            Some(patch) => patch,
            None => return Err(format!("the {machine} has no setting called « filter »")),
        };
        patch.filter = Pass::NAMED
            .iter()
            .find(|(known, _)| *known == value)
            .map(|(_, pass)| *pass)
            .ok_or_else(|| {
                format!("« {value} » is not a filter: a synthesiser's is low, band or high")
            })?;
        return Ok(());
    }
    // And what its drive does to the sound.
    if name == "bite" {
        let patch = match synth_patch(sounds, machine) {
            Some(patch) => patch,
            None => return Err(format!("the {machine} has no setting called « bite »")),
        };
        patch.bite = Bite::NAMED
            .iter()
            .find(|(known, _)| *known == value)
            .map(|(_, bite)| *bite)
            .ok_or_else(|| {
                format!(
                    "« {value} » is not what a drive does: a synthesiser's is soft, fuzz or fold"
                )
            })?;
        return Ok(());
    }
    // And what its slow oscillator moves.
    if name == "lfo" {
        let patch = match synth_patch(sounds, machine) {
            Some(patch) => patch,
            None => return Err(format!("the {machine} has no setting called « lfo »")),
        };
        patch.lfo = Lfo::NAMED
            .iter()
            .find(|(known, _)| *known == value)
            .map(|(_, lfo)| *lfo)
            .ok_or_else(|| {
                format!(
                    "« {value} » is not something a slow oscillator moves: it moves cutoff, pitch, level, width or scan, or is off"
                )
            })?;
        return Ok(());
    }
    // And the path it takes as it goes round.
    if name == "lfo_shape" {
        let patch = match synth_patch(sounds, machine) {
            Some(patch) => patch,
            None => return Err(format!("the {machine} has no setting called « lfo_shape »")),
        };
        patch.lfo_shape = LfoShape::NAMED
            .iter()
            .find(|(known, _)| *known == value)
            .map(|(_, shape)| *shape)
            .ok_or_else(|| {
                format!(
                    "« {value} » is not a way for a slow oscillator to go round: its shape is sine, square, fall, rise or random"
                )
            })?;
        return Ok(());
    }
    // A vowel is a choice too, and the strings have one as well: with
    // it they are a choir.
    if name == "vowel" {
        let vowel = match machine {
            "sequence" => &mut sounds.sequence.vowel,
            "bass" => &mut sounds.bass.vowel,
            "lead" => &mut sounds.lead.vowel,
            "sequence2" => &mut sounds.sequence2.vowel,
            "lead2" => &mut sounds.lead2.vowel,
            "pad" => &mut sounds.pad.vowel,
            "strings" => &mut sounds.strings_vowel,
            _ => match line_patch(sounds, machine) {
                Some(patch) => &mut patch.vowel,
                None => return Err(format!("the {machine} has no setting called « vowel »")),
            },
        };
        let named = |word: &str| {
            Vowel::NAMED
                .iter()
                .find(|(known, _)| *known == word)
                .map(|(_, vowel)| *vowel)
        };
        let mut words = value.split_whitespace();
        let first = words.next().unwrap_or(value);
        let rest: Vec<&str> = words.collect();
        if rest.is_empty() {
            *vowel = named(first).ok_or_else(|| {
                format!("« {value} » is not a vowel: write a, e, i, o or u, or off")
            })?;
            // One vowel alone takes the place of any that went round.
            if let Some(patch) = synth_patch(sounds, machine) {
                patch.after = [Vowel::Off; VOWELS_MOST - 1];
            }
            return Ok(());
        }
        // Several: a voice that goes from one to the next, a note each.
        let Some(patch) = synth_patch(sounds, machine) else {
            return Err(format!(
                "the {machine} keeps to one vowel: write « vowel a », e, i, o or u, or « vowel off ». A synthesiser goes from one vowel to the next, as in « vowel a o u »"
            ));
        };
        if rest.len() > VOWELS_MOST - 1 {
            return Err(format!(
                "« vowel {value} » is {} vowels: a voice goes round {VOWELS_MOST} at the most",
                rest.len() + 1
            ));
        }
        let sung = |word: &str| {
            named(word).filter(|vowel| *vowel != Vowel::Off).ok_or_else(|| {
                format!(
                    "« {word} » is not a vowel a voice can go to: write a, e, i, o or u, as in « vowel a o u ». « off » stands alone, as « vowel off »"
                )
            })
        };
        let mut after = [Vowel::Off; VOWELS_MOST - 1];
        let first = sung(first)?;
        for (place, word) in rest.into_iter().enumerate() {
            after[place] = sung(word)?;
        }
        patch.vowel = first;
        patch.after = after;
        return Ok(());
    }
    // Who sings is a choice as well.
    if name == "singer" {
        let patch = match synth_patch(sounds, machine) {
            Some(patch) => patch,
            None => return Err(format!("the {machine} has no setting called « singer »")),
        };
        patch.singer = Singer::NAMED
            .iter()
            .find(|(known, _)| *known == value)
            .map(|(_, singer)| *singer)
            .ok_or_else(|| {
                format!("« {value} » is not a singer: write soprano, alto, tenor or bass, or off")
            })?;
        return Ok(());
    }
    // A synthesiser's shape is a choice, not a number.
    if name == "wave" {
        let patch = match synth_patch(sounds, machine) {
            Some(patch) => patch,
            None => return Err(format!("the {machine} has no setting called « wave »")),
        };
        patch.wave = Wave::NAMED
            .iter()
            .find(|(known, _)| *known == value)
            .map(|(_, wave)| *wave)
            .ok_or_else(|| {
                format!(
                    "« {value} » is not a wave: a synthesiser's is saw, square, triangle, sine, fm, table or voice"
                )
            })?;
        return Ok(());
    }
    // Which table the `table` wave is read from is a choice as well.
    if name == "table" {
        let patch = match synth_patch(sounds, machine) {
            Some(patch) => patch,
            None => return Err(format!("the {machine} has no setting called « table »")),
        };
        patch.table = Table::NAMED
            .iter()
            .find(|(known, _)| *known == value)
            .map(|(_, table)| *table)
            .ok_or_else(|| {
                format!(
                    "« {value} » is not a table: the « table » wave is read from formant, drawbars or fold"
                )
            })?;
        return Ok(());
    }
    // The other setting that is a choice rather than a number: the kit
    // of the drums, or of one drum taken from another kit than theirs.
    let drummed = sounds.machine(machine);
    if let (Some(Machine::Drums | Machine::Drum(_)), "kit") = (drummed, name) {
        let named = |value: &str| match value {
            "box" => Some(DrumKit::Box),
            "recorded" => Some(DrumKit::Recorded),
            "hand" => Some(DrumKit::Hand),
            "deep" => Some(DrumKit::Deep),
            "dry" => Some(DrumKit::Dry),
            "hard" => Some(DrumKit::Hard),
            "gated" => Some(DrumKit::Gated),
            _ => None,
        };
        // A kit read from a bank: « sampled », its name or its number,
        // and then, if another than the usual box is wanted without a
        // bank, the kit that stands in for it.
        let mut words = value.split_whitespace();
        let (kit, sampled) = if words.next() == Some("sampled") {
            let wrong = || {
                format!(
                    "« kit {value} » is not a kit read from a bank: write « kit sampled », then its name, {}, or its number from 0 to 127, and then if wanted the kit that plays without a bank, as in « kit sampled power hard »",
                    crate::soundfont::kit_names()
                )
            };
            let sampled = words
                .next()
                .and_then(crate::soundfont::kit)
                .ok_or_else(wrong)?;
            let stand_in = match words.next() {
                Some(word) => named(word).ok_or_else(wrong)?,
                None => DrumKit::Box,
            };
            if words.next().is_some() {
                return Err(wrong());
            }
            (stand_in, Some(sampled))
        } else {
            let kit = named(value).ok_or_else(|| {
                format!(
                    "« {value} » is not a kit: the drums are « box », the synthesised rhythm box, « deep », the box long and low, « dry », the box cut short, « hard », the box struck hard, « gated », the box big and shut, « recorded », a real kit, « hand », a hand drum, or « sampled » and a name or a number, a kit read from a bank"
                )
            })?;
            (kit, None)
        };
        match drummed {
            Some(Machine::Drum(place)) => {
                let (track, drum) = Drum::NAMED[place];
                let boxed = matches!(drum, Drum::Clap | Drum::Open | Drum::Crash);
                if boxed && matches!(kit, DrumKit::Recorded | DrumKit::Hand) {
                    return Err(format!(
                        "the « {value} » kit has no {track}: a clap, an open hat and a cymbal are a rhythm box's, « box », « deep », « dry », « hard » or « gated »"
                    ));
                }
                sounds.drum_kits[place] = Some(kit);
                sounds.drum_sampled[place] = sampled;
            }
            _ => {
                sounds.drums_kit = kit;
                sounds.drums_sampled = sampled;
            }
        }
        return Ok(());
    }
    // A drum has two settings of its own, and the rest is the drums'.
    let unknown = || {
        match drummed {
        Some(Machine::Drum(_)) => format!(
            "the {machine} has no setting called « {name} »: a drum has a level and a kit of its own, and the rest is set for all the drums, in [sound drums]"
        ),
        _ => format!("the {machine} has no setting called « {name} »"),
    }
    };
    let setting = Setting::named(name).ok_or_else(unknown)?;
    let machine_id = drummed.ok_or_else(unknown)?;
    if setting == Setting::Pan && matches!(machine_id, Machine::Bass | Machine::Pad) {
        return Err(format!(
            "the {machine} has no « pan »: the bass is in the middle and the pad on both sides. Write it under a sequence or a lead, as in [sound lead]"
        ));
    }
    if setting == Setting::Grind
        && matches!(machine_id, Machine::Named(_))
        && sounds.slot(machine_id, setting).is_none()
    {
        return Err(format!(
            "the {machine} has no « grind »: only the pad, and a line made as the pad is, have a chord to drive as one sound. Write « like pad » first in its block"
        ));
    }
    let slot = sounds.slot(machine_id, setting).ok_or_else(unknown)?;
    *slot = setting_value(setting, name, value)?;
    Ok(())
}

/// Reads a curve: what it moves, written `wind`, `tempo` or
/// `machine.setting`, and the values it travels through, separated by `>`.
/// One value of `arp.fill`: how much of the arpeggiator's motif sounds.
fn arp_fill(written: &str) -> Read<f32> {
    let fill: f32 = number(written.trim(), "a share")?;
    if !(0.0..=1.0).contains(&fill) {
        return Err("arp.fill is the share of the motif that sounds, from 0 to 1".into());
    }
    Ok(fill)
}

fn curve(name: &str, written: &str, sounds: &Sounds) -> Read<Curve> {
    let (aim, range, label) = if name == "wind" {
        (Aim::Wind, (0.0, 1.0), "the wind".to_string())
    } else if name == "tempo" {
        (Aim::Tempo, TEMPOS, "the tempo".to_string())
    } else if name == "intensity" {
        (Aim::Intensity, (0.0, 1.0), "the intensity".to_string())
    } else if name == "density" {
        (Aim::Density, (0.0, 1.0), "the density".to_string())
    } else if name == "dull" {
        (Aim::Dull, crate::piece::DULLS, "dull".to_string())
    } else if name == "thin" {
        (Aim::Thin, crate::piece::THINS, "thin".to_string())
    } else if name == "room" {
        (Aim::Room, (0.0, 1.0), "room".to_string())
    } else if name == "echoes" {
        (Aim::Echoes, (0.0, 1.0), "echoes".to_string())
    } else {
        let (machine_name, setting_name) = name.split_once('.').unwrap_or((name, ""));
        let machine = sounds.machine(machine_name).ok_or_else(|| {
            format!(
                "there is no machine called « {machine_name} »: a curve is written machine.setting, with sequence, bass, lead, sequence2, lead2, pad, strings or drums, a drum, kick, snare, hat, clap, open or crash, or a line the piece declares before its sections"
            )
        })?;
        let unknown = || {
            match machine {
            Machine::Drum(_) => format!(
                "the {machine_name} has no setting called « {setting_name} »: a curve moves a drum's level, as in {machine_name}.level: 1 > 0.5, and the rest is the drums'"
            ),
            _ => format!("the {machine_name} has no setting called « {setting_name} »"),
        }
        };
        let setting = Setting::named(setting_name).ok_or_else(unknown)?;
        // Asked of a scratch copy: only whether the machine has it.
        let mut scratch = *sounds;
        scratch.slot(machine, setting).ok_or_else(unknown)?;
        (
            Aim::Sound(machine, setting),
            setting.range(),
            setting_name.to_string(),
        )
    };
    let mut points = Vec::new();
    for value in written.split('>') {
        let value = value.trim();
        if value.is_empty() {
            return Err("a curve is values separated by >, as in 400 > 1600".into());
        }
        let point: f32 = number(value, "a number")?;
        if !(range.0..=range.1).contains(&point) {
            return Err(format!(
                "{label} must be between {} and {}",
                range.0, range.1
            ));
        }
        points.push(point);
    }
    if points.len() < 2 {
        return Err(
            "a curve needs at least two values, where it starts and where it ends, as in 400 > 1600"
                .into(),
        );
    }
    Ok(Curve { aim, points })
}

/// The pitch classes of the chord sounding on a step of a track of
/// chords, which comes round every `length` steps.
fn chord_on(chords: &Track, step: usize) -> Vec<i32> {
    let step = step % chords.length.max(1);
    chords
        .marks
        .iter()
        .find(|mark| mark.at <= step && step < mark.at + mark.steps)
        .and_then(|mark| match mark.what {
            What::Chord { notes, count, .. } => Some(
                notes[..count]
                    .iter()
                    .map(|note| note.rem_euclid(12))
                    .collect(),
            ),
            _ => None,
        })
        .unwrap_or_default()
}

/// One more take of a version: the same marks, with each of its varied
/// motifs played another way. A take that would leave the keyboard keeps
/// the motif as written.
fn taken(
    version: &Track,
    varied: &[Varied],
    fine: usize,
    key: (i32, Scale),
    chords: Option<&Track>,
    rng: &mut Rng,
) -> Track {
    let mut marks = Vec::with_capacity(version.marks.len());
    let mut copied = 0;
    for motif in varied {
        // Each motif in its own scale, where its track says another.
        let key = (key.0, motif.scale.unwrap_or(key.1));
        let octave = key.1.steps().len() as i32;
        marks.extend_from_slice(&version.marks[copied..motif.marks.0]);
        copied = motif.marks.0 + motif.marks.1;
        let written: Vec<Tone> = motif
            .notes
            .iter()
            .map(|note| Tone {
                pitch: match note.pitch {
                    Some(MotifPitch::Degree { degree, alter }) => Some((degree, alter)),
                    _ => None,
                },
                // A varied motif is written in whole steps, and varied
                // in them: the track is told so as it is read.
                steps: note.steps.whole().unwrap_or(1),
                velocity: note.velocity,
                slide: note.slide,
            })
            .collect();
        // The chord its last note falls on: where the motif lands. The
        // section may be counted `fine` times finer than the motif is.
        let mut at = motif.at;
        let mut landing = at;
        for tone in &written {
            if tone.pitch.is_some() {
                landing = at;
            }
            at += tone.steps * fine;
        }
        let chord = chords
            .map(|chords| chord_on(chords, landing))
            .unwrap_or_default();
        let in_chord = |degree: i32| {
            let class = note_of_degree(key, degree, 0).rem_euclid(12);
            if chord.is_empty() {
                // No chord is written there: the key's own.
                matches!((class - key.0).rem_euclid(12), 0 | 3 | 4 | 7)
            } else {
                chord.contains(&class)
            }
        };
        let mut made = Vec::new();
        let mut inside = true;
        let mut at = motif.at;
        let ground = Ground {
            octave,
            in_chord: &in_chord,
            semitones: &|degree| note_of_degree(key, degree, 0),
        };
        for tone in variation::take(&written, motif.amount, motif.busy, &ground, rng) {
            if let Some((degree, alter)) = tone.pitch {
                let note = note_of_degree(key, degree, alter);
                inside &= (12..=120).contains(&note);
                made.push(Mark {
                    at,
                    steps: tone.steps * fine,
                    velocity: tone.velocity,
                    what: What::Note {
                        layer: motif.layer,
                        note,
                        slide: tone.slide,
                    },
                });
            }
            at += tone.steps * fine;
        }
        if inside {
            marks.append(&mut made);
        } else {
            marks.extend_from_slice(&version.marks[motif.marks.0..copied]);
        }
    }
    marks.extend_from_slice(&version.marks[copied..]);
    Track {
        marks,
        length: version.length,
    }
}

fn finish(
    mut draft: SectionDraft,
    tempo: f64,
    key: Option<(i32, Scale)>,
    budget: &mut ParseBudget,
    reading: bool,
) -> Result<Section, PieceError> {
    let fail = |message: String| PieceError {
        line: draft.line,
        message,
    };
    let bars = match (draft.bars, draft.minutes) {
        (Some(bars), _) => bars,
        (None, Some(minutes)) => {
            // A length in minutes is a whole number of bars at the
            // section's tempo, which must then hold still.
            if draft.curves.iter().any(|curve| curve.aim == Aim::Tempo) {
                return Err(fail(format!(
                    "« {} » is counted in minutes and its tempo moves, so its bars cannot be counted: say its length in bars",
                    draft.name
                )));
            }
            let bars = (minutes * draft.tempo.unwrap_or(tempo) / 4.0)
                .round()
                .max(1.0) as usize;
            if bars > MOST_BARS && !reading {
                return Err(fail(format!(
                    "« {} » would last {bars} bars, and a section has {MOST_BARS} at most: slow the tempo, or cut the section in two",
                    draft.name
                )));
            }
            bars
        }
        (None, None) => {
            return Err(fail(format!(
                "section « {} » does not say how long it is: add a line such as « bars 8 »",
                draft.name
            )))
        }
    };
    if reading && bars > crate::reading_score::BARS {
        return Err(PieceError {
            line: draft.duration_line.unwrap_or(draft.line),
            message: "a reading section has at most 64 bars: split it into shorter sections".into(),
        });
    }
    // Finishing can retain the written chords in the section, the arpeggiator and the band.
    budget
        .charge(|| draft.copy_cost().saturating_mul(3))
        .map_err(fail)?;
    // The section is counted as finely as the finest of its tracks, and
    // every track with it: in steps, unless a note is shorter than one.
    for track in &mut draft.tracks {
        track.coarsen();
    }
    let fine = draft
        .tracks
        .iter()
        .fold(1, |fine, track| fine * track.fine / gcd(fine, track.fine));
    for track in &mut draft.tracks {
        track.refine(fine);
    }
    let steps = bars * BAR * fine;
    let mut tracks = Vec::new();
    let (mut motif, mut harmony, mut strings) = (None, None, None);
    let mut pedal = None;
    let mut again = None;
    let mut written_sequence = false;
    // The chords a varied motif lands on: the harmony if the section
    // writes one, else what the strings play.
    let chords: Option<Track> = [Kind::Harmony, Kind::Chords].into_iter().find_map(|kind| {
        let track = draft.tracks.iter().find(|track| track.kind == kind)?;
        Some(Track {
            marks: track.marks.clone(),
            length: track.length,
        })
    });
    for track in draft.tracks {
        if let Some(varied) = track.variations().next().filter(|_| key.is_some()) {
            if reading && (track.earlier.len() + 1) * TAKES > crate::reading_score::VERSIONS {
                return Err(PieceError {
                    line: varied.line,
                    message: "varied expands beyond four reading track versions: remove varied or write up to four explicit versions".into(),
                });
            }
            // A varied note can add at most two notes in one take (a turn).
            budget
                .charge(|| {
                    let notes = track
                        .variations()
                        .map(|motif| motif.notes.len())
                        .sum::<usize>();
                    (track.mark_cost() + notes.saturating_mul(3)).saturating_mul(TAKES)
                })
                .map_err(fail)?;
        }
        let mut versions = track.earlier;
        versions.push(Track {
            marks: track.marks,
            length: track.length,
        });
        let mut varied = track.earlier_varied;
        varied.push(track.varied);
        let mut takes_each = 1;
        if let (true, Some(key)) = (varied.iter().any(|motifs| !motifs.is_empty()), key) {
            // Every version gives as many takes, varied or not, so that
            // each still has its even share of the passes.
            let mut takes = Vec::with_capacity(versions.len() * TAKES);
            for (index, (version, varied)) in versions.iter().zip(&varied).enumerate() {
                takes.push(version.clone());
                for take in 1..TAKES {
                    if varied.is_empty() {
                        takes.push(version.clone());
                        continue;
                    }
                    // The takes are the piece's own: the same for every
                    // seed, which only picks among them. They are drawn
                    // from the names of the section and of the track,
                    // never from where the section is written: a comment
                    // added above it must not change the music.
                    let mut seed = (index as u64) << 8 | take as u64;
                    for byte in draft.name.bytes().chain([0]).chain(track.name.bytes()) {
                        seed = seed.wrapping_mul(0x0100_0000_01B3) ^ u64::from(byte);
                    }
                    let mut rng = Rng::new(seed);
                    takes.push(taken(version, varied, fine, key, chords.as_ref(), &mut rng));
                }
            }
            versions = takes;
            takes_each = TAKES;
        }
        for version in &versions {
            if version.length == 0 {
                return Err(fail(format!(
                    "the {} track of « {} » is empty",
                    track.name, draft.name
                )));
            }
            if version.length > steps {
                return Err(fail(format!(
                    "the {} track of « {} » is {} steps long, but the section has only {} ({bars} bars)",
                    track.name,
                    draft.name,
                    Length(version.length * CUT / fine).said(),
                    bars * BAR
                )));
            }
        }
        let line = Line {
            versions,
            takes: takes_each,
        };
        match track.kind {
            // The motif and its harmony belong to the arpeggiator, not to
            // the tracks that are played as written.
            Kind::Ranks => motif = Some(line),
            // The harmony has one version only: an « or: » is refused.
            Kind::Harmony => harmony = line.versions.into_iter().next(),
            // So has the pedal, which is no track to be played either:
            // the notes it holds are told of it as they start.
            Kind::Pedal => pedal = line.versions.into_iter().next(),
            // And what is said again, which is of the whole piece.
            Kind::Again => again = line.versions.into_iter().next(),
            Kind::Chords => {
                strings = line.versions.first().cloned();
                tracks.push(line);
            }
            kind => {
                written_sequence |= kind == Kind::Notes(Layer::Sequence);
                tracks.push(line);
            }
        }
    }
    // A playhead keeps a place for so many tracks and would leave the
    // rest unplayed without a word: a section that holds more is refused
    // here. No piece can write one while every kind of track has its
    // place; this speaks the day a kind is added and the place is not.
    if tracks.len() > LINES {
        return Err(fail(format!(
            "section « {} » has {} tracks, and {LINES} at most are played: take one out, or give the engine a place for it, « LINES » in the piece module",
            draft.name,
            tracks.len()
        )));
    }
    // What the generated loops follow: the chords written for that, or
    // else those the strings play.
    let section_harmony = harmony.clone().or_else(|| strings.clone());
    let arp = match motif {
        None => None,
        Some(motif) => {
            if written_sequence {
                return Err(fail(format!(
                    "« {} » has both an arp and a sequence track: they are the same instrument, keep one",
                    draft.name
                )));
            }
            // The arp reads its own chords if the section gives it some,
            // and otherwise the chords the strings play.
            let harmony = harmony.or(strings).ok_or_else(|| {
                fail(format!(
                    "the arp of « {} » has no chords to play: add a strings track, or a chords track that only the arp reads",
                    draft.name
                ))
            })?;
            Some(Arp {
                motif,
                harmony,
                octave: draft.arp_octave,
                vary: draft.arp_vary,
                fill: draft.arp_fill,
                turn: draft.arp_turn,
            })
        }
    };
    let (moved, moved_at) = (draft.moved, draft.moved_at.unwrap_or(draft.line));
    let mut section = Section {
        name: draft.name,
        steps,
        fine,
        tempo: draft.tempo.unwrap_or(tempo),
        wind: draft.wind,
        echo: draft.echo,
        tracks,
        curves: draft.curves,
        arp,
        harmony: section_harmony,
        pedal,
        again,
        breaths: Vec::new(),
        parts: Vec::new(),
        drone: draft.drone.map_or(1.0, |(_, level)| level),
        band: draft.band.map_or([1.0; PLAYERS], |(_, band)| band),
        key: draft.key.map(|(_, home)| home),
        atmosphere: draft.atmosphere,
        intensity: draft.intensity,
        density: draft.density,
    };
    // A section that is moved sounds so many semitones from where it is
    // written, every pitch of it: its lines, and the chords its
    // arpeggiator and the loops read. It is done last, so that a motif
    // played `varied` is varied in the key it was written in.
    if moved != 0 {
        let lines = section
            .tracks
            .iter_mut()
            .flat_map(|line| &mut line.versions);
        let read = section.arp.iter_mut().map(|arp| &mut arp.harmony);
        for track in lines.chain(read).chain(section.harmony.as_mut()) {
            if let Err(note) = raise(&mut track.marks, moved) {
                let (by, way, back) = match moved {
                    1.. => (moved, "higher", "lower"),
                    _ => (-moved, "lower", "higher"),
                };
                return Err(PieceError {
                    line: moved_at,
                    message: format!(
                        "moved {by} semitones {way}, « {} » would play {}, outside the range c0 to c9: move the section less, or write that note an octave {back}",
                        section.name,
                        note_name(note)
                    ),
                });
            }
        }
    }
    Ok(section)
}

/// Moves every pitch the marks hold by so many semitones. The error is
/// the first pitch that leaves the range a note is written in.
fn raise(marks: &mut [Mark], by: i32) -> Result<(), i32> {
    for mark in marks {
        let notes = match &mut mark.what {
            What::Note { note, .. } => std::slice::from_mut(note),
            What::Chord { notes, count, .. } | What::Stack { notes, count } => &mut notes[..*count],
            What::Drum { .. } | What::Rank { .. } | What::Pedal | What::Again => continue,
        };
        for note in notes {
            *note += by;
            if !(12..=120).contains(note) {
                return Err(*note);
            }
        }
    }
    Ok(())
}

impl Piece {
    /// Reads a piece from its text; see the `notation` module for how it
    /// is written. The error says which line is wrong and why.
    pub fn parse(text: &str) -> Result<Self, PieceError> {
        Self::read(text, false, &|name| {
            Err(format!(
                "the album « {name} » is a file beside the piece, and this piece was read from its text alone: open the piece from its file"
            ))
        })
    }

    /// Maximum UTF-8 bytes accepted per score or companion by
    /// [`Self::parse_document`].
    pub const MAX_DOCUMENT_BYTES: usize = 1_048_576;

    /// Parses caller-supplied UTF-8 with byte and expansion limits. The
    /// parser never opens a file: the caller supplies the named companion
    /// or a corrective error message. No text is borrowed by the result.
    ///
    /// A score over [`Self::MAX_DOCUMENT_BYTES`] fails at line 0, before
    /// any lookup. A missing or oversized companion fails at the score's
    /// `album` line. Syntax errors in a companion also report that line,
    /// with the companion's own line in the message.
    pub fn parse_document<'a>(
        text: &str,
        companion: impl Fn(&str) -> Result<&'a str, String>,
    ) -> Result<Self, PieceError> {
        if text.len() > Self::MAX_DOCUMENT_BYTES {
            return Err(PieceError {
                line: 0,
                message: "the score exceeds 1 MiB: shorten it or split it into smaller scores"
                    .into(),
            });
        }
        Self::parse_document_with_expansion_limit(text, |name| {
            let shared = companion(name)?;
            if shared.len() > Self::MAX_DOCUMENT_BYTES {
                return Err(format!(
                    "the album « {name} » exceeds 1 MiB: shorten the companion notation"
                ));
            }
            Ok(shared)
        })
    }

    /// Compatibility path for existing player imports that bound notation
    /// expansion but historically did not cap the UTF-8 bytes.
    #[doc(hidden)]
    pub fn parse_document_with_expansion_limit<'a>(
        text: &str,
        companion: impl Fn(&str) -> Result<&'a str, String>,
    ) -> Result<Self, PieceError> {
        Self::read_budgeted(
            text,
            false,
            |name| companion(name).map(Cow::Borrowed),
            ParseBudget(Some(DOCUMENT_ITEMS)),
            None,
        )
    }

    pub(crate) fn read_for_reading(
        text: &str,
    ) -> Result<(Self, crate::reading_score::ScoreTexture), PieceError> {
        use crate::reading_score as profile;
        let mut texture = profile::Texture::default();
        let piece = Self::read_budgeted(
            text,
            false,
            |_| {
                Err("reading scores cannot use an album: put its motifs and sounds in the score and remove the album line".into())
            },
            ParseBudget(Some(profile::EXPANSION)),
            Some(&mut texture),
        )?;
        Ok((piece, texture.finish()))
    }

    /// Returns the companion named by the text without opening any file.
    pub fn companion_name(text: &str) -> Option<&str> {
        album_named(text).map(|(_, name)| name)
    }

    /// Reads a piece from a file. Unlike [`Piece::parse`], it can follow
    /// an `album` line to the file the piece shares its motifs and its
    /// sounds with, which is looked for beside the piece.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, PieceError> {
        let path = path.as_ref();
        let whole = |message: String| PieceError { line: 0, message };
        let text = std::fs::read_to_string(path).map_err(|error| whole(error.to_string()))?;
        Self::read(&text, false, &|name| {
            let album = path.with_file_name(name);
            std::fs::read_to_string(&album).map_err(|error| {
                format!("the album « {} » cannot be read: {error}", album.display())
            })
        })
    }

    /// The files a piece at `path` is made of: itself, and its album if
    /// it names one. For whoever watches a piece for changes.
    pub fn sources(path: impl AsRef<Path>) -> Vec<PathBuf> {
        let path = path.as_ref();
        let mut files = vec![path.to_path_buf()];
        if let Ok(text) = std::fs::read_to_string(path) {
            if let Some(name) = Self::companion_name(&text) {
                files.push(path.with_file_name(name));
            }
        }
        files
    }

    /// Reads a piece. `shipped` is for the engine's own lofi style: its
    /// groove must then say everything, since it is where the other
    /// grooves find what they leave out.
    pub(crate) fn read(text: &str, shipped: bool, album: Album) -> Result<Self, PieceError> {
        Self::read_budgeted(
            text,
            shipped,
            |name| album(name).map(Cow::Owned),
            ParseBudget(None),
            None,
        )
    }

    fn read_budgeted<'a>(
        text: &str,
        shipped: bool,
        album: impl Fn(&str) -> Result<Cow<'a, str>, String>,
        mut budget: ParseBudget,
        texture: Option<&mut crate::reading_score::Texture>,
    ) -> Result<Self, PieceError> {
        use crate::reading_score as profile;
        let reading = texture.is_some();
        let mut title = String::new();
        let mut wind_profile = None;
        let mut tempo = 100.0f64;
        let mut loop_name: Option<(usize, String)> = None;
        let mut play: Option<(usize, String)> = None;
        // Whether the piece comes round, if it says, and the line that does.
        let mut repeats: Option<(usize, bool)> = None;
        let mut sounds = Sounds::default();
        let mut seconds = Vec::new();
        let mut sections: Vec<Section> = Vec::new();
        let mut drafts: Vec<SectionDraft> = Vec::new();
        let mut parts: Vec<PartDraft> = Vec::new();
        let mut drone: Vec<DroneLayer> = Vec::new();
        let mut drone_instrument = Instrument::default();
        let mut piece_key: Option<(i32, Scale)> = None;
        let mut groove: Option<RulesDraft> = None;
        let mut motifs = Motifs::default();
        let mut motif_length = 0;
        let mut swing: Option<f64> = None;
        let mut level = 1.0f32;
        let mut clip = 0.0f32;
        let mut shimmer = 0.0f32;
        let mut walls = 0.0f32;
        let mut even_room = false;
        let mut dip = None;
        let mut tuning: Option<(usize, String)> = None;
        let mut sits = [Sits::default(); Sits::TRACKS];
        let mut air = 1.0f32;
        let mut rise = None;
        let mut block = Block::Top;

        let tempo_of = |value: &str| -> Read<f64> {
            let tempo: f64 = number(value, "a tempo")?;
            if (f64::from(TEMPOS.0)..=f64::from(TEMPOS.1)).contains(&tempo) {
                Ok(tempo)
            } else {
                Err(format!(
                    "a tempo must be between {} and {} beats per minute",
                    TEMPOS.0, TEMPOS.1
                ))
            }
        };

        // The album's lines are read where the piece names it, as if they
        // were written there: what follows in the piece may then use its
        // motifs, and retouch its sounds.
        let named = album_named(text);
        let shared = match named {
            Some((line, name)) => {
                Some(album(name).map_err(|message| PieceError { line, message })?)
            }
            None => None,
        };
        // Companion diagnostics point to both the album directive and
        // the line inside the album, even for validation deferred below.
        let located = |line, inside, message: String| PieceError {
            line,
            message: match (inside, named) {
                (Some(inside), Some((_, name))) => {
                    format!("in the album « {name} », line {inside}: {message}")
                }
                _ => message,
            },
        };
        let mut lines: Vec<(usize, Option<usize>, &str)> = Vec::new();
        let mut add_line = |line, inside, raw| -> Result<(), PieceError> {
            budget
                .charge(|| 1)
                .map_err(|message| located(line, inside, message))?;
            lines.push((line, inside, raw));
            Ok(())
        };
        for (index, raw) in text.lines().enumerate() {
            match (&shared, named) {
                (Some(shared), Some((at, _))) if at == index + 1 => {
                    for (inside, raw) in shared.lines().enumerate() {
                        add_line(at, Some(inside + 1), raw)?;
                    }
                }
                _ => add_line(index + 1, None, raw)?,
            }
        }
        let mut in_album = false;
        // The lines the album declares, and whether the block being read
        // is the piece's own word on one of them.
        let mut album_lines: Vec<String> = Vec::new();
        let mut retouching = false;

        for (line, inside, raw) in lines {
            let fail = |message| located(line, inside, message);
            // The album ends where the piece resumes, whatever block its
            // last line was in.
            if in_album && inside.is_none() {
                block = Block::Top;
            }
            in_album = inside.is_some();
            // A sharp note also uses « # », so only a word that starts with
            // one opens a comment.
            let words = || {
                raw.split_whitespace()
                    .take_while(|word| !word.starts_with('#'))
            };
            budget
                .charge(|| words().map(|word| 1 + word.len().div_ceil(8)).sum())
                .map_err(fail)?;
            let words: Vec<&str> = words().collect();
            let content = words.join(" ");
            let content = content.as_str();
            if content.is_empty() {
                continue;
            }

            if let Some(header) = content.strip_prefix('[') {
                let name = header
                    .strip_suffix(']')
                    .map(str::trim)
                    .filter(|name| !name.is_empty())
                    .ok_or_else(|| {
                        fail(
                            "a section starts with its name between brackets, as in [intro]".into(),
                        )
                    })?;
                if reading && (name == "lofi" || name.starts_with("lofi ")) {
                    return Err(fail("reading scores cannot use the lofi band: write the parts on synthesiser tracks".into()));
                }
                if reading && (name == "drone" || name.starts_with("part ")) {
                    return Err(fail("reading scores need written tracks: replace generated parts and free drones with notes in sections".into()));
                }
                if in_album
                    && !(name.starts_with("sound ")
                        || name.starts_with("line ")
                        || name.starts_with("motif ")
                        || name.starts_with("backing "))
                {
                    return Err(fail(format!(
                        "an album holds motifs, sounds, lines and backings, which its pieces share: [{name}] belongs in a piece"
                    )));
                }
                retouching = false;
                if let Some(machine) = name.strip_prefix("sound ") {
                    let machine = machine.trim();
                    if sounds.line(machine).is_some() {
                        return Err(fail(format!(
                            "« {machine} » is a line the piece declares for itself: what sets it goes in its own block, [line {machine}]"
                        )));
                    }
                    if Machine::named(machine).is_none() {
                        return Err(fail(format!(
                            "there is no machine called « {machine} »: the sounds are sequence, bass, lead, sequence2, lead2, pad, strings and drums, and a drum has its own, kick, snare, hat, clap, open or crash"
                        )));
                    }
                    block = Block::Sound(machine.to_string());
                } else if let Some(own) = name.strip_prefix("line ") {
                    let own = own.trim();
                    // A line the album declares is the piece's too: its
                    // block here retouches it, as a [sound …] block
                    // does a machine the album set.
                    if !in_album && album_lines.iter().any(|shared| shared == own) {
                        retouching = true;
                    } else {
                        declare_line(&mut sounds, own).map_err(fail)?;
                        if in_album {
                            album_lines.push(own.to_string());
                        }
                    }
                    block = Block::Sound(own.to_string());
                } else if let Some(part) = name.strip_prefix("part ") {
                    let part = part.trim();
                    if parts.iter().any(|other| other.name == part) {
                        return Err(fail(format!("there are two parts called « {part} »")));
                    }
                    parts.push(PartDraft {
                        name: part.to_string(),
                        line,
                        loops: None,
                        register: None,
                        notes: Notes::Consonant,
                        level: 0.1,
                        shyness: 0.0,
                        loop_seconds: None,
                        hold_seconds: None,
                        attack_seconds: (0.6, 1.3),
                        release_seconds: (1.5, 2.6),
                        phrase: None,
                        contour: Contour::Wander,
                        spacing_seconds: None,
                        grid: 0,
                        instrument: Instrument::default(),
                        stand_in: None,
                        brightness: 1.0,
                        breath: 1.0,
                        vibrato: None,
                        squeeze: None,
                        touch: 0.0,
                    });
                    block = Block::Part;
                } else if let Some(motif) = name.strip_prefix("motif ") {
                    let motif = motif.trim();
                    let free = !motif.is_empty()
                        && motif
                            .chars()
                            .all(|c| c.is_alphanumeric() || c == '-' || c == '_')
                        && !motif.starts_with(|c: char| c.is_ascii_digit())
                        && !TRANSFORMS.contains(&motif)
                        && note(motif).is_err();
                    if !free {
                        return Err(fail(format!(
                            "« {motif} » cannot name a motif: a name is one word of letters, not a note such as a4, and not one of the words that change a motif ({})",
                            TRANSFORMS.join(", ")
                        )));
                    }
                    if motifs.find(motif).is_some() {
                        return Err(fail(format!("there are two motifs called « {motif} »")));
                    }
                    motifs.named.push((motif.to_string(), line, Vec::new()));
                    motif_length = 0;
                    block = Block::Motif;
                } else if name == "drone" {
                    block = Block::Drone;
                } else if name == "lofi" || name.starts_with("lofi ") {
                    let which = match name.strip_prefix("lofi").unwrap_or("").trim() {
                        "" => GrooveBlock::Pulse,
                        "chords" => GrooveBlock::Chords,
                        "keys" => GrooveBlock::Keys,
                        "bass" => GrooveBlock::Bass,
                        "melody" => GrooveBlock::Melody,
                        "tape" => GrooveBlock::Tape,
                        other => {
                            return Err(fail(format!(
                                "a lofi groove has no « {other} »: its blocks are [lofi], [lofi chords], [lofi keys], [lofi bass], [lofi melody] and [lofi tape]"
                            )))
                        }
                    };
                    let draft = groove.get_or_insert_with(RulesDraft::default);
                    if draft.line == 0 {
                        draft.line = line;
                    }
                    block = Block::Groove(which);
                } else {
                    let (name, backing) = match name.strip_prefix("backing ") {
                        Some(name) => (name.trim(), true),
                        None => (name, false),
                    };
                    if let Some(other) = drafts.iter().find(|draft| draft.name == name) {
                        return Err(fail(match (backing, other.backing) {
                            (false, false) => format!("there are two sections called « {name} »"),
                            (true, true) => format!("there are two backings called « {name} »"),
                            _ => format!("« {name} » names both a section and a backing"),
                        }));
                    }
                    if reading
                        && !backing
                        && drafts.iter().filter(|draft| !draft.backing).count() >= profile::SECTIONS
                    {
                        return Err(fail("a reading score has at most 32 sections: combine some sections or split the score".into()));
                    }
                    drafts.push(SectionDraft {
                        name: name.to_string(),
                        line,
                        backing,
                        begun: false,
                        taken_curves: Vec::new(),
                        bars: None,
                        duration_line: None,
                        tempo: None,
                        wind: 0.0,
                        echo: 3.0,
                        tracks: Vec::new(),
                        last_track: None,
                        curves: Vec::new(),
                        arp_octave: 0,
                        arp_vary: 0.0,
                        arp_fill: vec![1.0],
                        arp_turn: 0.0,
                        parts: None,
                        drone: None,
                        band: None,
                        moved: 0,
                        moved_at: None,
                        minutes: None,
                        key: None,
                        atmosphere: None,
                        intensity: None,
                        density: None,
                    });
                    // Degrees are read in the key of the piece again.
                    motifs.key = piece_key;
                    block = Block::Section;
                }
                continue;
            }

            // In a motif every line is notes.
            if let Block::Motif = block {
                let notes = &mut motifs
                    .named
                    .last_mut()
                    .expect("a motif block has a motif")
                    .2;
                motif_line(notes, &mut motif_length, content).map_err(fail)?;
                continue;
            }

            if let Some((name, written)) = content
                .split_once(':')
                .filter(|(name, _)| !name.contains(char::is_whitespace) && !name.contains('['))
            {
                if !matches!(block, Block::Section) {
                    return Err(fail(format!(
                        "the {name} track is outside any section: start one first, as in [intro]"
                    )));
                }
                let (draft, above) = drafts
                    .split_last_mut()
                    .expect("a section block has a section");
                draft.begun = true;
                if reading {
                    let why = match name {
                        "again" => Some("reading scores cannot replay audio with again: repeat the written notes instead"),
                        "tempo" => Some("reading scores cannot use a tempo curve: set a steady tempo in each section"),
                        name if name.split_once('.').is_some_and(|(_, setting)| profile::cloud_setting(setting)) =>
                            Some("reading scores cannot use grain clouds: remove the cloud curve"),
                        _ => None,
                    };
                    if let Some(why) = why {
                        return Err(fail(why.into()));
                    }
                }
                // How much of the arpeggiator's motif sounds, as it travels.
                if name == "arp.fill" {
                    let points = written
                        .split('>')
                        .map(arp_fill)
                        .collect::<Read<Vec<f32>>>()
                        .map_err(fail)?;
                    if points.len() < 2 {
                        return Err(fail(
                            "a curve needs at least two values, where it starts and where it ends, as in « arp.fill: 0.3 > 1 »".into(),
                        ));
                    }
                    draft.arp_fill = points;
                    continue;
                }
                // A name with a dot, the wind or the tempo, is a curve and
                // not a track.
                if matches!(
                    name,
                    "wind"
                        | "tempo"
                        | "intensity"
                        | "density"
                        | "dull"
                        | "thin"
                        | "room"
                        | "echoes"
                ) || name.contains('.')
                {
                    let curve = curve(name, written, &sounds).map_err(fail)?;
                    if reading
                        && matches!(curve.aim, Aim::Sound(_, setting) if !matches!(setting, Setting::Rate | Setting::Depth))
                    {
                        return Err(fail("only rate and depth synthesiser curves fit the reading budget: set other values in their sound blocks".into()));
                    }
                    if let Some(at) = draft.taken_curves.iter().position(|aim| *aim == curve.aim) {
                        // The one taken with a « like » line gives way.
                        draft.taken_curves.remove(at);
                        draft.curves.retain(|other| other.aim != curve.aim);
                    }
                    if draft.curves.iter().any(|other| other.aim == curve.aim) {
                        return Err(fail(format!("{name} already has a curve in this section")));
                    }
                    if curve.aim == Aim::Wind {
                        draft.wind = curve.points[0];
                    }
                    // What asks for the section's tempo without a step
                    // is given the one it starts at.
                    if curve.aim == Aim::Tempo {
                        draft.tempo = Some(f64::from(curve.points[0]));
                    }
                    draft.curves.push(curve);
                    continue;
                }
                // « or: » writes another version of the track written last.
                if name == "or" {
                    let at = draft.last_track.ok_or_else(|| {
                        fail("an « or: » line gives another version of the track above it, and there is none".into())
                    })?;
                    let track = &mut draft.tracks[at];
                    if matches!(track.kind, Kind::Chords | Kind::Harmony) {
                        return Err(fail(format!(
                            "the {} track has one version only: to change the chords, write another section and let the play line choose",
                            track.name
                        )));
                    }
                    if track.kind == Kind::Again {
                        return Err(fail(
                            "the again track has one version only: what it says again is whatever was just heard, whichever version that was".into(),
                        ));
                    }
                    if track.kind == Kind::Pedal {
                        return Err(fail(
                            "the pedal track has one version only: the notes it holds are picked for each pass, and the pedal is the same under them all".into(),
                        ));
                    }
                    if track.length == 0 {
                        return Err(fail(format!(
                            "the {} track is empty: write a version before giving another",
                            track.name
                        )));
                    }
                    if reading && track.earlier.len() + 1 >= profile::VERSIONS {
                        return Err(fail(
                            "a reading track has at most four versions: remove an or: alternative"
                                .into(),
                        ));
                    }
                    let closed = Track {
                        marks: std::mem::take(&mut track.marks),
                        length: std::mem::take(&mut track.length),
                    };
                    track.earlier.push(closed);
                    let varied = std::mem::take(&mut track.varied);
                    track.earlier_varied.push(varied);
                    track
                        .write(written, &motifs, &mut budget, line)
                        .map_err(fail)?;
                    track.written_on(line);
                    continue;
                }
                let kind = kind(name)
                    .or_else(|| sounds.line(name).map(Kind::Notes))
                    .ok_or_else(|| {
                        fail(format!(
                            "there is no track called « {name} »: the tracks are strings, pad, sequence, sequence2, bass, lead, lead2, kick, snare, hat, clap, open, crash, arp, chords, pedal and again, and the lines the piece declares before its sections, as in [line {name}]"
                        ))
                    })?;
                let fresh = || Draft {
                    name: name.to_string(),
                    kind,
                    taken: false,
                    marks: Vec::new(),
                    length: 0,
                    fine: 1,
                    earlier: Vec::new(),
                    varied: Vec::new(),
                    earlier_varied: Vec::new(),
                    chords: false,
                    chord_line: None,
                };
                // « bass: as dawn » plays what the section above wrote.
                let from = written.trim().strip_prefix("as ").map(str::trim);
                let copied = match from {
                    None => None,
                    Some(from) => {
                        let source = above.iter().find(|other| other.name == from).ok_or_else(|| {
                            fail(format!(
                                "« {name}: as {from} » takes the {name} track of « {from} », and no section or backing of that name is written above this line"
                            ))
                        })?;
                        let track = source
                            .tracks
                            .iter()
                            .find(|track| track.name == name)
                            .ok_or_else(|| {
                                fail(format!("« {from} » has no {name} track to take"))
                            })?;
                        budget.charge(|| track.copy_cost()).map_err(fail)?;
                        Some(Draft {
                            taken: false,
                            ..track.clone()
                        })
                    }
                };
                let at = match draft.tracks.iter().position(|track| track.name == name) {
                    Some(at) => {
                        let track = &mut draft.tracks[at];
                        if track.taken {
                            *track = fresh();
                        } else if copied.is_some() {
                            return Err(fail(format!(
                                "the {name} track is already written in this section: « as » takes a whole track, and comes first"
                            )));
                        }
                        at
                    }
                    None => {
                        if reading && draft.tracks.len() >= profile::TRACKS {
                            return Err(fail("a reading section has at most eight tracks: remove a track or use another section".into()));
                        }
                        draft.tracks.push(fresh());
                        draft.tracks.len() - 1
                    }
                };
                draft.last_track = Some(at);
                match copied {
                    Some(copied) => draft.tracks[at] = copied,
                    None => {
                        draft.tracks[at]
                            .write(written, &motifs, &mut budget, line)
                            .map_err(fail)?;
                        draft.tracks[at].written_on(line);
                    }
                }
                continue;
            }

            let (key, value) = content
                .split_once(char::is_whitespace)
                .map(|(key, value)| (key, value.trim()))
                .unwrap_or((content, ""));
            if reading {
                let why = match (&block, key, value) {
                    (Block::Top, "repeat", "no") => Some("repeat no ends the score: use repeat yes and, if needed, loop followed by a section name"),
                    (Block::Sound(_), key, value) => profile::sound(key, value),
                    (Block::Top, key, value) => profile::room(key, value),
                    _ => None,
                };
                if let Some(why) = why {
                    return Err(fail(why.into()));
                }
            }
            if in_album && matches!(block, Block::Top) && key != "format" {
                return Err(fail(format!(
                    "an album holds motifs, sounds, lines and backings, which its pieces share: « {key} » belongs in a piece"
                )));
            }
            match (&block, key) {
                // A second sequence or lead starts from what the piece
                // makes of the first, wherever its block stands: it is
                // set once the whole piece has been read.
                // Which synthesiser a line of the piece's own is made
                // as: said first, since it is where the line starts from.
                (Block::Sound(machine), "like") if sounds.line(machine).is_some() => {
                    if retouching {
                        return Err(fail(format!(
                            "the album says what « {machine} » is like, and a piece cannot make it another: change its settings here, or declare a line under another name, as in [line {machine}2]"
                        )));
                    }
                    make_like(&mut sounds, machine, value).map_err(fail)?;
                }
                (Block::Sound(machine), _)
                    if matches!(machine.as_str(), "sequence2" | "lead2") =>
                {
                    seconds.push((machine.clone(), key.to_string(), value.to_string(), line, inside));
                }
                (Block::Sound(machine), _) => {
                    set_sound(&mut sounds, machine, key, value).map_err(fail)?;
                }
                (Block::Part, _) => {
                    let part = parts.last_mut().expect("a part block has a part");
                    set_part(part, key, value).map_err(fail)?;
                }
                // A motif's lines are notes, taken above.
                (Block::Motif, _) => {}
                (Block::Groove(which), _) => {
                    let draft = groove.as_mut().expect("a groove block has a groove");
                    set_groove(draft, *which, key, value).map_err(fail)?;
                }
                (Block::Drone, "instrument") => {
                    let instrument = Instrument::named(value)
                        .filter(|instrument| instrument.sustains())
                        .ok_or_else(|| {
                            fail(format!(
                                "« {value} » cannot play a drone, which holds its notes for the whole piece: a drone plays pad, strings, flute or reed"
                            ))
                        })?;
                    drone_instrument = instrument;
                }
                (Block::Drone, "layer") => {
                    if drone.len() == 8 {
                        return Err(fail("a drone has eight layers at most".into()));
                    }
                    drone.push(drone_layer(value).map_err(fail)?);
                }
                (Block::Drone, _) => {
                    return Err(fail(format!(
                        "« {key} » means nothing in a drone: it is made of lines such as « layer -12 2 0.1 », and may name its instrument"
                    )))
                }
                (Block::Top, "format") => {
                    let version: u32 = number(value, "a format version").map_err(fail)?;
                    if version != FORMAT {
                        return Err(fail(format!(
                            "this piece is written for format {version}, and this engine reads format {FORMAT}"
                        )));
                    }
                }
                (Block::Top, "album") => {
                    return Err(fail(
                        "a piece has one album, named once: put what the two hold in one file".into(),
                    ))
                }
                (Block::Top, "wind-profile") => {
                    if wind_profile.is_some() {
                        return Err(fail("write wind-profile only once in the header: wind-profile classic|breeze|gusts|whistle".into()));
                    }
                    let profile = match value {
                        "classic" => WindProfile::Classic,
                        "breeze" => WindProfile::Breeze,
                        "gusts" => WindProfile::Gusts,
                        "whistle" => WindProfile::Whistle,
                        _ => return Err(fail("expected wind-profile classic|breeze|gusts|whistle in the header".into())),
                    };
                    wind_profile = Some((line, profile));
                }
                (_, "wind-profile") => return Err(fail(
                    "wind-profile belongs in the header, before any block: wind-profile classic|breeze|gusts|whistle".into(),
                )),
                (Block::Top, "title") => title = value.to_string(),
                (Block::Top, "tempo") => tempo = tempo_of(value).map_err(fail)?,
                (Block::Top, "loop") => loop_name = Some((line, value.to_string())),
                (Block::Top, "play") => play = Some((line, value.to_string())),
                (Block::Top, "repeat") => {
                    repeats = Some((
                        line,
                        match value {
                            "yes" => true,
                            "no" => false,
                            _ => {
                                return Err(fail(format!(
                                    "« repeat {value} »: write « repeat no » for a piece that ends after its last section, or « repeat yes », which is what a piece does unless told"
                                )))
                            }
                        },
                    ));
                }
                (Block::Top, "key") => {
                    piece_key = Some(key_of(value).map_err(fail)?);
                    motifs.key = piece_key;
                }
                (Block::Top, "level") => {
                    level = range(value, "a level", 0.25, 4.0).map_err(fail)?.0 as f32;
                }
                (Block::Top, "clip") => {
                    clip = range(value, "a clip", 0.0, 9.0).map_err(fail)?.0 as f32;
                }
                (Block::Top, "shimmer") => {
                    shimmer = range(value, "a shimmer", 0.0, 1.0).map_err(fail)?.0 as f32;
                }
                (Block::Top, "dip") => {
                    dip = Some(range(value, "the dip", 0.0, 1.0).map_err(fail)?.0 as f32);
                }
                (Block::Top, "walls") => {
                    walls = range(value, "the walls", 0.0, 2.0).map_err(fail)?.0 as f32;
                }
                (Block::Top, "room") => {
                    even_room = match value {
                        "even" => true,
                        "deep" => false,
                        other => {
                            return Err(fail(format!(
                                "« {other} » is no room: expected deep, the usual one, or even"
                            )));
                        }
                    };
                }
                (Block::Top, "tuning") => tuning = Some((line, value.to_string())),
                (Block::Top, "late") => late_of(value, &mut sits).map_err(fail)?,
                (Block::Top, "loose") => loose_of(value, &mut sits).map_err(fail)?,
                (Block::Top, "uneven") => uneven_of(value, &mut sits).map_err(fail)?,
                (Block::Top, "air") => {
                    air = range(value, "an air", 0.0, 1.0).map_err(fail)?.0 as f32;
                }
                (Block::Top, "rise") => {
                    rise = Some(range(value, "a rise", 0.0, 30.0).map_err(fail)?.0 as f32);
                }
                (Block::Top, "swing") => {
                    swing = Some(range(value, "a swing", 0.0, 0.5).map_err(fail)?.0);
                }
                (Block::Section, "like") => {
                    let (draft, above) = drafts
                        .split_last_mut()
                        .expect("a section block has a section");
                    if draft.begun {
                        return Err(fail(
                            "a « like » line comes first in its section: what follows it changes what was taken".into(),
                        ));
                    }
                    let (from, without) = match value.split_once(" without ") {
                        Some((from, without)) => (from.trim(), without),
                        None => (value, ""),
                    };
                    let source = above.iter().find(|other| other.name == from).ok_or_else(|| {
                        fail(format!(
                            "« like {from} »: no section or backing called « {from} » is written above this line"
                        ))
                    })?;
                    budget
                        .charge(|| source.copy_cost() + source.curves.len())
                        .map_err(fail)?;
                    let mut taken = SectionDraft {
                        name: std::mem::take(&mut draft.name),
                        line: draft.line,
                        backing: draft.backing,
                        begun: true,
                        last_track: None,
                        taken_curves: source.curves.iter().map(|curve| curve.aim).collect(),
                        drone: source.drone.map(|(_, drone)| (line, drone)),
                        band: source.band.map(|(_, band)| (line, band)),
                        // How far the other is moved comes with it, and
                        // this one may still say its own line.
                        moved_at: None,
                        ..source.clone()
                    };
                    if let Some((at, _)) = &mut taken.parts {
                        *at = line;
                    }
                    for track in &mut taken.tracks {
                        track.taken = true;
                    }
                    for name in without.split_whitespace() {
                        let at = taken.tracks.iter().position(|track| track.name == name).ok_or_else(|| {
                            fail(format!("« {from} » has no {name} track to leave out"))
                        })?;
                        taken.tracks.remove(at);
                    }
                    *draft = taken;
                    // A key of its own comes with the section taken.
                    motifs.key = draft.degrees_in(piece_key);
                }
                (Block::Section, _) => {
                    let draft = drafts.last_mut().expect("a section block has a section");
                    draft.begun = true;
                    match key {
                        "bars" => {
                            let bars: usize = number(value, "a number of bars").map_err(fail)?;
                            if !(1..=MOST_BARS).contains(&bars) {
                                return Err(fail(format!(
                                    "a section lasts between 1 and {MOST_BARS} bars"
                                )));
                            }
                            draft.bars = Some(bars);
                            draft.duration_line = Some(line);
                            draft.minutes = None;
                        }
                        "minutes" => {
                            let minutes = range(value, "a number of minutes", 0.05, 600.0)
                                .map_err(fail)?
                                .0;
                            draft.minutes = Some(minutes);
                            draft.duration_line = Some(line);
                            draft.bars = None;
                        }
                        "key" => {
                            // Degrees are read as they are written, in
                            // the key that stands on their line.
                            if draft.tracks.iter().any(|track| !track.taken) {
                                return Err(fail(format!(
                                    "the key of « {} » comes before its tracks, which are read in it: move this line up, under the section's name",
                                    draft.name
                                )));
                            }
                            draft.key = Some((line, home_of(value).map_err(fail)?));
                            motifs.key = draft.degrees_in(piece_key);
                        }
                        "atmosphere" => {
                            draft.atmosphere = Some(Atmosphere::named(value).ok_or_else(|| {
                                let names: Vec<&str> =
                                    Atmosphere::NAMED.iter().map(|(name, _)| *name).collect();
                                fail(format!(
                                    "« {value} » is not an atmosphere: they are {}",
                                    names.join(", ")
                                ))
                            })?);
                        }
                        "intensity" => {
                            draft.intensity =
                                Some(range(value, "an intensity", 0.0, 1.0).map_err(fail)?.0 as f32);
                        }
                        "density" => {
                            draft.density =
                                Some(range(value, "a density", 0.0, 1.0).map_err(fail)?.0 as f32);
                        }
                        "tempo" => {
                            // A tempo said plainly takes the place of one
                            // that moves, if that came with a « like »
                            // line; beside one the section wrote itself,
                            // it would say nothing.
                            if let Some(at) =
                                draft.taken_curves.iter().position(|aim| *aim == Aim::Tempo)
                            {
                                draft.taken_curves.remove(at);
                                draft.curves.retain(|curve| curve.aim != Aim::Tempo);
                            }
                            if draft.curves.iter().any(|curve| curve.aim == Aim::Tempo) {
                                return Err(fail(
                                    "the tempo of this section moves already, by its « tempo: » line, which starts where it says: take one of the two lines out".into(),
                                ));
                            }
                            draft.tempo = Some(tempo_of(value).map_err(fail)?);
                        }
                        "wind" => {
                            let wind: f32 = number(value, "a level").map_err(fail)?;
                            if !(0.0..=1.0).contains(&wind) {
                                return Err(fail("the wind goes from 0 to 1".into()));
                            }
                            draft.wind = wind;
                        }
                        "parts" => draft.parts = Some((line, value.to_string())),
                        "band" => draft.band = Some((line, band_of(value).map_err(fail)?)),
                        "drone" => {
                            let level: f32 = number(value, "a level").map_err(fail)?;
                            if !(0.0..=2.0).contains(&level) {
                                return Err(fail("the drone goes from 0 to 2".into()));
                            }
                            draft.drone = Some((line, level));
                        }
                        "echo" => {
                            let echo: f64 = number(value, "a number of steps").map_err(fail)?;
                            if !(0.25..=16.0).contains(&echo) {
                                return Err(fail("the echo lasts between 0.25 and 16 steps".into()));
                            }
                            draft.echo = echo;
                        }
                        "higher" | "lower" => {
                            if draft.moved_at.is_some() {
                                return Err(fail(
                                    "a section says once how far it is moved: write one line for the whole way, as in « higher 5 »".into(),
                                ));
                            }
                            let semitones = value
                                .parse::<i32>()
                                .ok()
                                .filter(|semitones| (1..=MOST_MOVED).contains(semitones))
                                .ok_or_else(|| {
                                    fail(format!(
                                        "« {key} {value} »: a section is moved by a whole number of semitones, from 1 to {MOST_MOVED}, as in « higher 2 » for a tone up or « lower 7 » for a fifth down"
                                    ))
                                })?;
                            draft.moved += if key == "higher" { semitones } else { -semitones };
                            draft.moved_at = Some(line);
                        }
                        "arp.octave" => {
                            let octave: i32 = number(value, "a number of octaves").map_err(fail)?;
                            if !(-3..=4).contains(&octave) {
                                return Err(fail(
                                    "an arp plays between 3 octaves below its chords and 4 above".into(),
                                ));
                            }
                            draft.arp_octave = octave;
                        }
                        "arp.fill" => {
                            draft.arp_fill = vec![arp_fill(value).map_err(fail)?];
                        }
                        "arp.turn" => {
                            let turn: f32 = number(value, "a chance").map_err(fail)?;
                            if !(0.0..=1.0).contains(&turn) {
                                return Err(fail("arp.turn is a chance, from 0 to 1".into()));
                            }
                            draft.arp_turn = turn;
                        }
                        "arp.vary" => {
                            let vary: f32 = number(value, "a chance").map_err(fail)?;
                            if !(0.0..=1.0).contains(&vary) {
                                return Err(fail("arp.vary is a chance, from 0 to 1".into()));
                            }
                            draft.arp_vary = vary;
                        }
                        _ => {
                            return Err(fail(format!(
                                "« {key} » means nothing in a section: expected bars, minutes, tempo, wind, echo, key, atmosphere, intensity, density, like, higher, lower, arp.octave, arp.vary, arp.fill, arp.turn, or a track such as « lead: a4:4 »"
                            )))
                        }
                    }
                }
                (Block::Top, _) => {
                    return Err(fail(format!(
                        "« {key} » means nothing here: expected format, title, tempo, level, clip, shimmer, walls, room, dip, air, rise, wind-profile, swing, late, loose, uneven, key, tuning, album, play, loop, repeat, or a section such as [intro]"
                    )))
                }
            }
        }

        // What each section says of the generated parts, kept aside until
        // the parts themselves are known.
        let mut asked: Vec<Asked> = Vec::new();
        // The line each section starts on, for what can only be said of a
        // section once the whole piece is read.
        let mut section_lines: Vec<usize> = Vec::new();
        // The lines of single notes that write a chord: which, by what
        // name, and the line of the file that does.
        let mut chorded: Vec<(Layer, String, usize)> = Vec::new();
        // For each section, how far it is moved and the line that says so.
        let mut moved: Vec<(i32, usize)> = Vec::new();
        // For each section, the key of its own and the line that says so.
        let mut keyed: Vec<Option<(usize, Home)>> = Vec::new();
        // The first section to ask something of a band, if any does.
        let band_line = drafts
            .iter()
            .filter(|draft| !draft.backing)
            .find_map(|draft| draft.band.map(|(line, _)| line));
        for draft in drafts {
            if draft.backing {
                continue;
            }
            asked.push(Asked {
                parts: draft.parts.clone(),
                drone_line: draft.drone.map(|(line, _)| line),
            });
            section_lines.push(draft.line);
            moved.push((draft.moved, draft.moved_at.unwrap_or(draft.line)));
            chorded.extend(draft.tracks.iter().filter_map(|track| {
                match (track.kind, track.chord_line) {
                    (Kind::Notes(layer), Some(line)) => Some((layer, track.name.clone(), line)),
                    _ => None,
                }
            }));
            keyed.push(draft.key);
            let key = draft.degrees_in(piece_key);
            sections.push(finish(draft, tempo, key, &mut budget, reading)?);
        }
        if let Some((line, false)) = repeats {
            if sections.is_empty() {
                return Err(PieceError {
                    line,
                    message: "« repeat no » ends a piece after its last section, and this one has none: add a section such as [intro], or remove the line".into(),
                });
            }
            if let Some((_, name)) = &loop_name {
                return Err(PieceError {
                    line,
                    message: format!(
                        "the piece says both « repeat no » and « loop {name} »: one that ends does not come back, keep one of the two lines"
                    ),
                });
            }
        }
        let repeats = repeats.is_none_or(|(_, repeats)| repeats);
        if let Some((line, _)) = wind_profile {
            if sections.is_empty() {
                return Err(PieceError {
                    line,
                    message: "wind-profile needs a piece with sections: add a section such as [intro], or remove the wind-profile line".into(),
                });
            }
        }
        // The generated side of the piece: its parts and its drone.
        let score = if parts.is_empty() {
            if !drone.is_empty() {
                return Err(PieceError {
                    line: 0,
                    message: "a drone alone is not a piece: give it parts, as in [part body]"
                        .into(),
                });
            }
            None
        } else {
            // Written notes are in a key; loops left to find their own
            // would be in another.
            if !sections.is_empty() && piece_key.is_none() {
                return Err(PieceError {
                    line: 0,
                    message: "the piece has parts beside its sections but does not say its key, so the loops could not agree with the written notes: add a line such as « key d minor » at the top"
                        .into(),
                });
            }
            let mut finished = Vec::new();
            for part in parts {
                finished.push(finish_part(part)?);
            }
            let loops: usize = finished.iter().map(|part| part.loops).sum();
            if loops > MOST_LOOPS_IN_ALL {
                return Err(PieceError {
                    line: 0,
                    message: format!(
                        "the parts call for {loops} loops in all, and a piece has {MOST_LOOPS_IN_ALL} at most"
                    ),
                });
            }
            Some(Score {
                parts: finished,
                drone,
                drone_instrument,
            })
        };
        // Which parts play in each section: all of them unless it says.
        for (section, Asked { parts, drone_line }) in sections.iter_mut().zip(asked) {
            let Some(score) = &score else {
                if let Some(line) = parts.map(|(line, _)| line).or(drone_line) {
                    return Err(PieceError {
                        line,
                        message: "the piece has no parts and no drone to speak of: write them first, as in [part body] and [drone]"
                            .into(),
                    });
                }
                continue;
            };
            let Some((line, names)) = parts else {
                continue;
            };
            budget
                .charge(|| score.parts.len())
                .map_err(|message| PieceError { line, message })?;
            section.parts = vec![0.0; score.parts.len()];
            for word in names.split_whitespace() {
                // A name alone plays the part as it says; a level after a
                // colon makes it louder or quieter here.
                let (name, level) = match word.split_once(':') {
                    None => (word, 1.0f32),
                    Some((name, level)) => {
                        let fail = |message: String| PieceError { line, message };
                        let level: f32 = number(level, "a level").map_err(fail)?;
                        if !(0.0..=2.0).contains(&level) {
                            return Err(fail(format!(
                                "« {word} »: the level of a part in a section goes from 0 to 2"
                            )));
                        }
                        (name, level)
                    }
                };
                match name {
                    "none" => {}
                    "all" => section.parts.fill(level),
                    _ => {
                        let part = score
                            .parts
                            .iter()
                            .position(|part| part.name == name)
                            .ok_or_else(|| {
                                let known: Vec<&str> =
                                    score.parts.iter().map(|part| part.name.as_str()).collect();
                                PieceError {
                                    line,
                                    message: format!(
                                        "« {name} » is not a part of the piece: its parts are {}; « all » and « none » are understood too",
                                        known.join(", ")
                                    ),
                                }
                            })?;
                        section.parts[part] = level;
                    }
                }
            }
        }
        // A groove: the lofi style's band, alone or under written sections.
        let rules = match groove {
            None => None,
            Some(draft) => {
                if sections.is_empty() && score.is_some() {
                    return Err(PieceError {
                        line: draft.line,
                        message: "a band and parts need sections to say who plays where: write one, as in [intro], or keep only one of the two"
                            .into(),
                    });
                }
                // Written notes are in a key, and so must the band be.
                if !sections.is_empty() && piece_key.is_none() {
                    return Err(PieceError {
                        line: draft.line,
                        message: "the piece has a band beside its sections but does not say its key, so the band could not agree with the written notes: add a line such as « key d dorian » at the top"
                            .into(),
                    });
                }
                // The band builds its chords in thirds, which takes the
                // seven notes of a scale: five or six do not stack that way.
                if let Some((_, scale)) = piece_key {
                    if scale.steps().len() != 7 {
                        return Err(PieceError {
                            line: draft.line,
                            message: "the band builds its chords on a scale of seven notes, and the key of the piece has fewer: keep the band for a seven-note key, or leave the harmony to parts, which play any scale"
                                .into(),
                        });
                    }
                }
                for (line, home) in keyed.iter().flatten() {
                    if home.scale.is_some_and(|scale| scale.steps().len() != 7) {
                        return Err(PieceError {
                            line: *line,
                            message: "the band builds its chords on a scale of seven notes, and the key of this section has fewer: give it a seven-note key, or the note alone, as in « key a »"
                                .into(),
                        });
                    }
                }
                let base = (!shipped).then(Rules::lofi);
                Some(finish_rules(draft, base.as_ref())?)
            }
        };
        if let (None, Some(line)) = (&rules, band_line) {
            return Err(PieceError {
                line,
                message: "the piece has no band to speak of: give it one with a [lofi] block, which may be empty"
                    .into(),
            });
        }
        // What the engine makes up as it plays is in the key of the piece,
        // and a section that is moved leaves that key: the loops, the
        // drone and the band would stay behind. Such a section must be
        // without them.
        for (section, (by, line)) in sections.iter().zip(&moved) {
            if *by == 0 {
                continue;
            }
            let score = score.as_ref();
            let parts = score.is_some_and(|score| {
                (0..score.parts.len())
                    .any(|part| section.parts.get(part).is_none_or(|level| *level > 0.0))
            });
            let drone = score.is_some_and(|score| !score.drone.is_empty()) && section.drone > 0.0;
            let band = rules.is_some() && section.band.iter().any(|level| *level > 0.0);
            let stays = match (parts, drone, band) {
                (true, ..) => (
                    "the parts are",
                    "their loops stay in the key of the piece",
                    "parts none",
                ),
                (_, true, _) => (
                    "the drone is",
                    "it stays on the tonic of the piece",
                    "drone 0",
                ),
                (.., true) => (
                    "the band is",
                    "it plays in the key of the piece",
                    "band none",
                ),
                _ => continue,
            };
            return Err(PieceError {
                line: *line,
                message: format!(
                    "« {} » is moved and {} not: {}. Add « {} » to the section, or write it where it is to sound",
                    section.name, stays.0, stays.1, stays.2
                ),
            });
        }
        // The band changes chord at the bar line. A chord written for it
        // inside a bar would be passed over without a word, and would be
        // heard the day the band learns to change there: it is refused.
        if rules.is_some() {
            for (section, line) in sections.iter().zip(&section_lines) {
                let Some(harmony) = &section.harmony else {
                    continue;
                };
                let for_the_band = harmony.marks.iter().any(|mark| {
                    matches!(
                        mark.what,
                        What::Chord {
                            degree: Some(_),
                            ..
                        }
                    )
                });
                let on_bar_lines = harmony.length.is_multiple_of(BAR)
                    && harmony.marks.iter().all(|mark| mark.at.is_multiple_of(BAR));
                if for_the_band && !on_bar_lines {
                    return Err(PieceError {
                        line: *line,
                        message: format!(
                            "the band changes chord at the bar line, and a chord of « {} » begins inside a bar: give each chord of its chords track whole bars, as in 2:32 5:16 1:16",
                            section.name
                        ),
                    });
                }
            }
        }
        // A grid counts the steps of a tempo, and loops alone have none.
        if let (true, Some(score)) = (sections.is_empty(), &score) {
            if let Some(part) = score.parts.iter().find(|part| part.grid > 0) {
                return Err(PieceError {
                    line: 0,
                    message: format!(
                        "part « {} » has a grid, but the piece has no section and so no tempo to count steps by: remove the grid, or write a section",
                        part.name
                    ),
                });
            }
        }
        if sections.is_empty() && score.is_none() && rules.is_none() {
            return Err(PieceError {
                line: 0,
                message:
                    "the piece has no section: write one, starting with a line such as [intro]"
                        .into(),
            });
        }
        let mut section_indexes = BTreeMap::new();
        for (index, section) in sections.iter().enumerate() {
            section_indexes
                .entry(section.name.as_str())
                .or_insert(index);
        }
        let named = |name: &str| section_indexes.get(name).copied();

        // The order the sections are played in: the play line if there is
        // one, and otherwise each section once, as written.
        let order: Vec<Slot> = match &play {
            None => (0..sections.len())
                .map(|section| Slot {
                    choices: vec![section],
                })
                .collect(),
            Some((line, written)) => {
                let fail = |message: String| PieceError {
                    line: *line,
                    message,
                };
                let mut order = Vec::new();
                let mut named_in_play = vec![false; sections.len()];
                for place in written.split(|c: char| c.is_whitespace() || c == ',') {
                    if place.is_empty() {
                        continue;
                    }
                    let (names, times) = match place.split_once('*') {
                        Some((names, times)) => {
                            let times: usize = times
                                .parse()
                                .ok()
                                .filter(|times| (1..=MOST_TIMES).contains(times))
                                .ok_or_else(|| {
                                    fail(format!(
                                        "« {place} »: after the * comes how many times, from 1 to {MOST_TIMES}"
                                    ))
                                })?;
                            (names, times)
                        }
                        None => (place, 1),
                    };
                    let mut choices = Vec::new();
                    for name in names.split('|') {
                        let index = named(name).ok_or_else(|| {
                            fail(format!(
                                "play names « {name} », which is not a section of the piece"
                            ))
                        })?;
                        named_in_play[index] = true;
                        choices.push(index);
                    }
                    if reading && choices.len() > profile::CHOICES {
                        return Err(fail("a reading play position has at most four choices: remove a choice separated by |".into()));
                    }
                    if reading && order.len() + times > profile::PLACES {
                        return Err(fail("reading play has at most 128 positions after expansion: shorten the play line or reduce repetitions".into()));
                    }
                    budget
                        .charge(|| times.saturating_mul(choices.len() + 1))
                        .map_err(fail)?;
                    for _ in 0..times {
                        order.push(Slot {
                            choices: choices.clone(),
                        });
                    }
                }
                if order.is_empty() {
                    return Err(fail(
                        "play lists the sections in the order they are played, as in « play intro theme*2 end »"
                            .into(),
                    ));
                }
                // A section written and never played is a slip more often
                // than a draft.
                for (index, section) in sections.iter().enumerate() {
                    if !named_in_play[index] {
                        return Err(fail(format!(
                            "section « {} » is never played: add it to the play line or remove it",
                            section.name
                        )));
                    }
                }
                order
            }
        };
        let loop_from = match loop_name {
            None => 0,
            Some((line, name)) => {
                let fail = |message: String| PieceError { line, message };
                let section = named(&name).ok_or_else(|| {
                    fail(format!(
                        "loop names « {name} », which is not a section of the piece"
                    ))
                })?;
                order
                    .iter()
                    .position(|slot| slot.choices.contains(&section))
                    .ok_or_else(|| {
                        fail(format!(
                            "loop names « {name} », which the play line never plays"
                        ))
                    })?
            }
        };
        // A second line takes after the first in everything but where it
        // stands, which is across from it.
        sounds.sequence2 = Patch {
            pan: sounds.sequence2.pan,
            ..sounds.sequence
        };
        sounds.lead2 = Patch {
            pan: sounds.lead2.pan,
            ..sounds.lead
        };
        for (machine, key, value, line, inside) in seconds {
            set_sound(&mut sounds, &machine, &key, &value)
                .map_err(|message| located(line, inside, message))?;
        }
        // A chord on a line is for an instrument, which holds several
        // notes at once: a synthesiser holds one. And since a piece is
        // played without a bank too, a sampled instrument must name what
        // stands in for it, or the chord would fall on the synthesiser.
        for (layer, name, line) in chorded {
            let plays = sounds.patch(layer).played.is_some_and(|played| {
                !matches!(played.instrument, Instrument::Sampled(_)) || played.stand_in.is_some()
            });
            // A line of the piece's own has a few notes to itself on
            // its synthesiser, where a machine has one: a chord plays
            // there, and where a sampled instrument falls back on it.
            let own = matches!(layer, Layer::Named(_))
                && sounds.patch(layer).played.is_none_or(|played| {
                    matches!(played.instrument, Instrument::Sampled(_)) && played.stand_in.is_none()
                });
            let plays = plays || own;
            if !plays {
                let said = match sounds.patch(layer).played {
                    None => format!("the {name} is played by its synthesiser, which plays one note at a time"),
                    Some(played) => format!(
                        "the {name} asks for « {} » and names nothing to stand in for it, so that without a bank it falls on its synthesiser, which plays one note at a time",
                        played.instrument.name()
                    ),
                };
                let correction = if reading {
                    "write the chord on strings instead of monophonic tracks".to_string()
                } else {
                    format!("give the line an instrument that plays everywhere, as in « instrument sampled piano or piano » in [sound {name}], or write the chord on the pad or the strings")
                };
                return Err(PieceError {
                    line,
                    message: format!(
                        "a chord is written on the {name} track, and {said}: {correction}"
                    ),
                });
            }
        }
        let tuning = match tuning {
            Some((line, value)) => {
                tuning_of(&value, piece_key).map_err(|message| PieceError { line, message })?
            }
            None => Tuning::EQUAL,
        };
        let mut piece = Self {
            title,
            wind_profile: wind_profile.map_or(WindProfile::Classic, |(_, profile)| profile),
            sections,
            order,
            loop_from,
            repeats,
            sounds,
            score,
            rules,
            swing,
            key: piece_key,
            sits,
            tuning,
            level,
            clip,
            shimmer,
            walls,
            even_room,
            dip,
            air,
            rise,
        };
        // A breath can follow each written note, so reserve that extra list before it is built.
        if Layer::EVERY.iter().any(|&layer| {
            let patch = sounds.patch(layer);
            sounds.has(layer) && patch.wave == Wave::Voice && patch.inhale > 0.0
        }) {
            for (section, &line) in piece.sections.iter().zip(&section_lines) {
                budget
                    .charge(|| {
                        section
                            .tracks
                            .iter()
                            .flat_map(|track| &track.versions)
                            .map(|track| track.marks.len())
                            .sum::<usize>()
                            .saturating_mul(2)
                    })
                    .map_err(|message| PieceError { line, message })?;
            }
        }
        piece.breathe();
        if let Some(texture) = texture {
            if piece.sections.is_empty() {
                return Err(PieceError { line: 0, message: "a reading score needs a section: add one, such as [intro], with bars and written tracks".into() });
            }
            for (section, &line) in piece.sections.iter().zip(&section_lines) {
                profile::check_section(section).map_err(|why| PieceError {
                    line,
                    message: why.into(),
                })?;
                texture.include(section).map_err(|why| PieceError {
                    line,
                    message: why.into(),
                })?;
            }
        }
        Ok(piece)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn document_limits_expanded_play_order_without_changing_manual_parsing() {
        let score = format!(
            "format 1\ntempo 120\nplay {}\n[verse]\nbars 2\nstrings: [c3 g3 e4]:32\n",
            "verse*64 ".repeat(2_300)
        );
        let error = Piece::parse_document(&score, |_| unreachable!()).unwrap_err();
        assert_eq!(error.line, 3);
        assert_eq!(error.message, COMPLEX_DOCUMENT);
        assert_eq!(
            Piece::parse(&score).unwrap().pass_seconds(1),
            Some(588_800.0)
        );
    }

    #[test]
    fn document_budget_counts_section_copies_track_copies_and_varied_takes() {
        let section = "format 1\ntitle Evening\n[a]\nbars 2\nlead: a4:16 g4:16\n[b]\n";
        let like = format!("{section}like a\n");
        let borrowed = format!("{section}bars 2\nlead: as a\n");
        let varied = "format 1\nkey d minor\n[motif call]\n1:2 2:2 3:2\n[a]\nbars 2\nlead: call varied 0.3\n";
        for (text, limit, line) in [(&*like, 34, 7), (&*borrowed, 41, 8), (varied, 125, 5)] {
            assert!(Piece::parse(text).is_ok());
            let error = Piece::read_budgeted(
                text,
                false,
                |_| unreachable!(),
                ParseBudget(Some(limit)),
                None,
            )
            .unwrap_err();
            assert_eq!(error.line, line, "{text}");
            assert_eq!(error.message, COMPLEX_DOCUMENT);
        }
    }

    #[test]
    fn document_checks_motif_duration_after_cancelling_transforms() {
        let score = format!(
            "format 1\n[motif call]\na4:8\ng4:8 |\n[verse]\nbars 1\nlead: call {}{}\n",
            "slower ".repeat(14),
            "faster ".repeat(14),
        );
        let piece = Piece::parse_document(&score, |_| unreachable!()).unwrap();
        let marks = &piece.sections[0].tracks[0].versions[0].marks;
        assert_eq!(
            marks
                .iter()
                .map(|mark| (mark.at, mark.steps))
                .collect::<Vec<_>>(),
            [(0, 8), (8, 8)]
        );
    }

    #[test]
    fn a_voice_that_asks_breathes_before_each_phrase_and_no_other_does() {
        // At 150 beats a minute a step lasts a tenth of a second. The
        // line: a rest of a bar, a phrase of two notes that touch, a
        // rest of two steps, too short to breathe in, a note, a rest of
        // six steps, a note to the end of the second bar.
        let written = |inhale: &str| {
            format!(
                "format 1\ntempo 150\n[sound lead]\nwave voice\nvowel a\n{inhale}\n[a]\nbars 2\n\
                 lead: -:16 | a4:2 b4:2 -:2 c5:2 -:6 d5:2 |\nbass: a1:16 | a1:8 -:8 |\n"
            )
        };
        let breaths = |text: &str| {
            let piece = Piece::parse(text).unwrap_or_else(|error| panic!("{error}"));
            piece.sections[0]
                .breaths
                .iter()
                .map(|breath| {
                    assert_eq!(breath.layer, Layer::Lead);
                    (breath.at, (breath.late * 1e6).round() as i64)
                })
                .collect::<Vec<_>>()
        };
        // Before the first note, which is on step 16, and before the
        // last, on step 30: each starts three tenths of a second before
        // its note, to last two and leave one. None before the note
        // that follows two steps of rest, none at the end of the line,
        // which stops sounding as it comes round, and none for the
        // bass.
        assert_eq!(breaths(&written("inhale 1")), [(13, 0), (27, 0)]);
        // A voice that does not ask takes none, and neither does a
        // sound that asks and is no voice.
        assert_eq!(breaths(&written("")), []);
        assert_eq!(
            breaths(&written("inhale 1").replace("wave voice", "wave saw")),
            []
        );
        // A breath that does not start on a step waits for its time:
        // here six tenths of a step of an eighth of a second.
        let slower = written("inhale 1").replace("tempo 150", "tempo 120");
        assert_eq!(breaths(&slower), [(13, 75_000), (27, 75_000)]);
        // And the playhead says each on its step.
        let piece = Piece::parse(&written("inhale 1")).unwrap();
        let mut playhead = crate::piece::Playhead::seeded(1);
        let mut events = crate::events::Events::new();
        let mut said = Vec::new();
        for step in 0..32 {
            playhead.advance(&piece, &mut events);
            said.extend(events.iter().filter_map(|event| match event {
                crate::piece::Event::Breath { seconds, .. } => Some((step, *seconds)),
                _ => None,
            }));
        }
        assert_eq!(said, [(13, 0.2), (27, 0.2)]);
        // A line the piece declares for itself breathes as the lead
        // does, and one it declares with no `inhale` does not.
        let own = written("inhale 1")
            .replace("[sound lead]", "[line singer]")
            .replace("lead:", "singer:");
        let piece = Piece::parse(&own).unwrap_or_else(|error| panic!("{error}"));
        let placed: Vec<_> = piece.sections[0]
            .breaths
            .iter()
            .map(|breath| (breath.layer, breath.at))
            .collect();
        assert_eq!(placed, [(Layer::Named(0), 13), (Layer::Named(0), 27)]);
        let none = Piece::parse(&own.replace("inhale 1", "")).unwrap();
        assert!(none.sections[0].breaths.is_empty());
    }

    #[test]
    fn wind_profile_is_one_header_choice_for_sectioned_pieces() {
        // The accepted wind plan owns the names, default and diagnostic cases.
        let sketch = include_str!("../fixtures/pieces/wind.txt");
        let omitted = sketch.replace("wind-profile breeze\n", "");
        let plain = Piece::parse(&omitted).unwrap();
        assert_eq!(plain.wind_profile, WindProfile::Classic);
        assert_eq!(
            plain,
            Piece::parse(&sketch.replace("breeze", "classic")).unwrap()
        );
        for (name, expected) in [
            ("breeze", WindProfile::Breeze),
            ("gusts", WindProfile::Gusts),
            ("whistle", WindProfile::Whistle),
        ] {
            assert_eq!(
                Piece::parse(&sketch.replace("breeze", name))
                    .unwrap()
                    .wind_profile,
                expected
            );
        }
        for (text, line, message) in [
            (
                "wind-profile storm\n[open]\nbars 4",
                1,
                "classic|breeze|gusts|whistle",
            ),
            (
                "wind-profile breeze\nwind-profile gusts\n[open]\nbars 4",
                2,
                "only once",
            ),
            ("[open]\nbars 4\nwind-profile breeze", 3, "header"),
            ("wind-profile breeze\n", 1, "with sections"),
            ("wind-profile classic\n[lofi]", 1, "with sections"),
        ] {
            let error = Piece::parse(text).unwrap_err();
            assert_eq!(error.line, line, "{text}: {error}");
            assert!(error.message.contains(message), "{error}");
            assert!(error.message.contains("wind-profile"), "{error}");
        }
    }

    const TAKING: &str = "tempo 100
[dawn]
bars 2
wind 0.4
strings: [a2 e3 a3]:32
bass: a1:16 e1:16
kick: x... x... x... x...
lead.cutoff: 200 > 800
";

    fn section<'a>(piece: &'a Piece, name: &str) -> &'a Section {
        piece
            .sections
            .iter()
            .find(|section| section.name == name)
            .unwrap_or_else(|| panic!("no section {name}"))
    }

    #[test]
    fn a_section_is_like_another_but_for_what_it_writes() {
        let text = format!(
            "{TAKING}[day]\nlike dawn\nbass: e1:32\nlead: a4:32\nlead.cutoff: 500 > 1000\n"
        );
        let piece = Piece::parse(&text).unwrap_or_else(|error| panic!("{error}"));
        let (dawn, day) = (section(&piece, "dawn"), section(&piece, "day"));
        assert_eq!(day.steps, dawn.steps);
        assert_eq!(day.wind, dawn.wind);
        // Strings and kick as they were, the bass replaced, a lead added.
        assert_eq!(day.tracks.len(), dawn.tracks.len() + 1);
        assert_eq!(day.tracks[0], dawn.tracks[0]);
        assert_ne!(day.tracks[1], dawn.tracks[1]);
        assert_eq!(day.tracks[1].versions[0].marks.len(), 1);
        assert_eq!(day.tracks[2], dawn.tracks[2]);
        assert_eq!(day.curves.len(), 1);
        assert_eq!(day.curves[0].points, vec![500.0, 1000.0]);
        // Dawn itself is as it was written.
        assert_eq!(dawn.curves[0].points, vec![200.0, 800.0]);
    }

    #[test]
    fn a_section_leaves_out_tracks_of_the_one_it_is_like() {
        let text = format!("{TAKING}[bare]\nlike dawn without kick bass\n");
        let piece = Piece::parse(&text).unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(section(&piece, "bare").tracks.len(), 1);
        let wrong = Piece::parse(&format!("{TAKING}[bare]\nlike dawn without hat\n")).unwrap_err();
        assert!(wrong.message.contains("no hat track"), "{wrong}");
    }

    /// Every pitch a section plays, track by track, in the first version
    /// of each: what `higher` and `lower` move.
    fn pitches(section: &Section) -> Vec<Vec<i32>> {
        let of = |track: &Track| {
            let mut found = Vec::new();
            for mark in &track.marks {
                match mark.what {
                    What::Note { note, .. } => found.push(note),
                    What::Chord { notes, count, .. } | What::Stack { notes, count } => {
                        found.extend(&notes[..count]);
                    }
                    What::Drum { .. } | What::Rank { .. } | What::Pedal | What::Again => {}
                }
            }
            found
        };
        let lines = section.tracks.iter().map(|line| &line.versions[0]);
        lines.chain(&section.harmony).map(of).collect()
    }

    const MOVING: &str = "tempo 100
key d minor
[motif theme]
1:8 3:8 | 5:16 |
[first]
bars 2
strings: [d3 a3 d4 f4]:32
pad: [d2 a2]:32
bass: d2:16 a1:16
lead: theme
kick: x... x... x... x...
";

    #[test]
    fn a_section_sounds_higher_or_lower_than_it_is_written() {
        let text = format!(
            "{MOVING}[second]\nlike first\nhigher 2\n[low]\nbars 2\nlower 7\nlead: theme\nbass: d2:32\n"
        );
        let piece = Piece::parse(&text).unwrap_or_else(|error| panic!("{error}"));
        let (first, second) = (section(&piece, "first"), section(&piece, "second"));
        let written = pitches(first);
        // The chords, the pad, the bass, the motif, and what the loops read.
        assert_eq!(written.len(), 6);
        assert_eq!(written[3], [62, 65, 69]);
        let a_tone_up: Vec<Vec<i32>> = written
            .iter()
            .map(|track| track.iter().map(|note| note + 2).collect())
            .collect();
        assert_eq!(pitches(second), a_tone_up);
        // The drum is the drum, and the rest of the section is as it was.
        assert_eq!(second.tracks[4], first.tracks[4]);
        assert_eq!((second.steps, second.tempo), (first.steps, first.tempo));
        // The line may come anywhere in its section: what is written
        // after it is moved as what is written before.
        assert_eq!(
            pitches(section(&piece, "low")),
            [vec![55, 58, 62], vec![31]]
        );
        // A piece that moves nothing is what it was.
        let plain = Piece::parse(MOVING).unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(section(&plain, "first"), first);
    }

    #[test]
    fn a_section_like_a_moved_one_starts_from_where_that_one_sounds() {
        let text = format!(
            "{MOVING}[second]\nlike first\nhigher 2\n[third]\nlike second\nhigher 3\n[back]\nlike second\nlower 2\n[same]\nlike second\n[taking]\nbars 2\nbass: as second\n"
        );
        let piece = Piece::parse(&text).unwrap_or_else(|error| panic!("{error}"));
        let bass = |name: &str| pitches(section(&piece, name))[2].clone();
        assert_eq!(bass("first"), [38, 33]);
        assert_eq!(bass("second"), [40, 35]);
        assert_eq!(bass("third"), [43, 38]);
        assert_eq!(bass("back"), [38, 33]);
        assert_eq!(bass("same"), [40, 35]);
        // One track taken alone comes as it is written: the section that
        // takes it says for itself where it sounds.
        assert_eq!(pitches(section(&piece, "taking")), [[38, 33]]);
    }

    #[test]
    fn an_arpeggiator_follows_the_chords_of_a_moved_section() {
        let text =
            "[low]\nbars 1\nstrings: [c3 e3 g3]:16\narp: 1 2 3 2\n[high]\nlike low\nhigher 12\n";
        let piece = Piece::parse(text).unwrap_or_else(|error| panic!("{error}"));
        let chords = |name: &str| {
            let arp = section(&piece, name).arp.as_ref().expect("an arp");
            match arp.harmony.marks[0].what {
                What::Chord { notes, count, .. } => notes[..count].to_vec(),
                other => panic!("{other:?}"),
            }
        };
        assert_eq!(chords("low"), [48, 52, 55]);
        assert_eq!(chords("high"), [60, 64, 67]);
        let motif = |name: &str| {
            section(&piece, name)
                .arp
                .as_ref()
                .map(|arp| arp.motif.clone())
        };
        assert_eq!(motif("high"), motif("low"));
    }

    #[test]
    fn a_section_is_not_moved_out_of_reach_nor_away_from_what_stays() {
        let cases = [
            ("[a]\nbars 1\nhigher 2\nlower 2", 4, "says once how far"),
            ("[a]\nbars 1\nhigher 0", 3, "from 1 to 24"),
            ("[a]\nbars 1\nlower 25", 3, "from 1 to 24"),
            ("[a]\nbars 1\nhigher 1.5", 3, "a whole number of semitones"),
            ("[a]\nbars 1\nhigher a tone", 3, "as in « higher 2 »"),
            (
                "[a]\nbars 1\nlead: c9:16\nhigher 1",
                4,
                "would play c#9, outside the range c0 to c9",
            ),
            (
                "[a]\nbars 1\nbass: c0:16\n[b]\nlike a\nlower 12",
                6,
                "moved 12 semitones lower, « b » would play c-1",
            ),
        ];
        for (text, line, expected) in cases {
            let error = Piece::parse(text).unwrap_err();
            assert_eq!(error.line, line, "{error}");
            assert!(error.message.contains(expected), "{error}");
        }
        // Loops and a drone are in the key of the piece and stay there.
        let mixed = GENERATED.replace("title Loops", "key f# dorian");
        let moved = |section: &str| Piece::parse(&format!("{mixed}\n[walk]\nbars 4\n{section}"));
        let error = moved("higher 2").unwrap_err();
        assert!(error.message.contains("the parts are not"), "{error}");
        assert!(error.message.contains("« parts none »"), "{error}");
        let error = moved("higher 2\nparts none").unwrap_err();
        assert!(error.message.contains("the drone is not"), "{error}");
        assert!(error.message.contains("« drone 0 »"), "{error}");
        moved("higher 2\nparts none\ndrone 0").unwrap_or_else(|error| panic!("{error}"));
        // So is a band.
        let band = |section: &str| {
            Piece::parse(&format!(
                "key d minor\n[lofi]\n[a]\nbars 1\nchords: 1:16\n{section}"
            ))
        };
        let error = band("higher 2").unwrap_err();
        assert_eq!(error.line, 6, "{error}");
        assert!(error.message.contains("the band is not"), "{error}");
        band("higher 2\nband none").unwrap_or_else(|error| panic!("{error}"));
    }

    #[test]
    fn a_tempo_moves_through_a_section_as_a_wind_does() {
        let text = "tempo 100\n[a]\nbars 2\ntempo: 104 > 104 > 80\nlead: a4:32\n\
                    [b]\nlike a\n[c]\nlike a\ntempo 90\n[d]\nlike a\ntempo: 80 > 120\n\
                    [e]\nbars 1\ntempo 70\ntempo: 60 > 50\nlead: a4:16\n[f]\nbars 1\nlead: a4:16\n";
        let piece = Piece::parse(text).unwrap_or_else(|error| panic!("{error}"));
        // The curve a section's tempo follows, and the tempo it starts at.
        let tempo = |name: &str| {
            let section = section(&piece, name);
            let curve = section.curves.iter().find(|curve| curve.aim == Aim::Tempo);
            (curve.map(|curve| curve.points.clone()), section.tempo)
        };
        assert_eq!(tempo("a"), (Some(vec![104.0, 104.0, 80.0]), 104.0));
        // Taken with the section, replaced by a tempo said plainly, or
        // by another that moves.
        assert_eq!(tempo("b"), tempo("a"));
        assert_eq!(tempo("c"), (None, 90.0));
        assert_eq!(tempo("d"), (Some(vec![80.0, 120.0]), 80.0));
        // Written after a plain tempo, the curve is the one followed.
        assert_eq!(tempo("e"), (Some(vec![60.0, 50.0]), 60.0));
        assert_eq!(tempo("f"), (None, 100.0));
        let cases = [
            (
                "[a]\nbars 1\ntempo: 10 > 80",
                3,
                "the tempo must be between 20 and 300",
            ),
            ("[a]\nbars 1\ntempo: 100", 3, "at least two values"),
            (
                "[a]\nbars 1\ntempo: 100 > 80\ntempo: 80 > 60",
                4,
                "already has a curve",
            ),
            ("[a]\nbars 1\ntempo: 100 > 80\ntempo 90", 4, "moves already"),
        ];
        for (text, line, expected) in cases {
            let error = Piece::parse(text).unwrap_err();
            assert_eq!(error.line, line, "{error}");
            assert!(error.message.contains(expected), "{error}");
        }
    }

    #[test]
    fn the_strings_are_given_an_instrument_for_their_chords() {
        let piece = |block: &str| {
            Piece::parse(&format!(
                "[sound strings]\n{block}\n[a]\nbars 1\nstrings: [a2 e3 a3]:16"
            ))
        };
        // Left alone, the string machine plays them, as it always has.
        let plain = piece("level 1").unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(plain.sounds.strings_played, None);
        assert_eq!(plain.sounds.strings_strike, 0.0);
        // A sampled instrument, with what stands in for it, and how hard
        // it is played apart from its level.
        let choir = piece("instrument sampled choir or ensemble\nstrike 0.8\nlevel 0.6")
            .unwrap_or_else(|error| panic!("{error}"));
        let played = choir.sounds.strings_played.expect("an instrument");
        assert!(matches!(played.instrument, Instrument::Sampled(_)));
        assert_eq!(played.stand_in, Some(Instrument::Ensemble));
        assert_eq!(
            (choir.sounds.strings_strike, choir.sounds.strings_level),
            (0.8, 0.6)
        );
        // Without a bank, and with no stand-in named, the string machine
        // is what plays; with one, the stand-in.
        fn said(piece: &Piece) -> (&str, String, String) {
            piece.players(None, 48_000).pop().expect("the strings")
        }
        assert_eq!(said(&choir).2, Instrument::Ensemble.name());
        let alone = piece("instrument sampled choir").unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(said(&alone).0, "strings");
        assert_eq!(said(&alone).2, "the string machine");
        // One of the engine's own plays as asked, and a strike moves.
        piece("instrument vibes").unwrap_or_else(|error| panic!("{error}"));
        Piece::parse(
            "[sound strings]\ninstrument vibes\n[a]\nbars 1\nstrings: [a2 e3 a3]:16\nstrings.strike: 0.5 > 1",
        )
        .unwrap_or_else(|error| panic!("{error}"));
        // The pad and the drums are still what they are.
        for block in ["[sound pad]\nstrike 0.8", "[sound drums]\nstrike 0.8"] {
            let error = Piece::parse(&format!("{block}\n[a]\nbars 1\nkick: x")).unwrap_err();
            assert!(
                error.message.contains("only a line of single notes"),
                "{error}"
            );
        }
    }

    #[test]
    fn a_track_plays_as_another_section_wrote_it() {
        let text = format!("{TAKING}[day]\nbars 4\nbass: as dawn\nlead: a4:64\n");
        let piece = Piece::parse(&text).unwrap_or_else(|error| panic!("{error}"));
        let (dawn, day) = (section(&piece, "dawn"), section(&piece, "day"));
        assert_eq!(day.tracks[0], dawn.tracks[1]);
        assert_eq!(day.tracks.len(), 2);
    }

    #[test]
    fn a_backing_is_taken_and_never_played() {
        let text = "tempo 100
[backing floor]
bars 2
strings: [a2 e3 a3]:32
kick: x... x... x... x...
[one]
like floor
lead: a4:32
[two]
bars 4
kick: as floor
";
        let piece = Piece::parse(text).unwrap_or_else(|error| panic!("{error}"));
        let names: Vec<&str> = piece.sections.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["one", "two"]);
        assert_eq!(section(&piece, "one").tracks.len(), 3);
        assert_eq!(section(&piece, "one").steps, 2 * BAR);
        let played = Piece::parse(&format!("play floor one\n{text}")).unwrap_err();
        assert!(played.message.contains("floor"), "{played}");
    }

    #[test]
    fn taking_from_a_section_is_refused_when_it_cannot_be_meant() {
        let refused = |end: &str, part: &str| {
            let error = Piece::parse(&format!("{TAKING}{end}")).unwrap_err();
            assert!(error.message.contains(part), "{error}");
        };
        // Only from what is written above: a section cannot take from
        // itself, nor two from each other.
        refused(
            "[day]\nlike dusk\n[dusk]\nbars 2\nlead: a4:32\n",
            "written above",
        );
        refused("[day]\nlike day\n", "written above");
        refused("[day]\nbars 2\nlike dawn\n", "comes first");
        refused("[day]\nbars 2\nlead: as dawn\n", "no lead track");
        refused(
            "[day]\nbars 2\nbass: e1:16\nbass: as dawn\n",
            "already written",
        );
        refused("[day]\nbars 1\nbass: as dawn\n", "32 steps long");
        refused("[backing dawn]\nbars 2\n", "both a section and a backing");
    }

    fn error(text: &str) -> PieceError {
        Piece::parse(text).expect_err("this text should be refused")
    }

    #[test]
    fn a_clap_an_open_hat_and_a_cymbal_are_written_as_the_other_drums_are() {
        let piece = Piece::parse(
            "late clap 0.1\nloose open 0.05\nuneven crash 0.2\n[a]\nbars 1\n\
             kick: x...\nclap: ....x...\nopen: ..x.\ncrash: X... .... .... ....\n\
             open: {<xxx}",
        )
        .unwrap();
        // Each is a track of its own, with the marks of a grid, groups
        // and all.
        let section = &piece.sections[0];
        let drums: Vec<Drum> = section
            .tracks
            .iter()
            .map(|line| match line.versions[0].marks[0].what {
                What::Drum { drum } => drum,
                _ => panic!("a grid holds drums"),
            })
            .collect();
        assert_eq!(drums, [Drum::Kick, Drum::Clap, Drum::Open, Drum::Crash]);
        assert_eq!(section.fine, 3);
        // And sits where it is told, apart from the others.
        let sits = |drum: Drum| piece.sits[Sits::of_drum(drum)];
        assert_eq!(sits(Drum::Clap).late, 0.1);
        assert_eq!(sits(Drum::Open).loose, 0.05);
        assert_eq!(sits(Drum::Crash).uneven, 0.2);
        assert_eq!(sits(Drum::Snare), Sits::default());
        assert_eq!(sits(Drum::Hat), Sits::default());
        // A name that is none of them is refused with all of them.
        let error = error("[a]\nbars 1\ncymbal: x...");
        assert!(error.message.contains("clap, open, crash"), "{error}");
        // One of them alone is asked for as the drums are.
        for name in ["clap", "open", "crash"] {
            assert_eq!(
                crate::heard::Heard::only(Some(&piece), &[name]),
                crate::heard::Heard::only(Some(&piece), &["drums"])
            );
        }
    }

    #[test]
    fn a_drum_has_a_level_and_a_kit_of_its_own() {
        // Left unsaid, every drum is at its usual level, on the drums'
        // kit.
        let plain = Piece::parse("[a]\nbars 1\nkick: x...").unwrap().sounds;
        assert_eq!(plain.drum_levels, [1.0; Drum::COUNT]);
        assert_eq!(plain.drum_kits, [None; Drum::COUNT]);
        assert!(Drum::NAMED
            .iter()
            .all(|(_, drum)| plain.kit_of(*drum) == DrumKit::Box));

        let sounds = Piece::parse(
            "[sound drums]\nkit dry\nlevel 0.9\n[sound kick]\nkit deep\nlevel 1.2\n\
             [sound hat]\nkit recorded\n[sound crash]\nlevel 0.5\n\
             [a]\nbars 1\nkick: x...\nsnare.level: 1 > 0.5",
        )
        .unwrap()
        .sounds;
        // The drums' own settings are theirs still, over all of them.
        assert_eq!((sounds.drums_kit, sounds.drums_level), (DrumKit::Dry, 0.9));
        assert_eq!(sounds.drum_levels, [1.2, 1.0, 1.0, 1.0, 1.0, 0.5]);
        assert_eq!(
            sounds.drum_kits,
            [
                Some(DrumKit::Deep),
                None,
                Some(DrumKit::Recorded),
                None,
                None,
                None
            ]
        );
        // A drum given a kit is taken from it; the others from the drums'.
        let kits: Vec<DrumKit> = Drum::NAMED
            .iter()
            .map(|(_, drum)| sounds.kit_of(*drum))
            .collect();
        assert_eq!(
            kits,
            [
                DrumKit::Deep,
                DrumKit::Dry,
                DrumKit::Recorded,
                DrumKit::Dry,
                DrumKit::Dry,
                DrumKit::Dry
            ]
        );
        // Under drums that are recorded, or a hand drum, the three the
        // box alone has are the usual box's, unless given a box.
        let recorded = Piece::parse(
            "[sound drums]\nkit recorded\n[sound crash]\nkit deep\n[a]\nbars 1\nkick: x...",
        )
        .unwrap()
        .sounds;
        assert_eq!(recorded.kit_of(Drum::Snare), DrumKit::Recorded);
        assert_eq!(recorded.kit_of(Drum::Clap), DrumKit::Box);
        assert_eq!(recorded.kit_of(Drum::Open), DrumKit::Box);
        assert_eq!(recorded.kit_of(Drum::Crash), DrumKit::Deep);

        // What is refused, and what the message says to write.
        for (text, said) in [
            ("[sound clap]\nkit recorded", "kit has no clap"),
            ("[sound open]\nkit hand", "kit has no open"),
            (
                "[sound crash]\nkit recorded",
                "« box », « deep », « dry », « hard » or « gated »",
            ),
            ("[sound kick]\nkit loud", "is not a kit"),
            (
                "[sound kick]\ndrive 0.3",
                "a drum has a level and a kit of its own",
            ),
            ("[sound snare]\nreverb 1", "in [sound drums]"),
            ("[sound hat]\nlevel 3", "level must be between"),
            ("[sound tom]\nlevel 1", "no machine called « tom »"),
            (
                "[sound lead]\nkit box",
                "the lead has no setting called « kit »",
            ),
        ] {
            let error = error(&format!("{text}\n[a]\nbars 1\nkick: x..."));
            assert!(error.message.contains(said), "{text}: {error}");
        }
        // A curve moves a drum's level, and nothing else of a drum.
        assert!(Piece::parse("[a]\nbars 1\nkick: x...\nkick.level: 1 > 0").is_ok());
        assert!(Piece::parse("[a]\nbars 1\nkick: x...\ncrash.level: 0 > 2").is_ok());
        for (curve, said) in [
            ("kick.drive: 0 > 1", "a curve moves a drum's level"),
            ("kick.kit: 0 > 1", "a curve moves a drum's level"),
            ("hat.level: 0 > 3", "level must be between"),
            (
                "tom.level: 0 > 1",
                "a drum, kick, snare, hat, clap, open or crash",
            ),
        ] {
            let error = error(&format!("[a]\nbars 1\nkick: x...\n{curve}"));
            assert!(error.message.contains(said), "{curve}: {error}");
        }
    }

    #[test]
    fn a_group_in_a_drum_grid_shares_a_beat_between_its_strokes() {
        // Where each stroke of the hat falls, how long it has, and how
        // hard it is, as the section counts it.
        let grid = |hat: &str| {
            let piece = Piece::parse(&format!("[a]\nbars 1\nhat: {hat}")).unwrap();
            let section = &piece.sections[0];
            let track = &section.tracks[0].versions[0];
            let marks: Vec<(usize, usize, f32)> = track
                .marks
                .iter()
                .map(|mark| {
                    assert!(matches!(mark.what, What::Drum { drum: Drum::Hat }));
                    (mark.at, mark.steps, mark.velocity)
                })
                .collect();
            (section.fine, track.length, marks)
        };
        // A grid without one is a character a step, as it always was.
        let (fine, length, marks) = grid("x.o.X...");
        assert_eq!((fine, length), (1, 8));
        assert_eq!(marks, [(0, 1, NORMAL), (2, 1, SOFT), (4, 1, ACCENT)]);
        // Three in a group are three to a beat: a step is counted in
        // three, and each stroke has four of those thirds.
        let (fine, length, marks) = grid("{xxx}");
        assert_eq!((fine, length), (3, 12));
        assert_eq!(marks, [(0, 4, NORMAL), (4, 4, NORMAL), (8, 4, NORMAL)]);
        // A whole bar: three to a beat with a place left silent and an
        // accent, a beat written plain, and a beat of eight strokes whose
        // last four are a roll. Thirds and halves of a step both: the
        // step is counted in six.
        let (fine, length, marks) = grid("{xxx} {x.X} | x.o. {.... xxxx}");
        assert_eq!((fine, length), (6, 96));
        assert_eq!(
            marks,
            [
                (0, 8, NORMAL),
                (8, 8, NORMAL),
                (16, 8, NORMAL),
                (24, 8, NORMAL),
                (40, 8, ACCENT),
                (48, 6, NORMAL),
                (60, 6, SOFT),
                (84, 3, NORMAL),
                (87, 3, NORMAL),
                (90, 3, NORMAL),
                (93, 3, NORMAL),
            ]
        );
        // One stroke is a beat, two are its two halves, four its four
        // steps: the strokes a plain grid writes, in the same places and
        // no finer, each with its share of the beat to itself.
        for (group, plain) in [("{x}", "x..."), ("{xo}", "x.o."), ("{x.Xo}", "x.Xo")] {
            let (fine, length, marks) = grid(group);
            let (plain_fine, plain_length, plain_marks) = grid(plain);
            assert_eq!((fine, length), (plain_fine, plain_length), "{group}");
            let places = |marks: &[(usize, usize, f32)]| -> Vec<(usize, f32)> {
                marks.iter().map(|mark| (mark.0, mark.2)).collect()
            };
            assert_eq!(places(&marks), places(&plain_marks), "{group}");
        }
        // Up to forty-eight strokes to a beat, a twelfth of a step each.
        let (fine, length, marks) = grid(&format!("{{{}}}", "x".repeat(48)));
        assert_eq!((fine, length, marks.len()), (12, 48, 48));

        // What is refused, and what the message says to write.
        for (hat, said) in [
            ("{xxxxx}", "this one has 5"),
            ("{}", "this one has 0"),
            ("{xxxxxxx}", "2, 3, 4, 6, 8, 12, 16, 24 or 48"),
            ("{xxx", "is not closed on its line"),
            ("xxx}", "closes a group that no « { » opened"),
            ("{x{xx}}", "is not written inside another"),
            ("{x|xx}", "a bar line has no place inside a group"),
            ("{xqx}", "has no place in a drum grid"),
        ] {
            let error = error(&format!("[a]\nbars 1\nhat: {hat}"));
            assert_eq!(error.line, 3, "{hat}");
            assert!(error.message.contains(said), "{hat}: {error}");
        }
        // Only a grid has groups: on a line of notes a brace is no note.
        assert!(Piece::parse("[a]\nbars 1\nlead: {a4 a4 a4}").is_err());

        // A roll that rises goes evenly from a soft stroke to an accented
        // one, and one that falls from an accented one to a soft one,
        // whatever each stroke is written.
        let strengths = |hat: &str| -> Vec<f32> { grid(hat).2.iter().map(|mark| mark.2).collect() };
        let third = (ACCENT - SOFT) / 3.0;
        let near = |heard: &[f32], wanted: &[f32]| {
            assert_eq!(heard.len(), wanted.len(), "{heard:?}");
            for (heard, wanted) in heard.iter().zip(wanted) {
                assert!((heard - wanted).abs() < 1e-6, "{heard} for {wanted}");
            }
        };
        let rise = [SOFT, SOFT + third, ACCENT - third, ACCENT];
        near(&strengths("{<xxxx}"), &rise);
        near(&strengths("{<XoxX}"), &rise);
        let fall: Vec<f32> = rise.iter().rev().copied().collect();
        near(&strengths("{>xxxx}"), &fall);
        // Its ends are a soft stroke and an accented one, to the bit.
        let risen = strengths("{<xxxxxxxx}");
        assert_eq!((risen[0], risen[7]), (SOFT, ACCENT));
        assert!(risen.windows(2).all(|pair| pair[0] < pair[1]));
        // The places left silent are silent, and are not counted: the
        // strokes rise from one to the next.
        let (_, _, marks) = grid("{<x.x.x.x.}");
        let places: Vec<usize> = marks.iter().map(|mark| mark.0).collect();
        assert_eq!(places, [0, 2, 4, 6]);
        near(&strengths("{<x.x.x.x.}"), &rise);
        // The sign may stand after strokes that are played as written:
        // a stroke on the beat, and a roll that rises to the next.
        let mut hit_then_roll = vec![ACCENT];
        hit_then_roll.extend(rise);
        near(&strengths("{X...<xxxx}"), &hit_then_roll);
        // It moves no stroke: the same places as without it.
        let places = |hat: &str| -> Vec<usize> { grid(hat).2.iter().map(|mark| mark.0).collect() };
        assert_eq!(places("{X...<xxxx}"), places("{X...xxxx}"));
        assert_eq!(grid("{<xxx}").0, 3);

        for (hat, said) in [
            ("<xxxx", "has no place outside a group"),
            ("x.>.", "has no place outside a group"),
            ("{<xx>xx}", "rises or falls once"),
            ("{<<xxxx}", "rises or falls once"),
            ("{xxx<x}", "after its sign this one has 1"),
            ("{<....}", "after its sign this one has 0"),
            ("{xxxx<}", "after its sign this one has 0"),
        ] {
            let error = error(&format!("[a]\nbars 1\nhat: {hat}"));
            assert_eq!(error.line, 3, "{hat}");
            assert!(error.message.contains(said), "{hat}: {error}");
        }
    }

    #[test]
    fn a_note_is_named_as_it_is_read() {
        for midi in 12..=120 {
            assert_eq!(note(&crate::piece::note_name(midi)), Ok(midi));
        }
        assert_eq!(crate::piece::note_name(69), "a4");
        assert_eq!(crate::piece::note_name(58), "bb3");
        assert_eq!(crate::piece::note_name(56), "g#3");
    }

    #[test]
    fn note_names_are_the_usual_ones() {
        assert_eq!(note("a4"), Ok(69));
        assert_eq!(note("c4"), Ok(60));
        assert_eq!(note("C4"), Ok(60));
        assert_eq!(note("bb3"), Ok(58));
        assert_eq!(note("b3"), Ok(59));
        assert_eq!(note("f#2"), Ok(42));
        assert_eq!(note("eb5"), Ok(75));
        assert!(note("h4").is_err());
        assert!(note("c").is_err());
        assert!(note("c99").is_err());
    }

    #[test]
    fn a_piece_reads_as_it_is_written() {
        let piece = Piece::parse(
            "format 1
             title A test # with a comment
             tempo 90

             [sound lead]
             glide 0.2
             cutoff 900

             [sound strings]
             phaser 0.3
             level 0.5

             [sound drums]
             level 1.5

             [sound bass]
             level 0

             [one]
             bars 2
             tempo 60
             wind 0.5
             echo 4
             strings: [c3 g3 e4]:16 -:16
             lead: f#4:4! ~g4:4? a4:8 |
             lead: -:8
             hat: x.X. o...
             lead.cutoff: 600 > 2400 > 900
             wind: 0.2 > 0.8
            ",
        )
        .unwrap();
        assert_eq!(piece.title(), "A test");
        assert_eq!(piece.sounds.lead.glide, 0.2);
        assert_eq!(piece.sounds.lead.cutoff, 900.0);
        assert_eq!(piece.sounds.phaser, 0.3);
        assert_eq!(piece.sounds.strings_level, 0.5);
        assert_eq!(piece.sounds.drums_level, 1.5);
        assert_eq!(piece.sounds.bass.level, 0.0);
        assert_eq!(piece.sounds.lead.level, 1.0);
        // Untouched settings keep their defaults.
        assert_eq!(piece.sounds.sequence, Sounds::default().sequence);

        let section = &piece.sections[0];
        // The wind's curve takes over from the plain setting: the section
        // starts where the curve does.
        assert_eq!(
            (section.steps, section.tempo, section.wind, section.echo),
            (32, 60.0, 0.2, 4.0)
        );
        let [strings, lead, hat] = &section.tracks[..] else {
            panic!("three tracks expected");
        };
        let (strings, lead, hat) = (&strings.versions[0], &lead.versions[0], &hat.versions[0]);
        // A silence on the strings is written down: it stops the chord.
        assert_eq!(strings.marks.len(), 2);
        assert!(matches!(
            strings.marks[1].what,
            What::Chord { count: 0, .. }
        ));
        // The two lead lines are one track of 24 steps.
        assert_eq!(lead.length, 24);
        let heard: Vec<(usize, usize, f32)> = lead
            .marks
            .iter()
            .map(|mark| (mark.at, mark.steps, mark.velocity))
            .collect();
        assert_eq!(heard, [(0, 4, ACCENT), (4, 4, SOFT), (8, 8, NORMAL)]);
        let slides: Vec<bool> = lead
            .marks
            .iter()
            .map(|mark| matches!(mark.what, What::Note { slide: true, .. }))
            .collect();
        assert_eq!(slides, [false, true, false]);
        assert_eq!(hat.length, 8);
        let hits: Vec<(usize, f32)> = hat.marks.iter().map(|m| (m.at, m.velocity)).collect();
        assert_eq!(hits, [(0, NORMAL), (2, ACCENT), (4, SOFT)]);
        assert_eq!(
            section.curves,
            [
                Curve {
                    aim: Aim::Sound(Machine::Lead, Setting::Cutoff),
                    points: vec![600.0, 2400.0, 900.0],
                },
                Curve {
                    aim: Aim::Wind,
                    points: vec![0.2, 0.8],
                },
            ]
        );
    }

    #[test]
    fn what_is_wrong_is_refused_with_its_line_and_a_reason() {
        let cases = [
            ("[a]\nbars 1\nlead: h4", 3, "is not a note"),
            ("[a]\nbars 1\nlead: a4:3 | a4", 3, "has 3 steps, not 16"),
            ("[a]\nbars 1\nflute: a4", 3, "no track called"),
            ("[a]\nlead: a4", 1, "does not say how long"),
            ("[a]\nbars 1\nlead: a4:17", 1, "17 steps long"),
            ("[a]\nbars 1\nlead: [a4 c5]", 3, "one note at a time"),
            ("[a]\nbars 1\nstrings: a4", 3, "is not a chord"),
            ("[a]\nbars 1\nstrings: [a4 c5", 3, "never closed"),
            ("[a]\nbars 1\nlead: a4 ~-", 3, "slides into a note"),
            (
                "[a]\nbars 1\nlead: a4!:4",
                3,
                "goes after the duration, as in a4:4!",
            ),
            (
                "[a]\nbars 1\nstrings: [c3 e3]:16\narp: 1?:2",
                4,
                "as in 1:2?",
            ),
            (
                "[a]\nbars 1\nstrings: [c3 e3]:16\narp: 1 0 2",
                4,
                "is not a rank",
            ),
            (
                "[a]\nbars 1\nstrings: [c3 e3]:16\narp: 1 c4",
                4,
                "is not a rank",
            ),
            ("[a]\nbars 1\narp: 1 2 3", 1, "no chords to play"),
            (
                "[a]\nbars 1\nstrings: [c3 e3]:16\nsequence: c4\narp: 1 2",
                1,
                "both an arp and a sequence",
            ),
            ("[a]\nbars 1\narp.octave 9", 3, "between 3 octaves below"),
            ("[a]\nbars 1\nor: a4", 3, "there is none"),
            (
                "[a]\nbars 1\nstrings: [c3 e3]:16\nor: [d3 f3]:16",
                4,
                "one version only",
            ),
            ("[a]\nbars 1\nlead: a4:8\nor: a4:17", 1, "17 steps long"),
            ("play a b\n[a]\nbars 1", 1, "not a section"),
            ("play a\n[a]\nbars 1\n[b]\nbars 1", 1, "never played"),
            ("play a*0\n[a]\nbars 1", 1, "how many times"),
            ("play\n[a]\nbars 1", 1, "lists the sections"),
            (
                "play a\nloop b\n[a]\nbars 1\n[b]\nbars 1",
                1,
                "never played",
            ),
            ("[a]\nbars 1\narp.vary 2", 3, "from 0 to 1"),
            ("[a]\nbars 1\narp.turn 2", 3, "from 0 to 1"),
            ("[a]\nbars 1\narp.fill 2", 3, "from 0 to 1"),
            ("[a]\nbars 1\narp.fill: 0.5", 3, "at least two values"),
            ("[a]\nbars 1\narp.fill: 0.5 > 3", 3, "from 0 to 1"),
            ("[a]\nbars 1\nstrings: ~[a4 c5]", 3, "slides into a note"),
            ("[a]\nbars 1\nkick: x.y.", 3, "no place in a drum grid"),
            ("[a]\nbars 0", 2, "between 1 and"),
            ("[a]\nbars 1\nwind 3", 3, "from 0 to 1"),
            ("lead: a4", 1, "outside any section"),
            ("tempo fast", 1, "is not a tempo"),
            ("speed 3", 1, "means nothing here"),
            ("[a]\nbars 1\n[a]\nbars 1", 3, "two sections called"),
            ("loop end\n[a]\nbars 1", 1, "not a section"),
            ("[sound flute]", 1, "no machine called"),
            ("[sound lead]\nwarmth 3", 2, "no setting called"),
            ("[sound lead]\ncutoff 5", 2, "must be between"),
            ("[sound lead]\nlevel 3", 2, "must be between"),
            ("[sound drums]\ntone 900", 2, "no setting called"),
            ("[sound strings]\nglide 0.1", 2, "no setting called"),
            ("[a]\nbars 1\nlead.cutoff: 800", 3, "at least two values"),
            (
                "[a]\nbars 1\nlead.cutoff: 800 > ",
                3,
                "values separated by >",
            ),
            (
                "[a]\nbars 1\nlead.cutoff: 800 > 99999",
                3,
                "must be between",
            ),
            ("[a]\nbars 1\nlead.warmth: 1 > 2", 3, "no setting called"),
            ("[a]\nbars 1\nflute.level: 1 > 2", 3, "no machine called"),
            (
                "[a]\nbars 1\ndrums.cutoff: 100 > 200",
                3,
                "no setting called",
            ),
            ("[a]\nbars 1\nwind: 0.2 > 3", 3, "the wind must be between"),
            (
                "[a]\nbars 1\nlead.level: 0 > 1\nlead.level: 1 > 0",
                4,
                "already has a curve",
            ),
            ("title Nothing", 0, "no section"),
            ("format 2\n[a]\nbars 1", 1, "written for format 2"),
            ("format one", 1, "is not a format version"),
        ];
        for (text, line, reason) in cases {
            let error = error(text);
            assert_eq!(error.line, line, "{text:?}: {error}");
            assert!(error.message.contains(reason), "{text:?}: {error}");
        }
    }

    #[test]
    fn a_sharp_is_not_a_comment_but_a_word_starting_with_one_is() {
        let piece =
            Piece::parse("[a]\nbars 1\nlead: f#4:8 c#5:8 # the end\n# nothing here").unwrap();
        assert_eq!(piece.sections[0].tracks[0].versions[0].marks.len(), 2);
    }

    /// The complete pieces a document gives as examples: the fenced
    /// blocks it marks `piece`.
    fn examples(document: &str) -> Vec<String> {
        let mut found = Vec::new();
        let mut inside: Option<String> = None;
        for line in document.lines() {
            match &mut inside {
                None if line.trim() == "```piece" => inside = Some(String::new()),
                None => {}
                Some(text) if line.trim() == "```" => {
                    found.push(std::mem::take(text));
                    inside = None;
                }
                Some(text) => {
                    text.push_str(line);
                    text.push('\n');
                }
            }
        }
        found
    }

    #[test]
    fn every_example_of_the_reference_is_a_piece_the_engine_accepts() {
        let english = examples(include_str!("../docs/notation.md"));
        let french = examples(include_str!("../docs/notation.fr.md"));
        assert_eq!(english.len(), 22);
        // The two languages show the same music.
        assert_eq!(english, french);
        for example in english {
            let piece = Piece::parse(&example).unwrap_or_else(|error| {
                panic!("an example of the reference is refused: {error}\n{example}")
            });
            assert!(!piece.sections.is_empty() || piece.is_generated());
        }
    }

    const GENERATED: &str = "format 1
        title Loops
        [part body]
        loops 3
        register c3 c6
        loop 22 41
        hold 2.5 6
        [part tune]
        loops 2
        figure phrase 3 4
        contour arpeggio
        spacing 0.5 1
        register c4 c6
        notes colour
        level 0.2
        shyness 0.4
        loop 30 40
        hold 1
        release 1 2
        [drone]
        layer -12 2 0.1
        layer 7 4 0.07";

    #[test]
    fn a_generated_piece_reads_its_parts_and_its_drone() {
        let piece = Piece::parse(GENERATED).expect("a generated piece");
        assert!(piece.is_generated());
        assert!(piece.sections().is_empty());
        assert_eq!(piece.parts(), vec![("body", 3), ("tune", 2)]);
        let score = piece.score.as_ref().expect("a score");
        // What is left out takes its default.
        let body = &score.parts[0];
        assert_eq!(body.figure, Figure::Note);
        assert_eq!(body.instrument, Instrument::Pad);
        assert_eq!((body.level, body.shyness), (0.1, 0.0));
        assert_eq!(body.attack_seconds, (0.6, 1.3));
        assert_eq!(body.register, (48, 84));
        let tune = &score.parts[1];
        assert_eq!(
            tune.figure,
            Figure::Phrase {
                notes: (3, 4),
                spacing_seconds: (0.5, 1.0),
                contour: Contour::Arpeggio,
            }
        );
        // One number alone is a range of that single value.
        assert_eq!(tune.hold_seconds, (1.0, 1.0));
        assert_eq!(score.drone.len(), 2);
        assert_eq!(score.drone[1].interval, 7);
    }

    #[test]
    fn a_piece_may_have_loops_beside_its_written_sections() {
        let text = format!(
            "{GENERATED}
             [still]
             bars 16
             [walk]
             bars 16
             parts tune
             drone 0.4
             kick: x.......x.......
             [bare]
             bars 4
             parts none"
        );
        let mixed = text.replace("title Loops", "key f# dorian");
        let piece = Piece::parse(&mixed).expect("a mixed piece");
        assert!(!piece.is_generated());
        assert_eq!(piece.key, Some((6, Scale::Mode(-3))));
        assert_eq!(piece.sections().len(), 3);
        assert_eq!(piece.parts().len(), 2);
        // A section that says nothing plays every part, at the drone's level.
        assert!(piece.sections[0].parts.is_empty());
        assert_eq!(piece.sections[0].drone, 1.0);
        assert_eq!(piece.sections[1].parts, vec![0.0, 1.0]);
        assert_eq!(piece.sections[1].drone, 0.4);
        assert_eq!(piece.sections[2].parts, vec![0.0, 0.0]);

        // The loops are cast once: another key or another part is another piece.
        assert!(Piece::parse(&mixed.replace("drone 0.4", "drone 0.9"))
            .unwrap()
            .keeps_loops_of(&piece));
        assert!(!Piece::parse(&mixed.replace("f# dorian", "g minor"))
            .unwrap()
            .keeps_loops_of(&piece));
        assert!(!Piece::parse(&mixed.replace("loops 3", "loops 4"))
            .unwrap()
            .keeps_loops_of(&piece));

        for (wrong, said) in [
            (text.clone(), "does not say its key"),
            (
                mixed.replace("parts tune", "parts tuna"),
                "its parts are body, tune",
            ),
            (mixed.replace("drone 0.4", "drone 3"), "from 0 to 2"),
            (mixed.replace("f# dorian", "f# blues"), "the scales are"),
            (mixed.replace("f# dorian", "h minor"), "is not a key"),
        ] {
            let error = error(&wrong);
            assert!(error.message.contains(said), "{said}: {error}");
        }
        // A level after a colon, the chords the loops follow, and a grid.
        let shaped = mixed
            .replace("parts tune", "parts body:0.5 tune:1.5")
            .replace(
                "kick: x.......x.......",
                "chords: [a2 c3 e3]:32 [f2 a2 c3]:32",
            )
            .replace("shyness 0.4", "grid 4");
        let piece = Piece::parse(&shaped).expect("levels, chords and a grid");
        assert_eq!(piece.sections[1].parts, vec![0.5, 1.5]);
        assert_eq!(piece.score.as_ref().unwrap().parts[1].grid, 4);
        // A, C and E, then F, A and C; no chord where none is written.
        let walk = &piece.sections[1];
        assert_eq!(walk.chord_notes(0), 1 << 9 | 1 | 1 << 4);
        assert_eq!(walk.chord_notes(40), 1 << 5 | 1 << 9 | 1);
        assert_eq!(walk.chord_notes(64), walk.chord_notes(0));
        assert_eq!(piece.sections[0].chord_notes(0), 0);
        // Without a chords track, the strings say where the harmony is.
        let strung = shaped.replace("chords:", "strings:");
        assert_eq!(
            Piece::parse(&strung).unwrap().sections[1].chord_notes(0),
            walk.chord_notes(0)
        );
        for (wrong, said) in [
            (mixed.replace("parts tune", "parts tune:3"), "from 0 to 2"),
            (mixed.replace("shyness 0.4", "grid 0"), "between 1 and 64"),
            (
                GENERATED.replace("shyness 0.4", "grid 4"),
                "no tempo to count steps by",
            ),
        ] {
            let error = error(&wrong);
            assert!(error.message.contains(said), "{said}: {error}");
        }

        // Parts asked of a piece that has none.
        let none = error("format 1\n[intro]\nbars 1\nparts body\nlead: a4:16");
        assert!(none.message.contains("has no parts"), "{none}");
        assert_eq!(none.line, 4);
    }

    #[test]
    fn the_shipped_lofi_style_says_everything_and_reads_as_it_always_played() {
        // Read alone, with nothing to fall back on.
        let rules = Rules::lofi();
        assert_eq!(rules.tempo, (64.0, 84.0));
        assert_eq!(rules.swing, (0.12, 0.26));
        assert_eq!(
            (rules.phrase_bars, rules.phrase_returns, rules.ninths),
            (16, 0.4, 0.6)
        );
        // Degrees are written from 1 and kept from 0.
        assert_eq!(rules.openings, vec![(0, 3.0), (5, 2.0), (1, 2.0), (3, 2.0)]);
        assert_eq!(rules.chord_bars, vec![(2, 6.0), (1, 1.2), (4, 1.2)]);
        assert_eq!(
            rules.chord_moves[1],
            vec![(4, 4.0), (3, 1.0), (6, 0.7), (0, 0.5)]
        );
        assert_eq!(rules.chord_moves[6], vec![(0, 2.0), (2, 2.0), (4, 1.0)]);
        assert_eq!(rules.comping.len(), 9);
        assert_eq!(rules.comping[3], vec![0, 3, 10]);
        assert_eq!(rules.comping[5], vec![2, 8, 14]);
        assert_eq!(rules.arpeggios[1], [0, 2, 1, 3, 2, 1, 0, 2]);
        assert_eq!(rules.key_places, [55, 61, 65, 69, 73]);
        assert_eq!((rules.bass_place, rules.melody_register), (36, (62, 83)));
        assert_eq!(
            rules.melody_steps,
            vec![0, 2, 3, 4, 6, 7, 8, 10, 11, 12, 14]
        );
        assert_eq!(
            (rules.melody_answers, rules.melody_answer_level),
            (0.4, 0.75)
        );
        let entrances = rules.entrances;
        assert_eq!(
            (
                entrances.bass,
                entrances.hats,
                entrances.drums,
                entrances.melody
            ),
            (0.22, 0.34, 0.46, 0.6)
        );
        // Through the public door it is the same groove, and a piece.
        let piece = Piece::parse(include_str!("../styles/lofi.txt")).expect("the style");
        assert!(piece.is_groove() && piece.is_generated());
        assert_eq!(piece.rules, Some(rules));
    }

    #[test]
    fn a_groove_says_what_it_changes_and_takes_the_rest_from_the_style() {
        let text = "format 1
            [lofi]
            tempo 70
            melody 0.9
            [lofi chords]
            phrase 8
            from 5 to 1:1
            [lofi keys]
            strike x.......x.......
            [lofi melody]
            steps x...x...x...x...";
        let rules = Piece::parse(text).expect("a groove").rules.expect("rules");
        let shipped = Rules::lofi();
        assert_eq!(rules.tempo, (70.0, 70.0));
        assert_eq!(rules.entrances.melody, 0.9);
        assert_eq!(rules.entrances.bass, shipped.entrances.bass);
        assert_eq!(rules.phrase_bars, 8);
        // Its last chord is played to its end, as the style's is, unless
        // the line says how the phrase is kept to its bars.
        assert_eq!(
            (rules.phrase_end, shipped.phrase_end),
            (PhraseEnd::Over, PhraseEnd::Over)
        );
        let cut = Piece::parse(&text.replace("phrase 8", "phrase 8  cut"))
            .expect("a phrase kept to its bars")
            .rules
            .expect("rules");
        assert_eq!((cut.phrase_bars, cut.phrase_end), (8, PhraseEnd::Cut));
        assert_eq!(rules.chord_moves[4], vec![(0, 1.0)]);
        assert_eq!(rules.chord_moves[0], shipped.chord_moves[0]);
        // Its own ways of striking replace the style's; the walks stay.
        assert_eq!(rules.comping, vec![vec![0, 8]]);
        assert_eq!(rules.arpeggios, shipped.arpeggios);
        assert_eq!(rules.melody_steps, vec![0, 4, 8, 12]);
        assert_eq!(rules.swing, shipped.swing);

        let with = |from: &str, to: &str| text.replace(from, to);
        for (wrong, said) in [
            (with("tempo 70", "tempo 500"), "between 20 and 300"),
            (with("tempo 70", "speed 70"), "means nothing here"),
            (with("phrase 8", "phrase 8 held"), "as in phrase 8 cut"),
            (with("phrase 8", "phrase eight"), "is not a number of bars"),
            (
                with("from 5 to 1:1", "from 8 to 1:1"),
                "from 1, the tonic, to 7",
            ),
            (with("from 5 to 1:1", "from 5 to 1"), "with its weight"),
            (with("from 5 to 1:1", "from 5 1:1"), "a move is written"),
            (
                with("from 5 to 1:1", "lasts 12:1"),
                "longer than the phrase",
            ),
            (
                with("strike x.......x.......", "strike x..x"),
                "a grid of 16 steps",
            ),
            (with("strike x.......x.......", "walk 1 2 3"), "eight notes"),
            (
                with("x...x...x...x...", "x...x...x......."),
                "at least four steps",
            ),
            (
                with("[lofi keys]", "[lofi horns]"),
                "groove has no « horns »",
            ),
            (
                format!("{text}\n[a]\nbars 1\nlead: a4:16"),
                "does not say its key",
            ),
            (
                format!("{text}\n{}", &GENERATED[GENERATED.find("[part").unwrap()..]),
                "need sections to say who plays where",
            ),
        ] {
            let error = error(&wrong);
            assert!(error.message.contains(said), "{said}: {error}");
        }
        // The style itself may leave nothing out.
        let bare = Piece::read("[lofi]\ntempo 70", true, &|_| Err(String::new()))
            .expect_err("an incomplete style");
        assert!(bare.message.contains("the groove does not say"), "{bare}");
    }

    #[test]
    fn a_groove_says_what_its_keys_are_played_on() {
        let read = |keys: &str| {
            Piece::parse(&format!(
                "format 1\ntempo 74\nkey d dorian\n[lofi keys]\n{keys}\n[a]\nbars 4\nband keys"
            ))
        };
        let keyboard = |keys: &str| read(keys).expect("a groove").rules.expect("rules").keyboard;
        // The recorded electric piano unless it says otherwise, as every
        // groove was before it could say, the shipped style among them.
        assert_eq!(Rules::lofi().keyboard, Keyboard::Electric);
        assert_eq!(keyboard(""), Keyboard::Electric);
        assert_eq!(keyboard("instrument keys"), Keyboard::Electric);
        assert_eq!(keyboard("instrument piano"), Keyboard::Piano);
        // Anything else is refused, with the line and what to write.
        let error = read("instrument organ").expect_err("not a keyboard of the band");
        assert_eq!(error.line, 5);
        assert!(error.message.contains("« organ »"), "{error}");
        assert!(error.message.contains("instrument piano"), "{error}");
    }

    #[test]
    fn a_chord_is_written_as_a_degree_of_the_key_for_the_band_to_follow() {
        use crate::groove::WrittenChord;
        let text = "format 1
            tempo 74
            key d dorian
            [lofi]
            [alone]
            bars 8
            chords: 6:64 4:32 5:32
            [mixed]
            bars 4
            chords: -:16 [d3 f3 a3]:16 2:32
            [full]
            bars 8
            chords: as alone";
        let piece = Piece::parse(text).expect("chords written as degrees");
        let alone = &piece.sections[0];
        // The sixth degree of D dorian, as the band stacks it: B, D, F, A.
        assert_eq!(
            alone.harmony.as_ref().unwrap().marks[0].what,
            What::Chord {
                notes: [59, 62, 65, 69, 0, 0],
                count: 4,
                degree: Some(5),
            }
        );
        // Loops are given its notes, and the band its degree: where it
        // begins, and for as long as it is held.
        assert_eq!(alone.chord_notes(0), 1 << 11 | 1 << 2 | 1 << 5 | 1 << 9);
        let written = |degree, place, begins| {
            Some(WrittenChord {
                degree,
                place,
                begins,
            })
        };
        assert_eq!(alone.written_at(0), written(5, 0, true));
        assert_eq!(alone.written_at(48), written(5, 0, false));
        assert_eq!(alone.written_at(64), written(3, 1, true));
        assert_eq!(alone.written_at(127), written(4, 2, false));
        // A silence and a chord spelled note by note are not for the band,
        // and do not count among the chords it is given.
        let mixed = &piece.sections[1];
        assert_eq!((mixed.written_at(0), mixed.written_at(16)), (None, None));
        assert_ne!(mixed.chord_notes(16), 0);
        assert_eq!(mixed.written_at(32), written(1, 0, true));
        // Taken from another section, a chord keeps its degree.
        assert_eq!(piece.sections[2].written_at(64), written(3, 1, true));
        // A section that writes none gives the band nothing to follow.
        let score = Piece::parse(include_str!("../fixtures/pieces/courtyard.txt")).unwrap();
        assert!(score
            .sections
            .iter()
            .all(|section| section.written_at(0).is_none()));

        // Without a band a degree is a chord like any other, for loops or
        // an arpeggiator, and may begin anywhere in the bar.
        let arp = Piece::parse("key a minor\n[a]\nbars 1\nchords: 1:8 4:8\narp: 1 2 3 4")
            .expect("degrees for an arpeggiator");
        assert_eq!(
            arp.sections[0].arp.as_ref().unwrap().harmony.marks[1].what,
            What::Chord {
                notes: [62, 65, 69, 72, 0, 0],
                count: 4,
                degree: Some(3),
            }
        );

        let band = |chords: &str| text.replace("chords: 6:64 4:32 5:32", chords);
        for (wrong, said) in [
            (
                "[a]\nbars 1\nchords: 1:16".to_string(),
                "the piece names none",
            ),
            (
                "key d pentatonic\n[a]\nbars 1\nchords: 1:16".to_string(),
                "a scale of seven",
            ),
            (band("chords: 8:64 4:64"), "from 1, the tonic, to 7"),
            (band("chords: 7+:64 4:64"), "its number alone"),
            (band("strings: 6:64 4:64"), "the strings do not"),
            (band("chords: Bm7b5:64 4:64"), "or its degree in the key"),
            // The band changes chord at the bar line.
            (band("chords: 6:8 4:8 5:112"), "begins inside a bar"),
            (band("chords: 6:24"), "begins inside a bar"),
        ] {
            let error = error(&wrong);
            assert!(error.message.contains(said), "{said}: {error}");
        }
    }

    #[test]
    fn a_piece_gives_its_sections_a_band_and_says_who_plays_in_each() {
        let text = "format 1
            tempo 80
            swing 0.2
            key d dorian
            [lofi chords]
            phrase 8
            [alone]
            bars 4
            band keys
            [join]
            bars 4
            band keys:0.5 bass hats:1.5
            [full]
            bars 4
            [quiet]
            bars 4
            band none";
        let piece = Piece::parse(text).expect("a piece with a band");
        assert!(piece.is_groove() && !piece.is_generated());
        assert_eq!(piece.swing, Some(0.2));
        assert_eq!(piece.rules.as_ref().unwrap().phrase_bars, 8);
        // Keys, bass, hats, drums, melody.
        assert_eq!(piece.sections[0].band, [1.0, 0.0, 0.0, 0.0, 0.0]);
        assert_eq!(piece.sections[1].band, [0.5, 1.0, 1.5, 0.0, 0.0]);
        // A section that says nothing has everyone.
        assert_eq!(piece.sections[2].band, [1.0; 5]);
        assert_eq!(piece.sections[3].band, [0.0; 5]);
        // The band's rules are cast once, like loops.
        assert!(Piece::parse(&text.replace("band none", "band all"))
            .unwrap()
            .keeps_loops_of(&piece));
        assert!(!Piece::parse(&text.replace("phrase 8", "phrase 4"))
            .unwrap()
            .keeps_loops_of(&piece));

        let with = |from: &str, to: &str| text.replace(from, to);
        for (wrong, said) in [
            (
                with("band keys\n", "band horns\n"),
                "is not a player of the band",
            ),
            (with("hats:1.5", "hats:5"), "from 0 to 2"),
            (with("key d dorian", ""), "does not say its key"),
            (with("swing 0.2", "swing 0.9"), "between 0 and 0.5"),
            (
                with("[lofi chords]\n            phrase 8", ""),
                "has no band to speak of",
            ),
        ] {
            let error = error(&wrong);
            assert!(error.message.contains(said), "{said}: {error}");
        }
        // A written piece may swing without a band.
        let swung = Piece::parse("swing 0.25\n[a]\nbars 1\nhat: x.x.").unwrap();
        assert_eq!(swung.swing, Some(0.25));
    }

    #[test]
    fn a_piece_says_which_tracks_drag_and_which_are_loose() {
        let with = |top: &str| Piece::parse(&format!("{top}\n[a]\nbars 1\nhat: x.x."));
        // Without a line, every track is on the grid.
        let plain = with("tempo 90").unwrap();
        assert_eq!(plain.sits, [Sits::default(); Sits::TRACKS]);
        // A track is late by itself; « loose » alone is for all of them,
        // and a track named after it has its own.
        let piece = with("late snare 0.12\nlate bass 0.08\nloose 0.05\nloose hat 0.1").unwrap();
        let sits = |name: &str| piece.sits[sits_of(name).unwrap()];
        assert_eq!(
            sits("snare"),
            Sits {
                late: 0.12,
                loose: 0.05,
                uneven: 0.0,
            }
        );
        assert_eq!(
            sits("bass"),
            Sits {
                late: 0.08,
                loose: 0.05,
                uneven: 0.0,
            }
        );
        assert_eq!(
            sits("hat"),
            Sits {
                late: 0.0,
                loose: 0.1,
                uneven: 0.0,
            }
        );
        assert_eq!(
            sits("lead"),
            Sits {
                late: 0.0,
                loose: 0.05,
                uneven: 0.0,
            }
        );
        // Strength is uneven for every track or for one, as time is loose.
        let piece = with("uneven 0.1\nuneven hat 0.3").unwrap();
        let sits = |name: &str| piece.sits[sits_of(name).unwrap()];
        assert_eq!((sits("hat").uneven, sits("pad").uneven), (0.3, 0.1));
        assert_eq!((sits("hat").late, sits("hat").loose), (0.0, 0.0));
        for (wrong, said) in [
            ("late 0.1", "as in « late snare 0.12 »"),
            ("late strings 0.1", "the strings change chord on the step"),
            ("uneven strings 0.1", "they cannot be late, loose or uneven"),
            ("uneven 0.7", "stays between 0 and 0.5"),
            (
                "late cowbell 0.1",
                "is not a track that can be late, loose or uneven",
            ),
            ("late snare 0.6", "stays between 0 and 0.4"),
            ("loose 0.5", "stays between 0 and 0.3"),
            (
                "loose arp 0.1",
                "is not a track that can be late, loose or uneven",
            ),
        ] {
            let error = with(wrong).unwrap_err();
            assert_eq!(error.line, 1, "{wrong}");
            assert!(error.message.contains(said), "{said}: {error}");
        }
    }

    #[test]
    fn a_sound_may_ask_for_a_room_that_holds_still() {
        let with =
            |sound: &str| Piece::parse(&format!("[sound lead]\n{sound}\n[a]\nbars 1\nlead: d4:16"));
        assert_eq!(with("cutoff 900").unwrap().sounds.lead.still, 0.0);
        assert_eq!(with("still 1").unwrap().sounds.lead.still, 1.0);
        assert_eq!(with("still 0.4").unwrap().sounds.lead.still, 0.4);
        // The others are where they were.
        assert_eq!(with("still 1").unwrap().sounds.pad.still, 0.0);
        let error = with("still 2").unwrap_err();
        assert_eq!(error.line, 2);
        assert!(error.message.contains("between 0 and 1"), "{error}");
    }

    #[test]
    fn a_piece_names_its_tuning_and_is_on_the_keyboard_without_one() {
        let with = |top: &str| Piece::parse(&format!("{top}\n[a]\nbars 1\nlead: d4:16"));
        // Without the line, and with « equal », nothing is moved.
        assert_eq!(with("tempo 90").unwrap().tuning, Tuning::EQUAL);
        assert_eq!(with("tuning equal").unwrap().tuning, Tuning::EQUAL);
        // The note it is built on is written, or is the tonic of the key,
        // wherever the key line stands.
        let on_d = Tuning::named("just", 2);
        assert_eq!(with("tuning just d").ok().map(|piece| piece.tuning), on_d);
        assert_eq!(
            with("tuning just\nkey d minor")
                .ok()
                .map(|piece| piece.tuning),
            on_d
        );
        assert_eq!(
            with("key a minor\ntuning just d")
                .ok()
                .map(|piece| piece.tuning),
            on_d
        );
        assert_ne!(on_d, Tuning::named("just", 9));
        for (wrong, said) in [
            (
                "tuning just",
                "as in « tuning just d », or give the piece a key",
            ),
            (
                "tuning meantone d",
                "the tunings are equal, just, pythagorean, septimal",
            ),
            ("tuning just h", "is not a note to build a tuning on"),
            ("tuning just d minor", "is too much for a tuning"),
        ] {
            let error = with(wrong).unwrap_err();
            assert_eq!(error.line, 1, "{wrong}");
            assert!(error.message.contains(said), "{said}: {error}");
        }
    }

    /// A piece in D minor with one lead line, and what the line plays:
    /// each note as its place, its length and its MIDI number.
    fn lead_of(motifs: &str, line: &str) -> Vec<(usize, usize, i32)> {
        let text = format!("key d minor\n{motifs}\n[a]\nbars 16\nlead: {line}");
        let piece = Piece::parse(&text).unwrap_or_else(|error| panic!("{line}: {error}"));
        piece.sections[0].tracks[0].versions[0]
            .marks
            .iter()
            .map(|mark| match mark.what {
                What::Note { note, .. } => (mark.at, mark.steps, note),
                _ => panic!("a lead plays notes"),
            })
            .collect()
    }

    const THEME: &str = "[motif theme]\na4:6 d5:2 f5:4 e5:4 | ~d5:12 -:4 |";

    #[test]
    fn every_kind_of_track_has_a_place_to_be_played_from() {
        // Every name a track can have. One added to `kind` belongs here
        // too, and the count below then says to make room for it.
        const NAMES: [&str; 15] = [
            "strings",
            "pad",
            "sequence",
            "sequence2",
            "bass",
            "lead",
            "lead2",
            "kick",
            "snare",
            "hat",
            "clap",
            "open",
            "crash",
            "chords",
            "arp",
        ];
        for name in NAMES {
            assert!(kind(name).is_some(), "{name}");
        }
        // The harmony and the arpeggiator's motif are kept apart: every
        // other track takes one of the playhead's places.
        let played = NAMES
            .iter()
            .filter(|name| !matches!(kind(name), Some(Kind::Harmony | Kind::Ranks)))
            .count();
        // A line the piece declares takes one too, under a name of its
        // own, and there is a place for each it may declare.
        assert_eq!(played + Layer::NAMED, LINES);
        // All of them in one section: read, and none left unplayed.
        let piece = Piece::parse(
            "[a]\nbars 1\nstrings: [a2 e3 a3]:16\npad: [a3 c4 e4]:16\nsequence2: e3:16\n\
             bass: a1:16\nlead: a4:16\nlead2: e4:16\nkick: x\nsnare: x\nhat: x\n\
             clap: x\nopen: x\ncrash: x\n\
             chords: [a2 c3 e3]:16\narp: 1:4 2:4 3:4 2:4",
        )
        .expect("every kind of track at once");
        // The arpeggiator plays on the sequence, which is then not written.
        assert_eq!(piece.sections[0].tracks.len(), LINES - 1 - Layer::NAMED);
        assert!(piece.sections[0].arp.is_some());
    }

    #[test]
    fn a_length_is_steps_or_a_part_of_them() {
        assert_eq!(Length::written("4"), Ok(Length::steps(4)));
        assert_eq!(Length::written("3/3"), Ok(Length::steps(1)));
        // How finely a step must be cut to hold it.
        for (written, cut, said) in [
            ("4", 1, "4"),
            ("1/2", 2, "1/2"),
            ("3/2", 2, "1 1/2"),
            ("4/3", 3, "1 1/3"),
            ("2/3", 3, "2/3"),
            ("6/4", 2, "1 1/2"),
            ("1/4", 4, "1/4"),
            ("5/6", 6, "5/6"),
            ("1/12", 12, "1/12"),
        ] {
            let length = Length::written(written).expect(written);
            assert_eq!((length.cut(), length.said().as_str()), (cut, said));
            assert_eq!(length.parts(12), length.0);
        }
        assert_eq!(Length::steps(3).whole(), Some(3));
        assert_eq!(Length::written("1/2").unwrap().whole(), None);
        assert_eq!(Length::written("5/6").unwrap().parts(6), 5);
        for wrong in [
            "1/5", "1/8", "1/0", "half", "1/2/3", "/2", "1/", "-1", "1.5",
        ] {
            let error = Length::written(wrong).expect_err(wrong);
            assert!(
                error.contains("a step is cut in 2, 3, 4, 6 or 12"),
                "{error}"
            );
        }
    }

    /// Where the marks of a track of a section are, and how long: as the
    /// section counts them.
    fn places(section: &Section, track: usize) -> Vec<(usize, usize)> {
        section.tracks[track].versions[0]
            .marks
            .iter()
            .map(|mark| (mark.at, mark.steps))
            .collect()
    }

    #[test]
    fn a_section_is_counted_as_finely_as_its_shortest_note() {
        // Two thirty-second notes on one line: the section is counted in
        // half steps, and every track of it alike, the drums too.
        let piece = Piece::parse(
            "[a]\nbars 1\nlead: a4:1/2 b4:1/2 c5 d5:14 |\nbass: a2:8 e2:8\n\
             kick: X...x...\nstrings: [a3 c4 e4]:16",
        )
        .unwrap();
        let a = &piece.sections[0];
        assert_eq!((a.fine, a.steps), (2, 32));
        assert_eq!(places(a, 0), [(0, 1), (1, 1), (2, 2), (4, 28)]);
        assert_eq!(places(a, 1), [(0, 16), (16, 16)]);
        assert_eq!(places(a, 2), [(0, 2), (8, 2)]);
        assert_eq!(a.tracks[2].versions[0].length, 16);
        assert_eq!(places(a, 3), [(0, 32)]);
        // It lasts what a bar lasts: 2.4 s at a hundred to the minute.
        assert_eq!(piece.sections()[0].1, 2.4);
        assert_eq!(piece.pass_seconds(1), Some(2.4));

        // Three notes to a beat, and with halves beside them a step is
        // cut in six.
        let one = |line: &str| {
            let piece = Piece::parse(&format!("[a]\nbars 1\nlead: {line}")).expect(line);
            (piece.sections[0].fine, places(&piece.sections[0], 0))
        };
        assert_eq!(
            one("a4:4/3 b4:4/3 c5:4/3 d5:12 |"),
            (3, vec![(0, 4), (4, 4), (8, 4), (12, 36)])
        );
        assert_eq!(one("a4:1/2 -:1/2 a4:4/3 a4:4/3 a4:4/3 a4:11 |").0, 6);
        // What comes to whole steps is counted in steps, however it is
        // written, and is the piece it would be written plainly.
        assert_eq!(one("a4:2/2 b4:6/3 c5:13 |"), one("a4 b4:2 c5:13 |"));
        assert_eq!(one("a4:1/2 b4:1/2 c5:15 |").0, 2);
        assert_eq!(one("a4 b4 c5:14 |").0, 1);
        // A silence may be a part of a step as well, and an accent goes
        // after the length as ever.
        assert_eq!(one("-:1/2 a4:1/2! b4:15 |").1, [(1, 1), (2, 30)]);

        // A bar must still add up, and a track fit its section; both are
        // said in steps.
        for (line, said) in [
            ("a4:1/2 b4:15 |", "has 15 1/2 steps, not 16"),
            (
                "a4:16 b4:1/2",
                "is 16 1/2 steps long, but the section has only 16",
            ),
            ("a4:1/5 b4", "a step is cut in 2, 3, 4, 6 or 12"),
            ("a4:0/2 b4", "lasts no time"),
            ("a4!:1/2 b4", "goes after the duration, as in a4:1/2!"),
        ] {
            let error = error(&format!("[a]\nbars 1\nlead: {line}"));
            assert!(error.message.contains(said), "{said}: {error}");
        }
    }

    #[test]
    fn a_motif_played_faster_may_cut_a_step() {
        // Four sixteenths on one note: faster, a roll of thirty-seconds.
        let roll = "[motif roll]\na2 a2 a2 a2";
        let rolled = lead_of(roll, "roll faster roll faster a2:12");
        assert_eq!(rolled.len(), 9);
        assert_eq!(rolled[7], (7, 1, 45));
        assert_eq!(rolled[8], (8, 24, 45));
        // A motif may be written with parts of a step itself, and its
        // bar lines are checked as a track's are.
        let triplet = "[motif three]\n1:4/3 3:4/3 5:4/3 1:12 |";
        let played = lead_of(triplet, "three three down 2");
        assert_eq!(played[1], (4, 4, 65));
        assert_eq!(played[4].0, 48);
        // Slower, it is in whole steps only if every note comes to one.
        assert_eq!(lead_of(roll, "roll faster slower"), lead_of(roll, "roll"));
    }

    #[test]
    fn every_version_of_a_track_and_what_is_taken_is_counted_alike() {
        // A second version finer than the first: the first is counted
        // again, and is what it was.
        let piece = Piece::parse(
            "[a]\nbars 1\nlead: a4:16\nor: a4:1/2 b4:1/2 c5:15\nbass: a2:16\n\
             [b]\nlike a\nlead: e4:16\n[c]\nbars 1\nbass: as a",
        )
        .unwrap();
        let a = section(&piece, "a");
        assert_eq!(a.fine, 2);
        let lead = &a.tracks[0].versions;
        assert_eq!((lead[0].length, lead[0].marks[0].steps), (32, 32));
        assert_eq!((lead[1].length, lead[1].marks[2].at), (32, 2));
        // A section like it that writes the fine line over is in whole
        // steps again, and so is a track taken from it.
        let b = section(&piece, "b");
        assert_eq!((b.fine, b.steps), (1, 16));
        assert_eq!(places(b, 0), [(0, 16)]);
        assert_eq!(places(b, 1), [(0, 16)]);
        let c = section(&piece, "c");
        assert_eq!((c.fine, places(c, 0)), (1, vec![(0, 16)]));
    }

    #[test]
    fn a_motif_is_named_once_and_played_as_if_written_out() {
        let written = lead_of("", "a4:6 d5:2 f5:4 e5:4 | ~d5:12 -:4 |");
        assert_eq!(lead_of(THEME, "theme"), written);
        // Twice, with notes of the track's own between: it takes its
        // place in the line like any note.
        let twice = lead_of(THEME, "theme a4:16 theme");
        assert_eq!(twice.len(), 11);
        assert_eq!(twice[5], (32, 16, 69));
        assert_eq!(twice[6], (48, 6, 69));
        // Its marks come with it: the slide, and the strength.
        let piece = Piece::parse(&format!("{THEME}\n[a]\nbars 2\nlead: theme")).unwrap();
        let marks = &piece.sections[0].tracks[0].versions[0].marks;
        assert!(matches!(marks[4].what, What::Note { slide: true, .. }));
        assert!(matches!(marks[0].what, What::Note { slide: false, .. }));
        // Any of the three synthesisers may play it.
        let piece = Piece::parse(&format!("{THEME}\n[a]\nbars 2\nbass: theme")).unwrap();
        assert!(matches!(
            piece.sections[0].tracks[0].versions[0].marks[0].what,
            What::Note {
                layer: Layer::Bass,
                note: 69,
                ..
            }
        ));
    }

    #[test]
    fn a_motif_is_moved_slowed_turned_over_and_cut_down() {
        let notes = |line: &str| -> Vec<i32> {
            lead_of(THEME, line)
                .iter()
                .map(|(_, _, note)| *note)
                .collect()
        };
        let lengths = |line: &str| -> Vec<usize> {
            lead_of(THEME, line)
                .iter()
                .map(|(_, steps, _)| *steps)
                .collect()
        };
        // A, D, F, E, D in D minor.
        assert_eq!(notes("theme"), [69, 74, 77, 76, 74]);
        // By degrees of the scale, not by semitones: two up is C, F, A,
        // G, F, where B is flat because the key says so.
        assert_eq!(notes("theme up 2"), [72, 77, 81, 79, 77]);
        assert_eq!(notes("theme down 1"), [67, 72, 76, 74, 72]);
        assert_eq!(notes("theme up 7"), [81, 86, 89, 88, 86]);
        // Turned over around its first note: what rose a fourth falls one.
        assert_eq!(notes("theme mirror"), [69, 64, 60, 62, 64]);
        // Backwards, its silence first.
        assert_eq!(notes("theme reversed"), [74, 76, 77, 74, 69]);
        assert_eq!(lead_of(THEME, "theme reversed")[0].0, 4);
        assert_eq!(lengths("theme slower"), [12, 4, 8, 8, 24]);
        assert_eq!(lengths("theme faster"), [3, 1, 2, 2, 6]);
        // Faster again, its shortest note is half a step: the section is
        // counted in halves, and the lengths are the same numbers.
        assert_eq!(lengths("theme faster faster"), [3, 1, 2, 2, 6]);
        assert_eq!(lead_of(THEME, "theme faster faster")[4].0, 8);
        // And back: nothing is left that asks for more than steps.
        assert_eq!(lengths("theme faster faster slower"), [3, 1, 2, 2, 6]);
        // A fragment: its first notes, or its last.
        assert_eq!(notes("theme first 2"), [69, 74]);
        assert_eq!(notes("theme last 2"), [76, 74]);
        // Several at once, in the order written.
        assert_eq!(notes("theme mirror up 7 slower"), [81, 76, 72, 74, 76]);
        assert_eq!(lengths("theme mirror up 7 slower"), [12, 4, 8, 8, 24]);
        assert_eq!(notes("theme first 3 reversed"), [77, 74, 69]);
        // A note outside the scale keeps its sharp as it moves: the C
        // sharp of the last chord, a degree lower, is B natural.
        let sharp = "[motif close]\ne5:6 c#5:2 a4:8";
        let moved: Vec<i32> = lead_of(sharp, "close down 1").iter().map(|n| n.2).collect();
        assert_eq!(moved, [74, 71, 67]);
        let same: Vec<i32> = lead_of(sharp, "close").iter().map(|n| n.2).collect();
        assert_eq!(same, [76, 73, 69]);
    }

    #[test]
    fn a_motif_played_plain_loses_its_strengths_and_nothing_else() {
        // A marked line: a soft note, an accent, and a soft note slid into.
        const MARKED: &str = "[motif call]\na4:6 d5:2? f5:4! e5:4 | ~d5:12? -:4 |";
        // Where each note starts, how long it is, its pitch, how hard it
        // is struck and whether it is slid into.
        let heard = |motifs: &str, line: &str| -> Vec<(usize, usize, i32, f32, bool)> {
            let text = format!("key d minor\n{motifs}\n[a]\nbars 16\nlead: {line}");
            let piece = Piece::parse(&text).unwrap_or_else(|error| panic!("{line}: {error}"));
            piece.sections[0].tracks[0].versions[0]
                .marks
                .iter()
                .map(|mark| match mark.what {
                    What::Note { note, slide, .. } => {
                        (mark.at, mark.steps, note, mark.velocity, slide)
                    }
                    _ => panic!("a lead plays notes"),
                })
                .collect()
        };
        let strengths =
            |line: &str| -> Vec<f32> { heard(MARKED, line).iter().map(|note| note.3).collect() };
        // As it is, it is played as it is marked.
        assert_eq!(strengths("call"), [NORMAL, SOFT, ACCENT, NORMAL, SOFT]);
        // Plain, every note is at one strength, and the line is the one
        // the same notes make with no mark on them: its lengths, its
        // pitches and its slide are where they were.
        assert_eq!(strengths("call plain"), [NORMAL; 5]);
        assert_eq!(heard(MARKED, "call plain"), heard(THEME, "theme"));
        // A motif with no mark is not changed by it.
        assert_eq!(heard(THEME, "theme plain"), heard(THEME, "theme"));
        // Wherever it stands among the other words, the notes come out
        // the same: the strengths are dropped, not moved.
        for (one, other) in [
            ("call plain reversed", "call reversed plain"),
            (
                "call plain mirror up 7 slower",
                "call mirror up 7 slower plain",
            ),
            ("call plain first 3", "call first 3 plain"),
        ] {
            assert_eq!(heard(MARKED, one), heard(MARKED, other), "{one}");
            assert!(heard(MARKED, one).iter().all(|note| note.3 == NORMAL));
        }
        // Without it, a turned or a cut line keeps its marks, on the
        // notes they were written on.
        assert_eq!(
            strengths("call reversed"),
            [SOFT, NORMAL, ACCENT, SOFT, NORMAL]
        );
        assert_eq!(strengths("call first 3"), [NORMAL, SOFT, ACCENT]);
        // And a varied line may be plain: the takes are then made from
        // notes of one strength.
        let text = format!("key d minor\n{MARKED}\n[a]\nbars 4\nlead: call plain varied 0.3");
        let piece = Piece::parse(&text).unwrap();
        assert_eq!(piece.sections[0].tracks[0].versions.len(), TAKES);
        assert!(piece.sections[0].tracks[0].versions[0]
            .marks
            .iter()
            .all(|mark| mark.velocity == NORMAL));
    }

    #[test]
    fn a_motif_moves_by_the_notes_of_whatever_scale_the_key_names() {
        let notes = |key: &str, motif: &str, line: &str| -> Result<Vec<i32>, String> {
            let text = format!("key {key}\n[motif m]\n{motif}\n[a]\nbars 4\nsequence: {line}");
            let piece = Piece::parse(&text).map_err(|error| error.message)?;
            Ok(piece.sections[0].tracks[0].versions[0]
                .marks
                .iter()
                .filter_map(|mark| match mark.what {
                    What::Note { note, .. } => Some(note),
                    _ => None,
                })
                .collect())
        };
        let pulse = "1:2 5:2 1':2 5:2 3:2 5:2 1':2 5:2";
        // In the harmonic minor the figure on the fifth degree is a major
        // chord: the leading note is in the scale, where the natural
        // minor has to write it out.
        assert_eq!(
            notes("d harmonic-minor", pulse, "m down 3").unwrap(),
            [57, 64, 69, 64, 61, 64, 69, 64]
        );
        assert_eq!(
            notes("d minor", pulse, "m down 3").unwrap(),
            [57, 64, 69, 64, 60, 64, 69, 64]
        );
        // A written note outside the scale keeps its place and its
        // alteration: C natural in D harmonic minor is the seventh,
        // lowered, and stays C natural when nothing moves it.
        assert_eq!(
            notes("d harmonic-minor", "d4 c4 c#4 eb4", "m").unwrap(),
            [62, 60, 61, 63]
        );
        assert_eq!(
            notes("d harmonic-minor", "d4 c4 c#4 eb4", "m up 1").unwrap(),
            [64, 61, 62, 65]
        );
        // Five notes make the octave of a pentatonic scale: the mark of
        // an octave still means an octave, and a step is a step of five.
        assert_eq!(
            notes("c pentatonic", "1 2 3 4 5 1'", "m").unwrap(),
            [60, 62, 64, 67, 69, 72]
        );
        assert_eq!(
            notes("c pentatonic", "1 2 3 4 5 1'", "m up 1").unwrap(),
            [62, 64, 67, 69, 72, 74]
        );
        assert_eq!(
            notes("c pentatonic", "c4 e4 g4", "m up 5").unwrap(),
            [72, 76, 79]
        );
        assert_eq!(
            notes("c whole-tone", "1 6 1'", "m down 1").unwrap(),
            [58, 68, 70]
        );
        // It has no sixth degree, and says so rather than wrapping round.
        let refused = notes("c pentatonic", "1 6", "m").unwrap_err();
        assert!(
            refused.contains("degree 6") && refused.contains("pentatonic has only 5"),
            "{refused}"
        );
        // The band's chords want seven notes; parts play any scale.
        let band = |key: &str| {
            Piece::parse(&format!(
                "key {key}\n[lofi]\n[a]\nbars 4\nband keys\nlead: d4:16"
            ))
        };
        assert!(band("d harmonic-minor").is_ok());
        let refused = band("d minor-pentatonic").unwrap_err();
        assert!(refused.message.contains("seven notes"), "{refused}");
        let parts = "key d minor-pentatonic\n[part body]\nloops 4\nregister c3 c6\nlevel 0.14\nloop 22 41\nhold 2.5 6\nattack 0.6 1.3\nrelease 1.5 2.6\n[a]\nbars 4\nparts body\nlead: d4:16";
        assert_eq!(
            Piece::parse(parts).unwrap().key,
            Some((2, Scale::MinorPentatonic))
        );
    }

    #[test]
    #[ignore = "requires the verified score pack"]
    fn catalog_mirage_is_written_in_a_scale_off_the_chain_and_never_leaves_it() {
        let piece = catalog_piece("mirage.txt").expect("Mirage");
        let (root, scale) = piece.key.expect("it names its key");
        assert_eq!((root, scale), (4, Scale::PhrygianDominant));
        // Every note its motifs come to, moved up, down, turned over or
        // played backwards, is a note of the scale.
        let mut heard = std::collections::BTreeSet::new();
        for section in &piece.sections {
            for track in &section.tracks {
                for mark in &track.versions[0].marks {
                    if let What::Note { note, .. } = mark.what {
                        let step = (note - root).rem_euclid(12);
                        assert!(scale.steps().contains(&step), "{}: {note}", section.name);
                        heard.insert(step);
                    }
                }
            }
        }
        // And it uses all seven, the flat second and the major third
        // that make the scale among them.
        assert_eq!(heard.into_iter().collect::<Vec<_>>(), scale.steps());
    }

    #[test]
    fn the_takes_of_a_varied_line_do_not_depend_on_where_its_section_is_written() {
        let written = |above: &str, section: &str| {
            Piece::parse(&format!(
                "key d minor\n[motif theme]\na4:6 d5:2 f5:4 e5:4 | ~d5:12 -:4 |\n{above}[{section}]\nbars 4\nstrings: [d3 a3 d4 f4]:32 [bb2 f3 bb3 d4]:32\nlead: theme theme varied 0.4"
            ))
            .unwrap()
            .sections[0]
                .tracks[1]
                .clone()
        };
        // A comment and an empty line above the section: the same takes.
        assert_eq!(written("", "a"), written("# a word\n\n# another\n", "a"));
        // They are the section's: under another name, others.
        assert_ne!(written("", "a"), written("", "b"));
    }

    #[test]
    fn a_motif_is_played_in_another_scale_on_the_same_tonic() {
        let track = |key: &str, motif: &str, line: &str| -> Result<Line, String> {
            let text = format!("{key}\n[motif m]\n{motif}\n[a]\nbars 4\nsequence: {line}");
            let piece = Piece::parse(&text).map_err(|error| error.message)?;
            Ok(piece.sections[0].tracks[0].clone())
        };
        let heard = |version: &Track| -> Vec<i32> {
            version
                .marks
                .iter()
                .filter_map(|mark| match mark.what {
                    What::Note { note, .. } => Some(note),
                    _ => None,
                })
                .collect()
        };
        let notes = |key: &str, motif: &str, line: &str| -> Result<Vec<i32>, String> {
            track(key, motif, line).map(|track| heard(&track.versions[0]))
        };
        let pulse = "1:2 5:2 1':2 5:2 3:2 5:2 1':2 5:2";
        // On the fifth degree of D minor the figure wants a C sharp, which
        // is not in the key. Played in the harmonic minor it has it: the
        // same notes as in a piece whose key is the harmonic minor.
        let dominant = [57, 64, 69, 64, 61, 64, 69, 64];
        assert_eq!(
            notes("key d minor", pulse, "m down 3 in harmonic-minor").unwrap(),
            dominant
        );
        assert_eq!(
            notes("key d harmonic-minor", pulse, "m down 3").unwrap(),
            dominant
        );
        // Wherever the word stands among the others.
        assert_eq!(
            notes("key d minor", pulse, "m in harmonic-minor down 3").unwrap(),
            dominant
        );
        // The tonic is the piece's: a minor figure in the major is the
        // same figure, its third raised.
        assert_eq!(
            notes("key d minor", pulse, "m").unwrap(),
            [62, 69, 74, 69, 65, 69, 74, 69]
        );
        assert_eq!(
            notes("key d minor", pulse, "m in major").unwrap(),
            [62, 69, 74, 69, 66, 69, 74, 69]
        );
        // A motif written in notes is in the key first, and is played
        // from its degrees.
        assert_eq!(
            notes("key d minor", "d4:2 f4:2 a4:4", "m in major").unwrap(),
            [62, 66, 69]
        );
        // In the key's own scale, nothing changes.
        assert_eq!(
            notes("key d minor", pulse, "m in minor").unwrap(),
            notes("key d minor", pulse, "m").unwrap()
        );
        // Varied, it strays within the scale it is played in: every take
        // keeps to the harmonic minor, and its leading note is there.
        let turn = "1:4 7,:4 1:4 2:4 | 3:4 2:4 1:8 |";
        let varied = track("key d minor", turn, "m varied 0.5 in harmonic-minor").unwrap();
        assert_eq!(varied.versions.len(), TAKES);
        let harmonic_minor = [2, 4, 5, 7, 9, 10, 1];
        for (index, take) in varied.versions.iter().enumerate() {
            for note in heard(take) {
                assert!(
                    harmonic_minor.contains(&note.rem_euclid(12)),
                    "take {index}: {note}"
                );
            }
        }
        assert!(heard(&varied.versions[0]).contains(&61));
        // What cannot be played says why.
        for (key, motif, line, said) in [
            ("key d minor", pulse, "m in", "is followed by the scale"),
            ("key d minor", pulse, "m in blues", "the scales are"),
            (
                "key d minor",
                pulse,
                "m in pentatonic",
                "a scale of 5 notes: the key has 7",
            ),
            (
                "key d minor",
                pulse,
                "m in major in minor",
                "one « in » says it all",
            ),
            // The tonic is the key's: without one, there is no scale to
            // be in.
            (
                "tempo 100",
                "d4:2 f4:2 a4:4",
                "m in major",
                "is played in another scale, and the piece does not say its key",
            ),
        ] {
            let error = notes(key, motif, line).unwrap_err();
            assert!(error.contains(said), "{line}: {error}");
        }
    }

    #[test]
    fn a_varied_motif_gives_the_track_takes_of_the_same_length_in_the_scale() {
        let motif = "[motif theme]\na4:6 d5:2 f5:4 e5:4 | ~d5:12 -:4 |";
        let piece = |line: &str| {
            Piece::parse(&format!(
                "key d minor\n{motif}\n[a]\nbars 4\nstrings: [d3 a3 d4 f4]:32 [bb2 f3 bb3 d4]:32\n{line}"
            ))
        };
        let lead = |line: &str| piece(line).unwrap().sections[0].tracks[1].clone();
        // As written: one version, as before.
        assert_eq!(lead("lead: theme theme").versions.len(), 1);
        assert_eq!(lead("lead: theme theme").takes, 1);
        assert_eq!(
            lead("lead: theme varied 0 theme"),
            lead("lead: theme theme")
        );
        // Varied: the take as written first, then others.
        let line = lead("lead: theme theme varied 0.4");
        assert_eq!(line.versions.len(), TAKES);
        assert_eq!(line.takes, TAKES);
        assert_eq!(line.versions[0], lead("lead: theme theme").versions[0]);
        let scale = [2, 4, 5, 7, 9, 10, 0];
        for (index, take) in line.versions.iter().enumerate().skip(1) {
            assert_eq!(take.length, 64, "take {index}");
            assert_ne!(take, &line.versions[0], "take {index}");
            // The motif played plainly, in the first two bars, is not
            // touched; marks follow each other without overlapping.
            assert_eq!(take.marks[..5], line.versions[0].marks[..5], "take {index}");
            let mut end = 0;
            for mark in &take.marks {
                assert!(mark.at >= end && mark.steps >= 1, "take {index}: {mark:?}");
                end = mark.at + mark.steps;
                let What::Note { note, .. } = mark.what else {
                    panic!("a lead plays notes");
                };
                assert!(scale.contains(&note.rem_euclid(12)), "take {index}: {note}");
            }
            assert!(end <= 64);
            // The first note of the varied motif is the theme's own A,
            // in its octave or the next.
            let first = take.marks.iter().find(|mark| mark.at >= 32).unwrap();
            assert_eq!(first.at, 32);
            assert!(
                matches!(
                    first.what,
                    What::Note {
                        note: 57 | 69 | 81,
                        ..
                    }
                ),
                "take {index}: {first:?}"
            );
        }
        // The takes are the piece's own: read twice, they are the same.
        assert_eq!(line, lead("lead: theme theme varied 0.4"));
        // The other words still apply, before the variation.
        let moved = lead("lead: theme up 2 varied 0.3 theme");
        assert_eq!(moved.versions.len(), TAKES);
        assert_eq!(
            moved.versions[0],
            lead("lead: theme up 2 theme").versions[0]
        );
        // Beside an « or », every version has as many takes.
        let both = lead("lead: theme varied 0.5 theme\nor: a4:32");
        assert_eq!(both.versions.len(), 2 * TAKES);
        // The written ones sit at the multiples of the number of takes.
        assert_eq!(both.takes, TAKES);
        assert_eq!(
            both.versions[0],
            lead("lead: theme theme\nor: a4:32").versions[0]
        );
        assert_eq!(
            both.versions[TAKES],
            lead("lead: theme theme\nor: a4:32").versions[1]
        );
        // An « or » alone makes versions and no take.
        assert_eq!(lead("lead: theme theme\nor: a4:32").takes, 1);
        assert!(both.versions[TAKES..]
            .iter()
            .all(|take| take == &both.versions[TAKES]));
        // What it says when it is not understood.
        for (line, said) in [
            ("lead: theme varied", "from 0 to 1"),
            ("lead: theme varied 2", "from 0 to 1"),
            ("lead: theme varied lots", "from 0 to 1"),
            ("lead: theme varied 0.2 varied 0.4", "varied once"),
            ("lead: theme varied 0.2 busy", "busy » is followed"),
            ("lead: theme varied 0.2 busy 3", "busy » is followed"),
            ("lead: theme busy 0.8", "write « varied »"),
        ] {
            let error = piece(line).unwrap_err();
            assert!(error.message.contains(said), "{line}: {error}");
        }
        // It moves within the scale, so the piece must say which.
        let keyless = Piece::parse(&format!("{motif}\n[a]\nbars 4\nlead: theme varied 0.3"));
        assert!(keyless
            .unwrap_err()
            .message
            .contains("varied within the scale"));
    }

    #[test]
    fn a_motif_written_in_degrees_follows_the_key() {
        let pulse = "[motif pulse]\n1:2! 5:2 1':2 5:2 3:2 5:2 1':2 5:2 |";
        let notes = |key: &str, line: &str| -> Vec<i32> {
            let text = format!("key {key}\n{pulse}\n[a]\nbars 1\nsequence: {line}");
            let piece = Piece::parse(&text).unwrap_or_else(|error| panic!("{key}: {error}"));
            piece.sections[0].tracks[0].versions[0]
                .marks
                .iter()
                .map(|mark| match mark.what {
                    What::Note { note, .. } => note,
                    _ => panic!("a sequence plays notes"),
                })
                .collect()
        };
        // D, A, D, A, F, A, D, A: Nebula's own bar.
        assert_eq!(notes("d minor", "pulse"), [62, 69, 74, 69, 65, 69, 74, 69]);
        // The same figure under B flat and under G minor.
        assert_eq!(
            notes("d minor", "pulse down 2"),
            [58, 65, 70, 65, 62, 65, 70, 65]
        );
        assert_eq!(notes("d minor", "pulse down 4")[..3], [55, 62, 67]);
        // In another key it is another colour: the third is major.
        assert_eq!(notes("f major", "pulse"), [65, 72, 77, 72, 69, 72, 77, 72]);
        // Raised, lowered, and an octave down.
        let altered = "[motif m]\n7+:4 3-:4 5,:4 1'':4";
        let text = format!("key d minor\n{altered}\n[a]\nbars 1\nlead: m");
        let piece = Piece::parse(&text).unwrap();
        let played: Vec<i32> = piece.sections[0].tracks[0].versions[0]
            .marks
            .iter()
            .map(|mark| match mark.what {
                What::Note { note, .. } => note,
                _ => 0,
            })
            .collect();
        // C sharp, F flat, the A below, the D two octaves up.
        assert_eq!(played, [73, 64, 57, 86]);
    }

    #[test]
    fn a_motif_that_cannot_be_played_says_why() {
        let piece =
            |motifs: &str, line: &str| format!("key d minor\n{motifs}\n[a]\nbars 16\nlead: {line}");
        for (text, said) in [
            (piece(THEME, "thema"), "neither a note nor a motif"),
            // Half a step exists, and half of that: not an eighth.
            (
                piece(THEME, "theme faster faster faster faster"),
                "finer than a step can be cut",
            ),
            // A variation moves notes by the step.
            (
                piece(THEME, "theme faster faster varied 0.3"),
                "cannot be varied as it is played here",
            ),
            (piece(THEME, "theme first 9"), "has 5 notes"),
            (
                piece(THEME, "theme up"),
                "is followed by a number of degrees",
            ),
            (piece(THEME, "theme down 20 down 20"), "outside the range"),
            (piece("[motif up]\na4", "up"), "cannot name a motif"),
            (piece("[motif in]\na4", "in"), "cannot name a motif"),
            (piece("[motif plain]\na4", "plain"), "cannot name a motif"),
            (piece("[motif a4]\na4", "a4"), "cannot name a motif"),
            (
                piece(&format!("{THEME}\n{THEME}"), "theme"),
                "two motifs called",
            ),
            (piece("[motif m]\n9:4", "m"), "is not a degree"),
            (piece("[motif m]\na4:6 d5:2 |", "m"), "has 8 steps, not 16"),
            (
                piece("[motif m]\na4:6 d5:1/2 |", "m"),
                "has 6 1/2 steps, not 16",
            ),
            // Without a key, degrees mean nothing.
            (
                format!("{THEME}\n[a]\nbars 16\nlead: theme up 2"),
                "does not say its key",
            ),
            (
                "[motif m]\n1:4 5:4\n[a]\nbars 16\nlead: m".to_string(),
                "is written in degrees of the scale",
            ),
            // A motif is for the synthesisers.
            (
                format!("key d minor\n{THEME}\n[a]\nbars 16\nstrings: theme"),
                "is not a chord",
            ),
        ] {
            let error = error(&text);
            assert!(error.message.contains(said), "{said}: {error}");
        }
        // A motif written with notes alone needs no key to be played or
        // slowed.
        let keyless = format!("{THEME}\n[a]\nbars 16\nlead: theme slower reversed first 2");
        assert!(Piece::parse(&keyless).is_ok());
    }

    #[test]
    fn each_synthesiser_has_effects_of_its_own() {
        let piece = Piece::parse(
            "[sound bass]\ndrive 0.4\nreverb 0.5\n\
             [sound pad]\nchorus 0.6\necho 0.3\n\
             [sound lead]\necho 0\n\
             [a]\nbars 1\nlead.chorus: 0 > 1\npad.reverb: 1 > 2\nlead: a4:16",
        )
        .unwrap();
        let sounds = piece.sounds;
        assert_eq!((sounds.bass.drive, sounds.bass.reverb), (0.4, 0.5));
        assert_eq!((sounds.pad.chorus, sounds.pad.echo), (0.6, 0.3));
        // An echo of its own, a chorus with its pace and depth, and what
        // the strings and the drums have of all this.
        let more = Piece::parse(
            "[sound lead]\ndelay 3\nchorus 0.5\nchorus_rate 2\nchorus_depth 0.5\n\
             [sound strings]\necho 0.5\nreverb 1.5\n\
             [sound drums]\necho 0.3\nreverb 0.8\ndrive 0.4\n\
             [a]\nbars 1\nlead.delay: 3 > 6\ndrums.reverb: 0 > 1\nstrings.echo: 0 > 1\nlead: a4:16",
        )
        .unwrap()
        .sounds;
        assert_eq!(
            (
                more.lead.delay,
                more.lead.chorus_rate,
                more.lead.chorus_depth
            ),
            (3.0, 2.0, 0.5)
        );
        assert_eq!((more.strings_echo, more.strings_reverb), (0.5, 1.5));
        assert_eq!(
            (more.drums_echo, more.drums_reverb, more.drums_drive),
            (0.3, 0.8, 0.4)
        );
        let usual = Sounds::default();
        assert_eq!((usual.lead.delay, usual.lead.chorus_rate), (0.0, 0.4));
        assert_eq!((usual.strings_echo, usual.strings_reverb), (0.0, 1.0));
        assert_eq!(
            (usual.drums_echo, usual.drums_reverb, usual.drums_drive),
            (0.0, 0.0, 0.0)
        );
        // A second lead takes the first's, effects included.
        assert_eq!((sounds.lead.echo, sounds.lead2.echo), (0.0, 0.0));
        // Unless told: the sequence and the lead go to the echo and the
        // room, the bass to neither, the pad to the room only.
        let plain = Sounds::default();
        for (patch, echo, reverb) in [
            (plain.sequence, 1.0, 1.0),
            (plain.bass, 0.0, 0.0),
            (plain.lead, 1.0, 1.0),
            (plain.pad, 0.0, 1.0),
        ] {
            assert_eq!((patch.echo, patch.reverb), (echo, reverb));
            assert_eq!((patch.drive, patch.chorus), (0.0, 0.0));
        }
        for (text, said) in [
            (
                "[sound lead]\ndrive 2\n[a]\nbars 1\nlead: a4:16",
                "drive must be between",
            ),
            (
                "[sound lead]\necho 3\n[a]\nbars 1\nlead: a4:16",
                "echo must be between",
            ),
            (
                "[sound strings]\nchorus 1\n[a]\nbars 1\nlead: a4:16",
                "no setting called « chorus »",
            ),
            (
                "[sound drums]\nchorus 1\n[a]\nbars 1\nlead: a4:16",
                "no setting called « chorus »",
            ),
            (
                "[sound strings]\ndrive 1\n[a]\nbars 1\nlead: a4:16",
                "no setting called « drive »",
            ),
            (
                "[sound lead]\ndelay 20\n[a]\nbars 1\nlead: a4:16",
                "delay must be between",
            ),
        ] {
            let error = Piece::parse(text).unwrap_err();
            assert!(error.message.contains(said), "{said}: {error}");
        }
    }

    #[test]
    fn a_second_lead_and_a_second_sequence_start_from_the_first() {
        // The second's block stands before the first's: it still starts
        // from what the piece makes of the first, and changes only what
        // it says.
        let piece = Piece::parse(
            "key a minor\n[motif m]\n1:8 5:8 |\n\
             [sound lead2]\nwave triangle\nlevel 0.5\n\
             [sound lead]\ncutoff 2222\nattack 0.2\n\
             [sound sequence]\nresonance 3\n\
             [a]\nbars 1\nlead2.cutoff: 500 > 900\n\
             lead: a4:16\nlead2: ~c5:8 m first 1\nsequence: a3:16\nsequence2: e4:16",
        )
        .unwrap();
        let sounds = piece.sounds;
        assert_eq!((sounds.lead2.cutoff, sounds.lead2.attack), (2222.0, 0.2));
        assert_eq!(
            (sounds.lead2.wave, sounds.lead2.level),
            (Wave::Triangle, 0.5)
        );
        assert_eq!((sounds.lead.wave, sounds.lead.level), (Wave::Saw, 1.0));
        // In everything but where it stands, which is across from the
        // first.
        let moved = |second: Patch, first: Patch| Patch {
            pan: first.pan,
            ..second
        };
        assert_eq!(moved(sounds.sequence2, sounds.sequence), sounds.sequence);
        assert_eq!(sounds.sequence2.resonance, 3.0);
        assert!(sounds.sequence2.pan > 0.0 && sounds.sequence.pan < 0.0);
        // Left alone, each second is the first, across from it.
        let plain = Sounds::default();
        assert_eq!(moved(plain.lead2, plain.lead), plain.lead);
        assert_eq!(moved(plain.sequence2, plain.sequence), plain.sequence);
        // A first that is moved does not take its second with it, and a
        // second is moved by its own block. The bass has no place to be
        // moved from.
        let panned = Piece::parse(
            "[sound lead]\npan -0.6\n[sound sequence2]\npan 1\n[a]\nbars 1\nlead: a4:16",
        )
        .unwrap()
        .sounds;
        assert_eq!((panned.lead.pan, panned.lead2.pan), (-0.6, plain.lead2.pan));
        assert_eq!(panned.sequence2.pan, 1.0);
        let refused = Piece::parse("[sound bass]\npan 0.5\n[a]\nbars 1\nbass: a1:16");
        let message = refused.unwrap_err().to_string();
        assert!(
            message.contains("line 2") && message.contains("in the middle"),
            "{message}"
        );
        // Each track is a track of its own, with its notes, slides and
        // motifs.
        let layers: Vec<Layer> = piece.sections[0]
            .tracks
            .iter()
            .filter_map(|line| match line.versions[0].marks[0].what {
                What::Note { layer, .. } => Some(layer),
                _ => None,
            })
            .collect();
        assert_eq!(
            layers,
            [Layer::Lead, Layer::Lead2, Layer::Sequence, Layer::Sequence2]
        );
        for (text, said) in [
            (
                "[sound lead2]\nwave round\n[a]\nbars 1\nlead2: a4:16",
                "is not a wave",
            ),
            (
                "[sound lead2]\ntone 900\n[a]\nbars 1\nlead2: a4:16",
                "no setting called « tone »",
            ),
            (
                "[sound bass2]\nlevel 1\n[a]\nbars 1\nlead: a4:16",
                "no machine called",
            ),
            ("[a]\nbars 1\nlead2: [a3 c4]:16", "one note at a time"),
        ] {
            let error = Piece::parse(text).unwrap_err();
            assert!(error.message.contains(said), "{said}: {error}");
        }
    }

    #[test]
    fn the_pad_is_written_in_chords_or_notes_and_set_like_a_synthesiser() {
        let piece = Piece::parse(
            "[sound pad]\nwave square\nfilter band\nlfo cutoff\nvowel o\nattack 1\nlevel 0.5\n\
             [a]\nbars 2\npad.cutoff: 400 > 2000\npad: [a2 e3 a3 c4]:16 e4:8! -:4 [c3 g3]:4\nor: [f2 c3 f3]:32",
        )
        .unwrap();
        let pad = piece.sounds.pad;
        assert_eq!(
            (pad.wave, pad.filter, pad.lfo, pad.vowel),
            (Wave::Square, Pass::Band, Lfo::Cutoff, Vowel::O)
        );
        assert_eq!((pad.attack, pad.level), (1.0, 0.5));
        // Unless told, it is a slow swell of three oscillators a note.
        let plain = Sounds::default().pad;
        assert!(plain.attack > 0.2 && plain.rising > 0.0 && plain.voices == 3.0);
        // A chord, a note alone, a rest that takes its time, a chord.
        let line = &piece.sections[0].tracks[0];
        assert_eq!(line.versions.len(), 2);
        let marks: Vec<(usize, usize, usize)> = line.versions[0]
            .marks
            .iter()
            .map(|mark| match mark.what {
                What::Stack { count, .. } => (mark.at, mark.steps, count),
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(marks, [(0, 16, 4), (16, 8, 1), (28, 4, 2)]);
        // They reach the pad as one event a chord, held its written length.
        let mut playhead = crate::piece::Playhead::seeded(1);
        let mut events = crate::events::Events::new();
        playhead.advance(&piece, &mut events);
        let stacks = events
            .iter()
            .filter(|event| matches!(event, crate::piece::Event::Stack { .. }))
            .count();
        assert_eq!(stacks, 1);
        for (text, said) in [
            ("[a]\nbars 1\npad: [a2 e3:16", "never closed"),
            ("[a]\nbars 1\npad: []:16", "an empty chord"),
            (
                "[a]\nbars 1\npad: [c2 c3 c4 c5 c6 c7 c8]:16",
                "notes at most",
            ),
            ("[a]\nbars 1\nlead: [a3 c4]:16", "on the pad or the strings"),
            (
                "[sound pad]\ntone 900\n[a]\nbars 1\npad: a3:16",
                "no setting called « tone »",
            ),
        ] {
            let error = Piece::parse(text).unwrap_err();
            assert!(error.message.contains(said), "{said}: {error}");
        }
    }

    #[test]
    fn a_synthesiser_is_given_a_shape_and_what_goes_with_it() {
        let piece = |lines: &str| format!("[sound lead]\n{lines}\n[a]\nbars 1\nlead: a4:16");
        // Unless told, it is what it always was.
        let plain = Piece::parse(&piece("")).unwrap().sounds.lead;
        assert_eq!(plain.wave, Wave::Saw);
        assert_eq!(
            (plain.width, plain.pwm, plain.interval, plain.noise),
            (0.5, 0.0, 0.0, 0.0)
        );
        for (name, wave) in Wave::NAMED {
            let lead = Piece::parse(&piece(&format!("wave {name}")))
                .unwrap()
                .sounds
                .lead;
            assert_eq!(lead.wave, wave);
        }
        let lead = Piece::parse(&piece(
            "wave square\nwidth 0.2\npwm 0.1\ninterval -12\nnoise 0.3",
        ))
        .unwrap()
        .sounds
        .lead;
        assert_eq!(
            (lead.width, lead.pwm, lead.interval, lead.noise),
            (0.2, 0.1, -12.0, 0.3)
        );
        // The `table` wave names its table, and where it is read.
        assert_eq!((plain.table, plain.scan), (Table::Formant, 0.0));
        for (name, table) in Table::NAMED {
            let lead = Piece::parse(&piece(&format!("wave table\ntable {name}\nscan 0.4")))
                .unwrap()
                .sounds
                .lead;
            assert_eq!(
                (lead.wave, lead.table, lead.scan),
                (Wave::Table, table, 0.4)
            );
        }
        let lead = Piece::parse(&piece("wave table\ntravel -0.4"))
            .unwrap()
            .sounds
            .lead;
        assert_eq!((plain.travel, lead.travel), (0.0, -0.4));
        for (lines, said) in [
            ("table organ", "is not a table"),
            ("scan 2", "scan must be between"),
            ("travel 2", "travel must be between"),
        ] {
            let error = error(&piece(lines));
            assert!(error.message.contains(said), "{said}: {error}");
        }
        // A cloud of grains, and how it is set.
        assert_eq!(
            (
                plain.cloud,
                plain.grain,
                plain.scatter,
                plain.glitter,
                plain.freeze
            ),
            (0.0, 0.25, 0.5, 0.0, 0.0)
        );
        let lead = Piece::parse(&piece(
            "cloud 0.8\ngrain 0.2\nscatter 2\nglitter 0.3\nfreeze 1",
        ))
        .unwrap()
        .sounds
        .lead;
        assert_eq!(
            (
                lead.cloud,
                lead.grain,
                lead.scatter,
                lead.glitter,
                lead.freeze
            ),
            (0.8, 0.2, 2.0, 0.3, 1.0)
        );
        for (lines, said) in [
            ("grain 2", "grain must be between"),
            ("scatter 9", "scatter must be between"),
            ("freeze 2", "freeze must be between"),
        ] {
            let error = error(&piece(lines));
            assert!(error.message.contains(said), "{said}: {error}");
        }
        // The other two synthesisers have it too; the strings do not.
        let bass = "[sound bass]\nwave triangle\n[a]\nbars 1\nbass: a2:16";
        assert_eq!(Piece::parse(bass).unwrap().sounds.bass.wave, Wave::Triangle);
        for (lines, said) in [
            ("wave organ", "is not a wave"),
            ("width 0", "width must be between"),
            ("interval 40", "interval must be between"),
            ("noise 2", "noise must be between"),
        ] {
            let error = error(&piece(lines));
            assert!(error.message.contains(said), "{said}: {error}");
        }
        let strings = error("[sound strings]\nwave square\n[a]\nbars 1\nlead: a4:16");
        assert!(
            strings.message.contains("no setting called « wave »"),
            "{strings}"
        );
        // What the filter lets through is a choice too, and how it opens
        // two numbers.
        assert_eq!(plain.filter, Pass::Low);
        assert_eq!((plain.rising, plain.track), (0.0, 0.0));
        for (name, pass) in Pass::NAMED {
            let lead = Piece::parse(&piece(&format!("filter {name}")))
                .unwrap()
                .sounds
                .lead;
            assert_eq!(lead.filter, pass);
        }
        // So is what the drive does.
        assert_eq!(plain.bite, Bite::Soft);
        for (name, bite) in Bite::NAMED {
            let lead = Piece::parse(&piece(&format!("bite {name}")))
                .unwrap()
                .sounds
                .lead;
            assert_eq!(lead.bite, bite);
        }
        let wrong = error("[sound lead]\nbite loud\n[a]\nbars 1\nlead: a4:16");
        assert!(wrong.message.contains("soft, fuzz or fold"), "{wrong}");
        let lead = Piece::parse(&piece("rising 0.15\ntrack 0.5"))
            .unwrap()
            .sounds
            .lead;
        assert_eq!((lead.rising, lead.track), (0.15, 0.5));
        for (lines, said) in [
            ("filter notch", "is not a filter"),
            ("rising 20", "rising must be between"),
            ("track 2", "track must be between"),
        ] {
            let error = error(&piece(lines));
            assert!(error.message.contains(said), "{said}: {error}");
        }
        assert!(Piece::parse("[a]\nbars 1\nlead: a4:16\nlead.rising: 0.1 > 2").is_ok());
        // What the slow oscillator moves is a choice; how fast and how
        // far are numbers, and follow curves.
        assert_eq!(plain.lfo, Lfo::Off);
        for (name, lfo) in Lfo::NAMED {
            let lead = Piece::parse(&piece(&format!("lfo {name}")))
                .unwrap()
                .sounds
                .lead;
            assert_eq!(lead.lfo, lfo);
        }
        let lead = Piece::parse(&piece("lfo cutoff\nrate 0.05\ndepth 0.8"))
            .unwrap()
            .sounds
            .lead;
        assert_eq!((lead.lfo, lead.rate, lead.depth), (Lfo::Cutoff, 0.05, 0.8));
        for (lines, said) in [
            ("lfo resonance", "is not something a slow oscillator moves"),
            ("rate 50", "rate must be between"),
            ("depth 2", "depth must be between"),
        ] {
            let error = error(&piece(lines));
            assert!(error.message.contains(said), "{said}: {error}");
        }
        assert!(Piece::parse("[a]\nbars 1\nlead: a4:16\nlead.depth: 0 > 1").is_ok());
        assert!(Piece::parse("[a]\nbars 1\nlead: a4:16\nlead.lfo: 0 > 1").is_err());
        // The path it takes is a choice too, and the steps of a turn a
        // number, which a curve moves. Left unsaid, it goes round as it
        // always did, at its rate.
        assert_eq!((plain.lfo_shape, plain.turn), (LfoShape::Sine, 0.0));
        for (name, shape) in LfoShape::NAMED {
            let lead = Piece::parse(&piece(&format!("lfo_shape {name}")))
                .unwrap()
                .sounds
                .lead;
            assert_eq!(lead.lfo_shape, shape);
        }
        let lead = Piece::parse(&piece("lfo cutoff\nlfo_shape fall\nturn 2"))
            .unwrap()
            .sounds
            .lead;
        assert_eq!((lead.lfo_shape, lead.turn), (LfoShape::Fall, 2.0));
        for (lines, said) in [
            (
                "lfo_shape triangle",
                "is not a way for a slow oscillator to go round",
            ),
            ("turn 100", "turn must be between"),
            ("turn -1", "turn must be between"),
        ] {
            let error = error(&piece(lines));
            assert!(error.message.contains(said), "{said}: {error}");
        }
        assert!(Piece::parse("[a]\nbars 1\nlead: a4:16\nlead.turn: 4 > 0.5").is_ok());
        assert!(Piece::parse("[a]\nbars 1\nlead: a4:16\nlead.lfo_shape: 0 > 1").is_err());
        // How far a sound is crushed, and read fewer times a second,
        // are numbers: none of either unless told, and curves move them.
        assert_eq!((plain.crush, plain.downsample), (0.0, 0.0));
        let lead = Piece::parse(&piece("crush 0.6\ndownsample 0.4"))
            .unwrap()
            .sounds
            .lead;
        assert_eq!((lead.crush, lead.downsample), (0.6, 0.4));
        for (lines, said) in [
            ("crush 2", "crush must be between"),
            ("downsample -0.1", "downsample must be between"),
        ] {
            let error = error(&piece(lines));
            assert!(error.message.contains(said), "{said}: {error}");
        }
        assert!(Piece::parse("[a]\nbars 1\nlead: a4:16\nlead.crush: 0 > 0.8").is_ok());
        assert!(Piece::parse("[a]\nbars 1\nlead: a4:16\nlead.downsample: 0.8 > 0").is_ok());
        // The drums have both, the pad too, and the strings neither.
        let worn = Piece::parse(
            "[sound drums]\ncrush 0.5\ndownsample 0.3\n[sound pad]\ncrush 0.2\n[a]\nbars 1\nkick: x...\ndrums.crush: 0 > 1",
        )
        .unwrap()
        .sounds;
        assert_eq!(
            (worn.drums_crush, worn.drums_downsample, worn.pad.crush),
            (0.5, 0.3, 0.2)
        );
        for setting in ["crush 0.5", "downsample 0.5"] {
            let error = error(&format!(
                "[sound strings]\n{setting}\n[a]\nbars 1\nlead: a4:16"
            ));
            assert!(error.message.contains("has no setting called"), "{error}");
        }
        // Only a synthesiser has a slow oscillator.
        for block in ["[sound strings]\nlfo_shape square", "[sound drums]\nturn 2"] {
            let error = error(&format!("{block}\n[a]\nbars 1\nlead: a4:16"));
            assert!(error.message.contains("has no setting called"), "{error}");
        }
        // A width is a number and can follow a curve; a shape cannot.
        assert!(Piece::parse("[a]\nbars 1\nlead: a4:16\nlead.width: 0.5 > 0.1").is_ok());
        assert!(Piece::parse("[a]\nbars 1\nlead: a4:16\nlead.wave: 0 > 1").is_err());
    }

    #[test]
    fn a_sound_is_given_voices_and_a_vowel() {
        let piece = |lines: &str| format!("{lines}\n[a]\nbars 1\nlead: a4:16");
        let read = Piece::parse(&piece(
            "[sound lead]\nvoices 7\nvowel o\n[sound strings]\nvowel a",
        ))
        .unwrap();
        assert_eq!(
            (read.sounds.lead.voices, read.sounds.lead.vowel),
            (7.0, Vowel::O)
        );
        assert_eq!(read.sounds.strings_vowel, Vowel::A);
        assert_eq!(read.sounds.sequence.vowel, Vowel::Off);
        for (lines, said) in [
            ("[sound lead]\nvowel y", "is not a vowel"),
            ("[sound drums]\nvowel a", "no setting called « vowel »"),
            ("[sound lead]\nvoices 9", "voices"),
            ("[sound strings]\nvoices 3", "no setting called « voices »"),
        ] {
            let wrong = error(&piece(lines));
            assert!(wrong.message.contains(said), "{said}: {wrong}");
        }
        // The number of voices is a number: a curve may move it. The
        // vowel is a choice, and none does.
        assert!(Piece::parse("[a]\nbars 1\nlead: a4:16\nlead.voices: 2 > 7").is_ok());
        let curved = error("[a]\nbars 1\nlead: a4:16\nlead.vowel: 0 > 1");
        assert!(curved.message.contains("no setting called"), "{curved}");
    }

    #[test]
    fn a_voice_is_given_vowels_to_go_round_a_singer_and_a_drift() {
        let piece = |lines: &str| format!("{lines}\n[a]\nbars 1\nlead: a4:16");
        let read = Piece::parse(&piece(
            "[sound lead]\nvowel a o u\nsinger soprano\ndrift 0.4",
        ))
        .unwrap();
        let lead = read.sounds.lead;
        assert_eq!(lead.vowel, Vowel::A);
        assert_eq!(lead.after[..3], [Vowel::O, Vowel::U, Vowel::Off]);
        assert_eq!((lead.singer, lead.drift), (Singer::Soprano, 0.4));
        // What a piece does not say is as it was: no one sings, one
        // vowel at the most, a pitch on its note.
        let plain = Piece::parse(&piece("[sound lead]\nvowel o"))
            .unwrap()
            .sounds;
        assert_eq!(plain.lead.after, [Vowel::Off; VOWELS_MOST - 1]);
        assert_eq!((plain.lead.singer, plain.lead.drift), (Singer::Off, 0.0));
        // One vowel written after several takes their place.
        let back = Piece::parse(&piece("[sound lead]\nvowel a o\nvowel e")).unwrap();
        assert_eq!(back.sounds.lead.vowel, Vowel::E);
        assert_eq!(back.sounds.lead.after[0], Vowel::Off);
        for (lines, said) in [
            ("[sound lead]\nvowel a off", "« off » stands alone"),
            (
                "[sound lead]\nvowel a y",
                "is not a vowel a voice can go to",
            ),
            ("[sound lead]\nvowel a e i o u a e i o", "8 at the most"),
            ("[sound strings]\nvowel a o", "keeps to one vowel"),
            ("[sound lead]\nsinger mezzo", "is not a singer"),
            (
                "[sound strings]\nsinger alto",
                "no setting called « singer »",
            ),
            ("[sound lead]\ndrift 2", "drift"),
        ] {
            let wrong = error(&piece(lines));
            assert!(wrong.message.contains(said), "{said}: {wrong}");
        }
        // The drift is a number, and a curve moves it.
        assert!(Piece::parse("[a]\nbars 1\nlead: a4:16\nlead.drift: 0 > 1").is_ok());
    }

    #[test]
    fn a_groove_says_how_worn_its_tape_is() {
        // What a groove leaves out is the shipped style's.
        let shipped = Rules::lofi().tape;
        assert!(shipped.saturation > 0.0 && shipped.hiss > 0.0 && shipped.chorus > 0.0);
        let own = Piece::parse("[lofi tape]\nsaturation 0\nhiss 0.8\ntone 4000").unwrap();
        let tape = own.rules.expect("a groove").tape;
        assert_eq!((tape.saturation, tape.hiss, tape.tone), (0.0, 0.8, 4000.0));
        assert_eq!(
            (tape.wow, tape.crackle, tape.chorus),
            (shipped.wow, shipped.crackle, shipped.chorus)
        );
        for (line, said) in [
            ("saturation 2", "saturation"),
            ("tone 200", "tone"),
            (
                "flutter 1",
                "expected wow, saturation, hiss, crackle, tone or chorus",
            ),
        ] {
            let wrong = error(&format!("[lofi tape]\n{line}"));
            assert!(wrong.message.contains(said), "{said}: {wrong}");
        }
        // The shipped style itself must say all of it.
        let bare = include_str!("../styles/lofi.txt").replace("hiss 0.25", "");
        let missing = Piece::read(&bare, true, &|_| Err(String::new())).unwrap_err();
        assert!(
            missing.message.contains("how much the tape hisses"),
            "{missing}"
        );
    }

    #[test]
    fn the_drums_are_the_box_or_the_recorded_kit() {
        let piece = |kit: &str| format!("[sound drums]\n{kit}\n[a]\nbars 1\nkick: x...");
        assert_eq!(
            Piece::parse(&piece("")).unwrap().sounds.drums_kit,
            DrumKit::Box
        );
        for (kit, played_by) in [
            ("kit box", DrumKit::Box),
            ("kit recorded", DrumKit::Recorded),
            ("kit hand", DrumKit::Hand),
            ("kit deep", DrumKit::Deep),
            ("kit dry", DrumKit::Dry),
            ("kit hard", DrumKit::Hard),
            ("kit gated", DrumKit::Gated),
        ] {
            assert_eq!(
                Piece::parse(&piece(kit)).unwrap().sounds.drums_kit,
                played_by
            );
        }
        let wrong = error(&piece("kit jazz"));
        assert!(wrong.message.contains("is not a kit"), "{wrong}");
        // A kit read from a bank, by its name or its number, with the
        // kit that plays without a bank: the box unless another is said.
        let drums = |blocks: &str| {
            Piece::parse(&format!("{blocks}\n[a]\nbars 1\nkick: x..."))
                .unwrap()
                .sounds
        };
        for (kit, stands_in, sampled) in [
            ("kit sampled power", DrumKit::Box, Some(16)),
            ("kit sampled 25 hard", DrumKit::Hard, Some(25)),
            ("kit hard", DrumKit::Hard, None),
        ] {
            let sounds = drums(&format!("[sound drums]\n{kit}"));
            assert_eq!(
                (sounds.drums_kit, sounds.drums_sampled),
                (stands_in, sampled)
            );
        }
        // A drum given a kit of its own leaves the drums', read from a
        // bank or not.
        let mixed = drums("[sound drums]\nkit sampled power\n[sound snare]\nkit hard");
        assert_eq!(mixed.sampled_kit_of(Drum::Kick), Some(16));
        assert_eq!(mixed.sampled_kit_of(Drum::Snare), None);
        let one = drums("[sound snare]\nkit sampled room gated");
        assert_eq!(one.sampled_kit_of(Drum::Kick), None);
        assert_eq!(one.sampled_kit_of(Drum::Snare), Some(8));
        assert_eq!(one.kit_of(Drum::Snare), DrumKit::Gated);
        for wrong in [
            "kit sampled",
            "kit sampled loud",
            "kit sampled 128",
            "kit sampled power loud",
            "kit sampled power hard twice",
        ] {
            let said = error(&format!("[sound drums]\n{wrong}\n[a]\nbars 1\nkick: x..."));
            assert!(
                said.message.contains("is not a kit read from a bank"),
                "{wrong}: {said}"
            );
        }
        // Without a bank, a piece says its stand-in plays.
        let piece =
            Piece::parse("[sound drums]\nkit sampled power hard\n[a]\nbars 1\nkick: x...").unwrap();
        assert_eq!(
            piece.players(None, 48_000),
            vec![("drums", "sampled power".to_string(), "hard".to_string())]
        );
        // It is a choice, not a number: no curve moves it.
        let curved = error("[a]\nbars 1\nkick: x...\ndrums.kit: 0 > 1");
        assert!(curved.message.contains("no setting called"), "{curved}");
    }

    #[test]
    fn a_part_names_its_instrument() {
        for (name, instrument) in Instrument::NAMED {
            let text = GENERATED.replace("loops 3", &format!("loops 3\ninstrument {name}"));
            let piece = Piece::parse(&text).unwrap_or_else(|error| panic!("{name}: {error}"));
            let score = piece.score.expect("a score");
            assert_eq!(score.parts[0].instrument, instrument);
            // The other part keeps the default.
            assert_eq!(score.parts[1].instrument, Instrument::Pad);
        }
        // A part sets its instrument, and a drone names its own.
        let text = GENERATED
            .replace(
                "loops 3",
                "loops 3\nbrightness 0.5\nbreath 1.5\nvibrato 8 5.5",
            )
            .replace("[drone]", "[drone]\ninstrument reed");
        let score = Piece::parse(&text)
            .expect("a set part")
            .score
            .expect("a score");
        let body = &score.parts[0];
        assert_eq!((body.brightness, body.breath), (0.5, 1.5));
        assert_eq!(body.vibrato, Some((8.0, Some(5.5))));
        assert_eq!(score.parts[1].vibrato, None);
        assert_eq!(score.drone_instrument, Instrument::Reed);
        // Its notes are struck alike unless it asks for a touch.
        assert_eq!(body.touch, 0.0);
        let touch = |line: &str| {
            Piece::parse(&text.replace("breath 1.5", &format!("breath 1.5\n{line}")))
                .map(|piece| piece.score.expect("a score").parts[0].touch)
        };
        assert_eq!(touch("touch 0.3"), Ok(0.3));
        let refused = touch("touch 1").expect_err("too much");
        assert!(
            refused.to_string().contains("between 0 and 0.9"),
            "{refused}"
        );
        // A part is evened only if it says so, and is given nothing back
        // unless it says how much.
        assert_eq!(body.squeeze, None);
        let squeezed = |line: &str| {
            Piece::parse(&text.replace("breath 1.5", &format!("breath 1.5\n{line}")))
                .map(|piece| piece.score.expect("a score").parts[0].squeeze)
        };
        assert_eq!(squeezed("squeeze -30 3"), Ok(Some((-30.0, 3.0, 0.0))));
        assert_eq!(squeezed("squeeze -30 3 2.5"), Ok(Some((-30.0, 3.0, 2.5))));
        for wrong in [
            "squeeze -30",
            "squeeze 3 3",
            "squeeze -30 0.5",
            "squeeze -30 3 -2",
            "squeeze -30 3 2 1",
        ] {
            let error = squeezed(wrong).expect_err(wrong);
            assert!(
                error.to_string().contains("as in « squeeze -30 3 »"),
                "{error}"
            );
        }
        for (wrong, said) in [
            (
                text.replace("brightness 0.5", "brightness 5"),
                "between 0 and 2",
            ),
            (
                text.replace("vibrato 8 5.5", "vibrato 80"),
                "from 0 to 50 cents",
            ),
            (
                text.replace("vibrato 8 5.5", "vibrato 8 40"),
                "from 0.5 to 12 hertz",
            ),
            // A drone holds its notes: nothing struck, nothing outboard.
            (
                text.replace("instrument reed", "instrument glass"),
                "cannot play a drone",
            ),
            (
                text.replace("instrument reed", "instrument keys"),
                "cannot play a drone",
            ),
        ] {
            let error = error(&wrong);
            assert!(error.message.contains(said), "{said}: {error}");
        }

        // A sampled instrument is named, or numbered as General MIDI does.
        for (written, program) in [
            ("sampled cello", 42),
            ("sampled 73", 73),
            ("sampled  harp", 46),
            // One in another bank of a SoundFont, and one of our own
            // making, which lives there.
            ("sampled 48.2", 2 * 128 + 48),
            ("sampled short-strings", 128 + 48),
        ] {
            let text = GENERATED.replace("loops 3", &format!("loops 3\ninstrument {written}"));
            let score = Piece::parse(&text)
                .expect("a sampled part")
                .score
                .expect("a score");
            assert_eq!(score.parts[0].instrument, Instrument::Sampled(program));
        }
        // A kit, whose keys a line plays: by its name or its number.
        for (written, kit) in [("sampled kit room", 8), ("sampled kit 25", 25)] {
            let number = crate::soundfont::kit_number(kit);
            assert_eq!(
                Instrument::named(written),
                Some(Instrument::Sampled(number))
            );
            assert_eq!(
                Instrument::Sampled(number).name(),
                format!("sampled kit {}", crate::soundfont::kit_name(kit))
            );
            assert!(crate::soundfont::is_kit(number));
            assert!(!crate::soundfont::pedalled(Instrument::Sampled(number)));
        }
        assert_eq!(Instrument::named("sampled kit loud"), None);
        assert!(!crate::soundfont::is_kit(48));
        for wrong in ["sampled kazoo", "sampled 128", "sampled 48.128", "sampled"] {
            let text = GENERATED.replace("loops 3", &format!("loops 3\ninstrument {wrong}"));
            let error = error(&text);
            assert!(
                error.message.contains("as in « sampled cello »"),
                "{wrong}: {error}"
            );
        }
        // A part may choose what stands in for its sampled instrument.
        let chosen = GENERATED.replace("loops 3", "loops 3\ninstrument sampled cello or ensemble");
        let piece = Piece::parse(&chosen).expect("a chosen stand-in");
        let part = &piece.score.as_ref().expect("a score").parts[0];
        assert_eq!(part.instrument, Instrument::Sampled(42));
        assert_eq!(part.stand_in, Some(Instrument::Ensemble));
        // Without a bank the piece says who really plays.
        assert_eq!(
            piece.players(None, 48_000),
            vec![
                ("body", "sampled cello".to_string(), "ensemble".to_string()),
                ("tune", "pad".to_string(), "pad".to_string()),
            ]
        );
        for wrong in [
            "sampled cello or sampled viola",
            "sampled cello or kazoo",
            // Only a sampled instrument needs a stand-in.
            "flute or reed",
        ] {
            let text = GENERATED.replace("loops 3", &format!("loops 3\ninstrument {wrong}"));
            let error = error(&text);
            assert!(
                error.message.contains("names the engine's own"),
                "{wrong}: {error}"
            );
        }

        // A drone holds its notes on one of the engine's own.
        let droned = GENERATED.replace("[drone]", "[drone]\ninstrument sampled cello");
        assert!(error(&droned).message.contains("cannot play a drone"));
        let sampled = Piece::parse(include_str!("../fixtures/pieces/strings.txt")).unwrap();
        assert!(matches!(
            sampled.score.unwrap().parts[0].instrument,
            Instrument::Sampled(_)
        ));
    }

    #[test]
    #[ignore = "requires the verified score pack"]
    fn catalog_chapel_and_cloister_keep_their_instrument_palettes() {
        let chapel = catalog_piece("chapel.txt").expect("Chapel");
        assert!(chapel
            .score
            .unwrap()
            .parts
            .iter()
            .all(|part| matches!(part.instrument, Instrument::Sampled(_))));
        let cloister = catalog_piece("cloister.txt").expect("Cloister");
        let used: Vec<_> = cloister
            .score
            .unwrap()
            .parts
            .iter()
            .map(|part| part.instrument)
            .collect();
        assert_eq!(
            used,
            [
                Instrument::Strings,
                Instrument::Reed,
                Instrument::Flute,
                Instrument::Glass,
                Instrument::Pluck
            ]
        );
    }

    #[test]
    fn the_shipped_style_reads_through_the_same_door_as_any_piece() {
        let piece = Piece::parse(include_str!("../styles/ambient.txt")).expect("the style");
        assert_eq!(piece.score, Some(Score::ambient()));
    }

    #[test]
    fn a_generated_piece_is_refused_with_what_to_change() {
        let without = |line: &str| GENERATED.replace(line, "");
        let with = |from: &str, to: &str| GENERATED.replace(from, to);
        for (text, said) in [
            (without("loops 3"), "how many loops"),
            (without("register c3 c6"), "where it plays"),
            (without("loop 22 41"), "how long its loops are"),
            (without("hold 2.5 6"), "how long its notes are held"),
            (without("spacing 0.5 1"), "how far apart"),
            // A loop shorter than its own music would start on top of itself.
            (with("loop 22 41", "loop 12 41"), "lengthen the loop"),
            (
                with("loop 22 41", "loop 41 22"),
                "the smaller number comes first",
            ),
            (
                with("register c3 c6", "register c3 g3"),
                "at least an octave",
            ),
            (with("notes colour", "notes blue"), "consonant"),
            (
                with("contour arpeggio", "contour zigzag"),
                "wander or arpeggio",
            ),
            (with("loops 3", "loops 40"), "between 1 and 32"),
            (
                with("loops 3", "loops 3\ninstrument kazoo"),
                "a part plays pad, flute, strings, reed, glass, pluck, keys, piano, ensemble, sequence, bass, lead",
            ),
            (with("[part tune]", "[part body]"), "two parts called"),
            (with("layer 7 4 0.07", "layer 7 4"), "three numbers"),
            (
                with("layer 7 4 0.07", "pitch 7"),
                "means nothing in a drone",
            ),
            (with("shyness 0.4", "tempo 90"), "means nothing in a part"),
        ] {
            let error = error(&text);
            assert!(error.message.contains(said), "{said}: {error}");
        }
        // A drone alone, and parts beside sections, are not pieces.
        let drone = error("format 1\n[drone]\nlayer 0 2 0.1");
        assert!(drone.message.contains("give it parts"), "{drone}");
        let mixed = error(&format!("{GENERATED}\n[intro]\nbars 1\nlead: a4:16"));
        assert!(mixed.message.contains("does not say its key"), "{mixed}");
    }

    fn catalog_piece(file: &str) -> Result<Piece, PieceError> {
        Piece::open(crate::catalog_root().join("pieces").join(file))
    }

    #[test]
    fn a_piece_takes_its_motifs_and_its_sounds_from_the_album_it_names() {
        const ALBUM: &str =
            "format 1\n# shared\n[motif call]\na4:8 d5:8 |\n[sound lead]\ncutoff 900\nglide 0.2";
        let read = |piece: &str, album: &str| {
            Piece::read(piece, false, &|name| match name {
                "shared.txt" => Ok(album.to_string()),
                other => Err(format!("no file called {other}")),
            })
        };
        let notes = |piece: &Piece| -> Vec<i32> {
            piece.sections[0].tracks[0].versions[0]
                .marks
                .iter()
                .filter_map(|mark| match mark.what {
                    What::Note { note, .. } => Some(note),
                    _ => None,
                })
                .collect()
        };
        // The album's motif is played, and moved, as if written here; its
        // sound is the piece's, and the piece may retouch it for itself.
        const PIECE: &str = "key d minor\nalbum shared.txt  # the album\n[sound lead]\ncutoff 1200\n[a]\nbars 2\nlead: call call up 1";
        let piece = read(PIECE, ALBUM).unwrap();
        assert_eq!(notes(&piece), [69, 74, 70, 76]);
        assert_eq!(piece.sounds.lead.cutoff, 1200.0);
        assert_eq!(piece.sounds.lead.glide, 0.2);
        // It is the same piece as one that wrote all of it out.
        let whole = "key d minor\n[motif call]\na4:8 d5:8 |\n[sound lead]\ncutoff 1200\nglide 0.2\n[a]\nbars 2\nlead: call call up 1";
        assert_eq!(piece, Piece::parse(whole).unwrap());
        // What goes wrong says where, in the album or in the piece.
        for (piece, album, line, said) in [
            (
                PIECE,
                "[motif call]\na4:8 h5:8 |",
                2,
                "in the album « shared.txt », line 2",
            ),
            (PIECE, "tempo 90", 2, "« tempo » belongs in a piece"),
            (PIECE, "[intro]\nbars 2", 2, "[intro] belongs in a piece"),
            (PIECE, "album other.txt", 2, "belongs in a piece"),
            (
                &PIECE.replace("shared", "lost"),
                ALBUM,
                2,
                "no file called lost.txt",
            ),
            (
                &PIECE.replace("[sound lead]", "[motif call]\na4:16 |\n[sound lead]"),
                ALBUM,
                3,
                "two motifs called « call »",
            ),
            (
                &PIECE.replace("[sound", "album shared.txt\n[sound"),
                ALBUM,
                3,
                "one album",
            ),
        ] {
            let error = read(piece, album).unwrap_err();
            assert!(error.message.contains(said), "{said}: {error}");
            assert_eq!(error.line, line, "{said}: {error}");
        }
        // An album declares a line for its pieces, which a backing of
        // the album may write, and a piece retouches it in a block of
        // the same name: what it does not mention stays as the album
        // set it.
        const CAST: &str = "[line hook]\nlike sequence\ncutoff 900\npan 0.4\n\
            [backing riff]\nbars 1\nhook: a3:8 e4:8";
        const PLAYS: &str = "album shared.txt\n[line hook]\ncutoff 1200\n\
            [a]\nbars 1\nhook: as riff";
        let piece = read(PLAYS, CAST).unwrap();
        let hook = piece.sounds.line("hook").expect("the album's line");
        assert_eq!(piece.sounds.like(hook), Like::Sequence);
        let patch = piece.sounds.patch(hook);
        assert_eq!((patch.cutoff, patch.pan), (1200.0, 0.4));
        // It is the same piece as one that wrote all of it out.
        let whole = "[line hook]\nlike sequence\ncutoff 900\npan 0.4\ncutoff 1200\n\
            [backing riff]\nbars 1\nhook: a3:8 e4:8\n[a]\nbars 1\nhook: as riff";
        assert_eq!(piece, Piece::parse(whole).unwrap());
        for (piece, album, line, said) in [
            (
                PLAYS.replace("cutoff 1200", "like lead"),
                CAST,
                3,
                "the album says what « hook » is like",
            ),
            (
                PLAYS.replace("[a]", "[line hook]\npan 0\n[line other]\n[line other]\n[a]"),
                CAST,
                7,
                "two lines called « other »",
            ),
            (
                PLAYS.to_string(),
                "[line hook]\n[line hook]",
                1,
                "in the album « shared.txt », line 2: there are two lines called « hook »",
            ),
        ] {
            let error = read(&piece, album).unwrap_err();
            assert!(error.message.contains(said), "{said}: {error}");
            assert_eq!(error.line, line, "{said}: {error}");
        }
        // A text alone has no file beside it to look in.
        let alone = Piece::parse(PIECE).unwrap_err();
        assert!(
            alone.message.contains("open the piece from its file"),
            "{alone}"
        );
        // From a file, the album is looked for beside the piece.
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/pieces/morning.txt");
        assert_eq!(Piece::open(path).unwrap().title(), "Morning window");
        let files = Piece::sources(path);
        assert_eq!(files.len(), 2);
        assert!(
            files[1].ends_with("fixtures/pieces/shared.txt"),
            "{files:?}"
        );
    }

    #[test]
    #[ignore = "requires the verified score pack"]
    fn catalog_the_third_part_of_nebula_plays_the_album_theme_in_the_major() {
        let piece = catalog_piece("nebula-3.txt").expect("Nebula III");
        let lead = |section: &str| -> Vec<i32> {
            let section = piece
                .sections
                .iter()
                .find(|other| other.name == section)
                .expect("the section");
            section
                .tracks
                .iter()
                .flat_map(|track| &track.versions[0].marks)
                .filter_map(|mark| match mark.what {
                    What::Note { note, .. } if note >= 69 => Some(note),
                    _ => None,
                })
                .collect()
        };
        // The theme is written A D F E D, in D minor. A third higher in
        // F major it is C F A G F: the same degrees of a major key.
        let clearing = lead("clearing");
        assert!(
            clearing
                .windows(5)
                .any(|notes| notes == [72, 77, 81, 79, 77]),
            "{clearing:?}"
        );
        // The memory plays it where the first part wrote it, and closes
        // on the C sharp of A major, which the key does not hold.
        let memory = lead("memory");
        assert!(
            memory.windows(5).any(|notes| notes == [69, 74, 77, 76, 74]),
            "{memory:?}"
        );
        assert!(memory.contains(&73), "{memory:?}");
    }

    #[test]
    #[ignore = "requires the verified score pack"]
    fn catalog_the_second_part_of_nebula_plays_the_two_ideas_chosen_by_ear() {
        let piece = catalog_piece("nebula-2.txt").expect("Nebula II");
        let section = piece
            .sections
            .iter()
            .find(|section| section.name == "second")
            .expect("the section");
        // The lead is the highest track of notes: everything from A4 up.
        let lead: Vec<i32> = section
            .tracks
            .iter()
            .flat_map(|track| &track.versions[0].marks)
            .filter_map(|mark| match mark.what {
                What::Note { note, .. } if note >= 67 => Some(note),
                _ => None,
            })
            .collect();
        // The second theme as it was heard and kept, then the question,
        // whose last phrase is the third a degree higher and stops on
        // the leading note.
        let descent = [
            86, 84, 82, 81, 82, 81, 79, 77, 79, 77, 76, 74, 82, 81, 79, 76, 73,
        ];
        let question = [
            74, 86, 84, 81, 82, 81, 77, 74, 82, 81, 77, 79, 77, 74, 67, 79, 77, 74, 76, 74, 70, 69,
            81, 79, 76, 77, 76, 73,
        ];
        let heard = |notes: &[i32]| lead.windows(notes.len()).any(|window| window == notes);
        assert!(heard(&descent), "{lead:?}");
        assert!(heard(&question), "{lead:?}");
        // The climb goes up a step each phrase, to a top it reaches on
        // the last chord; and the first theme is nowhere in this part,
        // so that it is missed before it comes back.
        let whole: Vec<i32> = piece
            .sections
            .iter()
            .flat_map(|section| &section.tracks)
            .flat_map(|track| &track.versions[0].marks)
            .filter_map(|mark| match mark.what {
                What::Note {
                    layer: Layer::Lead,
                    note,
                    ..
                } => Some(note),
                _ => None,
            })
            .collect();
        let has = |notes: &[i32]| whole.windows(notes.len()).any(|window| window == notes);
        assert!(has(&[
            74, 76, 77, 81, 76, 77, 79, 84, 77, 79, 81, 86, 88, 86, 85, 81
        ]));
        assert!(!has(&[69, 74, 77, 76, 74]), "the first theme: {whole:?}");
    }

    #[test]
    #[ignore = "requires the verified score pack"]
    fn catalog_the_fourth_part_of_nebula_plays_the_dance_and_the_theme_at_twice_its_speed() {
        let piece = catalog_piece("nebula-4.txt").expect("Nebula IV");
        // The lead of a section: its notes from A4 up, with their lengths.
        let lead = |name: &str| -> Vec<(i32, usize)> {
            let section = piece
                .sections
                .iter()
                .find(|section| section.name == name)
                .expect("the section");
            section
                .tracks
                .iter()
                .flat_map(|track| &track.versions[0].marks)
                .filter_map(|mark| match mark.what {
                    What::Note { note, .. } if note >= 69 => Some((note, mark.steps)),
                    _ => None,
                })
                .collect()
        };
        // The dance as it was heard: threes against a bar of four.
        let dance = lead("dance");
        let first = [
            (74, 3),
            (77, 3),
            (81, 2),
            (79, 3),
            (76, 3),
            (77, 6),
            (74, 2),
            (69, 8),
        ];
        assert!(
            dance.windows(first.len()).any(|notes| notes == first),
            "{dance:?}"
        );
        // The first theme, every length halved.
        let turn = lead("turn");
        let theme = [(69, 3), (74, 1), (77, 2), (76, 2), (74, 6)];
        assert!(
            turn.windows(theme.len()).any(|notes| notes == theme),
            "{turn:?}"
        );
    }

    #[test]
    #[ignore = "requires the verified score pack"]
    fn catalog_the_sixth_part_of_nebula_plays_two_melodies_of_its_own_with_no_slide() {
        let piece = catalog_piece("nebula-6.txt").expect("Nebula VI");
        // The lead of a section: its notes, and whether each is slid
        // into.
        let lead = |name: &str| -> Vec<(i32, bool)> {
            let section = piece
                .sections
                .iter()
                .find(|section| section.name == name)
                .expect("the section");
            section
                .tracks
                .iter()
                .flat_map(|track| &track.versions[0].marks)
                .filter_map(|mark| match mark.what {
                    What::Note {
                        layer: Layer::Lead,
                        note,
                        slide,
                        ..
                    } => Some((note, slide)),
                    _ => None,
                })
                .collect()
        };
        let notes = |lead: &[(i32, bool)]| lead.iter().map(|note| note.0).collect::<Vec<_>>();
        let slides = |lead: &[(i32, bool)]| lead.iter().filter(|note| note.1).count();
        // The cradle song, in A minor, as it was chosen.
        let cradle = lead("cradle");
        assert_eq!(
            notes(&cradle),
            [
                76, 72, 76, 81, 79, 76, 77, 72, 77, 81, 79, 72, 76, 79, 84, 83, 81, 79, 74, 79, 83,
                81, 79
            ]
        );
        // The arrival, in D Lydian: its G sharp is not of the piece's
        // key, and is kept.
        let arrival = lead("arrival");
        assert_eq!(notes(&arrival)[..6], [78, 78, 81, 80, 78, 76]);
        // Asked for by ear, twice: these two melodies are not slid into
        // at all, where the album's other themes slide into their long
        // notes.
        assert_eq!((slides(&cradle), slides(&arrival)), (0, 0));
        // And the rhythm comes in by steps, not at once: a hat, then a
        // bass drum, and the snare only for the second time round.
        let grids = |name: &str| -> usize {
            let section = piece.sections.iter().find(|section| section.name == name);
            section.expect("the section").tracks.len()
        };
        assert!(grids("waking") < grids("arrival") && grids("arrival") < grids("joy"));
    }

    #[test]
    #[ignore = "requires the verified score pack"]
    fn catalog_the_finale_of_nebula_brings_back_every_melody_and_the_first_theme_last() {
        let piece = catalog_piece("nebula-8.txt").expect("the finale");
        let lead = |name: &str| -> Vec<i32> {
            let section = piece
                .sections
                .iter()
                .find(|section| section.name == name)
                .expect("the section");
            section
                .tracks
                .iter()
                .flat_map(|track| &track.versions[0].marks)
                .filter_map(|mark| match mark.what {
                    What::Note {
                        layer: Layer::Lead,
                        note,
                        ..
                    } => Some(note),
                    _ => None,
                })
                .collect()
        };
        let starts = |name: &str, notes: &[i32]| {
            let lead = lead(name);
            assert!(
                lead.windows(notes.len()).any(|window| window == notes),
                "{name}: {lead:?}"
            );
        };
        // The question, the second theme and the dance, as they were.
        starts("rise", &[74, 86, 84, 81]);
        starts("run", &[86, 84, 82, 81]);
        starts("run", &[74, 77, 81, 79, 76]);
        // The cradle song was in A minor: a fourth higher it is in D
        // minor, its F become B flat with no note rewritten.
        starts("cradle", &[81, 77, 81, 86, 84, 81, 82, 77, 82, 86]);
        // The first theme is kept for the end: it is in none of the
        // sections before the chase.
        let theme = [69, 74, 77, 76, 74];
        for early in ["rise", "run", "cradle"] {
            let lead = lead(early);
            assert!(!lead.windows(5).any(|window| window == theme), "{early}");
        }
        starts("return", &theme);
    }

    #[test]
    #[ignore = "requires the verified score pack"]
    fn catalog_every_shipped_piece_is_accepted_and_names_its_format() {
        let shipped = [
            ("Nebula", 5, "nebula-1.txt"),
            ("Lantern", 3, "lantern.txt"),
            ("Tide", 3, "tide.txt"),
            ("Shore", 4, "shore.txt"),
            ("Attic", 4, "attic.txt"),
            ("Nebula II", 4, "nebula-2.txt"),
            ("Nebula III", 3, "nebula-3.txt"),
            ("Nebula IV", 5, "nebula-4.txt"),
            ("Nebula V", 4, "nebula-5.txt"),
            ("Nebula VI", 7, "nebula-6.txt"),
            ("Nebula VII", 4, "nebula-7.txt"),
            ("Nebula VIII", 7, "nebula-8.txt"),
            ("Nebula, the run", 4, "nebula-run.txt"),
            ("Mirage", 9, "mirage.txt"),
            ("Shapes", 4, "shapes.txt"),
            ("Swell", 3, "swell.txt"),
            ("Drift", 3, "drift.txt"),
            ("Halo", 2, "halo.txt"),
            ("Braid", 2, "braid.txt"),
            ("Distance", 3, "distance.txt"),
            ("Solstice", 12, "solstice-1.txt"),
            ("Solstice, part two: the lion", 11, "solstice-2.txt"),
            ("Solstice, finale", 5, "solstice-3.txt"),
            ("Blazing Rides I: the oath", 6, "blazing-rides-1.txt"),
            ("Blazing Rides II: the riders", 5, "blazing-rides-2.txt"),
            ("Blazing Rides III: the return", 5, "blazing-rides-3.txt"),
            ("Blazing Rides IV: the ascent", 7, "blazing-rides-4.txt"),
            ("Foundry", 8, "foundry.txt"),
        ];
        for (title, sections, file) in shipped {
            let text =
                std::fs::read_to_string(crate::catalog_root().join("pieces").join(file)).unwrap();
            assert!(
                text.lines()
                    .any(|line| line.trim() == format!("format {FORMAT}")),
                "{title} does not name its format"
            );
            let piece = catalog_piece(file).unwrap_or_else(|error| panic!("{title}: {error}"));
            assert_eq!(piece.title(), title);
            assert_eq!(piece.sections().len(), sections);
        }
    }

    #[test]
    fn the_reference_gives_the_settings_and_defaults_the_code_has() {
        let defaults = Sounds::default();
        for document in [
            include_str!("../docs/notation.md"),
            include_str!("../docs/notation.fr.md"),
        ] {
            // Each row of the synthesisers' table: range, then the three
            // defaults.
            let rows = [
                (
                    "cutoff",
                    defaults.sequence.cutoff,
                    defaults.bass.cutoff,
                    defaults.lead.cutoff,
                ),
                (
                    "opening",
                    defaults.sequence.opening,
                    defaults.bass.opening,
                    defaults.lead.opening,
                ),
                (
                    "closing",
                    defaults.sequence.closing,
                    defaults.bass.closing,
                    defaults.lead.closing,
                ),
                (
                    "rising",
                    defaults.sequence.rising,
                    defaults.bass.rising,
                    defaults.lead.rising,
                ),
                (
                    "track",
                    defaults.sequence.track,
                    defaults.bass.track,
                    defaults.lead.track,
                ),
                (
                    "resonance",
                    defaults.sequence.resonance,
                    defaults.bass.resonance,
                    defaults.lead.resonance,
                ),
                (
                    "attack",
                    defaults.sequence.attack,
                    defaults.bass.attack,
                    defaults.lead.attack,
                ),
                (
                    "release",
                    defaults.sequence.release,
                    defaults.bass.release,
                    defaults.lead.release,
                ),
                (
                    "bend",
                    defaults.sequence.bend,
                    defaults.bass.bend,
                    defaults.lead.bend,
                ),
                (
                    "glide",
                    defaults.sequence.glide,
                    defaults.bass.glide,
                    defaults.lead.glide,
                ),
                (
                    "vibrato",
                    defaults.sequence.vibrato,
                    defaults.bass.vibrato,
                    defaults.lead.vibrato,
                ),
                (
                    "vibrato_rate",
                    defaults.sequence.vibrato_rate,
                    defaults.bass.vibrato_rate,
                    defaults.lead.vibrato_rate,
                ),
                (
                    "vibrato_delay",
                    defaults.sequence.vibrato_delay,
                    defaults.bass.vibrato_delay,
                    defaults.lead.vibrato_delay,
                ),
                (
                    "drift",
                    defaults.sequence.drift,
                    defaults.bass.drift,
                    defaults.lead.drift,
                ),
                (
                    "swell",
                    defaults.sequence.swell,
                    defaults.bass.swell,
                    defaults.lead.swell,
                ),
                (
                    "decay",
                    defaults.sequence.decay,
                    defaults.bass.decay,
                    defaults.lead.decay,
                ),
                (
                    "sustain",
                    defaults.sequence.sustain,
                    defaults.bass.sustain,
                    defaults.lead.sustain,
                ),
                (
                    "pump",
                    defaults.sequence.pump,
                    defaults.bass.pump,
                    defaults.lead.pump,
                ),
                (
                    "detune",
                    defaults.sequence.detune,
                    defaults.bass.detune,
                    defaults.lead.detune,
                ),
                (
                    "width",
                    defaults.sequence.width,
                    defaults.bass.width,
                    defaults.lead.width,
                ),
                (
                    "pwm",
                    defaults.sequence.pwm,
                    defaults.bass.pwm,
                    defaults.lead.pwm,
                ),
                (
                    "interval",
                    defaults.sequence.interval,
                    defaults.bass.interval,
                    defaults.lead.interval,
                ),
                (
                    "noise",
                    defaults.sequence.noise,
                    defaults.bass.noise,
                    defaults.lead.noise,
                ),
                (
                    "rate",
                    defaults.sequence.rate,
                    defaults.bass.rate,
                    defaults.lead.rate,
                ),
                (
                    "turn",
                    defaults.sequence.turn,
                    defaults.bass.turn,
                    defaults.lead.turn,
                ),
                (
                    "depth",
                    defaults.sequence.depth,
                    defaults.bass.depth,
                    defaults.lead.depth,
                ),
                (
                    "drive",
                    defaults.sequence.drive,
                    defaults.bass.drive,
                    defaults.lead.drive,
                ),
                (
                    "crush",
                    defaults.sequence.crush,
                    defaults.bass.crush,
                    defaults.lead.crush,
                ),
                (
                    "downsample",
                    defaults.sequence.downsample,
                    defaults.bass.downsample,
                    defaults.lead.downsample,
                ),
                (
                    "chorus",
                    defaults.sequence.chorus,
                    defaults.bass.chorus,
                    defaults.lead.chorus,
                ),
                (
                    "echo",
                    defaults.sequence.echo,
                    defaults.bass.echo,
                    defaults.lead.echo,
                ),
                (
                    "reverb",
                    defaults.sequence.reverb,
                    defaults.bass.reverb,
                    defaults.lead.reverb,
                ),
                (
                    "delay",
                    defaults.sequence.delay,
                    defaults.bass.delay,
                    defaults.lead.delay,
                ),
                (
                    "chorus_rate",
                    defaults.sequence.chorus_rate,
                    defaults.bass.chorus_rate,
                    defaults.lead.chorus_rate,
                ),
                (
                    "chorus_depth",
                    defaults.sequence.chorus_depth,
                    defaults.bass.chorus_depth,
                    defaults.lead.chorus_depth,
                ),
                (
                    "sub",
                    defaults.sequence.sub,
                    defaults.bass.sub,
                    defaults.lead.sub,
                ),
                (
                    "level",
                    defaults.sequence.level,
                    defaults.bass.level,
                    defaults.lead.level,
                ),
            ];
            for (name, sequence, bass, lead) in rows {
                let row = document
                    .lines()
                    .find(|line| line.starts_with(&format!("| `{name}` |")))
                    .unwrap_or_else(|| panic!("no row for {name}"));
                let cells: Vec<&str> = row.split('|').map(str::trim).collect();
                let (low, high) = sound_range(name);
                let range = cells[3].replace(" to ", " ").replace(" à ", " ");
                let bounds: Vec<f32> = range.split(' ').map(|n| n.parse().unwrap()).collect();
                assert_eq!(bounds, [low, high], "{name}: range");
                let written: Vec<f32> = cells[4..7].iter().map(|n| n.parse().unwrap()).collect();
                assert_eq!(written, [sequence, bass, lead], "{name}: defaults");
            }
            for (name, value) in [("tone", defaults.strings_tone), ("phaser", defaults.phaser)] {
                let row = document
                    .lines()
                    .find(|line| line.starts_with(&format!("| `{name}` |")))
                    .unwrap_or_else(|| panic!("no row for {name}"));
                let cells: Vec<&str> = row.split('|').map(str::trim).collect();
                assert_eq!(cells[4].parse::<f32>().unwrap(), value, "{name}: default");
            }
        }
    }

    #[test]
    fn an_arp_is_read_with_its_motif_its_chords_and_its_settings() {
        let piece = Piece::parse(
            "[a]
             bars 4
             strings: [a2 e3 a3 c4]:32 [f2 c3 f3 a3]:32
             arp: 1! 3 5:2 ~4? - 2
             arp.octave 1
             arp.vary 0.25

             [b]
             bars 2
             strings: [c3 g3 e4]:32
             chords: [c3 e3 g3 b3]:32
             arp: 1 2 3 4",
        )
        .unwrap();
        let first = piece.sections[0].arp.as_ref().unwrap();
        assert_eq!((first.octave, first.vary), (1, 0.25));
        assert_eq!(first.motif.versions[0].length, 7);
        let ranks: Vec<(usize, usize, bool)> = first.motif.versions[0]
            .marks
            .iter()
            .map(|mark| match mark.what {
                What::Rank { rank, slide } => (mark.at, rank, slide),
                _ => panic!("a motif holds ranks"),
            })
            .collect();
        // Written from 1, kept from 0; the rest leaves no mark.
        assert_eq!(
            ranks,
            [
                (0, 0, false),
                (1, 2, false),
                (2, 4, false),
                (4, 3, true),
                (6, 1, false)
            ]
        );
        // With no chords track, the arp reads the strings', which are
        // still played.
        assert_eq!(first.harmony, piece.sections[0].tracks[0].versions[0]);
        assert_eq!(piece.sections[0].tracks.len(), 1);

        // With one, it reads that instead, and nothing plays it.
        let second = &piece.sections[1];
        let arp = second.arp.as_ref().unwrap();
        assert_eq!(second.tracks.len(), 1);
        assert_ne!(arp.harmony, second.tracks[0].versions[0]);
        assert!(matches!(
            arp.harmony.marks[0].what,
            What::Chord { count: 4, .. }
        ));
    }

    #[test]
    fn the_play_line_sets_the_order_with_repeats_and_choices() {
        let piece = Piece::parse(
            "play intro, a*2 b|c a
             loop b
             [a]
             bars 1
             [b]
             bars 1
             [c]
             bars 1
             [intro]
             bars 1",
        )
        .unwrap();
        // Sections are numbered as written: a 0, b 1, c 2, intro 3.
        let order: Vec<&[usize]> = piece.order.iter().map(|slot| &slot.choices[..]).collect();
        assert_eq!(order, [&[3][..], &[0], &[0], &[1, 2], &[0]]);
        // The loop goes back to the first place that may play b.
        assert_eq!(piece.loop_from, 3);

        // Without a play line: each section once, as written.
        let plain = Piece::parse("loop b\n[a]\nbars 1\n[b]\nbars 1").unwrap();
        let order: Vec<&[usize]> = plain.order.iter().map(|slot| &slot.choices[..]).collect();
        assert_eq!(order, [&[0][..], &[1]]);
        assert_eq!(plain.loop_from, 1);
    }

    #[test]
    fn a_piece_says_that_it_ends_after_its_last_section() {
        let piece = |top: &str| Piece::parse(&format!("{top}\n[a]\nbars 1\n[b]\nbars 1"));
        assert!(piece("repeat no").unwrap().ends());
        // What a piece does unless told, and may say.
        assert!(!piece("repeat yes").unwrap().ends());
        assert!(!piece("").unwrap().ends());

        for (text, said) in [
            (piece("repeat never").err(), "write « repeat no »"),
            // One that ends does not come back to a section.
            (
                piece("repeat no\nloop b").err(),
                "keep one of the two lines",
            ),
            // And loops alone have no last section to end after.
            (
                Piece::parse("repeat no\n[part body]\nloops 2").err(),
                "this one has none",
            ),
        ] {
            let error = text.expect("refused").to_string();
            assert!(error.contains(said), "{error}");
        }
    }

    #[test]
    fn an_or_line_gives_another_version_of_the_track_above_it() {
        let piece = Piece::parse(
            "[a]
             bars 2
             lead: a4:16 |
             lead: c5:16 |
             or: e5:8 -:8 |
             or: -:16
             kick: x...x...x...x...
             or: x.......x.......
             strings: [c3 g3]:32",
        )
        .unwrap();
        let [lead, kick, strings] = &piece.sections[0].tracks[..] else {
            panic!("three tracks expected");
        };
        // The two lead lines are one version; each or: is another.
        let lengths: Vec<usize> = lead.versions.iter().map(|version| version.length).collect();
        assert_eq!(lengths, [32, 16, 16]);
        // A version may be a silence: the track then sits a pass out.
        assert!(lead.versions[2].marks.is_empty());
        assert_eq!(kick.versions.len(), 2);
        assert_eq!(kick.versions[1].marks.len(), 2);
        assert_eq!(strings.versions.len(), 1);
    }

    #[test]
    fn a_line_names_the_instrument_that_plays_it() {
        use crate::modal::Struck;
        const LINE: &str = "[a]\nbars 1\nlead: a4:16\nlead2: c5:16\nbass: a1:16";
        let sounds = |blocks: &str| {
            Piece::parse(&format!("{blocks}\n{LINE}"))
                .unwrap_or_else(|error| panic!("{blocks}: {error}"))
                .sounds
        };
        // Left alone, every line is its synthesiser.
        let plain = sounds("");
        for layer in Layer::ALL {
            assert_eq!(plain.patch(layer).played, None, "{}", layer.name());
        }
        // A sampled instrument, with or without the one that stands in.
        let cello = sounds("[sound lead]\ninstrument sampled cello");
        let played = cello.lead.played.expect("the lead names an instrument");
        assert_eq!(played.instrument, Instrument::Sampled(42));
        assert_eq!(played.stand_in, None);
        let stood = sounds("[sound bass]\ninstrument sampled 43 or bowl");
        let played = stood.bass.played.expect("the bass names an instrument");
        assert_eq!(played.instrument, Instrument::Sampled(43));
        assert_eq!(played.stand_in, Some(Instrument::Struck(Struck::ALL[3])));
        // One of the engine's own that is a player of its own.
        for own in [
            "marimba",
            "vibes",
            "kalimba",
            "bowl",
            "tom",
            "tom-taut",
            "tom-deep",
            "snare",
            "snare-deep",
            "cymbal",
            "cymbal-wash",
            "hat",
            "keys",
            "piano",
            "ensemble",
        ] {
            let named = sounds(&format!("[sound sequence]\ninstrument {own}"));
            assert_eq!(
                named.sequence.played.map(|played| played.instrument),
                Instrument::named(own),
                "{own}"
            );
        }
        // A recording from outside, by a word of the piece's own: its
        // file is not written here, and nothing stands in for it.
        let recorded = sounds("[sound sequence2]\ninstrument recording amen-1");
        let played = recorded
            .sequence2
            .played
            .expect("the line names a recording");
        assert!(matches!(played.instrument, Instrument::Recording(_)));
        assert_eq!(played.instrument.name(), "recording amen-1");
        assert_eq!(played.stand_in, None);
        assert_eq!(recorded.sequence.played, None);
        // The bank's piano, and the engine's own where there is none.
        let piano = sounds("[sound lead]\ninstrument sampled piano or piano");
        let played = piano.lead.played.expect("the lead names an instrument");
        assert_eq!(played.instrument, Instrument::Sampled(0));
        assert_eq!(played.stand_in, Some(Instrument::Piano));
        // The second lead is the first again, instrument included, and
        // takes its own synthesiser back if it says so.
        assert_eq!(cello.lead2.played, cello.lead.played);
        let back =
            sounds("[sound lead]\ninstrument sampled cello\n[sound lead2]\ninstrument synthesiser");
        assert!(back.lead.played.is_some());
        assert_eq!(back.lead2.played, None);
        // Nothing else of the block is lost for it: the synthesiser is
        // what plays where the instrument cannot.
        let set = sounds("[sound lead]\ncutoff 2222\ninstrument sampled cello\nlevel 0.5");
        assert_eq!((set.lead.cutoff, set.lead.level), (2222.0, 0.5));
    }

    #[test]
    fn a_line_writes_chords_for_an_instrument_that_plays_everywhere() {
        let read =
            |blocks: &str, lines: &str| Piece::parse(&format!("{blocks}\n[a]\nbars 1\n{lines}"));
        // A chord is its notes on one step, each a note of the line, at
        // the strength written after it.
        let piece = read(
            "[sound lead]\ninstrument sampled piano or piano",
            "lead: [a4 c5 e5]:8? g4:8",
        )
        .unwrap();
        let marks: Vec<(usize, usize, i32, f32)> = piece.sections[0].tracks[0].versions[0]
            .marks
            .iter()
            .map(|mark| match mark.what {
                What::Note { note, layer, .. } => {
                    assert_eq!(layer, Layer::Lead);
                    (mark.at, mark.steps, note, mark.velocity)
                }
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(
            marks,
            [
                (0, 8, 69, SOFT),
                (0, 8, 72, SOFT),
                (0, 8, 76, SOFT),
                (8, 8, 67, NORMAL)
            ]
        );
        // Any instrument a line may be given will do, and the second
        // lead is the first again, instrument included.
        for blocks in [
            "[sound lead]\ninstrument piano",
            "[sound lead]\ninstrument keys",
            "[sound lead]\ninstrument vibes",
            "[sound lead]\ninstrument sampled harp or kalimba",
        ] {
            read(blocks, "lead: [a4 c5]:16\nlead2: [e4 g4]:16")
                .unwrap_or_else(|error| panic!("{blocks}: {error}"));
        }
        // A chord of one note is a note, which a synthesiser plays.
        read("", "lead: [a4]:16").unwrap();
        // A line of the piece's own holds a few notes on its
        // synthesiser: a sampled instrument falls back on it, chord and
        // all, and needs to name nothing to stand in.
        read(
            "[line wall]\ninstrument sampled harp",
            "wall: [a4 c5 e5]:16",
        )
        .unwrap();
        // Refused, on the line that writes the chord, with what to write.
        for (blocks, lines, line, said) in [
            // A synthesiser plays one note at a time.
            ("", "lead: [a4 c5]:16", 4, "by its synthesiser"),
            (
                "[sound lead]\ninstrument piano\n[sound lead2]\ninstrument synthesiser",
                "lead: a4:16\nlead2: [e4 g4]:16",
                8,
                "the lead2 is played by its synthesiser",
            ),
            // So does what a sampled instrument falls on without a bank.
            (
                "[sound bass]\ninstrument sampled piano",
                "lead: a4:16\nbass: [a2 e3]:16",
                6,
                "names nothing to stand in for it",
            ),
            // What a chord may hold.
            (
                "[sound lead]\ninstrument piano",
                "lead: [a4 a4]:16",
                5,
                "written twice",
            ),
            (
                "[sound lead]\ninstrument piano",
                "lead: [c4 d4 e4 f4 g4 a4 b4]:16",
                5,
                "6 notes at most",
            ),
            (
                "[sound lead]\ninstrument piano",
                "lead: ~[a4 c5]:16",
                5,
                "before a chord",
            ),
        ] {
            let error = read(blocks, lines).expect_err(lines);
            assert_eq!(error.line, line, "{lines}: {error}");
            assert!(error.message.contains(said), "{said}: {error}");
        }
        // The refusal says what to write instead.
        let error = read("", "lead: [a4 c5]:16").unwrap_err();
        assert!(
            error.message.contains("instrument sampled piano or piano"),
            "{error}"
        );
    }

    #[test]
    fn the_pedal_is_a_track_of_spans_kept_apart_from_those_that_are_played() {
        const PIANO: &str = "tempo 120\n[sound lead]\ninstrument piano";
        let read = |section: &str| Piece::parse(&format!("{PIANO}\n{section}"));
        let spans = |piece: &Piece, section: usize| -> Vec<(usize, usize)> {
            let pedal = piece.sections[section].pedal.as_ref().expect("a pedal");
            pedal
                .marks
                .iter()
                .map(|mark| {
                    assert_eq!(mark.what, What::Pedal);
                    (mark.at, mark.steps)
                })
                .collect()
        };
        // Down for a span, up for a rest, and checked by the bar lines.
        let piece = read("[a]\nbars 2\nlead: a4:32\npedal: ped:8 ped:8 | ped:12 -:4 |").unwrap();
        assert_eq!(spans(&piece, 0), [(0, 8), (8, 8), (16, 12)]);
        assert_eq!(piece.sections[0].pedal.as_ref().unwrap().length, 32);
        // It is no track to be played: the section holds its lead only.
        assert_eq!(piece.sections[0].tracks.len(), 1);
        // A span may be a part of a step, and the section is then
        // counted as finely.
        let fine = read("[a]\nbars 1\nlead: a4:16\npedal: ped:4/3 ped:4/3 ped:4/3 -:12").unwrap();
        assert_eq!(fine.sections[0].fine, 3);
        assert_eq!(spans(&fine, 0), [(0, 4), (4, 4), (8, 4)]);
        // It is taken with a section, left out of one, and taken alone.
        let taken = read(
            "[a]\nbars 1\nlead: a4:16\npedal: ped:16\n\
             [b]\nlike a\n[c]\nlike a without pedal\n[d]\nbars 1\nlead: c5:16\npedal: as a",
        )
        .unwrap();
        assert_eq!(spans(&taken, 1), [(0, 16)]);
        assert!(taken.sections[2].pedal.is_none());
        assert_eq!(spans(&taken, 3), [(0, 16)]);
        // Refused, with what to write.
        for (section, said) in [
            (
                "[a]\nbars 1\nlead: a4:16\npedal: a4:16",
                "has no place on the pedal",
            ),
            ("[a]\nbars 1\nlead: a4:16\npedal: ped:16!", "at no strength"),
            (
                "[a]\nbars 1\nlead: a4:16\npedal: ped:12 |",
                "has 12 steps, not 16",
            ),
            (
                "[a]\nbars 1\nlead: a4:16\npedal: ped:16\nor: ped:8 -:8",
                "one version only",
            ),
            ("[a]\nbars 1\nlead: a4:16\npedal: ped:32", "32 steps long"),
        ] {
            let error = read(section).expect_err(section);
            assert!(error.message.contains(said), "{said}: {error}");
        }
        // It is down or up on the step it is written on: no hand drags it.
        let error = Piece::parse("late pedal 0.1\n[a]\nbars 1\nlead: a4:16").unwrap_err();
        assert!(
            error.message.contains("not a track that can be late"),
            "{error}"
        );
    }

    #[test]
    fn an_instrument_a_line_cannot_take_is_refused_with_what_to_write() {
        for (block, said) in [
            // What a loop makes for itself is not a player of its own.
            ("[sound lead]\ninstrument flute", "cannot play the lead"),
            ("[sound lead]\ninstrument strings", "cannot play the lead"),
            // A line that named a synthesiser would name what it is.
            ("[sound bass]\ninstrument lead", "cannot play the bass"),
            ("[sound lead]\ninstrument sampled kazoo", "sampled cello"),
            (
                "[sound lead]\ninstrument kazoo",
                "« synthesiser » to keep its own",
            ),
            // Only a line of single notes is given one.
            (
                "[sound pad]\ninstrument vibes",
                "only a line of single notes",
            ),
            (
                "[sound strings]\ninstrument flute",
                "cannot play the strings",
            ),
            (
                "[sound drums]\ninstrument marimba",
                "only a line of single notes",
            ),
            // A recording is called by one plain word, and has no
            // stand-in.
            (
                "[sound lead]\ninstrument recording",
                "cannot name a recording",
            ),
            (
                "[sound lead]\ninstrument recording two words",
                "as in « recording break »",
            ),
            (
                "[sound lead]\ninstrument recording été",
                "letters without accents",
            ),
            (
                "[sound lead]\ninstrument recording break or vibes",
                "nothing stands in for it",
            ),
            (
                "[sound lead]\ninstrument recordings",
                "« recording » and the name of a recording",
            ),
            (
                "[sound pad]\ninstrument recording break",
                "only a line of single notes",
            ),
            // « or » follows a sampled instrument, and names a player.
            (
                "[sound lead]\ninstrument vibes or bowl",
                "after a sampled instrument",
            ),
            (
                "[sound lead]\ninstrument sampled cello or flute",
                "after a sampled instrument",
            ),
            (
                "[sound lead]\ninstrument sampled cello or sampled viola",
                "after a sampled instrument",
            ),
        ] {
            let error = Piece::parse(&format!("{block}\n[a]\nbars 1\nlead: a4:16")).unwrap_err();
            assert!(error.message.contains(said), "{block}: {error}");
            assert_eq!(error.line, 2, "{block}");
        }
    }

    #[test]
    fn a_section_writes_what_is_said_again_as_spans() {
        let section = |lines: &str| {
            Piece::parse(&format!("[a]\nbars 1\nlead: a4:16\n{lines}"))
                .map(|piece| piece.sections[0].clone())
        };
        let said = section("again: -:8 x:4 x:2 x:2").expect("an again track");
        // The first of a run, and those that follow it without a gap.
        assert_eq!(said.again_at(8), Some((4, true)));
        assert_eq!(said.again_at(12), Some((2, false)));
        assert_eq!(said.again_at(14), Some((2, false)));
        assert_eq!(said.again_at(0), None);
        assert_eq!(said.again_at(9), None);
        // It is no track to be played, and a section without one says
        // nothing again.
        assert_eq!(said.tracks.len(), 1);
        assert_eq!(section("").expect("a section").again_at(8), None);
        // Two runs apart are each a first.
        let apart = section("again: -:4 x:2 -:6 x:2 -:2").expect("two runs");
        assert_eq!(apart.again_at(4), Some((2, true)));
        assert_eq!(apart.again_at(12), Some((2, true)));
        // What has no place on it is refused with what to write.
        for (lines, said) in [
            ("again: -:8 a4:8", "has no place on the again track"),
            ("again: -:8 x:8!", "at no strength"),
            ("again: -:8 x:8\nor: -:12 x:4", "one version only"),
        ] {
            let error = section(lines).unwrap_err();
            assert!(error.message.contains(said), "{lines}: {error}");
        }
    }

    #[test]
    fn a_piece_declares_a_line_of_its_own() {
        let piece = Piece::parse(
            "format 1\ntempo 100\n\
             [line low]\nlike bass\nlevel 0.8\n\
             [line hook]\npan 0.5\nwave square\nvowel a\n\
             [a]\nbars 1\nlow: a1:16\nhook: [a4 c5 e5]:8 e5:8\nhook.cutoff: 400 > 1600\nlow.level: 1 > 0.5",
        )
        .unwrap_or_else(|error| panic!("{error}"));
        // Each is the synthesiser it says it is like, a lead if it says
        // nothing, in the middle, and set as its block sets it.
        let usual = Sounds::default();
        let low = piece.sounds.named[0].expect("the first line");
        assert_eq!((low.name.as_str(), low.like), ("low", Like::Bass));
        assert_eq!(
            low.patch,
            Patch {
                pan: 0.0,
                level: 0.8,
                ..usual.bass
            }
        );
        let hook = piece.sounds.named[1].expect("the second line");
        assert_eq!((hook.name.as_str(), hook.like), ("hook", Like::Lead));
        assert_eq!(
            hook.patch,
            Patch {
                pan: 0.5,
                wave: Wave::Square,
                vowel: Vowel::A,
                ..usual.lead
            }
        );
        assert_eq!(piece.sounds.named[2], None);
        // One like the pad starts from the pad's usual settings.
        let padded = Piece::parse("[line haze]\nlike pad\n[a]\nbars 1\nhaze: [a3 c4 e4]:16")
            .unwrap_or_else(|error| panic!("{error}"));
        let haze = padded.sounds.named[0].expect("the line");
        assert_eq!((haze.like, haze.patch), (Like::Pad, usual.pad));
        // It has the pad's grind, which a line like another has not.
        let driven = Piece::parse("[line haze]\nlike pad\ngrind 0.6\n[a]\nbars 1\nhaze: a3:16")
            .unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(driven.sounds.named[0].expect("the line").patch.grind, 0.6);
        let error = Piece::parse("[line haze]\nlike sequence\ngrind 0.6\n[a]\nbars 1\nhaze: a3:16")
            .expect_err("a line like the sequence has no chord to drive");
        assert!(error.to_string().contains("« like pad »"), "{error}");
        // Its notes are its own, a chord among them, and a curve names
        // it as it names a machine.
        let layers: Vec<Layer> = piece.sections[0]
            .tracks
            .iter()
            .flat_map(|track| &track.versions)
            .flat_map(|version| &version.marks)
            .filter_map(|mark| match mark.what {
                What::Note { layer, .. } => Some(layer),
                _ => None,
            })
            .collect();
        assert_eq!(
            layers
                .iter()
                .filter(|layer| **layer == Layer::Named(0))
                .count(),
            1
        );
        assert_eq!(
            layers
                .iter()
                .filter(|layer| **layer == Layer::Named(1))
                .count(),
            4
        );
        let aims: Vec<Aim> = piece.sections[0]
            .curves
            .iter()
            .map(|curve| curve.aim)
            .collect();
        assert_eq!(
            aims,
            [
                Aim::Sound(Machine::Named(1), Setting::Cutoff),
                Aim::Sound(Machine::Named(0), Setting::Level)
            ]
        );
        // The five lines are what they were.
        assert_eq!(
            Piece::parse("[a]\nbars 1\nlead: a4:16").unwrap().sounds,
            usual
        );
        assert_eq!(usual.named, [None; Layer::NAMED]);

        // What is wrong is said with its line.
        let lines = |count: usize| {
            (0..count)
                .map(|place| format!("[line own{place}]\n"))
                .collect::<String>()
        };
        for (text, line, said) in [
            ("[line lead]", 1, "already the name"),
            ("[line kick]", 1, "already the name"),
            ("[line wind]", 1, "already the name"),
            ("[line 2nd]", 1, "cannot name a line"),
            ("[line my line]", 1, "cannot name a line"),
            ("[line hook]\n[line hook]", 2, "two lines called « hook »"),
            ("[line hook]\nlike drums", 2, "like sequence"),
            ("[line hook]\nlike strings", 2, "instrument ensemble"),
            ("[line hook]\npan 0.5\nlike bass", 3, "comes first"),
            ("[line hook]\nwarmth 3", 2, "no setting called « warmth »"),
            ("[line hook]\nkit box", 2, "no setting called « kit »"),
            ("[line hook]\n[sound hook]", 2, "[line hook]"),
            ("[a]\nbars 1\nhook: a4:16", 3, "[line hook]"),
            (
                "[a]\nbars 1\nlead: a4:16\nhook.cutoff: 400 > 800",
                4,
                "declares before its sections",
            ),
        ] {
            let error = Piece::parse(text).expect_err(text);
            assert_eq!(error.line, line, "{text}: {error}");
            assert!(error.message.contains(said), "{text}: {error}");
        }
        // It names a recorded voice to be heard through, as one of the
        // five does, and a curve moves how much of it there is.
        let spoken = Piece::parse(
            "[line hook]\nspoken recording lala\nvocoder 0.8\nbands 24\n\
             [a]\nbars 1\nhook: a4:16\nhook.vocoder: 0 > 1",
        )
        .unwrap_or_else(|error| panic!("{error}"));
        let patch = spoken.sounds.patch(Layer::Named(0));
        assert_eq!(patch.spoken, Label::new("lala"));
        assert_eq!((patch.vocoder, patch.bands), (0.8, 24.0));
        let error = Piece::parse(&lines(Layer::NAMED + 1)).expect_err("one line too many");
        assert_eq!(error.line, Layer::NAMED + 1);
        assert!(
            error.message.contains("12 lines of its own at most"),
            "{error}"
        );
        assert!(Piece::parse(&format!("{}[a]\nbars 1\nown0: a4:16", lines(Layer::NAMED))).is_ok());
    }

    #[test]
    fn a_section_says_what_the_whole_piece_is_heard_through() {
        let section = |lines: &str| {
            Piece::parse(&format!("[a]\nbars 1\nlead: a4:16\n{lines}"))
                .map(|piece| piece.sections[0].curves.clone())
        };
        // Two curves of a section, with no machine before them.
        let curves = section("dull: 400 > 20000\nthin: 20 > 800 > 20").expect("two curves");
        assert_eq!(curves[0].aim, Aim::Dull);
        assert_eq!(curves[0].points, [400.0, 20_000.0]);
        assert_eq!(curves[1].aim, Aim::Thin);
        assert_eq!(curves[1].points, [20.0, 800.0, 20.0]);
        // And two more for what comes back to it.
        let curves = section("room: 1 > 0\nechoes: 0 > 0").expect("two curves");
        assert_eq!((curves[0].aim, curves[1].aim), (Aim::Room, Aim::Echoes));
        // Out of its range, written once too often or with one value,
        // each is refused with what to write.
        for (lines, said) in [
            ("room: 0 > 2", "room must be between 0 and 1"),
            ("echoes: -1 > 0", "echoes must be between 0 and 1"),
            ("dull: 50 > 400", "dull must be between 100 and 20000"),
            ("thin: 20 > 9000", "thin must be between 20 and 8000"),
            (
                "dull: 400 > 800\ndull: 800 > 400",
                "dull already has a curve",
            ),
            ("thin: 400", "at least two values"),
        ] {
            let error = section(lines).unwrap_err();
            assert!(error.message.contains(said), "{lines}: {error}");
        }
    }

    #[test]
    fn a_line_names_the_recorded_voice_that_shapes_it() {
        const LINE: &str = "[a]\nbars 1\nlead: c4:16\npad: [a3 c4]:16";
        let sounds = |blocks: &str| {
            Piece::parse(&format!("{blocks}\n{LINE}"))
                .unwrap_or_else(|error| panic!("{blocks}: {error}"))
                .sounds
        };
        // Unless told, no line has a voice, and what would shape it is
        // set as it would be.
        let plain = sounds("");
        for layer in Layer::ALL {
            let patch = plain.patch(layer);
            assert_eq!(patch.spoken, None);
            assert_eq!(
                (patch.vocoder, patch.bands, patch.follow, patch.consonants),
                (0.0, 16.0, 0.02, 0.0)
            );
        }
        let said = sounds(
            "[sound lead]\nspoken recording la-la_2\nvocoder 0.8\nbands 24\nfollow 0.05\nconsonants 0.3",
        );
        assert_eq!(said.lead.spoken, Label::new("la-la_2"));
        assert_eq!(
            (
                said.lead.vocoder,
                said.lead.bands,
                said.lead.follow,
                said.lead.consonants
            ),
            (0.8, 24.0, 0.05, 0.3)
        );
        // A second line takes after its first, and may be told otherwise.
        assert_eq!(said.lead2.spoken, said.lead.spoken);
        let apart = sounds("[sound lead]\nspoken recording lala\n[sound lead2]\nspoken off");
        assert!(apart.lead.spoken.is_some() && apart.lead2.spoken.is_none());
        // A curve moves how much of the line the voice takes.
        let piece = Piece::parse(&format!("{LINE}\nlead.vocoder: 0 > 1")).expect("a curve");
        assert_eq!(
            piece.sections[0].curves[0].aim,
            Aim::Sound(Machine::Lead, Setting::Vocoder)
        );
        // Each is refused with what to write.
        for (blocks, said) in [
            ("[sound lead]\nspoken lala", "write « spoken recording »"),
            (
                "[sound lead]\nspoken recording",
                "write « spoken recording »",
            ),
            (
                "[sound lead]\nspoken recording la la",
                "write « spoken recording »",
            ),
            (
                "[sound pad]\nspoken recording lala",
                "shapes a line and nothing else",
            ),
            ("[sound pad]\nvocoder 1", "only a line of single notes"),
            ("[sound strings]\nbands 8", "only a line of single notes"),
            (
                "[sound lead]\nvocoder 1.5",
                "vocoder must be between 0 and 1",
            ),
            ("[sound lead]\nbands 3", "bands must be between 4 and 32"),
            (
                "[sound lead]\nfollow 0.001",
                "follow must be between 0.002 and 0.5",
            ),
            (
                "[sound lead]\nconsonants 3",
                "consonants must be between 0 and 2",
            ),
        ] {
            let error = Piece::parse(&format!("{blocks}\n{LINE}")).unwrap_err();
            assert!(error.message.contains(said), "{blocks}: {error}");
        }
    }

    #[test]
    fn a_line_says_where_its_notes_start_in_a_recording() {
        const LINE: &str = "[a]\nbars 1\nsequence2: c4:16\npad: [a3 c4]:16";
        let sounds = |blocks: &str| {
            Piece::parse(&format!("{blocks}\n{LINE}"))
                .unwrap_or_else(|error| panic!("{blocks}: {error}"))
                .sounds
        };
        // Left alone, a note starts where its recording does.
        let plain = sounds("[sound sequence2]\ninstrument recording break");
        assert_eq!(plain.sequence2.from, 0.0);
        // Said, it is so many seconds into it.
        let set = sounds("[sound sequence2]\ninstrument recording break\nfrom 0.6");
        assert_eq!(set.sequence2.from, 0.6);
        // It is a number, so a curve moves it: each note then starts
        // further into the recording than the one before.
        let curved = Piece::parse(&format!(
            "[sound sequence2]\ninstrument recording break\n{LINE}\nsequence2.from: 0 > 4.8"
        ))
        .expect("a curve moves where a note starts");
        assert_eq!(
            curved.sections[0].curves[0].aim,
            Aim::Sound(Machine::Sequence2, Setting::From)
        );
        // Cut into slices, the note is the slice: a number of them, and
        // none unless told.
        assert_eq!(plain.sequence2.slices, 0.0);
        let cut = sounds("[sound sequence2]\ninstrument recording break\nslices 16");
        assert_eq!(cut.sequence2.slices, 16.0);
        // Out of its range, or asked of what is given no recording, it
        // is refused with who has it.
        for (block, said) in [
            (
                "[sound sequence2]\nslices 65",
                "slices must be between 0 and 64",
            ),
            ("[sound pad]\nslices 4", "only a line of single notes"),
            (
                "[sound sequence2]\nfrom 4000",
                "from must be between 0 and 3600",
            ),
            ("[sound pad]\nfrom 1", "only a line of single notes"),
            ("[sound strings]\nfrom 1", "only a line of single notes"),
            ("[sound drums]\nfrom 1", "only a line of single notes"),
        ] {
            let error = Piece::parse(&format!("{block}\n{LINE}")).unwrap_err();
            assert!(error.message.contains(said), "{block}: {error}");
            assert_eq!(error.line, 2, "{block}");
        }
    }

    #[test]
    fn a_line_says_how_much_of_a_note_sounds() {
        const LINE: &str = "[a]\nbars 1\nlead: a4:16\nsequence: c5:16\npad: [a3 c4]:16";
        let sounds = |blocks: &str| {
            Piece::parse(&format!("{blocks}\n{LINE}"))
                .unwrap_or_else(|error| panic!("{blocks}: {error}"))
                .sounds
        };
        // Left alone, a line says nothing of it and is as it is by itself.
        let plain = sounds("");
        for layer in Layer::ALL {
            assert_eq!(plain.patch(layer).length, 0.0, "{}", layer.name());
        }
        // Said, it is the line's, and its second's unless that says its own.
        let set = sounds("[sound sequence]\nlength 1\n[sound lead]\nlength 0.5");
        assert_eq!((set.sequence.length, set.sequence2.length), (1.0, 1.0));
        assert_eq!((set.lead.length, set.lead2.length), (0.5, 0.5));
        let own = sounds("[sound lead]\nlength 0.5\n[sound lead2]\nlength 0.9");
        assert_eq!((own.lead.length, own.lead2.length), (0.5, 0.9));
        // It is a number, so a curve moves it.
        let curved = Piece::parse(&format!("{LINE}\nsequence.length: 0.3 > 1"))
            .expect("a curve moves a length");
        assert_eq!(
            curved.sections[0].curves[0].aim,
            Aim::Sound(Machine::Sequence, Setting::Length)
        );
        // Out of its range, or asked of what holds its chords for all
        // their length, it is refused with who has one.
        for (block, said) in [
            (
                "[sound lead]\nlength 0",
                "length must be between 0.05 and 1",
            ),
            (
                "[sound lead]\nlength 1.5",
                "length must be between 0.05 and 1",
            ),
            ("[sound pad]\nlength 0.5", "only a line of single notes"),
            ("[sound strings]\nlength 0.5", "only a line of single notes"),
            ("[sound drums]\nlength 0.5", "only a line of single notes"),
        ] {
            let error = Piece::parse(&format!("{block}\n{LINE}")).unwrap_err();
            assert!(error.message.contains(said), "{block}: {error}");
            assert_eq!(error.line, 2, "{block}");
        }
        let error = Piece::parse(&format!("{LINE}\npad.length: 0.5 > 1")).unwrap_err();
        assert!(
            error
                .message
                .contains("the pad has no setting called « length »"),
            "{error}"
        );
    }

    #[test]
    fn a_line_s_strike_is_read_apart_from_its_level() {
        const LINE: &str = "[a]\nbars 1\nlead: a4:16\nlead2: c5:16\npad: [a3 c4]:16";
        let sounds = |blocks: &str| {
            Piece::parse(&format!("{blocks}\n{LINE}"))
                .unwrap_or_else(|error| panic!("{blocks}: {error}"))
                .sounds
        };
        // Left alone, nothing is set apart: a line is struck as its
        // level says.
        let plain = sounds("");
        for layer in Layer::ALL {
            assert_eq!(plain.patch(layer).strike, 0.0, "{}", layer.name());
        }
        // Said, it is its own number, and the level stays the level.
        let set = sounds("[sound lead]\ninstrument sampled cello\nstrike 1.2\nlevel 0.5");
        assert_eq!((set.lead.strike, set.lead.level), (1.2, 0.5));
        // The second lead is the first again, its strike included, and
        // says its own if it has one.
        assert_eq!(set.lead2.strike, 1.2);
        let own = sounds("[sound lead]\nstrike 1.2\n[sound lead2]\nstrike 0.7");
        assert_eq!((own.lead.strike, own.lead2.strike), (1.2, 0.7));
        // It is a number, so a curve moves it.
        let curved = Piece::parse(&format!(
            "[sound lead]\ninstrument vibes\n{LINE}\nlead.strike: 0.6 > 1.2"
        ))
        .expect("a curve moves a strike");
        assert_eq!(
            curved.sections[0].curves[0].aim,
            Aim::Sound(Machine::Lead, Setting::Strike)
        );
        // Out of its range, or asked of what no instrument can play, it
        // is refused with who is struck.
        for (block, said) in [
            ("[sound lead]\nstrike 3", "strike must be between 0 and 2"),
            ("[sound pad]\nstrike 1", "only a line of single notes"),
            ("[sound drums]\nstrike 1", "only a line of single notes"),
        ] {
            let error = Piece::parse(&format!("{block}\n{LINE}")).unwrap_err();
            assert!(error.message.contains(said), "{block}: {error}");
            assert_eq!(error.line, 2, "{block}");
        }
        let error = Piece::parse(&format!("{LINE}\npad.strike: 0.5 > 1")).unwrap_err();
        assert!(
            error
                .message
                .contains("the pad has no setting called « strike »"),
            "{error}"
        );
    }

    /// Loops and a drone under two sections, the second with what a
    /// long piece asks of a section.
    const SEASONS: &str = "format 1
        tempo 60
        key d dorian
        [part body]
        loops 3
        register c3 c6
        loop 22 41
        hold 2.5 6
        [drone]
        layer -12 2 0.1
        [still]
        minutes 9
        [away]
        key a minor
        minutes 0.5
        atmosphere cave
        intensity 0.7
        density: 0.2 > 0.6
        chords: 1:32";

    #[test]
    fn a_section_says_its_key_its_mood_and_its_minutes() {
        let piece = Piece::parse(SEASONS).unwrap_or_else(|error| panic!("{error}"));
        let (still, away) = (section(&piece, "still"), section(&piece, "away"));
        // Nine minutes at sixty are 135 bars of four seconds.
        assert_eq!(still.steps, 135 * BAR);
        assert_eq!(
            (still.key, still.atmosphere, still.intensity),
            (None, None, None)
        );
        assert_eq!(away.steps, 8 * BAR);
        assert_eq!(
            away.key,
            Some(Home {
                root: 9,
                scale: Scale::named("minor"),
            })
        );
        assert_eq!(away.atmosphere, Some(Atmosphere::CAVE));
        assert_eq!(away.intensity, Some(0.7));
        assert!(away.curves.iter().any(|curve| curve.aim == Aim::Density));
        // Its chord on the first degree is A minor's, not D dorian's.
        let chord = &away.harmony.as_ref().expect("chords").marks[0];
        let What::Chord { notes, count, .. } = &chord.what else {
            panic!("a chord");
        };
        let classes: Vec<i32> = notes[..*count]
            .iter()
            .map(|note| note.rem_euclid(12))
            .collect();
        assert_eq!(classes, [9, 0, 4, 7]);
        // The note alone holds the tonic and names no scale.
        let drifting = Piece::parse(
            &SEASONS
                .replace("key a minor", "key a")
                .replace("chords: 1:32", ""),
        )
        .unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(
            section(&drifting, "away").key,
            Some(Home {
                root: 9,
                scale: None,
            })
        );
        // A loop may last an hour.
        Piece::parse(&SEASONS.replace("loop 22 41", "loop 22 3600"))
            .unwrap_or_else(|error| panic!("{error}"));

        for (text, line, told) in [
            (
                SEASONS.replace("key a minor", "key a minot"),
                14,
                "is not a key",
            ),
            (
                SEASONS.replace("key a minor", "key h"),
                14,
                "the note alone",
            ),
            (
                SEASONS.replace("atmosphere cave", "atmosphere cellar"),
                16,
                "is not an atmosphere",
            ),
            (
                SEASONS.replace("intensity 0.7", "intensity 1.7"),
                17,
                "intensity",
            ),
            (
                SEASONS.replace("chords: 1:32", "chords: 1:32\nkey a minor"),
                20,
                "comes before its tracks",
            ),
            (
                SEASONS.replace("minutes 0.5", "minutes 0.5\ntempo: 60 > 80"),
                13,
                "its tempo moves",
            ),
            (SEASONS.replace("minutes 9", "minutes 500"), 11, "at most"),
            (SEASONS.replace("loop 22 41", "loop 22 3601"), 7, "loop"),
        ] {
            let error = Piece::parse(&text).expect_err(told);
            assert!(error.message.contains(told), "{error}");
            assert_eq!(error.line, line, "{error}");
        }
    }
}
