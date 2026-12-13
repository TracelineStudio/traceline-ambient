use crate::{
    markers::{Identity, Marker, Store},
    session::Score,
};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};
use traceline_score::{AmbientConfig, AmbientEngine, PlaybackPosition};

pub(crate) struct Scratch(pub PathBuf);
impl Scratch {
    pub(crate) fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "traceline-markers-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).unwrap();
        // The folder as the player names it: a score is opened under its
        // resolved folder, and the temporary folder may be behind a link.
        Self(path.canonicalize().unwrap())
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn score(name: &str) -> Score {
    Score::read(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../ambient/pieces")
            .join(name),
    )
    .unwrap()
}

pub(crate) fn capture(score: &Score) -> Marker {
    let mut engine = AmbientEngine::with_piece(AmbientConfig::default(), score.piece.clone());
    let mut audio = vec![0.; 12345 * 2];
    engine.render(&mut audio);
    Marker::capture(
        1,
        PlaybackPosition {
            frames: engine.frames_rendered(),
            place: engine.place(),
        },
        48000,
        35,
        &score.context(),
    )
}

#[test]
fn capture_keeps_the_unrounded_piece_clock_and_reproduction_context() {
    let score = score("nebula-7.txt");
    let marker = capture(&score);
    assert_eq!(marker.frames, 12345);
    assert_eq!(marker.rate, 48000);
    assert_eq!(marker.seed, 1);
    assert_eq!(marker.volume, 35);
    assert_eq!(marker.spatial, "stereo");
    assert_eq!(marker.title, "Nebula VII");
    assert_eq!(marker.identity, Identity::read(&score.path).unwrap());
    assert!(marker.section.is_some());
    // At tempo 80, one sixteenth takes 9,000 frames at 48 kHz; 12,345 is in step 1.
    assert_eq!(marker.step, Some(1));
    assert!(marker.label().starts_with("00:00.257"));
}

#[test]
fn saved_notes_are_separate_and_write_failure_keeps_the_comment_for_retry() {
    let scratch = Scratch::new();
    let store = Store::at(scratch.0.join("data"));
    let nebula = score("nebula-7.txt");
    let chapel = score("chapel.txt");
    let original = fs::read(&nebula.path).unwrap();
    let mut ledger = store.load(&nebula.path);
    let mut marker = capture(&nebula);
    marker.note = "m — même passage, écouter l’attaque".into();
    ledger.markers.push(marker);
    store.save(&nebula.path, &mut ledger);
    assert!(ledger.error.is_none());
    assert!(!ledger.retryable());
    assert_eq!(
        store
            .load(&nebula.path)
            .markers
            .first()
            .map(|marker| marker.note.clone()),
        Some("m — même passage, écouter l’attaque".into())
    );
    assert!(store.load(&chapel.path).markers.is_empty());
    assert_eq!(fs::read(&nebula.path).unwrap(), original);
    let blocked = scratch.0.join("blocked");
    fs::write(&blocked, b"not a directory").unwrap();
    let failing = Store::at(blocked.clone());
    ledger.markers[0].note = "m: keep this unsaved note".into();
    failing.save(&nebula.path, &mut ledger);
    assert!(
        ledger
            .error
            .as_deref()
            .unwrap()
            .starts_with("Notes not saved:")
    );
    assert_eq!(ledger.markers[0].note, "m: keep this unsaved note");
    assert!(ledger.retryable());
    assert!(ledger.warning(&nebula.path).unwrap().retryable);
    fs::remove_file(&blocked).unwrap();
    failing.save(&nebula.path, &mut ledger);
    assert!(ledger.error.is_none());
    assert!(!ledger.retryable());
    assert_eq!(
        failing
            .load(&nebula.path)
            .markers
            .first()
            .map(|marker| marker.note.clone()),
        Some("m: keep this unsaved note".into())
    );
}

#[cfg(target_os = "macos")]
#[test]
fn companion_paths_stay_beside_the_opened_score() {
    use crate::finder_files::FinderFiles;
    use std::{
        os::unix::fs::symlink,
        time::{Duration, SystemTime},
    };

    const SCORE: &str =
        "format 1\ntitle Evening\nalbum shared.txt\n[a]\nbars 2\nstrings: [c3 g3 e4]:32\n";
    const COMPANION: &str = "format 1\n[sound lead]\ncutoff 1700\n";
    let scratch = Scratch::new();
    let folder = scratch.0.join("scores");
    fs::create_dir(&folder).unwrap();
    let path = folder.join("evening.tlscore");
    let alias = folder.join("shared.txt");
    let adjacent = folder.join("local.txt");
    let outside = scratch.0.join("shared.txt");
    fs::write(&path, SCORE).unwrap();
    fs::write(&adjacent, COMPANION).unwrap();
    fs::write(&outside, COMPANION.replace("1700", "2100")).unwrap();
    symlink("local.txt", &alias).unwrap();
    let original = Score::read_finder(FinderFiles::open(&path).unwrap()).unwrap();
    let original_folder = original.finder_folder.as_ref().unwrap();
    assert_eq!(original.title, "Evening");
    assert_eq!(
        original.identity.sources,
        Identity::read(&path).unwrap().sources
    );

    // The score's timestamp is newer than either companion version.
    fs::File::open(&path)
        .unwrap()
        .set_modified(SystemTime::now() + Duration::from_secs(60))
        .unwrap();
    let original_stamp = FinderFiles::watch(&path, original_folder).unwrap().stamp();
    fs::write(&adjacent, COMPANION.replace("1700", "1900")).unwrap();
    let scan = FinderFiles::watch(&path, original_folder).unwrap();
    let edited_stamp = scan.stamp();
    assert_ne!(original_stamp, edited_stamp);
    let edited_identity = Identity::read(&path).unwrap();

    fs::remove_file(&alias).unwrap();
    symlink(&outside, &alias).unwrap();
    let (_, held_identity) = scan.parse().unwrap();
    assert_eq!(held_identity, edited_identity);
    let rejected = FinderFiles::watch(&path, original_folder).unwrap();
    assert_ne!(edited_stamp, rejected.stamp());
    let error = rejected.parse().unwrap_err();
    assert!(
        error.to_string().starts_with("line 3:") && error.to_string().contains("beside the score"),
        "{error}"
    );

    fs::remove_file(&alias).unwrap();
    assert!(
        std::process::Command::new("/usr/bin/mkfifo")
            .arg(&alias)
            .status()
            .unwrap()
            .success()
    );
    let error = FinderFiles::watch(&path, original_folder)
        .unwrap()
        .parse()
        .unwrap_err();
    assert!(
        error.to_string().contains("regular file beside the score"),
        "{error}"
    );

    fs::write(
        &path,
        SCORE.replace("album shared.txt", "album ../shared.txt"),
    )
    .unwrap();
    let error = FinderFiles::watch(&path, original_folder)
        .unwrap()
        .parse()
        .unwrap_err();
    assert!(error.to_string().contains("beside the score"), "{error}");
    assert_eq!(Score::read(&path).unwrap().title, "Evening");

    let moved = scratch.0.join("moved");
    fs::rename(&folder, &moved).unwrap();
    symlink(&moved, &folder).unwrap();
    let error = FinderFiles::watch(&path, original_folder).err().unwrap();
    assert!(error.contains("original folder"), "{error}");
    fs::remove_file(&folder).unwrap();
    fs::create_dir(&folder).unwrap();
    fs::copy(moved.join("evening.tlscore"), &path).unwrap();
    let error = FinderFiles::watch(&path, original_folder).err().unwrap();
    assert!(error.contains("original folder was replaced"), "{error}");
}

#[test]
fn album_changes_warn_without_rewriting_old_positions_and_copy_retains_context() {
    let scratch = Scratch::new();
    let original = score("nebula-7.txt");
    for source in traceline_score::Piece::sources(&original.path) {
        fs::copy(&source, scratch.0.join(source.file_name().unwrap())).unwrap();
    }
    let path = scratch.0.join("nebula-7.txt");
    let before = Score::read(&path).unwrap();
    let mut marker = capture(&before);
    marker.note = "m: attack too strong?".into();
    let store = Store::at(scratch.0.join("notes"));
    let mut ledger = store.load(&path);
    ledger.markers.push(marker.clone());
    store.save(&path, &mut ledger);
    let album = scratch.0.join("nebula-album.txt");
    let mut text = fs::read_to_string(&album).unwrap();
    text.push_str("\n# Revision for the annotation identity check.\n");
    fs::write(&album, text).unwrap();
    let after = Score::read(&path).unwrap();
    let restored = store.load(&path);
    assert_ne!(restored.markers[0].identity, after.identity);
    assert_eq!(restored.markers[0].frames, 12345);
    let copied = marker.copied(&path);
    assert!(copied.contains("m: attack too strong?"));
    assert!(copied.contains("frames=12345 rate=48000 seed=1 placement=stereo volume=35%"));
    assert!(copied.contains("--from 0.000000000 --minutes 0.25"));
    assert!(copied.contains(&marker.identity.engine));
    assert!(copied.contains(&marker.identity.sources.join(",")));
    #[cfg(unix)]
    {
        let directory = scratch.0.join("linked");
        fs::create_dir(&directory).unwrap();
        let linked_path = directory.join("nebula-7.txt");
        std::os::unix::fs::symlink(&original.path, &linked_path).unwrap();
        fs::copy(&album, directory.join("nebula-album.txt")).unwrap();
        let linked = Score::read(&linked_path).unwrap();
        assert_eq!(linked.path, linked_path);
        assert_eq!(linked.identity, after.identity);
        let mut target_notes = store.load(&original.path);
        target_notes.markers.push(capture(&original));
        store.save(&original.path, &mut target_notes);
        assert!(store.load(&linked.path).markers.is_empty());
        assert!(
            capture(&linked)
                .copied(&linked.path)
                .contains(linked_path.to_str().unwrap())
        );
    }
}

#[test]
fn an_unreadable_notes_file_is_not_overwritten_by_a_new_marker() {
    let scratch = Scratch::new();
    let root = scratch.0.join("notes");
    let store = Store::at(root.clone());
    let score = score("nebula-7.txt");
    let mut ledger = store.load(&score.path);
    ledger.markers.push(capture(&score));
    store.save(&score.path, &mut ledger);
    let file = fs::read_dir(root)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| {
            path.extension()
                .is_some_and(|extension| extension == "json")
        })
        .unwrap();
    let mut truncated = fs::read(&file).unwrap();
    truncated.truncate(truncated.len() / 2);
    fs::write(&file, &truncated).unwrap();
    let mut damaged = store.load(&score.path);
    assert!(
        damaged
            .error
            .as_deref()
            .unwrap()
            .contains("Existing file left untouched")
    );
    assert!(!damaged.dirty);
    let read_warning = damaged.warning(&score.path).unwrap();
    assert!(read_warning.markers.is_empty());
    damaged.markers.push(capture(&score));
    damaged.markers[0].note = "keep this new comment in memory".into();
    store.save(&score.path, &mut damaged);
    assert_eq!(damaged.markers[0].note, "keep this new comment in memory");
    assert!(damaged.error.is_some());
    assert!(!damaged.retryable());
    assert!(!damaged.warning(&score.path).unwrap().retryable);
    assert_eq!(fs::read(file).unwrap(), truncated);
}

#[test]
fn another_player_cannot_silently_overwrite_a_saved_comment() {
    let scratch = Scratch::new();
    let root = scratch.0.join("notes");
    let first = Store::at(root.clone());
    let second = Store::at(root);
    let score = score("nebula-7.txt");
    let mut original = first.load(&score.path);
    original.markers.push(capture(&score));
    first.save(&score.path, &mut original);
    let mut concurrent = second.load(&score.path);
    original.markers[0].note = "first player comment".into();
    first.save(&score.path, &mut original);
    concurrent.markers[0].note = "second player comment".into();
    second.save(&score.path, &mut concurrent);
    assert!(
        concurrent
            .error
            .as_deref()
            .unwrap()
            .contains("changed outside this player")
    );
    assert_eq!(concurrent.markers[0].note, "second player comment");
    assert!(!concurrent.retryable());
    assert_eq!(
        first.load(&score.path).markers[0].note,
        "first player comment"
    );
}

#[test]
fn recovery_saves_only_changed_notes_without_overwriting() {
    let scratch = Scratch::new();
    let path = scratch.0.join("notes");
    let store = Store::at(path);
    let score = score("nebula-7.txt");
    let mut ledger = store.load(&score.path);
    let mut first = capture(&score);
    first.note = "unchanged saved comment".into();
    let mut second = first.clone();
    second.id = 2;
    second.note = "another saved comment".into();
    ledger.markers = vec![first, second];
    store.save(&score.path, &mut ledger);
    assert!(ledger.unsaved().is_empty());
    ledger.markers[1].note = "only this edit needs recovery".into();
    let blocked = scratch.0.join("blocked");
    fs::write(&blocked, b"not a directory").unwrap();
    Store::at(blocked).save(&score.path, &mut ledger);
    let warning = ledger.warning(&score.path).unwrap();
    assert_eq!(warning.markers.len(), 1);
    assert_eq!(warning.markers[0].id, 2);
    let recovery = scratch.0.join("recovery.txt");
    let recovered: super::markers::Notes = ledger
        .unsaved()
        .into_iter()
        .map(|marker| ((score.path.clone(), marker.id), marker))
        .collect();
    Store::recover(&recovery, &recovered).unwrap();
    let saved = fs::read(&recovery).unwrap();
    let text = String::from_utf8(saved.clone()).unwrap();
    assert!(text.contains("only this edit needs recovery"));
    assert!(!text.contains("unchanged saved comment"));
    assert!(!text.contains("another saved comment"));
    ledger.markers[1].note = "a later edit is not covered".into();
    Store::at(scratch.0.join("blocked")).save(&score.path, &mut ledger);
    let newer = ledger
        .unsaved()
        .into_iter()
        .map(|marker| ((score.path.clone(), marker.id), marker))
        .collect();
    assert!(Store::recover(&recovery, &newer).is_err());
    ledger.markers[1].note = "another saved comment".into();
    Store::at(scratch.0.join("blocked")).save(&score.path, &mut ledger);
    assert!(!ledger.dirty);
    assert!(ledger.warning(&score.path).is_none());
    drop(ledger);
    assert_eq!(fs::read(&recovery).unwrap(), saved);
}

/// The text of a line of a mark that is only there to be read, as any
/// shell that knows single quotes takes it: the one word given to `:`,
/// which does nothing with it. `None` for any other line, and for one that
/// holds, between its two quotes, what some shell acts on there: a single
/// quote, straight or curled, a backslash or an exclamation mark.
fn read_as_text(line: &str) -> Option<&str> {
    let text = line.strip_prefix(": '")?.strip_suffix('\'')?;
    let acted_on = [
        '\'', '\\', '!', '\u{2018}', '\u{2019}', '\u{201a}', '\u{201b}',
    ];
    (!text.contains(acted_on)).then_some(text)
}

/// A marker whose every field that is text holds the same thing.
fn marker_of(text: &str) -> Marker {
    Marker {
        id: 1,
        frames: 12345,
        rate: 48000,
        section: Some(text.into()),
        step: Some(16),
        seed: 1,
        spatial: text.into(),
        volume: 35,
        title: text.into(),
        identity: Identity {
            engine: text.into(),
            sources: vec![text.into()],
        },
        note: text.into(),
    }
}

/// Gives the whole of a copied mark to a shell in which `cargo` only
/// writes down what it was asked, and returns that, after checking that
/// nothing else was left behind.
#[cfg(unix)]
fn asked_of_a_shell(copied: &str) -> String {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    let scratch = Scratch::new();
    let mut shell = Command::new("sh")
        .current_dir(&scratch.0)
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = shell.stdin.take().unwrap();
    input
        .write_all(b"cargo() { printf '%s\\n' \"$@\" > asked; }\n")
        .unwrap();
    input.write_all(copied.as_bytes()).unwrap();
    drop(input);
    assert!(shell.wait().unwrap().success());
    let mut left: Vec<String> = fs::read_dir(&scratch.0)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    left.sort();
    assert_eq!(left, ["asked", "target"]);
    fs::read_to_string(scratch.0.join("asked")).unwrap()
}

#[test]
fn a_copied_mark_pasted_whole_into_a_shell_runs_only_its_command() {
    // What a piece from somewhere else, a typed note or a notes file changed
    // by hand could hold. A terminal acts on a control character as it is
    // pasted, before any quote is read: the escape here ends a paste. The
    // rest is for shells that do not read quotes as most do: one puts the
    // line before in place of `!!` even between quotes, one takes a curled
    // quote for a straight one, another takes a backslash before the
    // closing quote for a quote that does not close.
    let hostile = "it's $(touch x) `touch y`; touch z \"q\" !!\r\ntouch w\u{1b}[201~ \u{2019}; touch u; \u{2018}\\";
    let readable = "it\u{2bc}s $(touch x) `touch y`; touch z \"q\" \u{1c3}\u{1c3}  touch w [201~ \u{2bc}; touch u; \u{2bc}\u{2216}";
    let marker = marker_of(hostile);
    let copied = marker.copied(Path::new("/scores/$(touch v) `touch t`.txt"));
    assert!(copied.chars().all(|c| c == '\n' || !c.is_control()));
    // No shell given a script can show what one does with history: the
    // mark holds nothing for it to find.
    assert!(!copied.contains('!'));
    let lines: Vec<&str> = copied.lines().collect();
    let (command, context) = lines.split_last().unwrap();
    assert!(command.starts_with("mkdir -p target/ambient && "));
    assert!(command.contains(" --piece '/scores/$(touch v) `touch t`.txt' --seed 1 "));
    let read: Vec<&str> = context
        .iter()
        .filter(|line| !line.is_empty())
        .map(|line| read_as_text(line).unwrap_or_else(|| panic!("a shell would run: {line}")))
        .collect();
    assert_eq!(
        read,
        [
            readable.to_owned(),
            format!("00:00.257 · {readable} · bar 2"),
            readable.to_owned(),
            format!("frames=12345 rate=48000 seed=1 placement={readable} volume=35%"),
            format!("engine={readable}"),
            format!("sources={readable}"),
        ]
    );
    #[cfg(unix)]
    assert!(
        asked_of_a_shell(&copied).contains("--piece\n/scores/$(touch v) `touch t`.txt\n--seed\n")
    );
}

#[test]
fn the_path_of_a_score_is_written_so_that_every_shell_reads_the_same_one() {
    let marker = marker_of("theme");
    // A single quote, straight or curled, is only a character between
    // double quotes, as long as nothing else there is more than one.
    let quoted = "/scores/l'\u{e9}t\u{e9} d\u{2019}avant; touch v.txt";
    let copied = marker.copied(Path::new(quoted));
    let command = copied.lines().last().unwrap();
    assert!(command.contains(&format!(" --piece \"{quoted}\" --seed 1 ")));
    #[cfg(unix)]
    assert!(asked_of_a_shell(&copied).contains(&format!("--piece\n{quoted}\n--seed\n")));
    // No way of writing these is read alike everywhere, or a terminal
    // would act on them: the mark says so in place of the command.
    let refused = [
        "/scores/a\u{1b}[201~\ntouch x\n.txt",
        "/scores/it's $(touch x).txt",
        "/scores/it's `touch x`.txt",
        "/scores/it's \"x\"; touch x.txt",
        "/scores/\u{2019}; touch x; \u{2018}\u{201c}.txt",
        // No quotes make these two mean the same to every shell. The
        // second is in every path on Windows, where a shell that knows no
        // quotes would run what follows the `&`.
        "/scores/a!!.txt",
        "/scores/a\\",
        "C:\\scores\\a&calc&.txt",
    ];
    for path in refused {
        let copied = marker.copied(Path::new(path));
        assert!(copied.chars().all(|c| c == '\n' || !c.is_control()));
        assert!(!copied.contains('!'), "{path}");
        assert!(
            copied
                .lines()
                .all(|line| line.is_empty() || read_as_text(line).is_some()),
            "{path}"
        );
        let last = read_as_text(copied.lines().last().unwrap()).unwrap();
        assert!(last.starts_with("No command: "), "{path}");
    }
    let copied = marker.copied(Path::new("/scores/a\u{1b}[201~\ntouch x\n.txt"));
    assert!(copied.ends_with("/scores/a [201~ touch x .txt'\n"));
}
