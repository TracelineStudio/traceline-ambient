use crate::markers::{Ledger, Marker, Store};
use crate::session::{CompanionScope, Display, Score, Session, State};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, SystemTime};
use traceline_score::{
    AmbientConfig, AmbientEngine, Heard, Piece, PlaybackError, Player, VolumeControl,
};

pub enum Command {
    Open(PathBuf, CompanionScope),
    Play,
    Resume,
    Stop,
    Mark {
        path: PathBuf,
        marker: Marker,
        pause: bool,
    },
    Note {
        path: PathBuf,
        id: u64,
        text: String,
    },
    RetrySave,
    Flush,
    Replay {
        path: PathBuf,
        id: u64,
    },
    Volume(u8),
    /// Go to a section and stay in it, or let the piece move on.
    Loop(Option<usize>),
    Heard(Heard),
    Quit,
}

impl Command {
    pub fn open(path: PathBuf) -> Self {
        Self::Open(path, CompanionScope::AsNamed)
    }
}

#[derive(PartialEq, Eq)]
enum SourceStamp {
    Manual(SystemTime),
    #[cfg(target_os = "macos")]
    Finder(crate::finder_files::Stamp),
}

enum SourceScan {
    Manual(Option<SystemTime>),
    #[cfg(target_os = "macos")]
    Finder(Result<crate::finder_files::FinderFiles, String>),
}

impl SourceScan {
    fn open(path: &Path, companions: CompanionScope) -> Self {
        match companions {
            CompanionScope::AsNamed => Self::Manual(saved(path)),
            #[cfg(target_os = "macos")]
            CompanionScope::BesideScore => {
                Self::Finder(crate::finder_files::FinderFiles::open(path))
            }
        }
    }

    fn watch(path: &Path, score: &Score) -> Self {
        #[cfg(not(target_os = "macos"))]
        let _ = score;
        #[cfg(target_os = "macos")]
        if let Some(folder) = &score.finder_folder {
            return Self::Finder(crate::finder_files::FinderFiles::watch(path, folder));
        }
        Self::Manual(saved(path))
    }

    fn changed(&self, seen: Option<&SourceStamp>) -> bool {
        let stamp = match self {
            Self::Manual(stamp) => stamp.map(SourceStamp::Manual),
            #[cfg(target_os = "macos")]
            Self::Finder(scan) => match scan {
                Ok(files) => Some(SourceStamp::Finder(files.stamp())),
                Err(_) => return true,
            },
        };
        stamp.as_ref().is_some_and(|stamp| Some(stamp) != seen)
    }

    fn can_reload(&self, path: &Path) -> bool {
        match self {
            Self::Manual(_) => std::fs::read(path).is_ok(),
            #[cfg(target_os = "macos")]
            Self::Finder(_) => true,
        }
    }

    fn load(self, path: &Path, advice: &str) -> (Option<SourceStamp>, Result<Score, String>) {
        match self {
            Self::Manual(stamp) => (
                stamp.map(SourceStamp::Manual),
                Score::read_saying(path, advice),
            ),
            #[cfg(target_os = "macos")]
            Self::Finder(Ok(files)) => {
                let stamp = SourceStamp::Finder(files.stamp());
                let result = Score::read_finder(files);
                // A failed descriptor read did not load the stamped version. Retry it.
                let stamp = (!matches!(&result, Err(crate::finder_files::LoadError::Retry(_))))
                    .then_some(stamp);
                (stamp, result.map_err(|error| format!("{error}. {advice}")))
            }
            #[cfg(target_os = "macos")]
            Self::Finder(Err(error)) => (None, Err(format!("{error}. {advice}"))),
        }
    }
}

fn saved(path: &Path) -> Option<SystemTime> {
    Piece::sources(path)
        .iter()
        .filter_map(|file| {
            std::fs::metadata(file)
                .and_then(|file| file.modified())
                .ok()
        })
        .max()
}

fn start_at(
    score: &Score,
    volume: &VolumeControl,
    seconds: f64,
    seed: u64,
    looped: Option<usize>,
    heard: Heard,
) -> Result<Player, PlaybackError> {
    let piece = score.piece.clone();
    Player::start_engine_with_shared_volume(
        AmbientConfig {
            seed,
            ..AmbientConfig::default()
        },
        volume.clone(),
        move |config| {
            let mut engine = AmbientEngine::with_piece(config, piece);
            if seconds > 0.0 {
                // start_from truncates to frames; a half-frame keeps a rational marker time from rounding one sample early.
                let rate = f64::from(config.sample_rate);
                let frame = (seconds * rate).round();
                engine.start_from((frame + 0.5) / rate);
            }
            engine.set_heard(heard);
            if let Some(section) = looped {
                engine.go_to(section);
                engine.stay(true);
            }
            engine
        },
    )
}

struct Request {
    revision: u64,
    command: Command,
}

pub struct Worker {
    commands: Sender<Request>,
    next_revision: AtomicU64,
    volume: VolumeControl,
    pub updates: Receiver<Display>,
    thread: Option<std::thread::JoinHandle<()>>,
}

fn drain_before_exit(commands: &Sender<Request>, thread: Option<std::thread::JoinHandle<()>>) {
    let _ = commands.send(Request {
        revision: 0,
        command: Command::Quit,
    });
    if let Some(thread) = thread {
        let _ = thread.join();
    }
}

impl Worker {
    pub fn start() -> std::io::Result<Self> {
        Self::start_with_store(Store::local())
    }

    fn start_with_store(store: Store) -> std::io::Result<Self> {
        let volume = VolumeControl::new(0.5);
        let requested_volume = volume.clone();
        let (commands, receive) = mpsc::channel();
        let (updates, snapshots) = mpsc::sync_channel(1);
        let thread = std::thread::Builder::new().name("ambient-player".into()).spawn(move || {
            let mut session = Session::new();
            let mut player: Option<Player> = None;
            let mut ledgers: HashMap<PathBuf, Ledger> = HashMap::new();
            let diagnostics = std::env::var_os("TRACELINE_PLAYER_DIAGNOSTICS").is_some();
            let mut last_reading = None;
            // What the open score's files were when last read, and whether a
            // saved version is waiting for the stream to stop.
            let mut seen = None;
            let mut deferred = false;
            loop {
                let command = receive.recv_timeout(Duration::from_millis(100)).map(|request: Request| {
                    session.display.revision = request.revision;
                    request.command
                });
                let notes_changed = matches!(&command, Ok(Command::Open(..) | Command::Mark { .. } | Command::Note { .. } | Command::RetrySave));
                match command {
                    Ok(Command::Open(path, companions)) => {
                        let (stamp, result) = SourceScan::open(&path, companions)
                            .load(&path, "Choose a readable score and keep its album file beside it.");
                        if result.is_ok() {
                            session.display.state = State::Stopping;
                            let _ = updates.try_send(session.display.clone());
                            if let Some(old) = player.take() { old.stop(); }
                        }
                        if session.accept(result) && let Some(path) = &session.display.path {
                            seen = stamp;
                            deferred = false;
                            ledgers.entry(path.clone()).or_insert_with(|| store.load(path));
                        }
                    }
                    Ok(Command::Play) => {
                        if player.is_none() && let Some(score) = &session.score {
                                session.display.state = State::Starting;
                                let _ = updates.try_send(session.display.clone());
                                match start_at(score, &requested_volume, 0.0, AmbientConfig::default().seed, session.display.looped, session.display.heard) {
                                    Ok(started) => {
                                        session.display.position = Some(started.position_reader());
                                        player = Some(started);
                                        session.display.error = None;
                                        session.display.state = State::Playing;
                                    }
                                    Err(error) => {
                                        session.display.error = Some(format!("Could not play: {error}. Check the default sound output, then try Play again."));
                                        session.display.state = State::Stopped;
                                    }
                                }
                        }
                    }
                    Ok(Command::Resume) => {
                        // A queued acknowledgement must not overwrite a newer pause
                        // on the captured stream.
                        if let Some(playing) = &player {
                            session.display.state = if playing.position_reader().is_paused() { State::Paused } else { State::Playing };
                        }
                    }
                    Ok(Command::Stop) => {
                        session.display.state = State::Stopping;
                        let _ = updates.try_send(session.display.clone());
                        if let Some(old) = player.take() {
                            session.observe(&old);
                            old.stop();
                        }
                        session.display.state = if session.score.is_some() { State::Stopped } else { State::Empty };
                    }
                    Ok(Command::Mark { path, marker, pause }) => {
                        // A replacement can finish after the keypress; the captured marker still belongs to its original score.
                        let ledger = ledgers.entry(path.clone()).or_insert_with(|| store.load(&path));
                        ledger.markers.push(marker);
                        ledger.markers.sort_by(|a, b| a.seconds().total_cmp(&b.seconds()).then(a.id.cmp(&b.id)));
                        if pause && session.display.path.as_ref() == Some(&path)
                            && session.display.state == State::Playing && player.as_ref().is_some_and(|playing| playing.position_reader().is_paused()) {
                            session.display.state = State::Paused;
                        }
                        store.save(&path, ledger);
                    }
                    Ok(Command::Note { path, id, text }) => {
                        if let Some(ledger) = ledgers.get_mut(&path)
                            && let Some(marker) = ledger.markers.iter_mut().find(|marker| marker.id == id) {
                            marker.note = text;
                            store.save(&path, ledger);
                        }
                    }
                    Ok(Command::Replay { path, id }) => {
                        if session.display.path.as_ref() == Some(&path)
                            && let Some(marker) = ledgers.get(&path).and_then(|ledger| ledger.markers.iter().find(|marker| marker.id == id))
                            && let Some(score) = &session.score {
                            session.display.state = State::Preparing;
                            let _ = updates.try_send(session.display.clone());
                            if let Some(old) = player.take() { old.stop(); }
                            // A replay is a time in the piece, not a section to stay in.
                            session.display.looped = None;
                            match start_at(score, &requested_volume, marker.replay_seconds(), marker.seed, None, session.display.heard) {
                                Ok(started) => {
                                    session.display.position = Some(started.position_reader());
                                    session.observe(&started);
                                    player = Some(started);
                                    session.display.state = State::Playing;
                                    session.display.error = None;
                                }
                                Err(error) => {
                                    session.display.state = State::Stopped;
                                    session.display.error = Some(format!("Could not replay: {error}. Check the default sound output, then try Replay again."));
                                }
                            }
                        }
                    }
                    Ok(Command::RetrySave) => {
                        for (path, ledger) in &mut ledgers {
                            if ledger.retryable() { store.save(path, ledger); }
                        }
                    }
                    Ok(Command::Flush) => {}
                    Ok(Command::Volume(_)) => {
                        session.display.volume = (requested_volume.get() * 100.0).round() as u8;
                    }
                    Ok(Command::Loop(section)) => {
                        let sections = session.score.as_ref().map_or(0, |score| score.sections.len());
                        session.display.looped = section.filter(|section| *section < sections);
                        if let Some(playing) = &player {
                            if let Some(section) = session.display.looped { playing.go_to(section); }
                            playing.stay(session.display.looped.is_some());
                        }
                    }
                    Ok(Command::Heard(heard)) => {
                        session.display.heard = heard;
                        if let Some(playing) = &player { playing.set_heard(heard); }
                    }
                    Ok(Command::Quit) | Err(RecvTimeoutError::Disconnected) => {
                        if let Some(old) = player.take() { old.stop(); }
                        for (path, ledger) in &ledgers {
                            if let Some(error) = &ledger.error { eprintln!("Unsaved notes for {}: {error}", path.display()); }
                        }
                        break;
                    }
                    Err(RecvTimeoutError::Timeout) => {}
                }
                if let Some(playing) = &player {
                    session.observe(playing);
                    if playing.has_failed() {
                        session.display.error = Some("The sound output stopped. Check the default output, then try Play again.".into());
                        session.display.state = State::Stopped;
                        if let Some(old) = player.take() { old.stop(); }
                    }
                }
                if let (Some(path), Some(score)) = (session.display.path.clone(), &session.score) {
                    let scan = SourceScan::watch(&path, score);
                    let due = scan.changed(seen.as_ref()) || (deferred && player.is_none());
                    if due && scan.can_reload(&path) {
                        let (stamp, result) = scan.load(&path, "Still using the last version that could be read; save again once it is fixed.");
                        seen = stamp;
                        deferred = false;
                        match result {
                            Ok(score) => {
                                // Loops are cast once, when a piece starts: such a change waits for the next Play.
                                let swaps = session.score.as_ref().is_none_or(|old| !score.piece.is_generated() && score.piece.keeps_loops_of(&old.piece));
                                match &player {
                                    Some(_) if !swaps => {
                                        deferred = true;
                                        session.reload_notice(Some("Saved: the parts, the drone or the key changed, and loops are cast once. Stop, then Play to hear it; still playing the version before.".into()));
                                    }
                                    Some(playing) => {
                                        playing.replace_piece(score.piece.clone());
                                        if !session.reload(score) { playing.stay(false); }
                                    }
                                    None => { session.reload(score); }
                                }
                            }
                            Err(error) => session.reload_notice(Some(error)),
                        }
                    }
                }
                if notes_changed {
                    if let Some(path) = &session.display.path && let Some(ledger) = ledgers.get(path) { session.display.ledger = Arc::new(ledger.clone()); }
                    let mut warnings: Vec<_> = ledgers.iter().filter_map(|(path, ledger)| ledger.warning(path)).collect();
                    warnings.sort_by(|a, b| a.title.cmp(&b.title));
                    session.display.save_warnings = Arc::new(warnings);
                }
                let reading = (session.display.state, session.display.seconds, session.display.volume);
                if diagnostics && last_reading != Some(reading) {
                    let display = &session.display;
                    eprintln!("player state={:?} elapsed={} volume={} callbacks={} late={} glitches={} worst={:.3}", display.state, display.seconds, display.volume, display.callbacks, display.late, display.glitches, display.worst_load);
                    last_reading = Some(reading);
                }
                // Only the latest available reading matters; a stalled window must not grow a queue.
                let _ = updates.try_send(session.display.clone());
            }
        })?;
        Ok(Self {
            commands,
            next_revision: AtomicU64::new(1),
            volume,
            updates: snapshots,
            thread: Some(thread),
        })
    }

    pub fn finish_on_quit(&mut self, cx: &mut gpui::App) {
        let commands = self.commands.clone();
        let mut thread = self.thread.take();
        cx.on_app_quit(move |_| {
            // The observer cannot cancel termination; wait here rather than in GPUI's timed quit future.
            drain_before_exit(&commands, thread.take());
            async {}
        })
        .detach();
    }

    pub fn send(&self, command: Command) -> Result<u64, String> {
        if let Command::Volume(volume) = &command {
            self.volume.set(f32::from((*volume).min(100)) / 100.0);
        }
        let revision = self.next_revision.fetch_add(1, Ordering::Relaxed);
        self.commands
            .send(Request { revision, command })
            .map(|_| revision)
            .map_err(|_| "Playback worker stopped. Close and reopen the player.".into())
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.commands.send(Request {
            revision: 0,
            command: Command::Quit,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    // Each journey borrows the same default output; overlap is not a player workflow.
    static OUTPUT: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[cfg(target_os = "macos")]
    const COMPANION: &str = "format 1\n[sound lead]\ncutoff 1700\n";

    #[cfg(target_os = "macos")]
    fn finder_score(folder: &Path) -> PathBuf {
        let path = folder.join("evening.tlscore");
        std::fs::write(
            &path,
            "format 1\ntitle Evening\nalbum shared.txt\n[a]\nbars 2\nstrings: [c3 g3 e4]:32\n",
        )
        .unwrap();
        std::fs::write(folder.join("shared.txt"), COMPANION).unwrap();
        path
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn finder_retries_a_scanned_companion_that_changes_during_load() {
        let scratch = crate::marker_tests::Scratch::new();
        let path = finder_score(&scratch.0);
        let companion = scratch.0.join("shared.txt");
        let (_, initial) =
            SourceScan::open(&path, CompanionScope::BesideScore).load(&path, "Choose a score.");
        let initial = initial.unwrap();
        let scan = SourceScan::watch(&path, &initial);
        std::fs::write(
            &companion,
            format!("{COMPANION}\n# Intended companion revision.\n"),
        )
        .unwrap();

        let (seen, rejected) = scan.load(&path, "Try again.");
        assert!(seen.is_none());
        assert!(
            rejected
                .err()
                .unwrap()
                .contains("changed while it was being read")
        );
        let retry = SourceScan::watch(&path, &initial);
        assert!(retry.changed(seen.as_ref()));
        let (seen, reloaded) = retry.load(&path, "Try again.");
        let reloaded = reloaded.unwrap();
        assert!(seen.is_some());
        assert_eq!(reloaded.path, initial.path);
        assert_ne!(reloaded.identity, initial.identity);
        assert!(!SourceScan::watch(&path, &reloaded).changed(seen.as_ref()));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn finder_watch_warning_does_not_hide_a_replacement_parser_error() {
        let scratch = crate::marker_tests::Scratch::new();
        let folder = scratch.0.join("scores");
        std::fs::create_dir(&folder).unwrap();
        let score = finder_score(&folder);
        let worker = Worker::start_with_store(Store::at(scratch.0.join("notes"))).unwrap();
        let opened = worker
            .send(Command::Open(score.clone(), CompanionScope::BesideScore))
            .unwrap();
        until(&worker, |display| {
            display.revision >= opened && display.state == State::Ready
        });

        let moved = scratch.0.join("moved");
        std::fs::rename(&folder, &moved).unwrap();
        until(&worker, |display| display.finder_watch_warning.is_some());

        let malformed = scratch.0.join("malformed.tlscore");
        std::fs::write(
            &malformed,
            "format 1\nkey d unknown-mode\n[a]\nbars 2\nstrings: [c3 g3 e4]:32\n",
        )
        .unwrap();
        let rejected = worker
            .send(Command::Open(malformed, CompanionScope::BesideScore))
            .unwrap();
        let display = until(&worker, |display| display.revision >= rejected);
        assert_eq!(display.path.as_ref(), Some(&score));
        assert!(
            display
                .error
                .as_deref()
                .is_some_and(|error| error.starts_with("line 2:"))
        );
        assert!(
            display
                .finder_watch_warning
                .as_deref()
                .is_some_and(|warning| warning.contains("original folder"))
        );

        std::fs::rename(moved, folder).unwrap();
        let restored = until(&worker, |display| display.finder_watch_warning.is_none());
        assert_eq!(restored.error, display.error);
    }

    fn replay_ready(display: &Display, revision: u64) -> bool {
        display.revision >= revision && display.state == State::Playing
    }

    #[track_caller]
    fn until(worker: &Worker, matches: impl Fn(&Display) -> bool) -> Display {
        let mut last = None;
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let display = worker.updates.recv_timeout(deadline.saturating_duration_since(Instant::now())).unwrap_or_else(|error| panic!("The playback worker did not reach the requested state: {error:?}; last reading: {last:?}"));
            if matches(&display) {
                return display;
            }
            last = Some(display);
        }
    }

    #[test]
    fn application_quit_can_cancel_failed_saves_and_requires_current_recovery() {
        use crate::quit::{Decision, Gate, Target};
        let scratch = crate::marker_tests::Scratch::new();
        let blocked = scratch.0.join("blocked");
        std::fs::write(&blocked, b"not a directory").unwrap();
        let mut worker = Worker::start_with_store(Store::at(blocked)).unwrap();
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../ambient/fixtures/pieces/morning.txt")
            .canonicalize()
            .unwrap();
        worker.send(Command::open(path.clone())).unwrap();
        until(&worker, |display| display.state == State::Ready);
        let mut marker = crate::marker_tests::capture(&Score::read(&path).unwrap());
        let id = marker.id;
        marker.note = "still editable after cancelling Quit".into();
        worker
            .send(Command::Mark {
                path: path.clone(),
                marker,
                pause: false,
            })
            .unwrap();
        let before = until(&worker, |display| !display.save_warnings.is_empty());
        let drafts = crate::Drafts::new();
        let mut recovered = crate::markers::Notes::new();
        let mut gate = Gate::default();
        assert!(!gate.needs_poll(&before, false, true));
        let revision = worker.send(Command::Flush).unwrap();
        gate.begin(Target::Application, Some(revision));
        assert!(gate.needs_poll(&before, false, true));
        assert_eq!(
            gate.poll(
                &before,
                false,
                crate::notes_are_safe(&before, &drafts, &recovered, false)
            ),
            Decision::Wait
        );
        assert!(gate.cancel_application());
        let ack = until(&worker, |display| display.revision >= revision);
        assert_eq!(
            gate.poll(
                &ack,
                false,
                crate::notes_are_safe(&ack, &drafts, &recovered, false)
            ),
            Decision::Wait
        );
        let revision = worker.send(Command::Flush).unwrap();
        gate.begin(Target::Application, Some(revision));
        let ack = until(&worker, |display| display.revision >= revision);
        assert_eq!(
            gate.poll(
                &ack,
                false,
                crate::notes_are_safe(&ack, &drafts, &recovered, false)
            ),
            Decision::ConfirmQuit
        );
        assert!(!gate.needs_poll(&ack, false, false));
        assert!(gate.needs_poll(&ack, false, true));
        gate.begin(Target::Window, None);
        assert!(gate.application_pending());
        gate.begin(Target::Application, None);
        assert!(gate.application_pending());
        assert_eq!(
            gate.poll(
                &ack,
                false,
                crate::notes_are_safe(&ack, &drafts, &recovered, false)
            ),
            Decision::Wait
        );
        assert!(gate.cancel_application());
        gate.begin(Target::Window, None);
        assert_eq!(
            gate.poll(
                &ack,
                false,
                crate::notes_are_safe(&ack, &drafts, &recovered, false)
            ),
            Decision::WarnWindow
        );
        let revision = worker
            .send(Command::Note {
                path: path.clone(),
                id,
                text: "edited after cancelling Quit".into(),
            })
            .unwrap();
        let current = until(&worker, |display| display.revision >= revision);
        assert_eq!(
            current.ledger.markers[0].note,
            "edited after cancelling Quit"
        );
        drain_before_exit(&worker.commands, worker.thread.take());
        let rejected = worker.send(Command::Flush).ok();
        assert!(rejected.is_none());
        while worker.updates.try_recv().is_ok() {}
        let disconnected = matches!(
            worker.updates.try_recv(),
            Err(mpsc::TryRecvError::Disconnected)
        );
        assert!(disconnected);
        gate.begin(Target::Application, rejected);
        assert_eq!(
            gate.poll(
                &current,
                disconnected,
                crate::notes_are_safe(&current, &drafts, &recovered, false)
            ),
            Decision::ConfirmQuit
        );
        let notes = crate::pending_notes(&current, &drafts);
        Store::recover(&scratch.0.join("first-recovery.txt"), &notes).unwrap();
        recovered.extend(notes);
        let mut drafts = drafts;
        let mut changed = current.ledger.markers[0].clone();
        changed.note = "new text after the first recovery".into();
        drafts.insert((path, id), (u64::MAX, changed));
        assert_eq!(
            gate.poll(
                &current,
                disconnected,
                crate::notes_are_safe(&current, &drafts, &recovered, false)
            ),
            Decision::Wait
        );
        let notes = crate::pending_notes(&current, &drafts);
        let recovery = scratch.0.join("current-recovery.txt");
        Store::recover(&recovery, &notes).unwrap();
        recovered.extend(notes);
        assert!(
            std::fs::read_to_string(recovery)
                .unwrap()
                .contains("new text after the first recovery")
        );
        assert_eq!(
            gate.poll(
                &current,
                disconnected,
                crate::notes_are_safe(&current, &drafts, &recovered, false)
            ),
            Decision::QuitApplication
        );
        assert!(gate.terminating());
        assert!(!gate.cancel_application());
        gate.begin(Target::Window, None);
        assert_eq!(
            gate.poll(
                &current,
                disconnected,
                crate::notes_are_safe(&current, &drafts, &recovered, false)
            ),
            Decision::Wait
        );
    }

    #[test]
    fn close_targets_wait_for_successful_flush_before_allowing_exit() {
        use crate::quit::{Decision, Gate, Target};
        let scratch = crate::marker_tests::Scratch::new();
        let mut worker = Worker::start_with_store(Store::at(scratch.0.join("notes"))).unwrap();
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../ambient/fixtures/pieces/morning.txt")
            .canonicalize()
            .unwrap();
        worker.send(Command::open(path.clone())).unwrap();
        until(&worker, |display| display.state == State::Ready);
        let mut marker = crate::marker_tests::capture(&Score::read(&path).unwrap());
        marker.note = "saved before exit".into();
        worker
            .send(Command::Mark {
                path,
                marker,
                pause: false,
            })
            .unwrap();
        let mut current = until(&worker, |display| !display.ledger.markers.is_empty());
        let drafts = crate::Drafts::new();
        let recovered = crate::markers::Notes::new();
        for (target, allowed) in [
            (Target::Window, Decision::CloseWindow),
            (Target::Application, Decision::QuitApplication),
        ] {
            let revision = worker.send(Command::Flush).unwrap();
            let mut gate = Gate::default();
            gate.begin(target, Some(revision));
            assert_eq!(
                gate.poll(
                    &current,
                    false,
                    crate::notes_are_safe(&current, &drafts, &recovered, false)
                ),
                Decision::Wait
            );
            current = until(&worker, |display| display.revision >= revision);
            assert_eq!(
                gate.poll(
                    &current,
                    false,
                    crate::notes_are_safe(&current, &drafts, &recovered, false)
                ),
                allowed
            );
        }
        drain_before_exit(&worker.commands, worker.thread.take());
    }

    #[test]
    fn native_termination_permission_tracks_latest_local_notes_and_recovery() {
        let safety = crate::quit::Safety::new();
        assert!(safety.allows_termination());
        let scratch = crate::marker_tests::Scratch::new();
        let mut worker = Worker::start_with_store(Store::at(scratch.0.join("data"))).unwrap();
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../ambient/fixtures/pieces/morning.txt")
            .canonicalize()
            .unwrap();
        worker.send(Command::open(path.clone())).unwrap();
        until(&worker, |display| display.state == State::Ready);
        let marker = crate::marker_tests::capture(&Score::read(&path).unwrap());
        let id = marker.id;
        worker
            .send(Command::Mark {
                path: path.clone(),
                marker,
                pause: false,
            })
            .unwrap();
        let saved = until(&worker, |display| !display.ledger.markers.is_empty());
        let mut drafts = crate::Drafts::new();
        let mut recovered = crate::markers::Notes::new();
        safety.publish(crate::notes_are_safe(&saved, &drafts, &recovered, false));
        assert!(safety.allows_termination());

        safety.invalidate();
        assert!(!safety.allows_termination());
        let mut edited = saved.ledger.markers[0].clone();
        edited.note = "Keep the latest input, not the saved reading".into();
        let revision = worker
            .send(Command::Note {
                path: path.clone(),
                id,
                text: edited.note.clone(),
            })
            .unwrap();
        drafts.insert((path.clone(), id), (revision, edited.clone()));
        safety.publish(crate::notes_are_safe(&saved, &drafts, &recovered, false));
        assert!(!safety.allows_termination());
        let confirmed = until(&worker, |display| display.revision >= revision);
        drafts.retain(|_, (revision, _)| *revision > confirmed.revision);
        safety.publish(crate::notes_are_safe(
            &confirmed, &drafts, &recovered, false,
        ));
        assert!(safety.allows_termination());
        drain_before_exit(&worker.commands, worker.thread.take());

        safety.invalidate();
        edited.note = "Also retain input rejected by the disconnected worker".into();
        assert!(
            worker
                .send(Command::Note {
                    path: path.clone(),
                    id,
                    text: edited.note.clone()
                })
                .is_err()
        );
        drafts.insert((path.clone(), id), (u64::MAX, edited.clone()));
        safety.publish(crate::notes_are_safe(
            &confirmed, &drafts, &recovered, false,
        ));
        assert!(!safety.allows_termination());
        let notes = crate::pending_notes(&confirmed, &drafts);
        Store::recover(&scratch.0.join("recovery.txt"), &notes).unwrap();
        recovered.extend(notes);
        safety.publish(crate::notes_are_safe(
            &confirmed, &drafts, &recovered, false,
        ));
        assert!(safety.allows_termination());

        safety.invalidate();
        assert!(!safety.allows_termination());
        let notes = crate::pending_notes(&confirmed, &drafts);
        let (release, blocked) = mpsc::channel();
        let recovery_path = scratch.0.join("second-recovery.txt");
        let writing = std::thread::spawn(move || {
            blocked.recv().unwrap();
            Store::recover(&recovery_path, &notes).unwrap();
        });
        safety.publish(crate::notes_are_safe(
            &confirmed,
            &drafts,
            &recovered,
            !writing.is_finished(),
        ));
        assert!(!safety.allows_termination());
        release.send(()).unwrap();
        writing.join().unwrap();
        safety.publish(crate::notes_are_safe(
            &confirmed, &drafts, &recovered, false,
        ));
        assert!(safety.allows_termination());

        safety.invalidate();
        edited.note = "A clean permit must not survive a later edit".into();
        drafts.insert((path, id), (u64::MAX, edited));
        safety.publish(crate::notes_are_safe(
            &confirmed, &drafts, &recovered, false,
        ));
        assert!(!safety.allows_termination());
    }

    #[test]
    fn accepted_flush_finishes_on_drained_disconnect_and_keeps_recovery_guarded() {
        let scratch = crate::marker_tests::Scratch::new();
        let blocked = scratch.0.join("blocked");
        std::fs::write(&blocked, b"not a directory").unwrap();
        let mut worker = Worker::start_with_store(Store::at(blocked)).unwrap();
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../ambient/fixtures/pieces/morning.txt")
            .canonicalize()
            .unwrap();
        worker.send(Command::open(path.clone())).unwrap();
        let clean = until(&worker, |display| display.state == State::Ready);
        let score = Score::read(&path).unwrap();
        let mut marker = crate::marker_tests::capture(&score);
        marker.note = "keep the note after an accepted close request".into();
        worker
            .send(Command::Mark {
                path,
                marker,
                pause: false,
            })
            .unwrap();
        let cached = until(&worker, |display| !display.save_warnings.is_empty());
        let revision = worker.send(Command::Flush).unwrap();
        drain_before_exit(&worker.commands, worker.thread.take());
        // A full update channel can retain an earlier reading when the worker
        // exits without publishing the close acknowledgement.
        let (publish, readings) = mpsc::sync_channel(1);
        publish.send(cached.clone()).unwrap();
        drop(publish);
        let mut window = cached;
        assert!(!window.refresh_if_current(readings.try_recv().unwrap(), revision));
        let disconnected = matches!(readings.try_recv(), Err(mpsc::TryRecvError::Disconnected));
        assert!(disconnected);
        let drafts = crate::Drafts::new();
        let mut recovered = crate::markers::Notes::new();
        for (target, warning, allowed) in [
            (
                crate::quit::Target::Window,
                crate::quit::Decision::WarnWindow,
                crate::quit::Decision::CloseWindow,
            ),
            (
                crate::quit::Target::Application,
                crate::quit::Decision::ConfirmQuit,
                crate::quit::Decision::QuitApplication,
            ),
        ] {
            let mut gate = crate::quit::Gate::default();
            gate.begin(target, Some(revision));
            assert!(!gate.needs_poll(&window, false, false));
            assert!(gate.needs_poll(&window, disconnected, false));
            assert_eq!(
                gate.poll(
                    &window,
                    disconnected,
                    crate::notes_are_safe(&window, &drafts, &recovered, false)
                ),
                warning
            );
            let mut safe = crate::quit::Gate::default();
            safe.begin(target, Some(revision));
            assert!(safe.needs_poll(&clean, disconnected, false));
            assert_eq!(
                safe.poll(
                    &clean,
                    disconnected,
                    crate::notes_are_safe(&clean, &drafts, &recovered, false)
                ),
                allowed
            );
        }
        let notes = crate::pending_notes(&window, &drafts);
        let recovery = scratch.0.join("accepted-close-recovery.txt");
        Store::recover(&recovery, &notes).unwrap();
        recovered.extend(notes);
        for (target, allowed) in [
            (
                crate::quit::Target::Window,
                crate::quit::Decision::CloseWindow,
            ),
            (
                crate::quit::Target::Application,
                crate::quit::Decision::QuitApplication,
            ),
        ] {
            let mut gate = crate::quit::Gate::default();
            gate.begin(target, Some(revision));
            assert!(gate.needs_poll(&window, disconnected, false));
            assert_eq!(
                gate.poll(
                    &window,
                    disconnected,
                    crate::notes_are_safe(&window, &drafts, &recovered, false)
                ),
                allowed
            );
        }
        assert!(
            std::fs::read_to_string(&recovery)
                .unwrap()
                .contains("keep the note after an accepted close request")
        );
    }

    #[test]
    fn disconnected_worker_keeps_local_edits_guarded_until_exact_recovery() {
        let scratch = crate::marker_tests::Scratch::new();
        let mut worker = Worker::start_with_store(Store::at(scratch.0.join("notes"))).unwrap();
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../ambient/fixtures/pieces/morning.txt")
            .canonicalize()
            .unwrap();
        worker.send(Command::open(path.clone())).unwrap();
        until(&worker, |display| display.state == State::Ready);
        let score = Score::read(&path).unwrap();
        let mut marker = crate::marker_tests::capture(&score);
        let id = marker.id;
        worker
            .send(Command::Mark {
                path: path.clone(),
                marker: marker.clone(),
                pause: false,
            })
            .unwrap();
        let display = until(&worker, |display| display.ledger.markers.len() == 1);
        drain_before_exit(&worker.commands, worker.thread.take());
        marker.note = "typed after the worker disconnected".into();
        assert!(
            worker
                .send(Command::Note {
                    path: path.clone(),
                    id: marker.id,
                    text: marker.note.clone()
                })
                .is_err()
        );
        let mut drafts = crate::Drafts::from([((path.clone(), marker.id), (u64::MAX, marker))]);
        assert!(worker.send(Command::Flush).is_err());
        let mut recovered = crate::markers::Notes::new();
        assert!(!crate::notes_are_safe(&display, &drafts, &recovered, false));
        let notes = crate::pending_notes(&display, &drafts);
        let recovery = scratch.0.join("disconnected-recovery.txt");
        Store::recover(&recovery, &notes).unwrap();
        let (continue_save, wait_for_save) = mpsc::channel();
        let second_file = scratch.0.join("another-recovery.txt");
        let writing = notes.clone();
        let saving = std::thread::spawn(move || {
            wait_for_save.recv().unwrap();
            Store::recover(&second_file, &writing).unwrap();
        });
        recovered.extend(notes);
        assert!(!crate::notes_are_safe(
            &display,
            &drafts,
            &recovered,
            !saving.is_finished()
        ));
        continue_save.send(()).unwrap();
        saving.join().unwrap();
        assert!(crate::notes_are_safe(&display, &drafts, &recovered, false));
        assert!(
            std::fs::read_to_string(&recovery)
                .unwrap()
                .contains("typed after the worker disconnected")
        );
        drafts.get_mut(&(path, id)).unwrap().1.note = "a newer local edit".into();
        assert!(!crate::notes_are_safe(&display, &drafts, &recovered, false));
    }

    #[test]
    fn failed_retry_keeps_exact_recovery_credited_until_an_edit_changes() {
        let scratch = crate::marker_tests::Scratch::new();
        let blocked = scratch.0.join("blocked");
        std::fs::write(&blocked, b"not a directory").unwrap();
        let mut worker = Worker::start_with_store(Store::at(blocked)).unwrap();
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../ambient/fixtures/pieces/morning.txt")
            .canonicalize()
            .unwrap();
        worker.send(Command::open(path.clone())).unwrap();
        until(&worker, |display| display.state == State::Ready);
        let score = Score::read(&path).unwrap();
        let mut marker = crate::marker_tests::capture(&score);
        let id = marker.id;
        marker.note = "keep the valid recovery after retry".into();
        worker
            .send(Command::Mark {
                path: path.clone(),
                marker,
                pause: false,
            })
            .unwrap();
        let display = until(&worker, |display| !display.save_warnings.is_empty());
        let drafts = crate::Drafts::new();
        let recovered = crate::pending_notes(&display, &drafts);
        let recovery = scratch.0.join("retry-recovery.txt");
        Store::recover(&recovery, &recovered).unwrap();
        let saved = std::fs::read(&recovery).unwrap();
        assert!(crate::notes_are_safe(&display, &drafts, &recovered, false));
        let revision = worker.send(Command::RetrySave).unwrap();
        let retried = until(&worker, |display| display.revision >= revision);
        assert!(retried.save_warnings[0].retryable);
        assert!(crate::notes_are_safe(&retried, &drafts, &recovered, false));
        worker
            .send(Command::Note {
                path,
                id,
                text: "a later edit needs another backup".into(),
            })
            .unwrap();
        let changed = until(&worker, |display| {
            display.ledger.markers[0].note == "a later edit needs another backup"
        });
        assert!(!crate::notes_are_safe(&changed, &drafts, &recovered, false));
        assert_eq!(std::fs::read(&recovery).unwrap(), saved);
        drain_before_exit(&worker.commands, worker.thread.take());
    }

    #[test]
    fn periodic_refresh_reuses_note_snapshots_until_notes_change() {
        let scratch = crate::marker_tests::Scratch::new();
        let mut worker = Worker::start_with_store(Store::at(scratch.0.join("notes"))).unwrap();
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../ambient/fixtures/pieces/morning.txt")
            .canonicalize()
            .unwrap();
        worker.send(Command::open(path.clone())).unwrap();
        let first = until(&worker, |display| display.state == State::Ready);
        let refresh = until(&worker, |display| display.state == State::Ready);
        assert!(Arc::ptr_eq(&first.ledger, &refresh.ledger));
        assert!(Arc::ptr_eq(&first.save_warnings, &refresh.save_warnings));
        let score = Score::read(&path).unwrap();
        worker
            .send(Command::Mark {
                path,
                marker: crate::marker_tests::capture(&score),
                pause: false,
            })
            .unwrap();
        let changed = until(&worker, |display| display.ledger.markers.len() == 1);
        assert!(!Arc::ptr_eq(&first.ledger, &changed.ledger));
        let refresh = until(&worker, |display| display.ledger.markers.len() == 1);
        assert!(Arc::ptr_eq(&changed.ledger, &refresh.ledger));
        assert!(Arc::ptr_eq(&changed.save_warnings, &refresh.save_warnings));
        drain_before_exit(&worker.commands, worker.thread.take());
    }

    #[test]
    fn saved_score_is_read_again_and_a_wrong_one_keeps_the_last_good_version() {
        let scratch = crate::marker_tests::Scratch::new();
        let mut worker = Worker::start_with_store(Store::at(scratch.0.join("notes"))).unwrap();
        let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../ambient/fixtures/pieces/courtyard.txt");
        let text = std::fs::read_to_string(source).unwrap();
        let path = scratch.0.join("courtyard.txt");
        std::fs::write(&path, &text).unwrap();
        worker.send(Command::open(path.clone())).unwrap();
        let ready = until(&worker, |display| display.state == State::Ready);
        assert_eq!(ready.title, "Courtyard");
        let revision = worker.send(Command::Loop(Some(1))).unwrap();
        let looped = until(&worker, |display| display.revision >= revision);
        assert_eq!(looped.looped, Some(1));
        // File times can be a second coarse: a save is told by a later time.
        let later = |seconds| {
            let file = std::fs::File::options().write(true).open(&path).unwrap();
            file.set_modified(SystemTime::now() + Duration::from_secs(seconds))
                .unwrap();
        };
        std::fs::write(
            &path,
            text.replacen("title Courtyard", "title Courtyard, saved", 1),
        )
        .unwrap();
        later(2);
        let reloaded = until(&worker, |display| display.reloads == 1);
        assert_eq!(reloaded.title, "Courtyard, saved");
        assert_eq!(reloaded.state, State::Ready);
        assert_eq!(reloaded.looped, Some(1));
        std::fs::write(&path, text.replacen("format 1", "format 999", 1)).unwrap();
        later(4);
        let wrong = until(&worker, |display| display.error.is_some());
        assert_eq!(wrong.title, "Courtyard, saved");
        assert_eq!(wrong.reloads, 1);
        let error = wrong.error.unwrap();
        assert!(
            error.contains("line") && error.contains("Still using"),
            "{error}"
        );
        std::fs::write(&path, &text).unwrap();
        later(6);
        let fixed = until(&worker, |display| display.reloads == 2);
        assert_eq!(fixed.title, "Courtyard");
        assert_eq!(fixed.error, None);
        let revision = worker.send(Command::Loop(Some(99))).unwrap();
        let refused = until(&worker, |display| display.revision >= revision);
        assert_eq!(refused.looped, None);
        drain_before_exit(&worker.commands, worker.thread.take());
    }

    #[test]
    fn synchronous_quit_drains_notes_but_cannot_overcome_failed_storage() {
        let scratch = crate::marker_tests::Scratch::new();
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../ambient/fixtures/pieces/morning.txt")
            .canonicalize()
            .unwrap();
        let score = Score::read(&path).unwrap();
        for case in ["writable", "blocked", "conflicting"] {
            let root = scratch.0.join(case);
            if case == "blocked" {
                std::fs::write(&root, b"not a directory").unwrap();
            }
            if case == "conflicting" {
                let store = Store::at(root.clone());
                let mut ledger = store.load(&path);
                ledger.markers.push(crate::marker_tests::capture(&score));
                store.save(&path, &mut ledger);
            }
            let mut worker = Worker::start_with_store(Store::at(root.clone())).unwrap();
            worker.send(Command::open(path.clone())).unwrap();
            until(&worker, |display| display.state == State::Ready);
            if case == "conflicting" {
                let store = Store::at(root.clone());
                let mut ledger = store.load(&path);
                ledger.markers[0].note = "saved by another window".into();
                store.save(&path, &mut ledger);
            } else {
                worker
                    .send(Command::Mark {
                        path: path.clone(),
                        marker: crate::marker_tests::capture(&score),
                        pause: false,
                    })
                    .unwrap();
            }
            worker
                .send(Command::Note {
                    path: path.clone(),
                    id: 1,
                    text: "queued before native Quit".into(),
                })
                .unwrap();
            drain_before_exit(&worker.commands, worker.thread.take());
            let restored = Store::at(root).load(&path);
            println!(
                "Synchronous quit {case}: persisted note = {:?}",
                restored.markers.first().map(|marker| marker.note.as_str())
            );
            assert_eq!(
                restored.markers.first().map(|marker| marker.note.as_str()),
                match case {
                    "blocked" => None,
                    "conflicting" => Some("saved by another window"),
                    _ => Some("queued before native Quit"),
                }
            );
        }
    }

    #[test]
    #[ignore = "needs a real default output, or an isolated clocked null sink"]
    fn real_output_replay_uses_piece_time_and_clamps_at_the_start() {
        let _output = OUTPUT.lock().unwrap();
        let scratch = crate::marker_tests::Scratch::new();
        let mut worker = Worker::start_with_store(Store::at(scratch.0.join("notes"))).unwrap();
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../ambient/fixtures/pieces/morning.txt")
            .canonicalize()
            .unwrap();
        worker.send(Command::open(path.clone())).unwrap();
        until(&worker, |display| display.state == State::Ready);
        worker.send(Command::Volume(0)).unwrap();
        worker.send(Command::Play).unwrap();
        let mut targets = Vec::new();
        let mut window = None;
        let playing = until(&worker, |display| display.state == State::Playing);
        let rate = playing.position.as_ref().unwrap().sample_rate;
        let score = crate::session::Score::read(&path).unwrap();
        for (id, frame_count) in [
            (1, u64::from(rate) * 2 + 12345),
            (2, u64::from(rate) * 6 + 12345),
        ] {
            // A non-whole-second render exposes truncation that whole-second device buffers can hide.
            let mut engine = AmbientEngine::with_piece(
                AmbientConfig {
                    sample_rate: rate,
                    ..AmbientConfig::default()
                },
                score.piece.clone(),
            );
            engine.render(&mut vec![0.0; frame_count as usize * 2]);
            let position = traceline_score::PlaybackPosition {
                frames: engine.frames_rendered(),
                place: engine.place(),
            };
            targets.push((
                id,
                position.frames.saturating_sub(u64::from(rate) * 5),
                rate,
            ));
            let marker = Marker::capture(
                id,
                position,
                rate,
                playing.volume,
                playing.context.as_ref().unwrap(),
            );
            worker
                .send(Command::Mark {
                    path: path.clone(),
                    marker,
                    pause: false,
                })
                .unwrap();
            window = Some(until(&worker, |display| {
                display.ledger.markers.len() == id as usize
            }));
        }
        let mut window = window.expect("the two real marker readings were collected");
        for (id, expected, rate) in targets {
            let delayed = window.clone();
            let revision = worker
                .send(Command::Replay {
                    path: path.clone(),
                    id,
                })
                .unwrap();
            window.state = State::Preparing;
            assert!(!replay_ready(&delayed, revision));
            assert!(!window.refresh_if_current(delayed, revision));
            assert_eq!(window.state, State::Preparing);
            let played = until(&worker, |display| {
                replay_ready(display, revision)
                    && if id == 1 {
                        display.seconds == 0
                    } else {
                        display.seconds >= expected / u64::from(rate)
                    }
            });
            let actual = played.position.as_ref().unwrap().prepared.frames;
            assert_eq!(actual, expected, "replay {id}: prepared start frame");
            assert!(window.refresh_if_current(played.clone(), revision));
            assert_eq!(window.state, State::Playing);
            assert_eq!(played.volume, 0);
            assert!(played.error.is_none());
            println!(
                "Replay marker {id}: expected piece frame {expected}; observed {actual} at {rate} Hz, volume {}%",
                played.volume
            );
        }
        worker.send(Command::Stop).unwrap();
        until(&worker, |display| display.state == State::Stopped);
        worker.send(Command::Quit).unwrap();
        worker.thread.take().unwrap().join().unwrap();
    }

    #[test]
    #[ignore = "needs a real default output, or an isolated clocked null sink"]
    fn real_output_marker_capture_pause_and_notes() {
        let _output = OUTPUT.lock().unwrap();
        let scratch = crate::marker_tests::Scratch::new();
        let mut worker = Worker::start_with_store(Store::at(scratch.0.join("notes"))).unwrap();
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../ambient/fixtures/pieces/morning.txt")
            .canonicalize()
            .unwrap();
        worker.send(Command::open(path.clone())).unwrap();
        until(&worker, |display| display.state == State::Ready);
        worker.send(Command::Play).unwrap();
        let playing = until(&worker, |display| {
            display.state == State::Playing && display.seconds >= 1
        });
        let reader = playing.position.as_ref().unwrap();
        let captured = reader.read();
        let marker = Marker::capture(
            1,
            captured,
            reader.sample_rate,
            playing.volume,
            playing.context.as_ref().unwrap(),
        );
        worker
            .send(Command::Mark {
                path: path.clone(),
                marker,
                pause: false,
            })
            .unwrap();
        let marked = until(&worker, |display| display.ledger.markers.len() == 1);
        assert_eq!(marked.state, State::Playing);
        assert_eq!(marked.ledger.markers[0].frames, captured.frames);
        assert!(marked.ledger.error.is_none());
        reader.pause();
        let position = reader.read();
        assert!(reader.is_paused());
        let marker = Marker::capture(
            2,
            position,
            reader.sample_rate,
            playing.volume,
            playing.context.as_ref().unwrap(),
        );
        worker
            .send(Command::Mark {
                path: path.clone(),
                marker,
                pause: true,
            })
            .unwrap();
        let paused = until(&worker, |display| display.state == State::Paused);
        assert_eq!(paused.ledger.markers.len(), 2);
        worker
            .send(Command::Note {
                path,
                id: 2,
                text: "m — écouter cette attaque".into(),
            })
            .unwrap();
        let noted = until(&worker, |display| {
            display
                .ledger
                .markers
                .get(1)
                .is_some_and(|marker| marker.note == "m — écouter cette attaque")
        });
        assert_eq!(noted.state, State::Paused);
        assert_eq!(noted.ledger.markers.len(), 2);
        assert!(noted.ledger.error.is_none());
        let settled = until(&worker, |display| display.callbacks >= paused.callbacks + 2);
        let paused_frames = settled.position.as_ref().unwrap().read().frames;
        let still_paused = until(&worker, |display| {
            display.callbacks >= settled.callbacks + 3
        });
        assert_eq!(
            still_paused.position.as_ref().unwrap().read().frames,
            paused_frames
        );
        reader.resume();
        let delayed_resume = Command::Resume;
        reader.pause();
        let revision = worker.send(delayed_resume).unwrap();
        let latest_pause = until(&worker, |display| display.revision >= revision);
        assert_eq!(latest_pause.state, State::Paused);
        assert!(reader.is_paused());
        let settled = until(&worker, |display| {
            display.callbacks >= latest_pause.callbacks + 3
        });
        let held = reader.read().frames;
        until(&worker, |display| {
            display.callbacks >= settled.callbacks + 3
        });
        assert_eq!(reader.read().frames, held);
        reader.resume();
        worker.send(Command::Resume).unwrap();
        let resumed = until(&worker, |display| {
            display.state == State::Playing
                && display.position.as_ref().unwrap().read().frames > paused_frames
        });
        assert!(resumed.callbacks > playing.callbacks);
        worker.send(Command::Stop).unwrap();
        until(&worker, |display| display.state == State::Stopped);
        worker.send(Command::Quit).unwrap();
        worker.thread.take().unwrap().join().unwrap();
    }

    #[test]
    #[ignore = "needs a real default output, or an isolated clocked null sink"]
    fn real_output_controls() {
        let _output = OUTPUT.lock().unwrap();
        let scratch = crate::marker_tests::Scratch::new();
        let mut worker = Worker::start_with_store(Store::at(scratch.0.join("notes"))).unwrap();
        let pieces = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../ambient/fixtures/pieces");
        worker
            .send(Command::open(pieces.join("morning.txt")))
            .unwrap();
        let ready = until(&worker, |display| display.state == State::Ready);
        assert_eq!(ready.title, "Morning window");
        assert_eq!(ready.seconds, 0);
        worker.send(Command::Play).unwrap();
        let playing = until(&worker, |display| {
            display.state == State::Playing && display.seconds >= 1
        });
        assert!(playing.callbacks > 0);
        assert!(playing.section.is_some());
        worker.send(Command::Volume(35)).unwrap();
        let changed = until(&worker, |display| display.volume == 35);
        assert_eq!(changed.state, State::Playing);
        assert!(changed.seconds >= playing.seconds);
        // Delayed readings must not undo the newer volume request.
        let mut window = changed.clone();
        window.refresh_playback(playing.clone());
        assert_eq!(window.volume, 35);
        worker
            .send(Command::open(pieces.join("morning.txt/missing.txt")))
            .unwrap();
        let failed = until(&worker, |display| display.error.is_some());
        assert_eq!(failed.title, "Morning window");
        assert_eq!(failed.state, State::Playing);
        worker.send(Command::Stop).unwrap();
        let stopped = until(&worker, |display| display.state == State::Stopped);
        assert!(stopped.seconds >= playing.seconds);
        assert_eq!(worker.volume.get(), 0.35);
        worker.send(Command::Play).unwrap();
        let restarted = until(&worker, |display| display.state == State::Playing);
        assert_eq!(restarted.seconds, 0);
        assert_eq!(restarted.volume, 35);
        worker
            .send(Command::open(pieces.join("strings.txt")))
            .unwrap();
        let replaced = until(&worker, |display| display.title == "String loft");
        assert_eq!(replaced.state, State::Ready);
        assert_eq!(replaced.seconds, 0);
        assert_eq!(replaced.volume, 35);
        assert_eq!(replaced.error, None);
        println!(
            "Real Player: {} callbacks, {} late, {} glitches, worst {:.3}; volume, bad-file preservation, stop, restart and replacement passed",
            stopped.callbacks, stopped.late, stopped.glitches, stopped.worst_load
        );
        drain_before_exit(&worker.commands, worker.thread.take());
    }
}
