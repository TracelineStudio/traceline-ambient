use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{cell::RefCell, collections::HashMap};
use std::{
    fs, io,
    path::{Path, PathBuf},
};
use traceline_score::{Piece, PlaybackPosition};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Identity {
    pub engine: String,
    pub sources: Vec<String>,
}

impl Identity {
    pub fn read(path: &Path) -> Result<Self, String> {
        let sources = Piece::sources(path)
            .into_iter()
            .map(|source| {
                fs::read(&source)
                    .map(|bytes| format!("{:x}", Sha256::digest(bytes)))
                    .map_err(|error| {
                        format!("Could not identify score: {error}. Reopen a readable score.")
                    })
            })
            .collect::<Result<_, _>>()?;
        Ok(Self {
            engine: env!("TRACELINE_ENGINE_ID").into(),
            sources,
        })
    }

    #[cfg(target_os = "macos")]
    pub(crate) fn from_sources<'a>(sources: impl IntoIterator<Item = &'a [u8]>) -> Self {
        Self {
            engine: env!("TRACELINE_ENGINE_ID").into(),
            sources: sources
                .into_iter()
                .map(|bytes| format!("{:x}", Sha256::digest(bytes)))
                .collect(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct CaptureContext {
    pub title: String,
    pub sections: Vec<String>,
    pub identity: Identity,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Marker {
    pub id: u64,
    pub frames: u64,
    pub rate: u32,
    pub section: Option<String>,
    pub step: Option<usize>,
    pub seed: u64,
    pub spatial: String,
    pub volume: u8,
    pub title: String,
    pub identity: Identity,
    pub note: String,
}

impl Marker {
    pub fn capture(
        id: u64,
        position: PlaybackPosition,
        rate: u32,
        volume: u8,
        score: &CaptureContext,
    ) -> Self {
        Self {
            id,
            frames: position.frames,
            rate,
            section: position
                .place
                .and_then(|(section, _)| score.sections.get(section).cloned()),
            step: position.place.map(|(_, step)| step),
            seed: traceline_score::AmbientConfig::default().seed,
            spatial: "stereo".into(),
            volume,
            title: score.title.clone(),
            identity: score.identity.clone(),
            note: String::new(),
        }
    }

    pub fn seconds(&self) -> f64 {
        self.frames as f64 / f64::from(self.rate)
    }

    pub fn replay_seconds(&self) -> f64 {
        (self.seconds() - 5.0).max(0.0)
    }

    pub fn label(&self) -> String {
        let mut label = format!(
            "{}.{:03}",
            crate::session::elapsed(self.frames / u64::from(self.rate)),
            (self.frames % u64::from(self.rate)) * 1000 / u64::from(self.rate)
        );
        if let Some(section) = &self.section {
            label.push_str(&format!(" · {section}"));
        }
        if let Some(step) = self.step {
            label.push_str(&format!(" · bar {}", step / 16 + 1));
        }
        label
    }

    /// The mark as it goes to the clipboard and into a recovery file: what
    /// there is to read, then the command that renders the passage. It is
    /// made to be pasted whole into a shell, which runs every line it is
    /// given, and the title, the sections and the path come from a score
    /// that may be someone else's: only the command may do anything.
    pub fn copied(&self, path: &Path) -> String {
        let path = path.to_string_lossy();
        let command = match word(&path) {
            Some(piece) => format!(
                "mkdir -p target/ambient && excerpt=$(mktemp -d target/ambient/marker-XXXXXX) && cargo run -p traceline-score --release --example render -- --piece {piece} --seed {} --rate {} --from {:.9} --minutes 0.25 --out \"$excerpt/excerpt.wav\"",
                self.seed,
                self.rate,
                self.replay_seconds()
            ),
            None => aside(&format!(
                "No command: the path of the score holds a character that a terminal would act on, or that shells do not read alike. The path, to read and not to paste: {path}"
            )),
        };
        let note = if self.note.is_empty() {
            String::new()
        } else {
            aside(&self.note)
        };
        format!(
            "{}\n{}\n{}\n{}\n{}\n{}\n\n{}\n",
            aside(&self.title),
            aside(&self.label()),
            note,
            aside(&format!(
                "frames={} rate={} seed={} placement={} volume={}%",
                self.frames, self.rate, self.seed, self.spatial, self.volume
            )),
            aside(&format!("engine={}", self.identity.engine)),
            aside(&format!("sources={}", self.identity.sources.join(","))),
            command
        )
    }
}

/// A line of a mark that is only there to be read. A shell runs `:`, which
/// does nothing, with the text as its one word, between single quotes. A
/// comment would not do: an interactive shell does not always take `#` for
/// one.
///
/// The line is not the text to the letter, since it is read and never
/// used. Shells do not agree on how a quote is written between quotes, nor
/// on what a backslash does there; one takes the curled single quotes for
/// straight ones, and another puts an earlier line in place of an
/// exclamation mark even between quotes. Each of these becomes a character
/// that looks like it and means nothing to any of them. A control character
/// becomes a space, because a terminal acts on it as it is pasted, before
/// the shell reads any quote: a newline ends the line, and an escape can
/// end the paste.
fn aside(text: &str) -> String {
    let plain: String = text
        .chars()
        .map(|c| match c {
            c if c.is_control() => ' ',
            c if single_quote(c) => '\u{02bc}',
            '\\' => '\u{2216}',
            '!' => '\u{01c3}',
            c => c,
        })
        .collect();
    format!(": '{plain}'")
}

/// The path of the score as one word of the command, or nothing. A path
/// cannot lose a character and still name its file, so it is given only
/// when it can be written between quotes that hold nothing a shell or a
/// terminal acts on: between single quotes, or between double quotes when
/// it holds a single one. No quotes make a backslash or an exclamation mark
/// mean the same to every shell, so a path that holds one is not given:
/// that is every path on Windows, where the command, written for a POSIX
/// shell, would meet shells that do not know these quotes at all.
fn word(path: &str) -> Option<String> {
    if path.contains(|c: char| c.is_control() || c == '\\' || c == '!') {
        None
    } else if !path.contains(single_quote) {
        Some(format!("'{path}'"))
    } else if !path.contains(['$', '`', '"', '\u{201c}', '\u{201d}', '\u{201e}']) {
        Some(format!("\"{path}\""))
    } else {
        None
    }
}

/// The straight single quote, and the curled ones that a shell may take for
/// it.
fn single_quote(c: char) -> bool {
    matches!(c, '\'' | '\u{2018}'..='\u{201b}')
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ledger {
    pub markers: Vec<Marker>,
    #[serde(skip)]
    pub error: Option<String>,
    #[serde(skip)]
    unreadable: bool,
    #[serde(skip)]
    protected: bool,
    #[serde(skip)]
    pub dirty: bool,
    #[serde(skip)]
    saved: HashMap<u64, Marker>,
}

#[derive(Clone, Debug)]
pub struct SaveWarning {
    pub title: String,
    pub message: String,
    pub retryable: bool,
    pub path: PathBuf,
    pub markers: Vec<Marker>,
}

impl Ledger {
    pub fn unsaved(&self) -> Vec<Marker> {
        self.markers
            .iter()
            .filter(|marker| self.saved.get(&marker.id) != Some(*marker))
            .cloned()
            .collect()
    }

    fn acknowledge(&mut self) {
        self.saved = self
            .markers
            .iter()
            .cloned()
            .map(|marker| (marker.id, marker))
            .collect();
        self.dirty = false;
    }

    pub fn retryable(&self) -> bool {
        self.dirty && !self.unreadable && !self.protected
    }

    pub fn warning(&self, path: &Path) -> Option<SaveWarning> {
        Some(SaveWarning {
            title: self
                .markers
                .first()
                .map(|marker| marker.title.clone())
                .unwrap_or_else(|| {
                    path.file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned()
                }),
            message: self.error.clone()?,
            retryable: self.retryable(),
            path: path.to_path_buf(),
            markers: self.unsaved(),
        })
    }
}

pub type Notes = HashMap<(PathBuf, u64), Marker>;

pub struct Store {
    root: Result<PathBuf, String>,
    versions: RefCell<HashMap<PathBuf, Option<Vec<u8>>>>,
}

impl Store {
    #[cfg(test)]
    pub(crate) fn at(path: PathBuf) -> Self {
        Self {
            root: Ok(path),
            versions: RefCell::new(HashMap::new()),
        }
    }

    pub fn local() -> Self {
        let root = if let Some(path) = std::env::var_os("TRACELINE_PLAYER_DATA") {
            Some(PathBuf::from(path))
        } else if cfg!(target_os = "macos") {
            std::env::var_os("HOME").map(|home| {
                PathBuf::from(home).join("Library/Application Support/Traceline Ambient")
            })
        } else if cfg!(target_os = "windows") {
            std::env::var_os("LOCALAPPDATA")
                .map(|home| PathBuf::from(home).join("Traceline Ambient"))
        } else {
            std::env::var_os("XDG_DATA_HOME")
                .map(PathBuf::from)
                .or_else(|| {
                    std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share"))
                })
                .map(|root| root.join("traceline-ambient"))
        };
        Self {
            versions: RefCell::new(HashMap::new()),
            root: root.ok_or_else(|| {
                "No local data directory. Set TRACELINE_PLAYER_DATA to a writable folder.".into()
            }),
        }
    }

    fn file(&self, score: &Path) -> Result<PathBuf, String> {
        Ok(self.root.as_ref().map_err(Clone::clone)?.join(format!(
            "{:x}.json",
            Sha256::digest(score.as_os_str().as_encoded_bytes())
        )))
    }

    pub fn load(&self, score: &Path) -> Ledger {
        let result = self.file(score).and_then(|path| match fs::read(path) {
            Ok(bytes) => {
                self.versions
                    .borrow_mut()
                    .insert(score.to_path_buf(), Some(Sha256::digest(&bytes).to_vec()));
                serde_json::from_slice::<Ledger>(&bytes).map_err(|error| error.to_string())
            }
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
                ) =>
            {
                self.versions.borrow_mut().insert(score.to_path_buf(), None);
                Ok(Ledger::default())
            }
            Err(error) => Err(error.to_string()),
        });
        match result {
            Ok(mut ledger) => {
                ledger.acknowledge();
                if ledger.markers.iter().any(|marker| marker.rate == 0) {
                    return Ledger { error: Some("Could not read markers: invalid sample rate. Existing file left untouched.".into()), unreadable: true, ..Ledger::default() };
                }
                ledger
                    .markers
                    .sort_by(|a, b| a.seconds().total_cmp(&b.seconds()).then(a.id.cmp(&b.id)));
                ledger
            }
            Err(error) => Ledger {
                error: Some(format!(
                    "Could not read markers: {error}. Existing file left untouched; new notes stay in memory."
                )),
                unreadable: true,
                ..Ledger::default()
            },
        }
    }

    pub fn recover(path: &Path, notes: &Notes) -> Result<(), String> {
        let text = notes
            .iter()
            .map(|((score, _), marker)| marker.copied(score))
            .collect::<Vec<_>>()
            .join("\n");
        if text.is_empty() {
            return Err("No unsaved notes need recovery.".into());
        }
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options
            .open(path)
            .map_err(|error| format!("Choose a new writable recovery file: {error}"))?;
        use std::io::Write;
        if let Err(error) = file
            .write_all(text.as_bytes())
            .and_then(|_| file.sync_all())
        {
            drop(file);
            let _ = fs::remove_file(path);
            return Err(format!(
                "Recovery not saved: {error}. Choose another writable folder."
            ));
        }
        Ok(())
    }

    pub fn save(&self, score: &Path, ledger: &mut Ledger) {
        let unsaved = ledger.unsaved();
        ledger.dirty = !unsaved.is_empty();
        if !ledger.dirty {
            if !ledger.unreadable && !ledger.protected {
                ledger.error = None;
            }
            return;
        }
        if ledger.unreadable || ledger.protected {
            return;
        }
        let result = (|| -> Result<(), String> {
            let path = self.file(score)?;
            let parent = path.parent().ok_or("No marker directory")?;
            let mut directory = fs::DirBuilder::new();
            directory.recursive(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::DirBuilderExt;
                directory.mode(0o700);
            }
            directory
                .create(parent)
                .map_err(|error| error.to_string())?;
            let mut options = fs::OpenOptions::new();
            options.read(true).write(true).create(true).truncate(false);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.mode(0o600);
            }
            let lock = options
                .open(path.with_extension("json.lock"))
                .map_err(|error| error.to_string())?;
            lock.try_lock()
                .map_err(|error| format!("Another player is saving these notes: {error}"))?;
            // Compare under a cross-process file lock so another window cannot silently lose a comment.
            let current = match fs::read(&path) {
                Ok(bytes) => Some(Sha256::digest(bytes).to_vec()),
                Err(error) if error.kind() == io::ErrorKind::NotFound => None,
                Err(error) => return Err(error.to_string()),
            };
            let expected = self.versions.borrow().get(score).cloned().flatten();
            if current != expected {
                ledger.protected = true;
                return Err("The notes file changed outside this player; existing notes were left untouched. Copy your unsaved comments before reopening".into());
            }
            let bytes = serde_json::to_vec_pretty(ledger).map_err(|error| error.to_string())?;
            let temporary = path.with_extension("json.tmp");
            let mut file = options
                .truncate(true)
                .open(&temporary)
                .map_err(|error| error.to_string())?;
            use std::io::Write;
            file.write_all(&bytes)
                .and_then(|_| file.sync_all())
                .map_err(|error| error.to_string())?;
            fs::rename(&temporary, path).map_err(|error| error.to_string())?;
            self.versions
                .borrow_mut()
                .insert(score.to_path_buf(), Some(Sha256::digest(&bytes).to_vec()));
            Ok(())
        })();
        if result.is_ok() {
            ledger.acknowledge();
        }
        ledger.dirty = result.is_err();
        ledger.error = result.err().map(|error| {
            if ledger.protected {
                format!("Notes not saved: {error}. Copy unsaved notes, restore or merge the notes file, then reopen the player.")
            } else {
                format!("Notes not saved: {error}. Notes remain here; choose Retry save before closing.")
            }
        });
    }
}
