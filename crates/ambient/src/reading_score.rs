//! Control-side policy for scores played by the reading transport.

use crate::{
    events::ROOM,
    piece::{Layer, Line, Section, Track, What},
    Piece, PieceError,
};
use std::sync::Arc;

pub(crate) const MAX_BYTES: usize = 64 * 1024;
pub(crate) const EXPANSION: usize = 16_384;
pub(crate) const SECTIONS: usize = 32;
pub(crate) const BARS: usize = 64;
pub(crate) const PLACES: usize = 128;
pub(crate) const CHOICES: usize = 4;
pub(crate) const TRACKS: usize = 8;
pub(crate) const VERSIONS: usize = 4;
const MARKS: usize = 256;
const STARTS: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ScoreTexture {
    Lines,
    Strings,
}

/// Validated format 1 text and a fixed seed, reusable at any output rate.
#[derive(Debug, Clone)]
pub struct ReadingScore {
    text: Arc<str>,
    pub(crate) piece: Arc<Piece>,
    pub(crate) seed: u64,
    pub(crate) texture: ScoreTexture,
}

impl ReadingScore {
    /// Maximum UTF-8 bytes accepted by the reading profile.
    pub const MAX_TEXT_BYTES: usize = MAX_BYTES;

    /// Validates text on the control side. It never opens a file or bank.
    pub fn parse(text: &str, seed: u64) -> Result<Self, PieceError> {
        if text.len() > MAX_BYTES {
            return Err(PieceError {
                line: 0,
                message: "a reading score has at most 64 KiB of text: shorten the score or split it into pieces".into(),
            });
        }
        let (piece, texture) = Piece::read_for_reading(text)?;
        Ok(Self {
            text: Arc::from(text),
            piece: Arc::new(piece),
            seed,
            texture,
        })
    }
}

impl PartialEq for ReadingScore {
    fn eq(&self, other: &Self) -> bool {
        self.seed == other.seed && (Arc::ptr_eq(&self.text, &other.text) || self.text == other.text)
    }
}

impl Eq for ReadingScore {}

/// A ringing note can outlast the section that starts it, so the voice
/// budget is for the whole score rather than a single step or section.
#[derive(Default)]
pub(crate) struct Texture {
    mono: u32,
    strings: bool,
}

impl Texture {
    pub(crate) fn finish(self) -> ScoreTexture {
        if self.strings {
            ScoreTexture::Strings
        } else {
            ScoreTexture::Lines
        }
    }

    pub(crate) fn include(&mut self, section: &Section) -> Result<(), &'static str> {
        for mark in section
            .tracks
            .iter()
            .flat_map(|line| &line.versions)
            .flat_map(|track| &track.marks)
        {
            match mark.what {
                What::Chord { count, .. } if count > 0 => self.strings = true,
                What::Stack { .. } => return Err("the polyphonic pad exceeds the reading budget: write chords on strings instead"),
                What::Note { layer: Layer::Named(_), .. } => return Err("named synthesiser lines exceed the reading budget: use built-in sequence, bass or lead tracks"),
                What::Note { layer, .. } => self.mono |= 1 << layer.place(),
                _ => {}
            }
        }
        if section.arp.as_ref().is_some_and(|arp| {
            arp.motif
                .versions
                .iter()
                .flat_map(|track| &track.marks)
                .any(|mark| matches!(mark.what, What::Rank { .. }))
        }) {
            self.mono |= 1 << Layer::Sequence.place();
        }
        if self.strings && self.mono != 0 {
            return Err("strings and monophonic tracks cannot share a reading score: keep strings alone with percussion, or use monophonic tracks with percussion");
        }
        if self.mono.count_ones() > 3 {
            return Err("a reading score has at most three monophonic tracks across all sections: combine lines or split the score");
        }
        Ok(())
    }
}

pub(crate) fn room(key: &str, value: &str) -> Option<&'static str> {
    match key {
        "walls" | "shimmer" if value.parse::<f32>().is_ok_and(|amount| amount > 0.0) => Some(
            "extra early reflections and shimmer exceed the reading budget: remove walls or shimmer to use the standard room",
        ),
        _ => None,
    }
}

pub(crate) fn sound(key: &str, value: &str) -> Option<&'static str> {
    let first = value.split_whitespace().next().unwrap_or("");
    match (key, first) {
        ("instrument", "sampled") | ("kit", "sampled") => Some(
            "reading scores cannot use a sound bank, even with a fallback: choose a built-in synthesiser or drum kit",
        ),
        ("instrument", "keys" | "recording") | ("kit", "recorded")
        | ("spoken", "recording") => Some(
            "reading scores cannot use recordings: choose a built-in synthesiser or drum kit, or remove the recorded voice",
        ),
        ("instrument", "piano") => Some(
            "the additive piano is not qualified for the reading budget: remove the instrument line to use the track’s synthesiser",
        ),
        ("instrument", _) => Some(
            "instrument overrides exceed the reading budget: remove the instrument line to use the track's synthesiser",
        ),
        ("wave", "fm" | "table" | "voice") => Some(
            "this wave exceeds the reading budget: choose saw, square, triangle or sine",
        ),
        ("voices", _) if value.parse::<f32>().is_ok_and(|voices| voices >= 2.5) => Some(
            "a reading synthesiser uses at most two oscillators: write voices 2 or voices 1",
        ),
        ("vowel" | "singer", word) if word != "off" => Some(
            "voice formants exceed the reading budget: remove the vowel or singer setting",
        ),
        ("swell" | "drift" | "track" | "bend" | "drive" | "chorus" | "still" | "delay", _)
            if value.parse::<f32>().is_ok_and(|amount| amount != 0.0) => Some(
            "this synthesiser effect exceeds the reading budget: remove the setting or set it to zero",
        ),
        (name, _) if cloud_setting(name) => Some(
            "reading scores cannot use grain clouds: remove the cloud setting",
        ),
        _ => None,
    }
}

pub(crate) fn cloud_setting(name: &str) -> bool {
    matches!(name, "cloud" | "grain" | "scatter" | "glitter" | "freeze")
}

#[derive(Clone, Copy, Default)]
struct Load {
    events: usize,
    starts: usize,
    extra_scans: usize,
    pedal_lookups: usize,
}

impl Load {
    fn push(&mut self, starts: usize) {
        self.events += 1;
        self.starts += starts;
    }

    fn include(&mut self, other: Self) {
        self.events += other.events;
        self.starts += other.starts;
        self.extra_scans += other.extra_scans;
        self.pedal_lookups += other.pedal_lookups;
    }
}

pub(crate) fn check_section(section: &Section) -> Result<(), &'static str> {
    let notes = section.tracks.iter();
    let arp = section.arp.as_ref().map(|arp| &arp.motif);
    let lines = || notes.clone().chain(arp);
    if lines().any(|line| line.versions.len() > VERSIONS) {
        return Err("a reading track has at most four versions, including varied takes: use fewer alternatives or remove varied");
    }
    let max_marks = |line: &Line| {
        line.versions
            .iter()
            .map(|track| track.marks.len())
            .max()
            .unwrap_or(0)
    };
    let pedal_marks = section.pedal.as_ref().map_or(0, |pedal| pedal.marks.len());
    let marks = section.tracks.iter().map(max_marks).sum::<usize>()
        + section.arp.as_ref().map_or(0, |arp| {
            // The arpeggiator scans the motif for both its range and its notes.
            2 * max_marks(&arp.motif)
        })
        + pedal_marks
        + section
            .harmony
            .as_ref()
            .map_or(0, |harmony| harmony.marks.len())
        + section.breaths.len();
    if marks > MARKS {
        return Err("a reading section can scan at most 256 marks per step: shorten its patterns or split the section");
    }

    // Each line chooses independently. Take its heaviest possible version
    // at each step, including repetitions, without enumerating combinations.
    let mut summed = vec![Load::default(); section.steps];
    for (index, line) in lines().enumerate() {
        let mut worst = vec![Load::default(); section.steps];
        for (version, track) in line.versions.iter().enumerate() {
            let mut offsets = track_load(track, section.steps);
            for breath in section
                .breaths
                .iter()
                .filter(|breath| breath.track == index && breath.version == version)
            {
                if let Some(at) = offsets.get_mut(breath.at) {
                    at.push(0);
                }
            }
            if let Some(arp) = section
                .arp
                .as_ref()
                .filter(|_| index == section.tracks.len())
            {
                // Each candidate consults the harmony, and a filling
                // arpeggio may rank it against the rest of the motif.
                let fill = if arp.fill.iter().any(|&value| value < 1.0) {
                    track.marks.len()
                } else {
                    0
                };
                for step in &mut offsets {
                    step.extra_scans = step.starts * (arp.harmony.marks.len() + fill);
                }
            }
            for (possible, step) in worst.iter_mut().zip(offsets.iter().cycle()) {
                possible.events = possible.events.max(step.events);
                possible.starts = possible.starts.max(step.starts);
                possible.extra_scans = possible.extra_scans.max(step.extra_scans);
                possible.pedal_lookups = possible.pedal_lookups.max(step.pedal_lookups);
            }
        }
        for (sum, worst) in summed.iter_mut().zip(worst) {
            sum.include(worst);
        }
    }
    if let Some(pedal) = &section.pedal {
        for (sum, load) in summed
            .iter_mut()
            .zip(track_load(pedal, section.steps).into_iter().cycle())
        {
            sum.include(load);
        }
    }
    for (step, load) in summed.into_iter().enumerate() {
        if load.starts > STARTS {
            return Err("a reading step can start at most 20 notes or hits: spread the notes or reduce the chords");
        }
        // A note may scan the pedal again at its release point.
        if marks + load.extra_scans + load.pedal_lookups * pedal_marks > MARKS {
            return Err("a reading section can scan at most 256 marks per step: shorten the pedal, harmony or arpeggio patterns");
        }
        // A section entry announces wind, echo and tempo. A section jump
        // can also release a held chord before those announcements.
        let internal = if step == 0 { 4 } else { 0 };
        if load.events + internal > ROOM {
            return Err("a reading step can hold at most 32 events: spread notes, pedal and breaths across steps");
        }
    }
    Ok(())
}

fn track_load(track: &Track, steps: usize) -> Vec<Load> {
    let mut load = vec![Load::default(); track.length.min(steps)];
    for mark in &track.marks {
        let Some(at) = load.get_mut(mark.at) else {
            continue;
        };
        match mark.what {
            What::Chord { count, .. } | What::Stack { count, .. } => at.push(count),
            What::Note { .. } | What::Rank { .. } => {
                at.push(1);
                at.pedal_lookups += 1;
            }
            What::Drum { .. } => at.push(1),
            What::Pedal => at.push(0),
            What::Again => {}
        }
    }
    load
}
