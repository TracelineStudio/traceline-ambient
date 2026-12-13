use crate::markers::{CaptureContext, Identity, Ledger, SaveWarning};
use std::path::{Path, PathBuf};
use traceline_score::{Heard, Piece, Player, PositionReader};

#[derive(Clone, Copy)]
pub enum CompanionScope {
    AsNamed,
    #[cfg(target_os = "macos")]
    BesideScore,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Empty,
    Ready,
    Starting,
    Preparing,
    Playing,
    Paused,
    Stopping,
    Stopped,
}

impl State {
    pub fn label(self) -> &'static str {
        match self {
            Self::Empty => "No score loaded",
            Self::Ready => "Ready",
            Self::Starting => "Starting…",
            Self::Preparing => "Preparing replay…",
            Self::Playing => "Playing",
            Self::Paused => "Paused",
            Self::Stopping => "Stopping…",
            Self::Stopped => "Stopped",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Display {
    pub title: String,
    pub revision: u64,
    pub state: State,
    pub seconds: u64,
    pub section: Option<String>,
    pub volume: u8,
    pub error: Option<String>,
    pub finder_watch_warning: Option<String>,
    pub glitches: u64,
    pub worst_load: f32,
    pub callbacks: u64,
    pub late: u64,
    pub path: Option<PathBuf>,
    pub ledger: std::sync::Arc<Ledger>,
    pub save_warnings: std::sync::Arc<Vec<SaveWarning>>,
    pub position: Option<PositionReader>,
    pub context: Option<CaptureContext>,
    /// The section the piece stays in, by its place among the score's.
    pub looped: Option<usize>,
    pub heard: Heard,
    /// The score's sounds by name, each with what it is in a `Heard`.
    pub sounds: std::sync::Arc<Vec<(String, Heard)>>,
    /// How many saved versions took the place of the opened one.
    pub reloads: u64,
    /// Where to listen in the harmony of what the score writes.
    pub listen: std::sync::Arc<Vec<String>>,
}

impl Default for Display {
    fn default() -> Self {
        Self {
            title: "Open a text score to begin".into(),
            revision: 0,
            state: State::Empty,
            seconds: 0,
            section: None,
            volume: 50,
            error: None,
            finder_watch_warning: None,
            glitches: 0,
            worst_load: 0.0,
            callbacks: 0,
            late: 0,
            path: None,
            ledger: std::sync::Arc::new(Ledger::default()),
            save_warnings: std::sync::Arc::new(Vec::new()),
            position: None,
            context: None,
            looped: None,
            heard: Heard::ALL,
            sounds: std::sync::Arc::new(Vec::new()),
            reloads: 0,
            listen: std::sync::Arc::new(Vec::new()),
        }
    }
}

/// A take's added note is looked for where it sounds this many steps or
/// more with the note it is a semitone from: what `check` looks for unless told otherwise.
const ADDED_STEPS: usize = 4;

/// Where to listen in the harmony of what a piece writes, a line for each
/// place: a chord that starts over a bass note it lacks, a note a take
/// adds a semitone from another. The engine reads it from the text, and
/// nothing is rendered for it. These are places to listen, not faults.
fn listen(piece: &Piece) -> Vec<String> {
    let (off, looked) = piece.bass_off_chord();
    let mut lines = Vec::new();
    if looked > 0 && off.is_empty() {
        lines.push(format!(
            "The bass is on the chord at each of the {looked} places a chord starts over it."
        ));
    }
    lines.extend(off.into_iter().map(|found| {
        format!(
            "{}, bar {}: {} starts over a bass {} it does not have ({} of {looked} chord starts). It may be meant, as another chord.",
            found.section, found.bar, found.chord, found.bass, found.times
        )
    }));
    lines.extend(piece.added_by_takes(ADDED_STEPS).into_iter().map(|found| {
        format!(
            "{}, bar {}: a take of {} adds {} {} {} {}, for {:.2}s, in {} of {} takes. Stay on the section to hear it.",
            found.section,
            found.bar,
            found.line,
            found.note,
            if found.above { "over" } else { "under" },
            found.against.0,
            found.against.1,
            found.seconds,
            found.takes.0,
            found.takes.1
        )
    }));
    lines
}

impl Display {
    pub fn refresh_if_current(&mut self, reading: Self, pending_revision: u64) -> bool {
        // A queued reading cannot end replay preparation or undo a newer control request.
        if reading.revision < pending_revision {
            return false;
        }
        self.refresh_playback(reading);
        true
    }

    pub fn refresh_playback(&mut self, reading: Self) {
        // A delayed worker reading must not undo volume keys already pressed in the window.
        let requested_volume = self.volume;
        *self = reading;
        self.volume = requested_volume;
    }
}

pub struct Score {
    pub piece: Piece,
    pub title: String,
    pub sections: Vec<String>,
    pub sounds: Vec<(String, Heard)>,
    pub listen: Vec<String>,
    pub path: PathBuf,
    pub identity: Identity,
    #[cfg(target_os = "macos")]
    pub finder_folder: Option<crate::finder_files::Folder>,
}

impl Score {
    pub fn context(&self) -> CaptureContext {
        CaptureContext {
            title: self.title.clone(),
            sections: self.sections.clone(),
            identity: self.identity.clone(),
        }
    }

    #[cfg(test)]
    pub fn read(path: &Path) -> Result<Self, String> {
        Self::read_saying(
            path,
            "Choose a readable score and keep its album file beside it.",
        )
    }

    /// Reads a score; `advice` follows the parser's own error, since what to do next depends on who asked.
    pub fn read_saying(path: &Path, advice: &str) -> Result<Self, String> {
        let absolute = if path.is_absolute() {
            path.to_path_buf()
        } else {
            std::env::current_dir()
                .map_err(|error| error.to_string())?
                .join(path)
        };
        // Resolve the directory, not the score link: its adjacent album belongs to the opened filename.
        let parent = absolute
            .parent()
            .ok_or("The score needs a containing folder.")?
            .canonicalize()
            .map_err(|error| {
                format!("Could not read score folder: {error}. Choose a readable score.")
            })?;
        let path = parent.join(absolute.file_name().ok_or("Choose a score file.")?);
        // Keep the parser's line-numbered error ahead of a fingerprint failure.
        let identity = Identity::read(&path);
        let piece = Piece::open(&path).map_err(|error| format!("{error}. {advice}"))?;
        let identity = identity?;
        if identity != Identity::read(&path)? {
            return Err("The score or album changed while loading. Open it again to capture its current version.".into());
        }
        Ok(Self::from_file_piece(piece, path, identity))
    }

    #[cfg(target_os = "macos")]
    pub fn read_finder(
        files: crate::finder_files::FinderFiles,
    ) -> Result<Self, crate::finder_files::LoadError> {
        let path = files.path.clone();
        let folder = files.folder.clone();
        let (piece, identity) = files.parse()?;
        let mut score = Self::from_file_piece(piece, path, identity);
        score.finder_folder = Some(folder);
        Ok(score)
    }

    fn from_file_piece(piece: Piece, path: PathBuf, identity: Identity) -> Self {
        let mut score = Self::from_piece(
            piece,
            path.file_stem()
                .and_then(|name| name.to_str())
                .unwrap_or("Untitled"),
        );
        score.path = path;
        score.identity = identity;
        score
    }

    fn from_piece(piece: Piece, fallback: &str) -> Self {
        let title = if piece.title().is_empty() {
            fallback
        } else {
            piece.title()
        }
        .to_owned();
        let sections = piece
            .sections()
            .into_iter()
            .map(|(name, _)| name.to_owned())
            .collect();
        // The names are the engine's, and only those the piece gives
        // something to play; a name it would not take back is left out.
        let sounds = Heard::used(&piece)
            .into_iter()
            .filter_map(|name| {
                let heard = Heard::only(Some(&piece), &[name.as_str()]).ok()?;
                Some((name, heard))
            })
            .collect();
        Self {
            listen: listen(&piece),
            piece,
            title,
            sections,
            sounds,
            path: PathBuf::new(),
            #[cfg(target_os = "macos")]
            finder_folder: None,
            identity: Identity {
                engine: env!("TRACELINE_ENGINE_ID").into(),
                sources: Vec::new(),
            },
        }
    }
}

pub struct Session {
    pub display: Display,
    pub score: Option<Score>,
}

impl Session {
    pub fn new() -> Self {
        Self {
            display: Display::default(),
            score: None,
        }
    }

    // The old score and stream remain usable until the replacement has parsed.
    pub fn accept(&mut self, result: Result<Score, String>) -> bool {
        match result {
            Ok(score) => {
                self.display.title = score.title.clone();
                self.display.path = Some(score.path.clone());
                self.display.context = Some(score.context());
                self.display.position = None;
                self.display.state = State::Ready;
                self.display.seconds = 0;
                self.display.section = None;
                self.display.error = None;
                self.display.finder_watch_warning = None;
                self.display.glitches = 0;
                self.display.worst_load = 0.0;
                self.display.callbacks = 0;
                self.display.late = 0;
                self.display.looped = None;
                self.display.heard = Heard::ALL;
                self.display.sounds = std::sync::Arc::new(score.sounds.clone());
                self.display.reloads = 0;
                self.display.listen = std::sync::Arc::new(score.listen.clone());
                self.score = Some(score);
                true
            }
            Err(error) => {
                self.display.error = Some(error);
                false
            }
        }
    }

    pub fn reload_notice(&mut self, warning: Option<String>) {
        #[cfg(target_os = "macos")]
        if self
            .score
            .as_ref()
            .is_some_and(|score| score.finder_folder.is_some())
        {
            self.display.finder_watch_warning = warning;
            return;
        }
        self.display.error = warning;
    }

    /// Takes a saved version of the score that is open: the place, the
    /// state and the choice of sounds are kept. Returns `false` when the
    /// section stayed in is gone, and with it the loop.
    pub fn reload(&mut self, score: Score) -> bool {
        self.display.title = score.title.clone();
        self.display.context = Some(score.context());
        self.display.sounds = std::sync::Arc::new(score.sounds.clone());
        self.reload_notice(None);
        self.display.reloads += 1;
        self.display.listen = std::sync::Arc::new(score.listen.clone());
        let kept = self
            .display
            .looped
            .is_none_or(|section| section < score.sections.len());
        if !kept {
            self.display.looped = None;
        }
        self.score = Some(score);
        kept
    }

    pub fn observe(&mut self, player: &Player) {
        self.display.seconds = player.piece_frames() / u64::from(player.sample_rate());
        self.display.section = player
            .place()
            .and_then(|(index, _)| self.score.as_ref()?.sections.get(index).cloned());
        self.display.glitches = player.glitches();
        let load = player.load();
        self.display.worst_load = load.worst;
        self.display.callbacks = load.callbacks;
        self.display.late = load.late;
    }
}

pub fn elapsed(seconds: u64) -> String {
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    const STRINGS: &str = include_str!("../../ambient/fixtures/pieces/strings.txt");
    fn fixture(name: &str) -> Result<Score, String> {
        Score::read(
            &Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../ambient/fixtures/pieces")
                .join(name),
        )
    }

    #[test]
    fn score_filenames_accept_tlambient_txt_and_unrestricted_paths() {
        // Approved naming convention: suffixes must not change a score's title or sections.
        struct Copies(PathBuf);
        impl Drop for Copies {
            fn drop(&mut self) {
                std::fs::remove_dir_all(&self.0).unwrap();
            }
        }
        let directory =
            std::env::temp_dir().join(format!("traceline-score-suffixes-{}", std::process::id()));
        std::fs::create_dir(&directory).unwrap();
        let copies = Copies(directory);
        let source =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../ambient/fixtures/pieces/courtyard.txt");
        for filename in [
            "courtyard.txt",
            "courtyard.tlambient",
            "courtyard.tla",
            "courtyard",
        ] {
            let path = copies.0.join(filename);
            std::fs::copy(&source, &path).unwrap();
            let score = Score::read(&path).unwrap();
            assert_eq!(score.title, "Courtyard", "{filename}");
            assert_eq!(score.sections, ["shade", "steps"], "{filename}");
            assert_eq!(score.path.file_name(), path.file_name());
        }
    }

    #[test]
    fn failed_open_preserves_the_playable_score_and_position() {
        // Approved player scope: a bad file must not replace or stop the current piece.
        let mut session = Session::new();
        assert!(
            session.accept(fixture("morning.txt")),
            "{:?}",
            session.display.error
        );
        session.display.state = State::Playing;
        session.display.seconds = 24;
        session.display.section = Some("Line".into());
        let bad = STRINGS.replacen("format 1", "format 999", 1);
        assert!(
            !session.accept(
                Piece::parse(&bad)
                    .map(|piece| Score::from_piece(piece, "broken"))
                    .map_err(|error| error.to_string())
            )
        );
        assert_eq!(session.display.title, "Morning window");
        assert_eq!(
            session.score.as_ref().unwrap().piece.title(),
            "Morning window"
        );
        assert_eq!(session.display.state, State::Playing);
        assert_eq!(session.display.seconds, 24);
        assert_eq!(session.display.section.as_deref(), Some("Line"));
        let error = session.display.error.as_ref().unwrap();
        assert!(error.contains("line"));
        assert!(error.contains("format"));
    }

    #[test]
    fn successful_open_is_ready_at_zero_and_keeps_volume() {
        // Approved player scope: opening a valid score stops, but never autoplays it.
        let mut session = Session::new();
        assert!(
            session.accept(fixture("morning.txt")),
            "{:?}",
            session.display.error
        );
        session.display.state = State::Playing;
        session.display.seconds = 24;
        session.display.volume = 35;
        session.display.error = Some("Previous file was unreadable".into());
        assert!(
            session.accept(fixture("strings.txt")),
            "{:?}",
            session.display.error
        );
        assert_eq!(session.display.title, "String loft");
        assert_eq!(session.display.state, State::Ready);
        assert_eq!(session.display.seconds, 0);
        assert_eq!(session.display.section, None);
        assert_eq!(session.display.volume, 35);
        assert_eq!(session.display.error, None);
        assert_eq!(session.score.as_ref().unwrap().piece.title(), "String loft");
    }

    #[test]
    fn saved_version_keeps_place_state_and_sounds_and_drops_a_missing_loop() {
        let mut session = Session::new();
        assert!(session.accept(fixture("market.txt")));
        session.display.state = State::Playing;
        session.display.seconds = 24;
        let names: Vec<_> = session
            .display
            .sounds
            .iter()
            .map(|(name, _)| name.as_str())
            .collect();
        // Only what the score gives something to play: its wind and the
        // players of its band, and no machine it writes nothing for.
        assert_eq!(names, ["bass", "drums", "wind", "keys", "place"]);
        let band = session
            .display
            .sounds
            .iter()
            .find(|(name, _)| name == "keys")
            .unwrap()
            .1;
        session.display.heard = Heard::ALL.without(band);
        session.display.looped = Some(3);
        assert!(session.reload(fixture("market.txt").unwrap()));
        assert_eq!(session.display.looped, Some(3));
        let mut shorter = fixture("market.txt").unwrap();
        shorter.sections.truncate(2);
        assert!(!session.reload(shorter));
        assert_eq!(session.display.looped, None);
        assert_eq!(session.display.state, State::Playing);
        assert_eq!(session.display.seconds, 24);
        assert_eq!(session.display.heard, Heard::ALL.without(band));
        assert_eq!(session.display.reloads, 2);
        // Opening another score starts from the piece as it is.
        assert!(session.accept(fixture("strings.txt")));
        assert_eq!(session.display.heard, Heard::ALL);
        assert_eq!(session.display.reloads, 0);
    }

    #[test]
    fn harmony_reading_follows_the_saved_text() {
        let written = |bass: &str| {
            let text = format!("[a]\nbars 4\nstrings: [a2 c3 e3]:32 [f2 a2 c3]:32\nbass: {bass}");
            Score::from_piece(Piece::parse(&text).unwrap(), "written")
        };
        // Loops alone write no note: nothing to say.
        assert!(listen(&Piece::parse(STRINGS).unwrap()).is_empty());
        let mut session = Session::new();
        assert!(session.accept(Ok(written("a1:32 f1:32"))));
        assert_eq!(
            *session.display.listen,
            ["The bass is on the chord at each of the 2 places a chord starts over it."]
        );
        // G saved under F, A and C: the reading names the section, the bar, the chord and the note.
        session.reload(written("a1:32 g1:32"));
        assert_eq!(session.display.listen.len(), 1);
        let line = &session.display.listen[0];
        assert!(
            line.starts_with("a, bar 3: [f2 a2 c3] starts over a bass g1 it does not have (1 of 2"),
            "{line}"
        );
        session.reload(written("a1:32 f1:32"));
        assert!(session.display.listen[0].starts_with("The bass is on the chord"));
    }

    #[test]
    fn elapsed_display_uses_audio_seconds_without_wrapping_minutes() {
        // Approved sketch: elapsed time is minutes and seconds, not a wall clock.
        assert_eq!(elapsed(0), "00:00");
        assert_eq!(elapsed(24), "00:24");
        assert_eq!(elapsed(65), "01:05");
        assert_eq!(elapsed(3600), "60:00");
    }
}
