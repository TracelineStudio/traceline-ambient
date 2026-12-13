//! Playlists: pieces that follow one another without a seam.
//!
//! A piece never ends on its own, and stopping one cuts the sound. A
//! playlist says which pieces are played, for how long each, and how
//! slowly one gives way to the next. It is a text file, written like a
//! piece.
//!
//! Three things are here, each usable without the others:
//!
//! - [`Playlist`] reads the file and builds the engine of each entry.
//! - [`Deck`] is the crossfade itself: two engines sounding at once while
//!   one takes over from the other. It never allocates, so it is what the
//!   audio thread runs.
//! - [`PlaylistRun`] plays a whole playlist into a buffer, moving on by
//!   the clock. It builds engines as it goes, which allocates: it is for
//!   rendering to a file, not for the audio thread. Live, the player
//!   builds each engine on its own thread and hands it to a deck.
//!
//! **How a change is made unheard.** The two pieces overlap for the
//! length of the fade, tens of seconds, and they do not trade places:
//! the one that arrives is there before the one that leaves has gone.
//!
//! - The arriving piece comes in already playing: it has been run for a
//!   while unheard, so its loops are going and its room is full. It
//!   rises on an S-shaped curve and is at its level a little past the
//!   middle of the fade.
//! - The leaving piece sinks at a steady rate, in decibels, from a fifth
//!   of the way into the fade to its end. A steady background such as wind
//!   or a fire is what the ear follows in a fade: sinking it evenly, and
//!   under music that has already arrived, is what keeps it from leaving
//!   a hole.
//! - Meanwhile the leaving piece is thinned out: its loops are asked to
//!   fall silent one by one, so that two harmonies are never fully heard
//!   together.

use crate::notation::PieceError;
use crate::{
    AmbientConfig, AmbientEngine, Atmosphere, Ending, Piece, RenderSpec, SoundBank, Style,
};
use std::{borrow::BorrowMut, fmt, path::Path};

/// The version of the playlist format this engine reads.
const FORMAT: u32 = 1;

/// Seconds a fade lasts when the playlist does not say.
const FADE_SECONDS: f64 = 30.0;

/// Minutes an entry plays when the playlist does not say.
const MINUTES: f64 = 8.0;

/// Frames the entering piece is rendered at a time during a fade.
const SCRATCH_FRAMES: usize = 1024;

/// How early in a fade the leaving piece has been asked to fall silent:
/// `0.6` is by six tenths of the way.
const THINNED_BY: f32 = 0.6;

/// How far along a fade the arriving piece is at its full level.
const ARRIVED_BY: f32 = 0.6;

/// How far along a fade the leaving piece starts to sink.
const LEAVES_FROM: f32 = 0.2;

/// How far the leaving piece has sunk, in decibels, when the last of it
/// is let go. By then it is far under the piece that has arrived.
const LEAVING_DEPTH: f32 = 30.0;

/// The last share of a fade, over which what is left of the leaving piece
/// goes to nothing.
const LAST_OF_IT: f32 = 0.08;

/// Seconds a piece is run unheard before it comes in, so that it arrives
/// already playing: long for loops, which take their time to gather, and
/// just enough to fill the room for a piece that has a beginning worth
/// hearing.
const WARMING: (f64, f64) = (25.0, 3.0);

/// The loudest the two pieces of a fade may be together. Each is under
/// this alone; together, for a moment, they might not be.
const TOGETHER: f32 = 0.9;

/// Seconds the level takes to come back after the two were held down.
const TOGETHER_RELEASE: f64 = 0.4;

/// What an entry plays.
#[derive(Debug, Clone, PartialEq)]
enum Source {
    /// A piece file, as a path from the playlist's own folder.
    File(String),
    /// One of the engine's own styles, with no file.
    Style(Style),
}

/// One entry of a playlist: what is played, for how long, and in which
/// mood.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    name: String,
    source: Source,
    /// The piece, once its file has been read.
    piece: Option<Piece>,
    minutes: f64,
    /// How many times a written piece is played through before the next
    /// entry, if the entry counts in passes rather than in minutes.
    passes: Option<u32>,
    /// Seconds of the fade that brings this entry in.
    fade: f64,
    atmosphere: Option<Atmosphere>,
    intensity: Option<f32>,
    density: Option<f32>,
    seed: Option<u64>,
}

/// A list of pieces played one after another. Build one with
/// [`Playlist::open`].
#[derive(Debug, Clone, PartialEq)]
pub struct Playlist {
    title: String,
    entries: Vec<Entry>,
    /// Whether the first entry follows the last.
    repeats: bool,
    /// Whether an entry is other music each time it comes round.
    varies: bool,
}

/// A playlist whose file entries have all been supplied and checked.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedPlaylist(Playlist);

impl ResolvedPlaylist {
    /// Starts rendering offline. Crossings can allocate and free engines;
    /// do not use this runner in an audio callback.
    pub fn start_offline<'a>(
        &'a self,
        spec: RenderSpec,
        bank: Option<&'a SoundBank>,
    ) -> PlaylistRun<'a> {
        PlaylistRun::new(&self.0, spec.config(), bank)
    }
}

/// A playlist file reference could not be resolved to a usable piece.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistResolveError {
    /// Zero-based index of the failing entry.
    pub index: usize,
    /// Name of the failing entry.
    pub entry: String,
    /// Reference as written in the playlist, without resolving it to a path.
    pub reference: String,
    /// Diagnostic from the resolver or the playlist's validation.
    pub source: PieceError,
}

impl fmt::Display for PlaylistResolveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "entry « {} »: {}: {}",
            self.entry, self.reference, self.source
        )
    }
}

impl std::error::Error for PlaylistResolveError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.source)
    }
}

const NEEDS_MINUTES: &str = "has no sections, so no end to count passes to: give the entry minutes";

impl Entry {
    fn needs_minutes(&self, piece: &Piece) -> bool {
        self.passes.is_some() && piece.pass_seconds(1).is_none()
    }
}

fn number<T: std::str::FromStr>(text: &str, what: &str) -> Result<T, String> {
    text.parse()
        .map_err(|_| format!("« {text} » is not {what}"))
}

fn within(value: f64, low: f64, high: f64, what: &str) -> Result<f64, String> {
    if (low..=high).contains(&value) {
        Ok(value)
    } else {
        Err(format!("{what} goes from {low} to {high}"))
    }
}

impl Playlist {
    /// Reads a playlist from its text. Supply the named scores through
    /// [`Self::resolve`], or load them from files with [`Self::load`]. A
    /// parse error says which line is wrong and why.
    pub fn parse(text: &str) -> Result<Self, PieceError> {
        let mut title = String::new();
        let mut fade = FADE_SECONDS;
        let mut minutes = MINUTES;
        let mut repeats = true;
        let mut varies = true;
        // Each entry as written: what it leaves out is filled in at the
        // end, from the playlist's own settings.
        struct Draft {
            line: usize,
            name: String,
            source: Option<Source>,
            minutes: Option<f64>,
            passes: Option<(usize, u32)>,
            fade: Option<f64>,
            atmosphere: Option<Atmosphere>,
            intensity: Option<f32>,
            density: Option<f32>,
            seed: Option<u64>,
        }
        let mut drafts: Vec<Draft> = Vec::new();

        for (index, raw) in text.lines().enumerate() {
            let line = index + 1;
            let fail = |message: String| PieceError { line, message };
            // A # starts a comment where it begins a word.
            let content = match raw.find(" #") {
                Some(at) => &raw[..at],
                None => raw,
            }
            .trim();
            if content.is_empty() || content.starts_with('#') {
                continue;
            }
            if let Some(name) = content.strip_prefix('[') {
                let name = name
                    .strip_suffix(']')
                    .map(str::trim)
                    .filter(|name| !name.is_empty())
                    .ok_or_else(|| {
                        fail(
                            "an entry starts with its name between brackets, as in [forest]".into(),
                        )
                    })?;
                if drafts.iter().any(|draft| draft.name == name) {
                    return Err(fail(format!("there are two entries called « {name} »")));
                }
                drafts.push(Draft {
                    line,
                    name: name.to_string(),
                    source: None,
                    minutes: None,
                    passes: None,
                    fade: None,
                    atmosphere: None,
                    intensity: None,
                    density: None,
                    seed: None,
                });
                continue;
            }
            let (key, value) = content
                .split_once(char::is_whitespace)
                .map(|(key, value)| (key, value.trim()))
                .unwrap_or((content, ""));
            let seconds = |value: &str| {
                number::<f64>(value, "a number of seconds")
                    .and_then(|seconds| within(seconds, 0.0, 600.0, "a fade"))
            };
            let long = |value: &str| {
                number::<f64>(value, "a number of minutes")
                    .and_then(|minutes| within(minutes, 0.1, 1440.0, "the minutes of an entry"))
            };
            let Some(draft) = drafts.last_mut() else {
                match key {
                    "format" => {
                        let version: u32 = number(value, "a format version").map_err(fail)?;
                        if version != FORMAT {
                            return Err(fail(format!(
                                "this playlist is written for format {version}, and this engine reads format {FORMAT}"
                            )));
                        }
                    }
                    "title" => title = value.to_string(),
                    "fade" => fade = seconds(value).map_err(fail)?,
                    "minutes" => minutes = long(value).map_err(fail)?,
                    "repeat" => {
                        repeats = match value {
                            "yes" => true,
                            "no" => false,
                            _ => return Err(fail("repeat is yes or no".into())),
                        }
                    }
                    "vary" => {
                        varies = match value {
                            "yes" => true,
                            "no" => false,
                            _ => return Err(fail("vary is yes or no".into())),
                        }
                    }
                    _ => {
                        return Err(fail(format!(
                            "« {key} » means nothing here: expected format, title, fade, minutes, repeat, vary, or an entry such as [forest]"
                        )))
                    }
                }
                continue;
            };
            match key {
                "piece" => {
                    if value.is_empty() {
                        return Err(fail("piece is followed by the path of a piece file".into()));
                    }
                    draft.source = Some(Source::File(value.to_string()));
                }
                "style" => {
                    let style = Style::named(value).ok_or_else(|| {
                        let names = Style::NAMED.map(|(name, _)| name);
                        fail(format!(
                            "« {value} » is not a style: the engine's own are {}",
                            names.join(", ")
                        ))
                    })?;
                    draft.source = Some(Source::Style(style));
                }
                "minutes" => draft.minutes = Some(long(value).map_err(fail)?),
                "passes" => {
                    let passes: u32 = number(value, "a number of passes").map_err(fail)?;
                    if !(1..=64).contains(&passes) {
                        return Err(fail("an entry is played through 1 to 64 times".into()));
                    }
                    draft.passes = Some((line, passes));
                }
                "fade" => draft.fade = Some(seconds(value).map_err(fail)?),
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
                    let value = number::<f64>(value, "an intensity")
                        .and_then(|value| within(value, 0.0, 1.0, "an intensity"))
                        .map_err(fail)?;
                    draft.intensity = Some(value as f32);
                }
                "density" => {
                    let value = number::<f64>(value, "a density")
                        .and_then(|value| within(value, 0.0, 1.0, "a density"))
                        .map_err(fail)?;
                    draft.density = Some(value as f32);
                }
                "seed" => draft.seed = Some(number(value, "a seed").map_err(fail)?),
                _ => {
                    return Err(fail(format!(
                        "« {key} » means nothing in an entry: expected piece, style, minutes, passes, fade, atmosphere, intensity, density or seed"
                    )))
                }
            }
        }

        let mut entries = Vec::new();
        for draft in drafts {
            let source = draft.source.ok_or_else(|| PieceError {
                line: draft.line,
                message: format!(
                    "entry « {} » does not say what it plays: add a line such as « piece chapel.txt » or « style ambient »",
                    draft.name
                ),
            })?;
            if let (Some(_), Some((line, _))) = (draft.minutes, draft.passes) {
                return Err(PieceError {
                    line,
                    message: format!(
                        "entry « {} » gives both minutes and passes: it leaves by the clock or at the end of the piece, not both",
                        draft.name
                    ),
                });
            }
            if let (Some((line, _)), Source::Style(_)) = (draft.passes, &source) {
                return Err(PieceError {
                    line,
                    message: format!(
                        "entry « {} » plays a style, which has no end to count passes to: give it minutes",
                        draft.name
                    ),
                });
            }
            entries.push(Entry {
                name: draft.name,
                source,
                piece: None,
                passes: draft.passes.map(|(_, passes)| passes),
                minutes: draft.minutes.unwrap_or(minutes),
                fade: draft.fade.unwrap_or(fade),
                atmosphere: draft.atmosphere,
                intensity: draft.intensity,
                density: draft.density,
                seed: draft.seed,
            });
        }
        if entries.is_empty() {
            return Err(PieceError {
                line: 0,
                message:
                    "the playlist has no entry: write one, starting with a line such as [forest]"
                        .into(),
            });
        }
        Ok(Self {
            title,
            entries,
            repeats,
            varies,
        })
    }

    /// Supplies every file entry through the host's lookup before any
    /// rendering can start. The lookup sees each reference as written, in
    /// order, and is not called for generated styles. It returns an owned
    /// piece or a diagnostic (`line: 0` for lookup failures).
    ///
    /// This method never opens a file. It stops at the first failing entry
    /// and returns no partially resolved playlist. Even previously loaded
    /// file entries are resolved through the supplied lookup.
    pub fn resolve(
        mut self,
        mut lookup: impl FnMut(&str) -> Result<Piece, PieceError>,
    ) -> Result<ResolvedPlaylist, PlaylistResolveError> {
        for (index, entry) in self.entries.iter_mut().enumerate() {
            let Source::File(reference) = &entry.source else {
                continue;
            };
            let at_entry = |source| PlaylistResolveError {
                index,
                entry: entry.name.clone(),
                reference: reference.clone(),
                source,
            };
            let piece = lookup(reference).map_err(at_entry)?;
            if entry.needs_minutes(&piece) {
                return Err(at_entry(PieceError {
                    line: 0,
                    message: format!("the score {NEEDS_MINUTES}"),
                }));
            }
            entry.piece = Some(piece);
        }
        Ok(ResolvedPlaylist(self))
    }

    /// Reads the piece files the entries name, from `folder`. A file
    /// that is missing or wrong is refused with its entry's name, before
    /// anything is played.
    pub fn load(&mut self, folder: &Path) -> Result<(), String> {
        for entry in &mut self.entries {
            let Source::File(file) = &entry.source else {
                continue;
            };
            let path = folder.join(file);
            let piece = Piece::open(&path).map_err(|error| {
                format!("entry « {} »: {}: {error}", entry.name, path.display())
            })?;
            if entry.needs_minutes(&piece) {
                return Err(format!(
                    "entry « {} »: {} {NEEDS_MINUTES}",
                    entry.name,
                    path.display()
                ));
            }
            entry.piece = Some(piece);
        }
        Ok(())
    }

    /// Reads a playlist from a file, and the pieces it names, whose
    /// paths are taken from the playlist's own folder.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, String> {
        let path = path.as_ref();
        let text = std::fs::read_to_string(path)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        let mut playlist =
            Self::parse(&text).map_err(|error| format!("{}: {error}", path.display()))?;
        playlist.load(path.parent().unwrap_or(Path::new(".")))?;
        Ok(playlist)
    }

    /// The playlist's title, empty if it gave none.
    pub fn title(&self) -> &str {
        &self.title
    }

    /// How many entries it has. Never zero.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Never: a playlist has at least one entry.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The entries in order: name, minutes played, seconds of the fade
    /// that brings each in.
    pub fn entries(&self) -> Vec<(&str, f64, f64)> {
        self.entries
            .iter()
            .enumerate()
            .map(|(index, entry)| (entry.name.as_str(), self.seconds(index) / 60.0, entry.fade))
            .collect()
    }

    /// The score path as written, relative to the playlist file. A
    /// generated entry plays no score file.
    pub fn score_path(&self, index: usize) -> Option<&str> {
        match &self.entries.get(index)?.source {
            Source::File(path) => Some(path),
            Source::Style(_) => None,
        }
    }

    /// Whether a loaded entry requests any sampled instrument or kit.
    pub fn requests_soundfont(&self) -> bool {
        self.entries
            .iter()
            .filter_map(|entry| entry.piece.as_ref())
            .any(Piece::requests_soundfont)
    }

    /// Whether a bank changes the routing of any loaded entry.
    pub fn uses_soundfont(&self, bank: &SoundBank, rate: u32) -> bool {
        self.entries
            .iter()
            .filter_map(|entry| entry.piece.as_ref())
            .any(|piece| piece.players(Some(bank), rate) != piece.players(None, rate))
    }

    /// The entry of that name, or of that number counted from 1.
    pub fn find(&self, wanted: &str) -> Option<usize> {
        self.entries
            .iter()
            .position(|entry| entry.name == wanted)
            .or_else(|| {
                wanted
                    .parse::<usize>()
                    .ok()
                    .filter(|number| (1..=self.entries.len()).contains(number))
                    .map(|number| number - 1)
            })
    }

    /// The entry that follows `index`: the next one, the first after the
    /// last if the playlist repeats, none otherwise.
    pub fn after(&self, index: usize) -> Option<usize> {
        if index + 1 < self.entries.len() {
            Some(index + 1)
        } else {
            self.repeats.then_some(0)
        }
    }

    /// The entry before `index`, the last one before the first.
    pub fn before(&self, index: usize) -> usize {
        (index + self.entries.len() - 1) % self.entries.len()
    }

    /// How long an entry plays, in seconds, from the moment it starts to
    /// come in to the moment the next one does.
    ///
    /// An entry counted in passes leaves so that the fade to the next one
    /// ends as the piece does: the next entry comes in over the piece's
    /// last section, and the piece is gone before it would start again.
    pub fn seconds(&self, index: usize) -> f64 {
        let entry = &self.entries[index];
        let whole = entry
            .passes
            .zip(entry.piece.as_ref())
            .and_then(|(passes, piece)| piece.pass_seconds(passes));
        match whole {
            Some(whole) => {
                let fade = self
                    .after(index)
                    .map_or(0.0, |next| self.fade_seconds(next));
                // An entry that takes over has been run unheard for a
                // moment first, and is that far into itself.
                (whole - WARMING.1 - fade).max(1.0)
            }
            None => 60.0 * entry.minutes,
        }
    }

    /// How long an entry plays before the playlist is over, in seconds
    /// from the moment it starts: the length of its passes, for an entry
    /// that counts in passes and that nothing follows. `None` for every
    /// other entry: a playlist that repeats never ends, and an entry left
    /// by the clock has no end of its own to stop at.
    ///
    /// `came_in` says whether the entry took over from another, in which
    /// case it had been run unheard for a moment and is that far into
    /// itself; the first entry of a playlist did not.
    pub fn ends_in(&self, index: usize, came_in: bool) -> Option<f64> {
        if self.after(index).is_some() {
            return None;
        }
        let entry = &self.entries[index];
        let whole = entry.piece.as_ref()?.pass_seconds(entry.passes?)?;
        Some(whole - if came_in { WARMING.1 } else { 0.0 })
    }

    /// Frame at which the next entry is due, relative to this entry's start.
    pub fn transition_frame(&self, index: usize, rate: u32) -> u64 {
        (self.seconds(index) * f64::from(rate)) as u64
    }

    /// The end and its fade, at the same rate as the deck.
    pub fn end_frames(&self, index: usize, came_in: bool, rate: u32) -> Option<PlaylistEnd> {
        let end = self.ends_in(index, came_in)?;
        let fade = self.fade_seconds(index).min(end);
        Some(PlaylistEnd {
            frame: (end * f64::from(rate)) as u64,
            fade: (fade * f64::from(rate)) as u64,
        })
    }

    /// How long the whole playlist lasts, in seconds, if it ends: see
    /// [`Playlist::ends_in`]. It is played through once, each entry for
    /// its time and the last one to its end.
    pub fn whole_seconds(&self) -> Option<f64> {
        let last = self.entries.len() - 1;
        let before: f64 = (0..last).map(|index| self.seconds(index)).sum();
        Some(before + self.ends_in(last, last > 0)?)
    }

    /// Where the last thing written starts in a playlist that ends, the
    /// first time it is played from `base`: what [`Piece::ending`] says
    /// of its last entry, with the times counted from the start of the
    /// playlist. `None` for a playlist that does not end, and for one
    /// whose last entry writes no note.
    pub fn ending(&self, base: AmbientConfig) -> Option<Ending> {
        let whole = self.whole_seconds()?;
        let last = self.entries.len() - 1;
        let entry = &self.entries[last];
        let ending = entry
            .piece
            .as_ref()?
            .ending(entry.passes?, self.config(last, base).seed)?;
        // The playlist ends as the piece does.
        Some(Ending {
            starts: whole - (ending.lasts - ending.starts),
            lasts: whole,
            ..ending
        })
    }

    /// Seconds of the fade that brings an entry in.
    pub fn fade_seconds(&self, index: usize) -> f64 {
        self.entries[index].fade
    }

    /// What entries are played with the `pass`-th time they come round,
    /// counted from 0: `base`, with another seed for each pass. An entry
    /// then gives other music every time, which is what generated music
    /// is for; one that names its seed, or a playlist that says `vary
    /// no`, is the same music each time, as a place one comes back to
    /// should be. Hand the result to [`Playlist::config`] and to
    /// [`Playlist::engine`] in place of `base`.
    pub fn on_pass(&self, base: AmbientConfig, pass: u64) -> AmbientConfig {
        if !self.varies {
            return base;
        }
        // Past every entry's own share of seeds, so that no entry is ever
        // given the music another had on an earlier pass.
        let apart = pass.wrapping_mul(self.entries.len() as u64);
        AmbientConfig {
            seed: base.seed.wrapping_add(apart),
            ..base
        }
    }

    /// How an entry is played: `base` with what the entry sets. An entry
    /// that gives no seed takes the base's plus its place, so that two
    /// entries of the same piece are not the same music.
    pub fn config(&self, index: usize, base: AmbientConfig) -> AmbientConfig {
        let entry = &self.entries[index];
        AmbientConfig {
            seed: entry.seed.unwrap_or(base.seed.wrapping_add(index as u64)),
            style: match entry.source {
                Source::Style(style) => style,
                Source::File(_) => base.style,
            },
            atmosphere: entry.atmosphere.unwrap_or(base.atmosphere),
            intensity: entry.intensity.unwrap_or(base.intensity),
            density: entry.density.unwrap_or(base.density),
            ..base
        }
    }

    /// Builds the engine of an entry that takes over from another: the
    /// same as [`Playlist::engine`], already playing. It has been run
    /// unheard for a while, so that it does not come in empty; see the
    /// module's introduction. Like it, not for the audio thread.
    pub fn entering(
        &self,
        index: usize,
        base: AmbientConfig,
        bank: Option<&SoundBank>,
    ) -> AmbientEngine {
        let entry = &self.entries[index];
        // What has a beginning is not robbed of it.
        let gathers = match (&entry.piece, &entry.source) {
            (Some(piece), _) => piece.is_generated() && !piece.is_groove(),
            (None, Source::Style(style)) => *style == Style::Ambient,
            (None, Source::File(_)) => false,
        };
        let mut engine = self.engine(index, base, bank);
        engine.warm_up(if gathers { WARMING.0 } else { WARMING.1 });
        engine
    }

    /// Builds the engine of an entry. This casts the piece and allocates:
    /// it is not for the audio thread.
    pub fn engine(
        &self,
        index: usize,
        base: AmbientConfig,
        bank: Option<&SoundBank>,
    ) -> AmbientEngine {
        let config = self.config(index, base);
        let piece = self.entries[index].piece.clone();
        match (piece, bank) {
            (piece, Some(bank)) => AmbientEngine::with_bank(config, piece, bank),
            (Some(piece), None) => AmbientEngine::with_piece(config, piece),
            (None, None) => AmbientEngine::new(config),
        }
    }
}

/// Two engines and the fade between them: one piece playing, and for the
/// length of a fade the piece that takes over.
///
/// Nothing here allocates or frees. An engine is handed in through a slot
/// and the one it replaced is handed back through another, for whoever
/// owns the deck to dispose of away from the audio thread.
pub struct Deck<E = AmbientEngine> {
    playing: E,
    entering: Option<E>,
    /// The engine a finished fade replaced, waiting to be taken away.
    retired: Option<E>,
    fade_frames: u64,
    faded: u64,
    /// How full the leaving piece was when its fade began.
    leaving_density: f32,
    scratch: Vec<f32>,
    /// By how much the two pieces are held down together, `1` for not at
    /// all, and how fast that comes back.
    held: f32,
    release: f32,
}

impl<E: BorrowMut<AmbientEngine>> Deck<E> {
    pub fn new(engine: E) -> Self {
        let engine_rate = engine.borrow().sample_rate();
        Self {
            playing: engine,
            entering: None,
            retired: None,
            fade_frames: 0,
            faded: 0,
            leaving_density: 0.0,
            scratch: vec![0.0; 2 * SCRATCH_FRAMES],
            held: 1.0,
            release: (1.0 - (-1.0 / (TOGETHER_RELEASE * f64::from(engine_rate))).exp()) as f32,
        }
    }

    /// The length of an overlap at a given sample rate.
    pub fn overlap_frames(seconds: f64, rate: u32) -> u64 {
        ((seconds.max(0.0) * f64::from(rate)) as u64).max(1)
    }

    /// Starts fading to another engine over `seconds`. The engine is
    /// taken out of `slot`, and `true` returned, only if the deck can
    /// start now: no fade under way, and the last engine replaced taken
    /// away. Otherwise the slot is left as it is, to be offered again.
    pub fn fade_to(&mut self, slot: &mut Option<E>, seconds: f64) -> bool {
        if self.entering.is_some() || self.retired.is_some() || slot.is_none() {
            return false;
        }
        self.entering = slot.take();
        self.fade_frames = Self::overlap_frames(seconds, self.playing.borrow().sample_rate());
        self.faded = 0;
        self.leaving_density = self.playing.borrow().density();
        true
    }

    /// Whether one piece is giving way to another right now.
    pub fn is_fading(&self) -> bool {
        self.entering.is_some()
    }

    /// The engine the last finished fade replaced, to be dropped away
    /// from the audio thread. Until it is taken, no new fade starts.
    pub fn take_retired(&mut self) -> Option<E> {
        self.retired.take()
    }

    /// Moves the engine the last finished fade replaced into `slot`, if
    /// there is one and the slot is free. Like [`Deck::take_retired`], for
    /// an owner that can only offer a place now and then.
    pub fn retire_into(&mut self, slot: &mut Option<E>) {
        if slot.is_none() {
            *slot = self.retired.take();
        }
    }

    /// Whether a replaced engine is waiting to be taken away.
    pub fn has_retired(&self) -> bool {
        self.retired.is_some()
    }

    /// The engine a change of mood is meant for: the one coming in, if
    /// there is one, otherwise the one playing.
    pub fn newest(&mut self) -> &mut AmbientEngine {
        self.entering
            .as_mut()
            .unwrap_or(&mut self.playing)
            .borrow_mut()
    }

    /// The sample rate of the piece playing.
    pub fn sample_rate(&self) -> u32 {
        self.playing.borrow().sample_rate()
    }

    /// Fills `out` with interleaved stereo frames. Never allocates, locks
    /// or blocks.
    pub fn render(&mut self, out: &mut [f32]) {
        let mut out = out;
        while !out.is_empty() {
            let Some(entering) = &mut self.entering else {
                self.playing.borrow_mut().render(out);
                // What a fade held down comes back; then nothing is
                // touched, and the deck is the piece itself.
                if self.held < 1.0 {
                    for pair in out.chunks_exact_mut(2) {
                        pair[0] *= self.held;
                        pair[1] *= self.held;
                        self.held += (1.0 - self.held) * self.release;
                        if self.held > 0.9999 {
                            self.held = 1.0;
                        }
                    }
                }
                return;
            };
            let left = (self.fade_frames - self.faded) as usize;
            // The fade is worked through in stretches that start at fixed
            // places along it, whatever the size of the buffers asked
            // for: the sound must not depend on how its caller cuts it.
            let into = self.faded as usize % SCRATCH_FRAMES;
            let frames = (out.len() / 2).min(SCRATCH_FRAMES - into).min(left);
            if frames == 0 {
                // A lone trailing sample: silence, as an engine gives.
                out.fill(0.0);
                return;
            }
            let (now, later) = out.split_at_mut(2 * frames);
            // The piece that leaves is asked to fall silent as it goes.
            let along = (self.faded - into as u64) as f32 / self.fade_frames as f32;
            let playing = self.playing.borrow_mut();
            playing.set_density(self.leaving_density * (1.0 - along / THINNED_BY).max(0.0));
            playing.render(now);
            let scratch = &mut self.scratch[..2 * frames];
            entering.borrow_mut().render(scratch);
            for (index, (pair, coming)) in now
                .chunks_exact_mut(2)
                .zip(scratch.chunks_exact(2))
                .enumerate()
            {
                let (leaving, arriving) =
                    levels((self.faded + index as u64) as f32 / self.fade_frames as f32);
                let left = leaving * pair[0] + arriving * coming[0];
                let right = leaving * pair[1] + arriving * coming[1];
                // Held down at once if the two together reach too high,
                // and let back up slowly.
                let peak = left.abs().max(right.abs()) * self.held;
                if peak > TOGETHER {
                    self.held *= TOGETHER / peak;
                } else {
                    self.held += (1.0 - self.held) * self.release;
                }
                pair[0] = left * self.held;
                pair[1] = right * self.held;
            }
            self.faded += frames as u64;
            if self.faded >= self.fade_frames {
                // Moved, not dropped: freeing is for another thread.
                if let Some(entered) = self.entering.take() {
                    self.retired = Some(std::mem::replace(&mut self.playing, entered));
                }
            }
            out = later;
        }
    }
}

/// The levels of the leaving and of the arriving piece, `along` a fade
/// from `0` to `1`. They overlap rather than trade places: the arriving
/// piece rises on an S-shaped curve and is there by [`ARRIVED_BY`]; the
/// leaving one sinks from [`LEAVES_FROM`] at a steady rate in decibels,
/// which is how a steady sound is heard to recede without a moment when
/// it gives way.
fn levels(along: f32) -> (f32, f32) {
    let along = along.clamp(0.0, 1.0);
    let eased = |x: f32| {
        let x = x.clamp(0.0, 1.0);
        x * x * (3.0 - 2.0 * x)
    };
    let arriving = (eased(along / ARRIVED_BY) * std::f32::consts::FRAC_PI_2).sin();
    let sunk = ((along - LEAVES_FROM) / (1.0 - LEAVES_FROM)).clamp(0.0, 1.0);
    let leaving = 10f32.powf(-LEAVING_DEPTH * sunk / 20.0)
        * (1.0 - eased((along - (1.0 - LAST_OF_IT)) / LAST_OF_IT));
    (leaving, arriving)
}

/// The finite end of a playlist, counted in frames from entry to silence.
pub struct PlaylistEnd {
    pub frame: u64,
    fade: u64,
}

impl PlaylistEnd {
    /// Applies the final fade to interleaved stereo starting at `since`.
    pub fn apply(&self, since: u64, out: &mut [f32]) {
        for (frame, pair) in out.chunks_exact_mut(2).enumerate() {
            let left = self.frame.saturating_sub(since + frame as u64);
            let gain = if left == 0 {
                0.0
            } else if left >= self.fade {
                1.0
            } else {
                let along = left as f32 / self.fade as f32;
                0.5 - 0.5 * (std::f32::consts::PI * along).cos()
            };
            pair[0] *= gain;
            pair[1] *= gain;
        }
    }
}

/// A playlist played by the clock into a buffer: each entry for its
/// minutes, each change over its fade.
///
/// It builds the engine of an entry when its turn comes, which allocates:
/// this is for rendering to a file. To play a playlist live, build each
/// engine on another thread and hand it to the player.
pub struct PlaylistRun<'a> {
    playlist: &'a Playlist,
    base: AmbientConfig,
    bank: Option<&'a SoundBank>,
    deck: Deck,
    index: usize,
    /// Frames since the entry playing started to come in.
    since: u64,
    /// How many times each entry has come round.
    passes: Vec<u64>,
    /// Whether the entry playing took over from another.
    came_in: bool,
}

impl<'a> PlaylistRun<'a> {
    /// Whether the playlist has ended: its last entry has been played to
    /// its end, and what is rendered from now on is silence. A playlist
    /// that repeats, or whose last entry is left by the clock, never is.
    pub fn is_over(&self) -> bool {
        self.ending().is_some_and(|end| self.since >= end.frame)
    }

    fn ending(&self) -> Option<PlaylistEnd> {
        self.playlist
            .end_frames(self.index, self.came_in, self.deck.sample_rate())
    }

    /// Legacy offline constructor. File entries must already be loaded
    /// to play their scores; unresolved ones use the generated engine.
    /// For host-resolved input, use [`ResolvedPlaylist::start_offline`].
    pub fn new(playlist: &'a Playlist, base: AmbientConfig, bank: Option<&'a SoundBank>) -> Self {
        Self {
            deck: Deck::new(playlist.engine(0, base, bank)),
            playlist,
            base,
            bank,
            index: 0,
            since: 0,
            // The first entry is on its first pass already.
            passes: (0..playlist.len())
                .map(|index| u64::from(index == 0))
                .collect(),
            came_in: false,
        }
    }

    /// The entry playing, or coming in.
    pub fn index(&self) -> usize {
        self.index
    }

    pub fn sample_rate(&self) -> u32 {
        self.deck.sample_rate()
    }

    /// Fills `out` with interleaved Float32 stereo, moving on at each
    /// entry's transition. Offline only: crossings can prepare, allocate
    /// and drop engines. For live playback use a prepared [`Deck`].
    pub fn render(&mut self, out: &mut [f32]) {
        let rate = self.deck.sample_rate();
        let mut out = out;
        while !out.is_empty() {
            // The engine a finished fade replaced is dropped here.
            drop(self.deck.take_retired());
            let due = self.playlist.transition_frame(self.index, rate);
            if self.since >= due && !self.deck.is_fading() {
                if let Some(next) = self.playlist.after(self.index) {
                    let base = self.playlist.on_pass(self.base, self.passes[next]);
                    let mut engine = Some(self.playlist.entering(next, base, self.bank));
                    if self
                        .deck
                        .fade_to(&mut engine, self.playlist.fade_seconds(next))
                    {
                        self.index = next;
                        self.came_in = true;
                        self.since = 0;
                        self.passes[next] += 1;
                        continue;
                    }
                }
            }
            // Up to the moment the next entry is due, so that the change
            // falls on the same frame however the buffer is cut.
            let available = (out.len() / 2) as u64;
            let frames = match due.saturating_sub(self.since) {
                // Nothing follows, or the deck is busy: no change to wait
                // for.
                0 => available,
                until => until.min(available),
            } as usize;
            if frames == 0 {
                // A lone trailing sample: silence, as an engine gives.
                out.fill(0.0);
                return;
            }
            let (now, later) = out.split_at_mut(2 * frames);
            self.deck.render(now);
            // The last entry of a playlist that ends goes down to silence
            // as it reaches its end, and stays there.
            if let Some(end) = self.ending() {
                end.apply(self.since, now);
            }
            self.since += frames as u64;
            out = later;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 8_000;

    const LIST: &str = "format 1
        title An evening   # with a comment
        fade 20
        minutes 4

        [still]
        style ambient
        atmosphere forest
        density 0.8

        [band]
        style lofi
        minutes 2
        fade 5
        seed 9
        intensity 0.7";

    #[test]
    fn playlists_accept_the_four_exact_reading_style_names() {
        for (name, want) in [
            ("ambient", Style::Ambient),
            ("lofi", Style::Lofi),
            ("folk", Style::Folk),
            ("pulse", Style::Pulse),
        ] {
            let list = Playlist::parse(&format!("format 1\n[reading]\nstyle {name}")).unwrap();
            assert_eq!(list.config(0, AmbientConfig::default()).style, want);
        }
        for unknown in ["Folk", "electronic"] {
            assert!(Playlist::parse(&format!("format 1\n[reading]\nstyle {unknown}")).is_err());
        }
    }

    fn error(text: &str) -> PieceError {
        Playlist::parse(text).expect_err("this playlist should be refused")
    }

    #[test]
    fn a_playlist_reads_as_it_is_written() {
        let playlist = Playlist::parse(LIST).expect("a playlist");
        assert_eq!(playlist.title(), "An evening");
        assert_eq!(
            playlist.entries(),
            vec![("still", 4.0, 20.0), ("band", 2.0, 5.0)]
        );
        // What an entry leaves out is the playlist's own, then the
        // player's.
        let base = AmbientConfig {
            seed: 100,
            sample_rate: RATE,
            intensity: 0.3,
            ..AmbientConfig::default()
        };
        let still = playlist.config(0, base);
        assert_eq!(
            (still.style, still.density, still.intensity),
            (Style::Ambient, 0.8, 0.3)
        );
        assert_eq!(still.atmosphere, Atmosphere::named("forest").unwrap());
        let band = playlist.config(1, base);
        assert_eq!(
            (band.style, band.seed, band.intensity),
            (Style::Lofi, 9, 0.7)
        );
        assert_eq!(band.density, base.density);
        // Two entries without a seed are not the same music.
        let unseeded = Playlist::parse("[a]\nstyle ambient\n[b]\nstyle ambient").unwrap();
        assert_ne!(unseeded.config(0, base).seed, unseeded.config(1, base).seed);
    }

    #[test]
    fn an_entry_is_other_music_each_time_it_comes_round_unless_it_names_its_seed() {
        let text = "[a]\nstyle ambient\n[b]\nstyle ambient\n[home]\nstyle ambient\nseed 7";
        let playlist = Playlist::parse(text).unwrap();
        let base = AmbientConfig {
            seed: 100,
            sample_rate: RATE,
            ..AmbientConfig::default()
        };
        let seed =
            |index: usize, pass: u64| playlist.config(index, playlist.on_pass(base, pass)).seed;
        // The first time round is what it always was.
        assert_eq!((seed(0, 0), seed(1, 0)), (100, 101));
        // No entry is ever given a seed it or another has had.
        let mut seen = Vec::new();
        for pass in 0..50 {
            for index in 0..2 {
                assert!(!seen.contains(&seed(index, pass)), "pass {pass}");
                seen.push(seed(index, pass));
            }
            // A place that names its seed is the same place every time.
            assert_eq!(seed(2, pass), 7);
        }
        // And a playlist can ask that nothing vary.
        let fixed = Playlist::parse(&format!("vary no\n{text}")).unwrap();
        assert_eq!(fixed.config(0, fixed.on_pass(base, 9)).seed, 100);
        assert!(Playlist::parse("vary maybe\n[a]\nstyle ambient").is_err());
    }

    #[test]
    fn entries_are_found_by_name_or_number_and_follow_one_another() {
        let playlist = Playlist::parse(LIST).unwrap();
        assert_eq!(playlist.find("band"), Some(1));
        assert_eq!(playlist.find("1"), Some(0));
        assert_eq!(playlist.find("3"), None);
        assert_eq!(playlist.find("nowhere"), None);
        // It repeats unless told otherwise.
        assert_eq!((playlist.after(0), playlist.after(1)), (Some(1), Some(0)));
        assert_eq!((playlist.before(0), playlist.before(1)), (1, 0));
        let once = Playlist::parse(&LIST.replace("fade 20", "fade 20\nrepeat no")).unwrap();
        assert_eq!(once.after(1), None);
    }

    #[test]
    fn a_playlist_is_refused_with_the_line_and_what_to_change() {
        let with = |from: &str, to: &str| LIST.replace(from, to);
        for (text, line, said) in [
            (with("format 1", "format 2"), 1, "reads format 1"),
            (with("fade 20", "fade 2000"), 3, "a fade goes from 0 to 600"),
            (with("minutes 4", "minutes 0"), 4, "the minutes of an entry"),
            (with("style lofi", "style jazz"), 12, "is not a style"),
            (
                with("atmosphere forest", "atmosphere beach"),
                8,
                "is not an atmosphere",
            ),
            (
                with("density 0.8", "density 3"),
                9,
                "a density goes from 0 to 1",
            ),
            (
                with("seed 9", "colour blue"),
                15,
                "means nothing in an entry",
            ),
            (with("title An evening", "speed 3"), 2, "means nothing here"),
            (with("[band]", "[still]"), 11, "two entries called"),
            (with("style lofi", ""), 11, "does not say what it plays"),
            ("format 1\ntitle Empty".to_string(), 0, "has no entry"),
        ] {
            let error = error(&text);
            assert!(error.message.contains(said), "{said}: {error}");
            assert_eq!(error.line, line, "{said}");
        }
    }

    #[test]
    fn piece_files_are_read_from_the_playlists_folder_or_refused_by_name() {
        let folder =
            std::env::temp_dir().join(format!("traceline-playlist-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("pieces")).unwrap();
        std::fs::write(
            folder.join("pieces/one.txt"),
            "tempo 120\n[a]\nbars 1\nlead: a4:16",
        )
        .unwrap();
        std::fs::write(folder.join("pieces/bad.txt"), "[a]\nlead: a4:16").unwrap();
        std::fs::write(folder.join("list.txt"), "[one]\npiece pieces/one.txt").unwrap();
        let playlist = Playlist::open(folder.join("list.txt")).expect("a playlist and its piece");
        assert!(playlist.entries[0].piece.is_some());

        std::fs::write(folder.join("list.txt"), "[gone]\npiece pieces/none.txt").unwrap();
        let missing = Playlist::open(folder.join("list.txt")).unwrap_err();
        assert!(missing.contains("entry « gone »"), "{missing}");
        std::fs::write(folder.join("list.txt"), "[wrong]\npiece pieces/bad.txt").unwrap();
        let wrong = Playlist::open(folder.join("list.txt")).unwrap_err();
        assert!(
            wrong.contains("entry « wrong »") && wrong.contains("bars"),
            "{wrong}"
        );
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    #[ignore = "requires the verified score pack"]
    fn catalog_the_second_album_plays_its_three_parts_once_each() {
        let album =
            Playlist::open(crate::catalog_root().join("playlists/solstice.txt")).expect("Solstice");
        assert_eq!(album.len(), 3);
        assert!((0..album.len()).all(|index| album.entries[index].passes == Some(1)));
    }

    #[test]
    #[ignore = "requires the verified score pack"]
    fn catalog_the_piece_in_four_parts_plays_each_once() {
        let piece = Playlist::open(crate::catalog_root().join("playlists/blazing-rides.txt"))
            .expect("Blazing Rides");
        assert_eq!(piece.len(), 4);
        assert!((0..piece.len()).all(|index| piece.entries[index].passes == Some(1)));
    }

    #[test]
    #[ignore = "requires the verified score pack"]
    fn catalog_an_entry_counted_in_passes_is_left_as_its_piece_ends() {
        let album =
            Playlist::open(crate::catalog_root().join("playlists/nebula.txt")).expect("the album");
        // Nebula: a dawn of eight bars and an air of sixteen heard once,
        // then thirty-two bars that come round, at 104 to the minute.
        let bar = 16.0 * 15.0 / 104.0;
        let piece = Piece::open(crate::catalog_root().join("pieces/nebula-1.txt")).unwrap();
        assert!((piece.pass_seconds(1).unwrap() - 56.0 * bar).abs() < 1e-9);
        assert!((piece.pass_seconds(2).unwrap() - 88.0 * bar).abs() < 1e-9);
        // The first entry is left so that the fade to the second ends
        // with the piece's second pass: the next part comes in over its
        // last section, and the piece is gone before it starts again.
        let fade = album.fade_seconds(1);
        assert!((album.seconds(0) - (88.0 * bar - WARMING.1 - fade)).abs() < 1e-9);
        // What it shows is that time, in minutes.
        assert!((album.entries()[0].1 * 60.0 - album.seconds(0)).abs() < 1e-9);
        // Every part of the album ends on a section quiet enough to be
        // left over: none is cut by the clock.
        assert!((0..album.len()).all(|index| album.entries[index].passes == Some(2)));
    }

    #[test]
    fn a_relative_score_plays_one_pass_before_the_next_entry() {
        // TRA-156: retain the pass and relative-path contract without the catalog.
        let list = Playlist::open(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/fixtures/playlists/morning.txt"
        ))
        .unwrap();
        assert_eq!(list.len(), 2);
        // Twelve bars at 80, minus the three-second warm-in and two-second fade.
        assert!((list.seconds(0) - 31.0).abs() < 1e-9);
        // Passes and minutes are two ways to leave, and a style has no
        // end to count to.
        let both = Playlist::parse("[a]\npiece a.txt\nminutes 3\npasses 2").unwrap_err();
        assert!(
            both.message.contains("not both") && both.line == 4,
            "{both}"
        );
        let style = Playlist::parse("[a]\nstyle ambient\npasses 2").unwrap_err();
        assert!(style.message.contains("has no end"), "{style}");
        let many = Playlist::parse("[a]\npiece a.txt\npasses 0").unwrap_err();
        assert!(many.message.contains("1 to 64"), "{many}");
    }

    #[test]
    fn a_playlist_that_ends_goes_down_to_silence_at_the_end_of_its_last_piece() {
        // Two short written pieces, each played once through, and no
        // repeat: an album in miniature.
        let folder =
            std::env::temp_dir().join(format!("traceline-ambient-ends-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let piece = "format 1\ntempo 240\n[a]\nbars 4\nstrings: [a2 e3 a3]:32\n[b]\nbars 4\nwind 0.4\nstrings: [a2 e3 a3]:32";
        std::fs::write(folder.join("one.txt"), piece).unwrap();
        std::fs::write(folder.join("two.txt"), piece).unwrap();
        let list = "format 1\nfade 1\nrepeat no\n[one]\npiece one.txt\npasses 1\n[two]\npiece two.txt\npasses 1";
        std::fs::write(folder.join("list.txt"), list).unwrap();
        let playlist = Playlist::open(folder.join("list.txt")).unwrap();
        std::fs::remove_dir_all(&folder).unwrap();
        // Eight bars at 240 are eight seconds. The first is left a fade
        // and a warm-up early; the second, warmed up, is that far in.
        assert!((playlist.seconds(0) - (8.0 - WARMING.1 - 1.0)).abs() < 1e-9);
        assert_eq!(playlist.ends_in(0, false), None);
        assert!((playlist.ends_in(1, true).unwrap() - (8.0 - WARMING.1)).abs() < 1e-9);
        let whole = playlist.whole_seconds().unwrap();
        assert!((whole - (8.0 - WARMING.1 - 1.0 + 8.0 - WARMING.1)).abs() < 1e-9);
        // Rendered: sound up to the end, then nothing at all, however
        // the buffer is cut.
        let config = AmbientConfig {
            sample_rate: 32_000,
            ..AmbientConfig::default()
        };
        let render = |block: usize| -> (Vec<f32>, bool) {
            let mut run = PlaylistRun::new(&playlist, config, None);
            let mut out = vec![0.0f32; 2 * 32_000 * 11];
            for chunk in out.chunks_mut(2 * block) {
                run.render(chunk);
            }
            (out, run.is_over())
        };
        let (out, over) = render(1024);
        assert!(over);
        let end = 2 * (whole * 32_000.0) as usize;
        assert!(out[end..].iter().all(|sample| *sample == 0.0));
        let before = &out[end - 2 * 32_000..end - 2 * 16_000];
        assert!(before.iter().any(|sample| sample.abs() > 1e-4));
        assert_eq!(out, render(333).0);
        // The last thing written is the chord the strings say again half
        // way through the last section: two seconds before the end, of
        // the piece and so of the playlist.
        let ending = playlist.ending(config).expect("a last chord");
        assert!((ending.lasts - whole).abs() < 1e-9);
        assert!((ending.starts - (whole - 2.0)).abs() < 1e-9, "{ending:?}");
        assert_eq!(
            (ending.section.as_str(), ending.bar, ending.track),
            ("b", 3, "strings")
        );
        // A playlist that repeats never ends.
        let round = Playlist::parse(&list.replace("repeat no\n", "")).unwrap();
        assert_eq!(round.whole_seconds(), None);
        assert_eq!(round.ending(config), None);
    }

    #[test]
    #[ignore = "requires the verified score pack"]
    fn catalog_playlists_resolve_all_relative_score_paths() {
        let folder = crate::catalog_root().join("playlists");
        let mut count = 0;
        for entry in folder.read_dir().unwrap() {
            let path = entry.unwrap().path();
            let playlist =
                Playlist::open(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
            match path.file_name().unwrap().to_str().unwrap() {
                "evening.txt" => assert_eq!(
                    (playlist.title(), playlist.len()),
                    ("An evening of writing", 6)
                ),
                "adventure.txt" => {
                    assert_eq!((playlist.title(), playlist.len()), ("An adventure", 6))
                }
                _ => assert!(!playlist.is_empty()),
            }
            count += 1;
        }
        assert_eq!(count, 10, "TRA-156: all v1 catalog playlists are checked");
    }

    #[test]
    fn the_playlist_example_is_accepted_in_both_languages() {
        // The reference shows the same playlist in both languages.
        let example = |document: &str| -> String {
            let from = document.find("```text\nformat 1").expect("an example") + 8;
            let to = from + document[from..].find("```").expect("its end");
            document[from..to].to_string()
        };
        let english = example(include_str!("../docs/playlist.md"));
        assert_eq!(english, example(include_str!("../docs/playlist.fr.md")));
        assert_eq!(Playlist::parse(&english).expect("the example").len(), 3);
    }

    #[test]
    fn the_arriving_piece_is_there_before_the_leaving_one_has_gone() {
        assert_eq!(levels(0.0), (1.0, 0.0));
        let (leaving, arriving) = levels(1.0);
        assert!(leaving.abs() < 1e-6 && (arriving - 1.0).abs() < 1e-6);
        let decibels = |level: f32| 20.0 * level.log10();
        let mut before = levels(0.0);
        for step in 1..=200 {
            let along = step as f32 / 200.0;
            let now = levels(along);
            // Never a step back, either way.
            assert!(now.0 <= before.0 && now.1 >= before.1, "at {along}");
            // The leaving piece sinks evenly: over any two-hundredth of
            // the fade before its last moments, by the same fraction of
            // a decibel, never by a drop.
            if along > LEAVES_FROM && along < 1.0 - LAST_OF_IT {
                let sinks = decibels(before.0) - decibels(now.0);
                assert!((0.0..0.25).contains(&sinks), "at {along}: {sinks} dB");
            }
            // And there is never a hole: one of the two is always most
            // of the way up.
            assert!(now.0.max(now.1) > 0.6, "at {along}: {now:?}");
            before = now;
        }
        // It starts slowly: a twentieth of the way in, the arriving piece
        // is barely there and the leaving one untouched.
        assert!(levels(0.05).1 < 0.05 && levels(0.05).0 == 1.0);
        // By six tenths the arriving piece is at its level, while the
        // leaving one, well down, still has a third of the fade to go.
        assert!(levels(ARRIVED_BY).1 > 0.999);
        let (leaving, _) = levels(ARRIVED_BY);
        assert!(decibels(leaving) < -12.0 && decibels(leaving) > -24.0);
    }

    fn engine(seed: u64, style: Style) -> AmbientEngine {
        AmbientEngine::new(AmbientConfig {
            seed,
            style,
            sample_rate: RATE,
            density: 0.9,
            ..AmbientConfig::default()
        })
    }

    fn seconds_of(deck: &mut Deck, seconds: usize, block_frames: usize) -> Vec<f32> {
        let mut out = vec![0.0; seconds * RATE as usize * 2];
        for block in out.chunks_mut(block_frames * 2) {
            deck.render(block);
        }
        out
    }

    #[test]
    fn a_deck_with_one_piece_is_that_piece() {
        let mut alone = engine(3, Style::Ambient);
        let mut expected = vec![0.0; 5 * RATE as usize * 2];
        alone.render(&mut expected);
        assert_eq!(
            seconds_of(&mut Deck::new(engine(3, Style::Ambient)), 5, 512),
            expected
        );
    }

    #[test]
    fn a_fade_goes_from_one_piece_to_the_other_and_hands_the_first_back() {
        let fade = |block_frames: usize| {
            let mut deck = Deck::new(engine(3, Style::Ambient));
            let mut out = seconds_of(&mut deck, 4, block_frames);
            let mut next = Some(engine(8, Style::Lofi));
            assert!(deck.fade_to(&mut next, 6.0));
            assert!(next.is_none() && deck.is_fading());
            // A second request waits its turn.
            let mut third = Some(engine(1, Style::Ambient));
            assert!(!deck.fade_to(&mut third, 1.0));
            assert!(third.is_some());
            out.extend(seconds_of(&mut deck, 10, block_frames));
            (deck, out)
        };
        let (mut deck, out) = fade(512);
        assert!(out
            .iter()
            .all(|sample| sample.is_finite() && sample.abs() <= 1.0));
        assert!(!deck.is_fading());
        // Once over, what plays is the second piece and nothing else: the
        // same as that piece played alone from the moment it came in.
        let mut alone = engine(8, Style::Lofi);
        let mut expected = vec![0.0; 10 * RATE as usize * 2];
        alone.render(&mut expected);
        let at = |second: usize| second * RATE as usize * 2;
        assert_eq!(out[at(4 + 6)..], expected[at(6)..]);
        // Until the first is taken away, no new fade starts; then one does.
        let mut third = Some(engine(1, Style::Ambient));
        assert!(!deck.fade_to(&mut third, 1.0));
        assert!(deck.take_retired().is_some());
        assert!(deck.fade_to(&mut third, 1.0));
        // And however the buffer is cut, it is the same sound.
        assert_eq!(out, fade(64).1);
        assert_eq!(out, fade(477).1);
    }

    #[test]
    fn a_playlist_runs_by_the_clock_through_its_entries_and_round_again() {
        let text =
            "fade 2\nminutes 0.1\n[a]\nstyle ambient\ndensity 0.9\n[b]\nstyle lofi\ndensity 0.9";
        let playlist = Playlist::parse(text).unwrap();
        let base = AmbientConfig {
            seed: 5,
            sample_rate: RATE,
            ..AmbientConfig::default()
        };
        let render = |block_frames: usize| {
            let mut run = PlaylistRun::new(&playlist, base, None);
            let mut out = vec![0.0; 20 * RATE as usize * 2];
            let mut seen = Vec::new();
            for block in out.chunks_mut(block_frames * 2) {
                run.render(block);
                if seen.last() != Some(&run.index()) {
                    seen.push(run.index());
                }
            }
            (out, seen)
        };
        // Six seconds each: a, then b, then a again, and b.
        let (out, seen) = render(500);
        assert_eq!(seen, vec![0, 1, 0, 1]);
        assert!(out
            .iter()
            .all(|sample| sample.is_finite() && sample.abs() <= 1.0));
        // The second time round, « a » is other music than the first.
        let at = |second: usize| second * RATE as usize * 2;
        assert_ne!(out[at(2)..at(5)], out[at(14)..at(17)]);
        let fixed = Playlist::parse(&format!("vary no\n{text}")).unwrap();
        let mut run = PlaylistRun::new(&fixed, base, None);
        let mut same = vec![0.0; 20 * RATE as usize * 2];
        run.render(&mut same);
        // What is asked not to vary starts again from the same seed.
        assert_eq!(same[..at(6)], out[..at(6)]);
        // The first six seconds are the first entry alone.
        let mut alone = playlist.engine(0, base, None);
        let mut expected = vec![0.0; 6 * RATE as usize * 2];
        alone.render(&mut expected);
        assert_eq!(out[..expected.len()], expected[..]);
        // The changes fall on the same frame however the buffer is cut.
        assert_eq!(out, render(64).0);
        assert_eq!(out, render(1231).0);
        // A playlist that does not repeat stays on its last entry.
        let once = Playlist::parse(&format!("repeat no\n{text}")).unwrap();
        let mut run = PlaylistRun::new(&once, base, None);
        let mut out = vec![0.0; 20 * RATE as usize * 2];
        run.render(&mut out);
        assert_eq!(run.index(), 1);
    }
}
