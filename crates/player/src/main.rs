mod comment;
#[cfg(target_os = "macos")]
mod finder_files;
#[cfg(test)]
mod marker_tests;
mod markers;
mod quit;
mod session;
mod worker;

use gpui::{
    App, Bounds, Context, FocusHandle, KeyDownEvent, MouseButton, PathPromptOptions, SharedString,
    Window, WindowBounds, WindowOptions, div, prelude::*, px, rgb, size,
};
use session::{Display, State, elapsed};
use std::{sync::mpsc, time::Duration};
use traceline_score::Heard;
use worker::{Command, Worker};

const APP_NAME: &str = "Traceline Score";

gpui::actions!(player, [Quit]);

/// Open, Play, Stop, Mark and Volume come first in the order of focus;
/// then the sections, the sounds, the markers and the footer.
const FIXED: usize = 5;

type Drafts = std::collections::HashMap<(std::path::PathBuf, u64), (u64, markers::Marker)>;

fn pending_notes(display: &Display, drafts: &Drafts) -> markers::Notes {
    let mut notes: markers::Notes = display
        .save_warnings
        .iter()
        .flat_map(|warning| {
            warning
                .markers
                .iter()
                .map(|marker| ((warning.path.clone(), marker.id), marker.clone()))
        })
        .collect();
    // Local edits supersede older worker readings, including edits the worker never accepted.
    notes.extend(
        drafts
            .iter()
            .map(|(key, (_, marker))| (key.clone(), marker.clone())),
    );
    notes
}

fn notes_are_safe(
    display: &Display,
    drafts: &Drafts,
    recovered: &markers::Notes,
    saving_recovery: bool,
) -> bool {
    !saving_recovery
        && pending_notes(display, drafts)
            .iter()
            .all(|(key, marker)| recovered.get(key) == Some(marker))
}

struct PlayerWindow {
    worker: Option<Worker>,
    display: Display,
    focus: FocusHandle,
    control: usize,
    /// Whether a sound asked for is heard alone.
    solo: bool,
    opening: bool,
    picker_error: Option<String>,
    font: SharedString,
    editing: Option<(std::path::PathBuf, u64, gpui::Entity<comment::Comment>)>,
    edit_subscription: Option<gpui::Subscription>,
    next_marker: u64,
    pending_revision: u64,
    marker_scroll: gpui::ScrollHandle,
    drafts: Drafts,
    recovered: markers::Notes,
    exit: quit::Gate,
    exit_check: bool,
    close_error: Option<String>,
    saving_recovery: bool,
}

impl PlayerWindow {
    fn new(
        window: &mut Window,
        cx: &mut Context<Self>,
        documents: mpsc::Receiver<Result<Command, &'static str>>,
    ) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let (mut worker, error) = match Worker::start() {
            Ok(worker) => (Some(worker), None),
            Err(error) => (
                None,
                Some(format!(
                    "Could not start playback: {error}. Close and reopen the player."
                )),
            ),
        };
        if let Some(worker) = &mut worker {
            worker.finish_on_quit(cx);
        }
        // A score named on the command line is opened as Open… would open it, and not played.
        let opened = std::env::args_os()
            .nth(1)
            .filter(|path| !path.to_string_lossy().starts_with('-'))
            .and_then(|path| worker.as_ref()?.send(Command::open(path.into())).ok());
        let weak = cx.weak_entity();
        window.on_window_should_close(cx, move |_, cx| {
            weak.update(cx, |view, cx| {
                if view.exit.application_pending() {
                    return false;
                }
                view.begin_exit(quit::Target::Window, cx);
                view.resolve_exit(false, cx) == quit::Decision::CloseWindow
            })
            .unwrap_or(true)
        });
        let handle = window.window_handle();
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(100))
                    .await;
                let close = this.update(cx, |view, cx| {
                    if quit::take_request() {
                        view.begin_exit(quit::Target::Application, cx);
                    }
                    if let Ok(document) = documents.try_recv()
                        && !view.exit.application_pending()
                    {
                        view.open_document(document, cx);
                    }
                    let mut disconnected = false;
                    if let Some(worker) = &view.worker {
                        loop {
                            let display = match worker.updates.try_recv() {
                                Ok(display) => display,
                                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                                    disconnected = true;
                                    break;
                                }
                            };
                            let notes_changed =
                                !std::sync::Arc::ptr_eq(&view.display.ledger, &display.ledger)
                                    || !std::sync::Arc::ptr_eq(
                                        &view.display.save_warnings,
                                        &display.save_warnings,
                                    );
                            let previous_drafts = view.drafts.len();
                            let previous_path = view.display.path.clone();
                            let focused_marker = view
                                .control
                                .checked_sub(view.first_marker())
                                .and_then(|index| {
                                    view.display
                                        .ledger
                                        .markers
                                        .get(index / 3)
                                        .map(|marker| (marker.id, index % 3))
                                });
                            if !view
                                .display
                                .refresh_if_current(display, view.pending_revision)
                            {
                                continue;
                            }
                            // FIFO revisions acknowledge edits even after switching to another score.
                            view.drafts
                                .retain(|_, (revision, _)| *revision > view.display.revision);
                            view.exit_check |=
                                notes_changed || previous_drafts != view.drafts.len();
                            if previous_path != view.display.path {
                                view.editing = None;
                                view.edit_subscription = None;
                                view.control = view.control.min(4);
                            } else if let Some((id, action)) = focused_marker
                                && let Some(row) = view
                                    .display
                                    .ledger
                                    .markers
                                    .iter()
                                    .position(|marker| marker.id == id)
                            {
                                view.control = view.first_marker() + row * 3 + action;
                            }
                            view.next_marker = view.next_marker.max(
                                view.display
                                    .ledger
                                    .markers
                                    .iter()
                                    .map(|marker| marker.id)
                                    .max()
                                    .unwrap_or(0)
                                    .saturating_add(1),
                            );
                            cx.notify();
                        }
                    }
                    view.resolve_exit(disconnected, cx)
                });
                match close {
                    Ok(quit::Decision::CloseWindow) => {
                        let _ = handle.update(cx, |_, window, _| window.remove_window());
                        break;
                    }
                    Ok(quit::Decision::QuitApplication) => {
                        let _ = handle.update(cx, |_, window, cx| window.blur(cx));
                        quit::reply(true);
                    }
                    Err(_) => break,
                    _ => {}
                }
            }
        })
        .detach();
        let fonts = cx.text_system().all_font_names();
        let font = ["DejaVu Sans Mono", "Menlo", "Consolas", "Liberation Mono"]
            .into_iter()
            .find(|name| fonts.iter().any(|font| font == name))
            .unwrap_or("monospace")
            .into();
        Self {
            worker,
            display: Display {
                error,
                ..Display::default()
            },
            focus,
            control: 0,
            solo: false,
            opening: false,
            picker_error: None,
            font,
            editing: None,
            edit_subscription: None,
            next_marker: 1,
            pending_revision: opened.unwrap_or(0),
            marker_scroll: gpui::ScrollHandle::new(),
            drafts: std::collections::HashMap::new(),
            exit: quit::Gate::default(),
            exit_check: false,
            close_error: None,
            saving_recovery: false,
            recovered: markers::Notes::new(),
        }
    }

    fn begin_exit(&mut self, target: quit::Target, cx: &mut Context<Self>) {
        if self.exit.application_pending() {
            return;
        }
        self.close_error = (target == quit::Target::Application).then(|| {
            "Quit is waiting for pending note saves. Cancel Quit to keep the player open.".into()
        });
        let revision = self
            .send(Command::Flush, cx)
            .then_some(self.pending_revision);
        self.exit.begin(target, revision);
        cx.notify();
    }

    fn resolve_exit(&mut self, disconnected: bool, cx: &mut Context<Self>) -> quit::Decision {
        let changed = std::mem::take(&mut self.exit_check);
        let needed = self.exit.needs_poll(&self.display, disconnected, changed);
        if changed || needed {
            self.refresh_quit_safety();
        }
        if !needed {
            return quit::Decision::Wait;
        }
        let decision = self
            .exit
            .poll(&self.display, disconnected, quit::notes_safe());
        if decision == quit::Decision::QuitApplication {
            self.editing = None;
            self.edit_subscription = None;
            cx.notify();
        }
        self.close_error = match decision {
            quit::Decision::ConfirmQuit => Some("Quit is waiting because notes could not be saved. Cancel Quit to keep editing, or retry saving or save a recovery file.".into()),
            quit::Decision::WarnWindow if disconnected => Some("Playback worker stopped before closing. Save a recovery file before closing again.".into()),
            quit::Decision::WarnWindow => Some("Could not close with unsaved notes. Retry saving, or save a recovery file before closing again.".into()),
            _ => return decision,
        };
        cx.notify();
        decision
    }

    fn refresh_quit_safety(&self) {
        quit::publish_notes(notes_are_safe(
            &self.display,
            &self.drafts,
            &self.recovered,
            self.saving_recovery,
        ));
    }

    fn sections(&self) -> &[String] {
        self.display
            .context
            .as_ref()
            .map_or(&[], |context| &context.sections)
    }

    /// The Solo switch, which stands before the sounds when there are any.
    fn solo_at(&self) -> Option<usize> {
        (!self.display.sounds.is_empty()).then(|| FIXED + self.sections().len())
    }

    fn first_sound(&self) -> usize {
        self.solo_at()
            .map_or(FIXED + self.sections().len(), |solo| solo + 1)
    }

    fn first_marker(&self) -> usize {
        self.first_sound() + self.display.sounds.len()
    }

    /// Goes to a section and stays in it; asked of the one stayed in, lets the piece move on.
    fn toggle_loop(&mut self, section: usize, cx: &mut Context<Self>) {
        self.display.looped = (self.display.looped != Some(section)).then_some(section);
        self.send(Command::Loop(self.display.looped), cx);
    }

    /// Takes a sound out of what is heard or brings it back. With `alone`
    /// it is left alone, and asked again brings everything back.
    fn toggle_sound(&mut self, index: usize, alone: bool, cx: &mut Context<Self>) {
        let alone = alone || self.solo;
        let Some((_, sound)) = self.display.sounds.get(index) else {
            return;
        };
        let heard = self.display.heard;
        self.display.heard = if alone {
            if heard == *sound { Heard::ALL } else { *sound }
        } else if heard.with(*sound) == heard {
            heard.without(*sound)
        } else {
            heard.with(*sound)
        };
        self.send(Command::Heard(self.display.heard), cx);
    }

    /// Turns Solo on or off. While it is on, a sound asked for is heard
    /// alone; turned off, everything is heard again.
    fn toggle_solo(&mut self, cx: &mut Context<Self>) {
        self.solo = !self.solo;
        if !self.solo && !self.display.heard.is_all() {
            self.display.heard = Heard::ALL;
            self.send(Command::Heard(Heard::ALL), cx);
        }
    }

    fn footer_end(&self) -> usize {
        self.first_marker()
            + self.display.ledger.markers.len() * 3
            + usize::from(self.can_retry())
            + usize::from(self.has_unsaved()) * 2
    }

    fn can_retry(&self) -> bool {
        self.display
            .save_warnings
            .iter()
            .any(|warning| warning.retryable)
    }

    fn has_unsaved(&self) -> bool {
        !self.drafts.is_empty()
            || self
                .display
                .save_warnings
                .iter()
                .any(|warning| !warning.markers.is_empty())
    }

    fn save_recovery(&mut self, cx: &mut Context<Self>) {
        if self.saving_recovery {
            return;
        }
        quit::invalidate_notes();
        self.saving_recovery = true;
        self.exit_check = true;
        let directory = self
            .display
            .path
            .as_deref()
            .and_then(|path| path.parent())
            .unwrap_or(std::path::Path::new("."));
        let choice = cx.prompt_for_new_path(directory, Some("listening-notes-recovery.txt"));
        cx.spawn(async move |this, cx| {
            let result = match choice.await {
                Ok(Ok(Some(path))) => {
                    let Ok(notes) = this.update(cx, |view, _| pending_notes(&view.display, &view.drafts)) else { return; };
                    Some(cx.background_executor().spawn(async move {
                        markers::Store::recover(&path, &notes).map(|()| (path, notes))
                    }).await)
                }
                Ok(Ok(None)) => None,
                _ => Some(Err("Could not choose a recovery file. Try another writable folder.".into())),
            };
            let _ = this.update(cx, |view, cx| {
                view.saving_recovery = false;
                view.exit_check = true;
                match result {
                    Some(Ok((path, notes))) => {
                        view.recovered.extend(notes);
                        view.close_error = Some(format!("Recovery saved to {}. Original notes files are unchanged; you can now close if there are no newer edits.", path.display()));
                    }
                    Some(Err(error)) => view.close_error = Some(error),
                    None => {}
                }
                view.refresh_quit_safety();
                cx.notify();
            });
        }).detach();
    }

    fn local_note<'a>(
        &'a self,
        path: Option<&std::path::Path>,
        marker: &'a markers::Marker,
    ) -> &'a str {
        path.and_then(|path| self.drafts.get(&(path.to_path_buf(), marker.id)))
            .map(|(_, marker)| marker.note.as_str())
            .unwrap_or(&marker.note)
    }

    fn local_marker(
        &self,
        path: Option<&std::path::Path>,
        marker: &markers::Marker,
    ) -> markers::Marker {
        let mut marker = marker.clone();
        marker.note = self.local_note(path, &marker).to_owned();
        marker
    }

    fn recovery_text(&self) -> String {
        pending_notes(&self.display, &self.drafts)
            .iter()
            .map(|((path, _), marker)| marker.copied(path))
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn send(&mut self, command: Command, cx: &mut Context<Self>) -> bool {
        if matches!(&command, Command::Mark { .. } | Command::Note { .. }) {
            quit::invalidate_notes();
        }
        self.exit_check |= matches!(
            &command,
            Command::Flush
                | Command::Open(..)
                | Command::Mark { .. }
                | Command::Note { .. }
                | Command::RetrySave
        );
        let accepted = if let Some(worker) = &self.worker {
            match worker.send(command) {
                Ok(revision) => {
                    self.pending_revision = revision;
                    true
                }
                Err(error) => {
                    self.display.error = Some(error);
                    false
                }
            }
        } else {
            false
        };
        cx.notify();
        accepted
    }

    fn open_document(&mut self, document: Result<Command, &'static str>, cx: &mut Context<Self>) {
        match document {
            Ok(command) => {
                self.picker_error = None;
                self.send(command, cx);
            }
            Err(error) => {
                self.picker_error = Some(error.into());
                cx.notify();
            }
        }
    }

    fn open(&mut self, cx: &mut Context<Self>) {
        if self.exit.terminating() {
            return;
        }
        if self.opening {
            return;
        }
        self.opening = true;
        self.picker_error = None;
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Open a score".into()),
        });
        cx.spawn(async move |this, cx| {
            let result = paths.await;
            let _ = this.update(cx, |view, cx| {
                view.opening = false;
                if view.exit.terminating() { return; }
                match result {
                    Ok(Ok(Some(paths))) => {
                        if let [path] = paths.as_slice() {
                            view.open_document(Ok(Command::open(path.clone())), cx);
                        }
                    }
                    Ok(Ok(None)) => {}
                    _ => view.picker_error = Some("Could not open the file picker. Check your desktop file-picker service and try again.".into()),
                }
                cx.notify();
            });
        }).detach();
        cx.notify();
    }

    fn can_play(&self) -> bool {
        self.worker.is_some()
            && matches!(
                self.display.state,
                State::Ready | State::Stopped | State::Paused
            )
    }

    fn can_stop(&self) -> bool {
        matches!(self.display.state, State::Playing | State::Paused)
    }

    fn activate(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.exit.terminating() {
            return;
        }
        self.control = index;
        match index {
            0 => self.open(cx),
            1 if self.can_play() => {
                if self.display.state == State::Paused
                    && let Some(reader) = &self.display.position
                {
                    reader.resume();
                    self.display.state = State::Playing;
                    self.send(Command::Resume, cx);
                } else {
                    self.display.state = State::Starting;
                    self.send(Command::Play, cx);
                }
            }
            2 if self.can_stop() => {
                self.display.state = State::Stopping;
                self.send(Command::Stop, cx);
            }
            3 => self.mark(false, window, cx),
            index if (FIXED..FIXED + self.sections().len()).contains(&index) => {
                self.toggle_loop(index - FIXED, cx)
            }
            index if self.solo_at() == Some(index) => self.toggle_solo(cx),
            index if (self.first_sound()..self.first_marker()).contains(&index) => {
                self.toggle_sound(index - self.first_sound(), false, cx)
            }
            index if index >= self.first_marker() => {
                let first = self.first_marker();
                let row = (index - first) / 3;
                let footer = first + self.display.ledger.markers.len() * 3;
                if index == self.footer_end() && self.exit.application_pending() {
                    if self.exit.cancel_application() {
                        quit::reply(false);
                        self.close_error = Some("Quit cancelled. Your notes remain open.".into());
                        self.control = 4;
                        if let Some((_, _, editor)) = &self.editing {
                            let focus = editor.read(cx).focus.clone();
                            window.focus(&focus, cx);
                        }
                    }
                } else if index == footer && self.can_retry() {
                    self.close_error = None;
                    self.send(Command::RetrySave, cx);
                } else if index == footer + usize::from(self.can_retry()) && self.has_unsaved() {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(self.recovery_text()));
                    self.close_error = Some("Unsaved changes copied. The clipboard is not a saved backup; save a recovery file before closing.".into());
                } else if index == footer + usize::from(self.can_retry()) + 1 && self.has_unsaved()
                {
                    self.save_recovery(cx);
                } else if let Some(marker) = self.display.ledger.markers.get(row) {
                    let marker = self.local_marker(self.display.path.as_deref(), marker);
                    match (index - first) % 3 {
                        0 => self.edit(marker.id, marker.note, window, cx),
                        1 => {
                            if let Some(path) = &self.display.path {
                                cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                    marker.copied(path),
                                ));
                            }
                        }
                        _ if !matches!(
                            self.display.state,
                            State::Starting | State::Preparing | State::Stopping
                        ) =>
                        {
                            if let Some(path) = self.display.path.clone() {
                                self.display.state = State::Preparing;
                                self.send(
                                    Command::Replay {
                                        path,
                                        id: marker.id,
                                    },
                                    cx,
                                );
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
        cx.notify();
    }

    fn edit(&mut self, id: u64, text: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.display.path.clone() else {
            return;
        };
        let Some(marker) = self
            .drafts
            .get(&(path.clone(), id))
            .map(|(_, marker)| marker.clone())
            .or_else(|| {
                self.display
                    .ledger
                    .markers
                    .iter()
                    .find(|marker| marker.id == id)
                    .cloned()
            })
        else {
            return;
        };
        let editor = cx.new(|cx| comment::Comment::new(text, cx));
        let save_path = path.clone();
        self.edit_subscription = Some(cx.subscribe(
            &editor,
            move |view, _, change: &comment::Changed, cx| {
                view.close_error = None;
                let accepted = view.send(
                    Command::Note {
                        path: save_path.clone(),
                        id,
                        text: change.0.clone(),
                    },
                    cx,
                );
                let revision = if accepted {
                    view.pending_revision
                } else {
                    u64::MAX
                };
                let mut marker = marker.clone();
                marker.note = change.0.clone();
                view.drafts
                    .insert((save_path.clone(), id), (revision, marker));
                view.refresh_quit_safety();
            },
        ));
        let focus = editor.read(cx).focus.clone();
        window.focus(&focus, cx);
        self.editing = Some((path, id, editor));
        cx.notify();
    }

    fn mark(&mut self, pause: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.exit.terminating() {
            return;
        }
        if self.display.state != State::Playing {
            return;
        }
        let (Some(reader), Some(path)) = (&self.display.position, &self.display.path) else {
            return;
        };
        self.close_error = None;
        if pause {
            reader.pause();
        }
        let position = reader.read();
        let Some(context) = &self.display.context else {
            return;
        };
        let rate = reader.sample_rate;
        let id = self.next_marker;
        self.next_marker = self.next_marker.saturating_add(1);
        let marker = markers::Marker::capture(id, position, rate, self.display.volume, context);
        let save_path = path.clone();
        let accepted = self.send(
            Command::Mark {
                path: path.clone(),
                marker: marker.clone(),
                pause,
            },
            cx,
        );
        let revision = if accepted {
            self.pending_revision
        } else {
            u64::MAX
        };
        self.drafts.insert((save_path, id), (revision, marker));
        self.refresh_quit_safety();
        if pause {
            self.display.state = State::Paused;
            self.edit(id, String::new(), window, cx);
        }
    }

    fn volume(&mut self, volume: u8, cx: &mut Context<Self>) {
        if self.exit.terminating() {
            return;
        }
        self.control = 4;
        self.display.volume = volume.min(100);
        self.send(Command::Volume(self.display.volume), cx);
    }

    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((_, _, editor)) = &self.editing
            && editor.read(cx).focus.is_focused(window)
        {
            if matches!(event.keystroke.key.as_str(), "escape" | "enter" | "tab") {
                self.editing = None;
                self.edit_subscription = None;
                window.focus(&self.focus, cx);
                cx.stop_propagation();
                cx.notify();
            }
            return;
        }
        let controls = self.footer_end() + usize::from(self.exit.application_pending());
        match event.keystroke.key.as_str() {
            "m" | "M"
                if !event.keystroke.modifiers.control
                    && !event.keystroke.modifiers.platform
                    && !event.is_held =>
            {
                self.mark(event.keystroke.modifiers.shift, window, cx);
            }
            "tab" => {
                self.control = (self.control
                    + if event.keystroke.modifiers.shift {
                        controls - 1
                    } else {
                        1
                    })
                    % controls
            }
            "o" if event.keystroke.modifiers.control || event.keystroke.modifiers.platform => {
                self.open(cx)
            }
            "enter" | "space"
                if event.keystroke.modifiers.shift
                    && (self.first_sound()..self.first_marker()).contains(&self.control) =>
            {
                self.toggle_sound(self.control - self.first_sound(), true, cx)
            }
            "enter" | "space" => self.activate(self.control, window, cx),
            "left" | "down" if self.control == 4 => {
                self.volume(self.display.volume.saturating_sub(5), cx)
            }
            "right" | "up" if self.control == 4 => {
                self.volume(self.display.volume.saturating_add(5).min(100), cx)
            }
            "home" if self.control == 4 => self.volume(0, cx),
            "end" if self.control == 4 => self.volume(100, cx),
            _ => return,
        }
        if self.control >= self.first_marker() {
            self.marker_scroll
                .scroll_to_item(1 + (self.control - self.first_marker()) / 3);
        }
        cx.stop_propagation();
        cx.notify();
    }

    fn button(
        &self,
        label: &'static str,
        index: usize,
        enabled: bool,
        window: &Window,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        div()
            .id(SharedString::from(label))
            .px_4()
            .py_2()
            .min_w(px(86.))
            .text_center()
            .bg(rgb(if enabled { 0x3b443c } else { 0x303731 }))
            .border_1()
            .border_color(rgb(
                if self.control == index && self.focus.is_focused(window) {
                    0xb7efbf
                } else {
                    0x626d63
                },
            ))
            .text_color(rgb(if enabled { 0xf0f4ef } else { 0x909a92 }))
            .when(enabled, |button| {
                button
                    .cursor_pointer()
                    .hover(|style| style.bg(rgb(0x4b574d)))
            })
            .on_click(cx.listener(move |view, _, window, cx| {
                if index == 3 {
                    view.mark(false, window, cx);
                } else {
                    window.focus(&view.focus, cx);
                    view.activate(index, window, cx);
                }
            }))
            .child(label)
    }

    /// A small switch: a section to stay in, or a sound that is heard.
    fn chip(
        &self,
        label: &str,
        index: usize,
        on: bool,
        window: &Window,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        div()
            .id(("chip", index))
            .px_2()
            .py_1()
            .bg(rgb(if on { 0x3f6a47 } else { 0x303731 }))
            .border_1()
            .border_color(rgb(
                if self.control == index && self.focus.is_focused(window) {
                    0xb7efbf
                } else {
                    0x626d63
                },
            ))
            .text_color(rgb(if on { 0xf0f4ef } else { 0x909a92 }))
            .cursor_pointer()
            .hover(|style| style.bg(rgb(0x4b574d)))
            .on_click(
                cx.listener(move |view, event: &gpui::ClickEvent, window, cx| {
                    window.focus(&view.focus, cx);
                    let first = view.first_sound();
                    if event.modifiers().shift && (first..view.first_marker()).contains(&index) {
                        view.control = index;
                        view.toggle_sound(index - first, true, cx);
                    } else {
                        view.activate(index, window, cx);
                    }
                }),
            )
            .child(label.to_owned())
    }
}

impl Render for PlayerWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut messages: Vec<String> = self
            .display
            .save_warnings
            .iter()
            .map(|warning| format!("{}: {}", warning.title, warning.message))
            .collect();
        if self.exit.application_pending() && !self.exit.terminating() && self.close_error.is_none()
        {
            messages.push(
                "Quit is waiting. Cancel Quit to keep editing, or save your current notes.".into(),
            );
        }
        messages.extend(self.close_error.clone());
        messages.extend(self.picker_error.clone());
        messages.extend(self.display.error.clone());
        messages.extend(self.display.finder_watch_warning.clone());
        if messages.is_empty() {
            messages.push("Tab: focus · Enter: activate · Volume: ← → · Ctrl/Cmd+O: open · Solo, then a sound: alone".into());
        }
        div()
            .id("player")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .size_full()
            .flex()
            .flex_col()
            .p_5()
            .gap_3()
            .bg(rgb(0x292e2a))
            .text_color(rgb(0xf0f4ef))
            .font_family(self.font.clone())
            .text_size(px(15.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_4()
                    .child(
                        div()
                            .font_weight(gpui::FontWeight::BOLD)
                            .child(APP_NAME),
                    )
                    .child(self.button(
                        if self.opening {
                            "Opening…"
                        } else {
                            "Open…"
                        },
                        0,
                        !self.opening,
                        window,
                        cx,
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .p_4()
                    .flex_1()
                    .min_h(px(200.))
                    .bg(rgb(0x101813))
                    .border_1()
                    .border_color(rgb(0x535f54))
                    .text_color(rgb(0xccf0d2))
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .gap_4()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_ellipsis()
                                    .child(self.display.title.clone()),
                            )
                            .child(div().flex_shrink_0().child(self.display.state.label())),
                    )
                    .child(
                        div()
                            .id("listen")
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_h_0()
                            .gap_1()
                            .overflow_y_scroll()
                            .text_size(px(12.))
                            .when(!self.display.listen.is_empty(), |panel| {
                                panel.child("Where to listen, read from the text:").children(
                                    self.display
                                        .listen
                                        .iter()
                                        .map(|line| div().child(format!("· {line}"))),
                                )
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_shrink_0()
                            .items_end()
                            .justify_between()
                            .gap_4()
                            .child(
                                div()
                                    .child(
                                        div()
                                            .text_size(px(40.))
                                            .child(elapsed(self.display.seconds)),
                                    )
                                    .child(div().text_size(px(12.)).child("Elapsed")),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .items_end()
                                    .when(self.display.reloads > 0, |column| {
                                        column.child(div().text_size(px(12.)).child(format!(
                                            "Read again after a save: {}",
                                            self.display.reloads
                                        )))
                                    })
                                    .child(format!(
                                        "Section: {}",
                                        self.display.section.as_deref().unwrap_or("—")
                                    )),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(self.button("Play", 1, self.can_play(), window, cx))
                    .child(self.button("Stop", 2, self.can_stop(), window, cx))
                    .child(self.button("Mark · M", 3, self.display.state == State::Playing, window, cx))
                    .child(div().flex_1())
                    .child(div().child("Volume"))
                    .child(
                        div()
                            .id("volume")
                            .flex()
                            .h(px(30.))
                            .items_center()
                            .border_1()
                            .border_color(rgb(if self.control == 4 && self.focus.is_focused(window) {
                                0xb7efbf
                            } else {
                                0x626d63
                            }))
                            .children((0..=20u8).map(|step| {
                                let volume = step * 5;
                                div()
                                    .id(("level", u64::from(step)))
                                    .w(px(6.))
                                    .h(px(22.))
                                    .cursor_pointer()
                                    .bg(rgb(if volume <= self.display.volume {
                                        0xa8dcaf
                                    } else {
                                        0x3b443c
                                    }))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |view, _, window, cx| {
                                            window.focus(&view.focus, cx);
                                            view.volume(volume, cx);
                                        }),
                                    )
                                    .on_mouse_move(cx.listener(
                                        move |view, event: &gpui::MouseMoveEvent, _, cx| {
                                            if event.dragging() {
                                                view.volume(volume, cx);
                                            }
                                        },
                                    ))
                            })),
                    )
                    .child(
                        div()
                            .w(px(40.))
                            .text_right()
                            .child(format!("{}%", self.display.volume)),
                    ),
            )
            .when(!self.sections().is_empty(), |panel| {
                panel.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_1()
                        .text_size(px(13.))
                        .child(div().w(px(56.)).child("Loop"))
                        .children(self.sections().iter().enumerate().map(|(place, name)| {
                            self.chip(
                                name,
                                FIXED + place,
                                self.display.looped == Some(place),
                                window,
                                cx,
                            )
                        })),
                )
            })
            .when(!self.display.sounds.is_empty(), |panel| {
                panel.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_1()
                        .text_size(px(13.))
                        .child(div().w(px(56.)).child("Heard"))
                        .children(
                            self.solo_at()
                                .map(|at| self.chip("Solo", at, self.solo, window, cx)),
                        )
                        .children(self.display.sounds.iter().enumerate().map(
                            |(place, (name, sound))| {
                                self.chip(
                                    name,
                                    self.first_sound() + place,
                                    self.display.heard.with(*sound) == self.display.heard,
                                    window,
                                    cx,
                                )
                            },
                        )),
                )
            })
            .child(
                div().id("markers").track_scroll(&self.marker_scroll).flex().flex_col().gap_2().h(px(136.)).flex_shrink_0().overflow_y_scroll()
                    .child(format!("Markers ({}) · Shift-M: mark, pause and comment", self.display.ledger.markers.len()))
                    .children(self.display.ledger.markers.iter().enumerate().map(|(row, marker)| {
                        let note = self.local_note(self.display.path.as_deref(), marker);
                        let changed = self.display.context.as_ref().map(|context| &context.identity) != Some(&marker.identity);
                        div().id(("marker", marker.id)).flex().flex_col().gap_1().p_2().bg(rgb(0x101813))
                            .child(div().flex().items_center().gap_2()
                                .child(div().flex_1().min_w_0().text_ellipsis().child(marker.label()))
                                .child(self.button("Note", self.first_marker() + row * 3, true, window, cx))
                                .child(self.button("Copy", self.first_marker() + 1 + row * 3, true, window, cx))
                                .child(self.button("Replay", self.first_marker() + 2 + row * 3, !matches!(self.display.state, State::Starting | State::Preparing | State::Stopping), window, cx)))
                            .when(!note.is_empty(), |row| row.child(div().text_size(px(13.)).child(note.to_owned())))
                            .when(changed, |row| row.child(div().text_size(px(12.)).text_color(rgb(0xf0d0ac)).child("Different engine, score or album version; the original time is unchanged.")))
                    }))

            )
            .when_some(self.editing.as_ref().map(|(_, _, editor)| editor.clone()), |panel, editor| panel.child(
                div().flex().flex_col().gap_1().child("Comment · Enter, Tab or Escape: finish (saved as you type)").child(editor)
            ))
            .child(
                div()
                    .id("message")
                    .flex().gap_2().items_start()
                    .h(px(80.))
                    .flex_shrink_0()
                    .text_size(px(12.))
                    .text_color(rgb(0xf0d0ac))
                    .child(div().id("errors").flex_1().min_w_0().h_full().overflow_y_scroll().flex().flex_col().gap_1().children(messages.into_iter().map(|message| div().child(message))))
                    .child(div().flex().flex_col().gap_1()
                        .when(self.can_retry() || self.exit.application_pending(), |panel| panel.child(div().flex().gap_1()
                            .when(self.can_retry(), |row| row.child(self.button("Retry save", self.first_marker() + self.display.ledger.markers.len() * 3, true, window, cx)))
                            .when(self.exit.application_pending() && !self.exit.terminating(), |row| row.child(self.button("Cancel Quit", self.footer_end(), true, window, cx)))))
                        .when(self.has_unsaved(), |panel| panel.child(div().flex().gap_1()
                            .child(self.button("Copy unsaved", self.first_marker() + self.display.ledger.markers.len() * 3 + usize::from(self.can_retry()), true, window, cx))
                            .child(self.button("Save recovery…", self.first_marker() + 1 + self.display.ledger.markers.len() * 3 + usize::from(self.can_retry()), !self.saving_recovery, window, cx))))),
            )
    }
}

#[cfg(target_os = "macos")]
fn finder_document(urls: &[String]) -> Result<Command, &'static str> {
    let [url] = urls else {
        return Err("Open one score at a time.");
    };
    url::Url::parse(url)
        .ok()
        .filter(|url| url.scheme() == "file")
        .and_then(|url| url.to_file_path().ok())
        .filter(|path| {
            path.extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("tlscore"))
        })
        .map(|path| Command::Open(path, session::CompanionScope::BesideScore))
        .ok_or("Open a .tlscore file from Finder, or use Open for an older score.")
}

fn main() {
    let (deliver_document, documents) = mpsc::channel();
    let app = gpui_platform::application();
    #[cfg(target_os = "macos")]
    app.on_open_urls(move |urls| {
        // Finder can deliver its first document before GPUI creates a window.
        let _ = deliver_document.send(finder_document(&urls));
    });
    #[cfg(not(target_os = "macos"))]
    drop(deliver_document);
    app.run(move |cx: &mut App| {
        if let Err(error) = quit::install() {
            eprintln!("{error}");
            quit::reply(true);
            cx.quit();
            return;
        }
        if cfg!(target_os = "macos") {
            cx.bind_keys([gpui::KeyBinding::new("cmd-q", Quit, None)]);
            cx.on_action(|_: &Quit, cx| cx.quit());
            cx.set_menus(vec![gpui::Menu {
                name: APP_NAME.into(),
                disabled: false,
                items: vec![gpui::MenuItem::action(format!("Quit {APP_NAME}"), Quit)],
            }]);
        }
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                quit::reply(true);
                cx.quit();
            }
        })
        .detach();
        let bounds = Bounds::centered(None, size(px(820.), px(760.)), cx);
        if let Err(error) = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(760.), px(720.))),
                titlebar: Some(gpui::TitlebarOptions {
                    title: Some(APP_NAME.into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            |window, cx| cx.new(|cx| PlayerWindow::new(window, cx, documents)),
        ) {
            eprintln!("Could not open the player window: {error}");
            quit::reply(true);
            cx.quit();
        }
        cx.activate(true);
    });
}
