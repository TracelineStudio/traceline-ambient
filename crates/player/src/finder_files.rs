use crate::markers::Identity;
use rustix::fs::{self, AtFlags, FileType, Mode, OFlags};
use std::{
    ffi::{OsStr, OsString},
    fs::{File, Metadata},
    io::{self, Read},
    os::unix::{ffi::OsStrExt, fs::MetadataExt},
    path::{Path, PathBuf},
    sync::Arc,
};
use traceline_score::Piece;

#[derive(Clone, Debug, Eq, PartialEq)]
struct FileStamp {
    device: u64,
    inode: u64,
    bytes: u64,
    modified: (i64, i64),
    changed: (i64, i64),
}

impl From<Metadata> for FileStamp {
    fn from(meta: Metadata) -> Self {
        Self {
            device: meta.dev(),
            inode: meta.ino(),
            bytes: meta.len(),
            modified: (meta.mtime(), meta.mtime_nsec()),
            changed: (meta.ctime(), meta.ctime_nsec()),
        }
    }
}

struct Source {
    file: File,
    stamp: FileStamp,
}

impl Source {
    fn open(folder: &File, name: &Path, flags: OFlags) -> io::Result<Self> {
        // A replacement between stat and open must not block on a FIFO or evade fstat.
        let file = File::from(fs::openat(
            folder,
            name,
            OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NONBLOCK | flags,
            Mode::empty(),
        )?);
        let metadata = file.metadata()?;
        if !metadata.is_file() {
            return Err(not_regular());
        }
        Ok(Self {
            file,
            stamp: metadata.into(),
        })
    }

    fn text(mut self) -> io::Result<String> {
        let mut text = String::new();
        self.file.read_to_string(&mut text)?;
        if FileStamp::from(self.file.metadata()?) != self.stamp {
            return Err(io::Error::other("the file changed while it was being read"));
        }
        Ok(text)
    }
}

fn not_regular() -> io::Error {
    io::Error::other("choose a regular text file")
}

#[derive(Debug, Eq, PartialEq)]
pub(crate) struct Stamp {
    score: FileStamp,
    companion: Option<Result<FileStamp, String>>,
}

#[derive(Clone, Debug)]
pub(crate) struct Folder(Arc<File>);

impl Folder {
    fn identity(&self) -> io::Result<(u64, u64)> {
        let metadata = self.0.metadata()?;
        Ok((metadata.dev(), metadata.ino()))
    }
}

#[derive(Debug)]
pub(crate) enum LoadError {
    Retry(String),
    Invalid(String),
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Retry(message) | Self::Invalid(message) => out.write_str(message),
        }
    }
}

pub(crate) struct FinderFiles {
    pub path: PathBuf,
    pub folder: Folder,
    score_stamp: FileStamp,
    text: String,
    companion: Option<Result<Source, String>>,
}

impl FinderFiles {
    pub(crate) fn open(path: &Path) -> Result<Self, String> {
        let folder = path
            .parent()
            .ok_or("The score needs a containing folder.")?;
        let folder = folder.canonicalize().map_err(|error| error.to_string())?;
        let name = path.file_name().ok_or("Choose a score file.")?;
        Self::read(&folder.join(name), None)
    }

    pub(crate) fn watch(path: &Path, folder: &Folder) -> Result<Self, String> {
        Self::read(path, Some(folder))
    }

    fn read(path: &Path, expected: Option<&Folder>) -> Result<Self, String> {
        let folder = path
            .parent()
            .ok_or("The score needs a containing folder.")?;
        let directory = File::from(
            fs::open(
                folder,
                OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC | OFlags::NOFOLLOW_ANY,
                Mode::empty(),
            )
            .map_err(|error| format!("Could not open the score’s original folder: {error}"))?,
        );
        let opened = Folder(Arc::new(directory));
        if let Some(expected) = expected {
            let original = expected.identity().map_err(|error| error.to_string())?;
            if opened.identity().map_err(|error| error.to_string())? != original {
                return Err("The score’s original folder was replaced; open the score again to use the new folder".into());
            }
        }
        let name = path.file_name().ok_or("Choose a score file.")?;
        let source = Source::open(&opened.0, Path::new(name), OFlags::empty())
            .map_err(|error| error.to_string())?;
        let score_stamp = source.stamp.clone();
        let text = source.text().map_err(|error| error.to_string())?;
        let companion =
            Piece::companion_name(&text).map(|name| open_companion(&opened.0, folder, name));
        Ok(Self {
            path: path.to_path_buf(),
            folder: expected.cloned().unwrap_or(opened),
            score_stamp,
            text,
            companion,
        })
    }

    pub(crate) fn stamp(&self) -> Stamp {
        Stamp {
            score: self.score_stamp.clone(),
            companion: self.companion.as_ref().map(|source| {
                source
                    .as_ref()
                    .map(|source| source.stamp.clone())
                    .map_err(Clone::clone)
            }),
        }
    }

    pub(crate) fn parse(self) -> Result<(Piece, Identity), LoadError> {
        let companion = match self.companion {
            Some(Ok(source)) => Some(Ok(source.text().map_err(|error| {
                let name = Piece::companion_name(&self.text).unwrap_or("companion");
                LoadError::Retry(format!("Could not read the album « {name} »: {error}"))
            })?)),
            Some(Err(error)) => Some(Err(error)),
            None => None,
        };
        let piece =
            Piece::parse_document_with_expansion_limit(&self.text, |name| match &companion {
                Some(Ok(text)) => Ok(text.as_str()),
                Some(Err(error)) => Err(format!("the album « {name} » cannot be read: {error}")),
                None => Err(format!("the companion « {name} » is missing")),
            })
            .map_err(|error| LoadError::Invalid(error.to_string()))?;
        let sources = std::iter::once(self.text.as_bytes()).chain(
            companion
                .as_ref()
                .and_then(|source| source.as_ref().ok())
                .map(String::as_bytes),
        );
        Ok((piece, Identity::from_sources(sources)))
    }
}

fn open_companion(directory: &File, folder: &Path, name: &str) -> Result<Source, String> {
    let beside = "the companion must be a regular file beside the score";
    if !Path::new(name).file_name().is_some_and(|file| file == name) {
        return Err(beside.into());
    }
    let mut name = OsString::from(name);
    // Inspect each link without letting the filesystem traverse an off-folder target.
    for _ in 0..32 {
        let metadata = fs::statat(directory, &name, AtFlags::SYMLINK_NOFOLLOW)
            .map_err(|error| error.to_string())?;
        match FileType::from_raw_mode(metadata.st_mode) {
            FileType::RegularFile => {
                return Source::open(directory, Path::new(&name), OFlags::NOFOLLOW)
                    .map_err(|error| error.to_string());
            }
            FileType::Symlink => {
                let target = fs::readlinkat(directory, &name, Vec::new())
                    .map_err(|error| error.to_string())?;
                let target = Path::new(OsStr::from_bytes(target.to_bytes()));
                let relative = if target.is_absolute() {
                    target.strip_prefix(folder).map_err(|_| beside)?
                } else {
                    target.strip_prefix(".").unwrap_or(target)
                };
                name = relative
                    .file_name()
                    .filter(|file| *file == relative.as_os_str())
                    .ok_or(beside)?
                    .to_os_string();
            }
            _ => return Err(beside.into()),
        }
    }
    Err("the companion link has too many hops: name the adjacent file directly".into())
}
