//! Interactive event loop and key event handling for the tree navigator.

use super::action::{
    execute_nav_tmux, format_kill_command, format_kill_other_windows_command,
    format_new_session_command, format_new_window_command, format_rename_command, switch_to_item,
};
use super::model::{
    NavView, TreeItem, fetch_tmux_snapshot, find_next_session, find_next_window, find_prev_session,
    find_prev_window, visible_items_for_view,
};
use super::state::{CollapseTarget, NavigatorApp, collapse_target};
use super::view::render_navigator_with_theme;
use crate::tui::RawModeGuard;
use crate::ui::picker::Input;
use crate::ui::preview::{Preview, PreviewWorker};
use crate::ui::theme::Theme;
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use crossterm::terminal::{self, Clear, ClearType};
use crossterm::{cursor, execute};
use std::io::stdout;
use std::time::Duration;

/// Runs the interactive Navigator TUI inside a tmux popup.
pub fn run_navigator(socket: Option<&str>) -> Result<(), String> {
    run_navigator_with_view(socket, NavView::All)
}

/// Runs the interactive Navigator TUI starting in the requested view mode.
pub fn run_navigator_with_view(socket: Option<&str>, initial_view: NavView) -> Result<(), String> {
    let theme = Theme::load(socket);
    let _guard = RawModeGuard::new()?;
    let mut app = NavigatorApp::with_view(fetch_tmux_snapshot(socket)?, initial_view);
    let preview_worker = PreviewWorker::new(socket);
    let mut preview_generation = 0u64;
    let mut requested_pane = String::new();
    let mut preview_sent = false;
    let mut out = std::io::BufWriter::new(stdout());

    let _ = execute!(out, Clear(ClearType::All), cursor::MoveTo(0, 0));

    let mut needs_redraw = true;
    let mut last_size = (0usize, 0usize);

    loop {
        let (term_w, term_h) = terminal::size().unwrap_or((80, 24));
        let (term_w, term_h) = (term_w as usize, term_h as usize);

        if (term_w, term_h) != last_size {
            last_size = (term_w, term_h);
            needs_redraw = true;
            let _ = execute!(out, Clear(ClearType::All), cursor::MoveTo(0, 0));
        }

        let items = visible_items_for_view(&app.sessions, &app.picker.query, app.view);
        app.picker.viewport(items.len(), term_h.saturating_sub(4));

        let active_pane = items
            .get(app.picker.selected)
            .map(|item| item.active_pane_id())
            .filter(|pane| !pane.is_empty())
            .unwrap_or_default();
        if active_pane != requested_pane {
            requested_pane = active_pane.to_owned();
            preview_generation = preview_generation.wrapping_add(1);
            preview_sent = false;
            app.cached_preview_lines.clear();
            needs_redraw = true;
        }
        if requested_pane.is_empty() {
            if !app.cached_preview_lines.is_empty() {
                app.cached_preview_lines.clear();
                needs_redraw = true;
            }
            preview_sent = true;
        } else if app.show_preview && !preview_sent {
            preview_sent =
                preview_worker.request(preview_generation, &Preview::Pane(requested_pane.clone()));
        }
        if let Some(lines) = preview_worker.result(preview_generation) {
            app.cached_preview_lines = lines;
            needs_redraw = true;
        }

        if needs_redraw {
            render_navigator_with_theme(&app, &items, term_w, term_h, &mut out, &theme)?;
            needs_redraw = false;
        }

        let poll_timeout = if app.show_preview
            && (!preview_sent
                || (app.cached_preview_lines.is_empty() && !requested_pane.is_empty()))
        {
            Duration::from_millis(30)
        } else {
            Duration::from_millis(200)
        };

        if !event::poll(poll_timeout).map_err(|error| error.to_string())? {
            continue;
        }
        let Event::Key(key_event) = event::read().map_err(|error| error.to_string())? else {
            continue;
        };
        if key_event.kind != KeyEventKind::Press {
            continue;
        }

        needs_redraw = true;
        app.status_message = None;

        if key_event.modifiers.contains(KeyModifiers::ALT) && key_event.code == KeyCode::Char('m') {
            break;
        }

        if let Some((_, command)) = app.confirm_action.take() {
            if matches!(key_event.code, KeyCode::Char('y' | 'Y')) {
                let _ = execute_nav_tmux(socket, &command);
                drop(items);
                refresh(
                    &mut app,
                    socket,
                    &mut requested_pane,
                    &mut preview_generation,
                    &mut preview_sent,
                );
            }
            continue;
        }

        if app.new_session_prompt {
            match edit_inline_buffer(&mut app.rename_buffer, key_event) {
                InlineEdit::Continue => {}
                InlineEdit::Cancel => {
                    app.new_session_prompt = false;
                    app.rename_buffer.clear();
                }
                InlineEdit::Submit => {
                    let name = app.rename_buffer.trim().to_owned();
                    app.new_session_prompt = false;
                    app.rename_buffer.clear();
                    if !name.is_empty() {
                        let cmd = format_new_session_command(&name);
                        let res = execute_nav_tmux(socket, &cmd);
                        drop(items);
                        match res {
                            Ok(()) => {
                                refresh(
                                    &mut app,
                                    socket,
                                    &mut requested_pane,
                                    &mut preview_generation,
                                    &mut preview_sent,
                                );
                                if let Some(pos) = app.visible_items().iter().position(
                                    |it| matches!(it, TreeItem::Session(s) if s.name == name),
                                ) {
                                    app.picker.selected = pos;
                                }
                                app.status_message = Some(format!("Created session '{name}'"));
                            }
                            Err(err) => {
                                app.status_message = Some(format!("New session failed: {err}"));
                            }
                        }
                    }
                }
            }
            continue;
        }

        if let Some((target_type, target_id)) = app.rename_target.take() {
            match edit_inline_buffer(&mut app.rename_buffer, key_event) {
                InlineEdit::Continue => {
                    app.rename_target = Some((target_type, target_id));
                }
                InlineEdit::Cancel => {
                    app.rename_buffer.clear();
                }
                InlineEdit::Submit => {
                    let new_name = app.rename_buffer.trim().to_owned();
                    let command = if new_name.is_empty() {
                        None
                    } else {
                        items.iter().find_map(|item| {
                            let target = match item {
                                TreeItem::Session(session) => {
                                    target_type == "session" && session.id == target_id
                                }
                                TreeItem::Window { window, .. } => {
                                    target_type == "window" && window.id == target_id
                                }
                                TreeItem::Pane { pane, .. } => {
                                    target_type == "pane" && pane.id == target_id
                                }
                            };
                            target
                                .then(|| format_rename_command(item, &new_name))
                                .flatten()
                        })
                    };
                    if let Some(command) = command {
                        let _ = execute_nav_tmux(socket, &command);
                        drop(items);
                        refresh(
                            &mut app,
                            socket,
                            &mut requested_pane,
                            &mut preview_generation,
                            &mut preview_sent,
                        );
                    }
                    app.rename_buffer.clear();
                }
            }
            continue;
        }

        if app.in_search_mode {
            if key_event.modifiers.contains(KeyModifiers::CONTROL)
                && key_event.code == KeyCode::Char('x')
            {
                if let Some(item) = items.get(app.picker.selected) {
                    let outcome = kill_item_quick(socket, item);
                    drop(items);
                    apply_kill_outcome(
                        &mut app,
                        socket,
                        outcome,
                        &mut requested_pane,
                        &mut preview_generation,
                        &mut preview_sent,
                    );
                }
                continue;
            }
            match key_event.code {
                KeyCode::Esc => {
                    if app.picker.query.is_empty() {
                        app.in_search_mode = false;
                    } else {
                        app.picker.query.clear();
                    }
                    app.picker.selected = 0;
                    app.picker.offset = 0;
                }
                KeyCode::Tab => {
                    if app.view == NavView::All {
                        let target = items.get(app.picker.selected).and_then(collapse_target);
                        drop(items);
                        if let Some(target) = target {
                            app.toggle_collapse(target);
                        }
                    }
                }
                KeyCode::Enter => {
                    if let Some(item) = items.get(app.picker.selected) {
                        let _ = switch_to_item(socket, item);
                        break;
                    }
                }
                _ => match app.picker.input(key_event, items.len(), true) {
                    Input::Changed => {
                        app.picker.selected = 0;
                        app.picker.offset = 0;
                    }
                    Input::Accept => {
                        if let Some(item) = items.get(app.picker.selected) {
                            let _ = switch_to_item(socket, item);
                            break;
                        }
                    }
                    Input::Cancel | Input::None => {}
                },
            }
            continue;
        }

        match key_event.code {
            KeyCode::Esc | KeyCode::Char('q') => break,
            KeyCode::Char('/') => app.in_search_mode = true,
            KeyCode::Char('?') => app.show_preview = !app.show_preview,
            KeyCode::Char('f') => {
                drop(items);
                app.set_view(app.view.next());
                app.pending_g = false;
                app.pending_d = false;
            }
            KeyCode::Char('1') => {
                drop(items);
                app.set_view(NavView::All);
                app.pending_g = false;
                app.pending_d = false;
            }
            KeyCode::Char('2') => {
                drop(items);
                app.set_view(NavView::Sessions);
                app.pending_g = false;
                app.pending_d = false;
            }
            KeyCode::Char('3') => {
                drop(items);
                app.set_view(NavView::Windows);
                app.pending_g = false;
                app.pending_d = false;
            }
            KeyCode::Char('n') => {
                app.new_session_prompt = true;
                app.rename_buffer.clear();
                app.pending_g = false;
                app.pending_d = false;
            }
            KeyCode::Char('c') => {
                let target_session = items
                    .get(app.picker.selected)
                    .map(|it| it.session_id().to_owned())
                    .or_else(|| app.sessions.first().map(|s| s.id.clone()));
                drop(items);
                if let Some(sid) = target_session {
                    let cmd = format_new_window_command(&sid);
                    if execute_nav_tmux(socket, &cmd).is_ok() {
                        refresh(
                            &mut app,
                            socket,
                            &mut requested_pane,
                            &mut preview_generation,
                            &mut preview_sent,
                        );
                        app.status_message = Some("Created new window".into());
                    }
                }
                app.pending_g = false;
                app.pending_d = false;
            }
            KeyCode::Tab => {
                if app.view == NavView::All {
                    let target = items.get(app.picker.selected).and_then(collapse_target);
                    drop(items);
                    if let Some(target) = target {
                        app.toggle_collapse(target);
                    }
                }
            }
            KeyCode::Char('s') => {
                if let Some(idx) = find_next_session(&items, app.picker.selected) {
                    app.picker.selected = idx;
                }
                app.pending_g = false;
                app.pending_d = false;
            }
            KeyCode::Char('S') => {
                if let Some(idx) = find_prev_session(&items, app.picker.selected) {
                    app.picker.selected = idx;
                }
                app.pending_g = false;
                app.pending_d = false;
            }
            KeyCode::Char('w') => {
                if let Some(idx) = find_next_window(&items, app.picker.selected) {
                    app.picker.selected = idx;
                }
                app.pending_g = false;
                app.pending_d = false;
            }
            KeyCode::Char('W') => {
                if let Some(idx) = find_prev_window(&items, app.picker.selected) {
                    app.picker.selected = idx;
                }
                app.pending_g = false;
                app.pending_d = false;
            }
            KeyCode::Char('h') | KeyCode::Left => {
                if let Some(item) = items.get(app.picker.selected) {
                    match item {
                        TreeItem::Session(session) => {
                            if !session.collapsed {
                                let sid = session.id.clone();
                                drop(items);
                                app.toggle_collapse(CollapseTarget::Session(sid));
                            }
                        }
                        TreeItem::Window { session, window } => {
                            if !window.collapsed {
                                let sid = session.id.clone();
                                let wid = window.id.clone();
                                drop(items);
                                app.toggle_collapse(CollapseTarget::Window {
                                    session_id: sid,
                                    window_id: wid,
                                });
                            } else {
                                let parent_id = session.id.clone();
                                if let Some(parent_idx) = items.iter().position(
                                    |it| matches!(it, TreeItem::Session(s) if s.id == parent_id),
                                ) {
                                    app.picker.selected = parent_idx;
                                }
                            }
                        }
                        TreeItem::Pane { window, .. } => {
                            let parent_win_id = window.id.clone();
                            if let Some(parent_idx) = items.iter().position(|it| {
                                matches!(it, TreeItem::Window { window: w, .. } if w.id == parent_win_id)
                            }) {
                                app.picker.selected = parent_idx;
                            }
                        }
                    }
                }
                app.pending_g = false;
                app.pending_d = false;
            }
            KeyCode::Char('l') | KeyCode::Right => {
                if let Some(item) = items.get(app.picker.selected) {
                    if app.view != NavView::All {
                        let _ = switch_to_item(socket, item);
                        break;
                    }
                    match item {
                        TreeItem::Session(session) => {
                            if session.collapsed {
                                let sid = session.id.clone();
                                drop(items);
                                app.toggle_collapse(CollapseTarget::Session(sid));
                            } else if app.picker.selected + 1 < items.len() {
                                app.picker.selected += 1;
                            }
                        }
                        TreeItem::Window { session, window } => {
                            if window.collapsed {
                                let sid = session.id.clone();
                                let wid = window.id.clone();
                                drop(items);
                                app.toggle_collapse(CollapseTarget::Window {
                                    session_id: sid,
                                    window_id: wid,
                                });
                            } else if app.picker.selected + 1 < items.len() {
                                app.picker.selected += 1;
                            }
                        }
                        TreeItem::Pane { .. } => {
                            let _ = switch_to_item(socket, item);
                            break;
                        }
                    }
                }
                app.pending_g = false;
                app.pending_d = false;
            }
            KeyCode::Char('g') => {
                if app.pending_g {
                    app.picker.selected = 0;
                    app.pending_g = false;
                } else {
                    app.pending_g = true;
                }
                app.pending_d = false;
            }
            KeyCode::Char('G') => {
                if !items.is_empty() {
                    app.picker.selected = items.len() - 1;
                }
                app.pending_g = false;
                app.pending_d = false;
            }
            KeyCode::Char('x') => {
                if let Some(item) = items.get(app.picker.selected) {
                    let outcome = kill_item_quick(socket, item);
                    drop(items);
                    apply_kill_outcome(
                        &mut app,
                        socket,
                        outcome,
                        &mut requested_pane,
                        &mut preview_generation,
                        &mut preview_sent,
                    );
                }
                app.pending_g = false;
                app.pending_d = false;
            }
            KeyCode::Char('X') => {
                if let Some(item) = items.get(app.picker.selected)
                    && let Some(cmd) = format_kill_other_windows_command(item)
                {
                    let session_name = match item {
                        TreeItem::Session(session)
                        | TreeItem::Window { session, .. }
                        | TreeItem::Pane { session, .. } => &session.name,
                    };
                    app.confirm_action = Some((
                        format!("Kill other windows in session '{session_name}'? (y/n)"),
                        cmd,
                    ));
                }
                app.pending_g = false;
                app.pending_d = false;
            }
            KeyCode::Char('d') => {
                if app.pending_d {
                    app.pending_d = false;
                    if let Some(item) = items.get(app.picker.selected) {
                        let command = format_kill_command(item);
                        let description = match item {
                            TreeItem::Session(session) => format!("session '{}'", session.name),
                            TreeItem::Window { window, .. } => {
                                format!("window '{}'", window.name)
                            }
                            TreeItem::Pane { pane, .. } => format!("pane '{}'", pane.id),
                        };
                        app.confirm_action = Some((format!("Kill {description}? (y/n)"), command));
                    }
                } else {
                    app.pending_d = true;
                }
                app.pending_g = false;
            }
            KeyCode::Char('r') => {
                if let Some(item) = items.get(app.picker.selected) {
                    match item {
                        TreeItem::Session(session) => {
                            app.rename_target = Some(("session".into(), session.id.clone()));
                            app.rename_buffer.clone_from(&session.name);
                        }
                        TreeItem::Window { window, .. } => {
                            app.rename_target = Some(("window".into(), window.id.clone()));
                            app.rename_buffer.clone_from(&window.name);
                        }
                        TreeItem::Pane { pane, .. } => {
                            app.rename_target = Some(("pane".into(), pane.id.clone()));
                            app.rename_buffer.clone_from(&pane.title);
                        }
                    }
                }
                app.pending_g = false;
                app.pending_d = false;
            }
            KeyCode::Enter => {
                if let Some(item) = items.get(app.picker.selected) {
                    let _ = switch_to_item(socket, item);
                    break;
                }
            }
            _ => {
                match app.picker.input(key_event, items.len(), false) {
                    Input::Accept => {
                        if let Some(item) = items.get(app.picker.selected) {
                            let _ = switch_to_item(socket, item);
                            break;
                        }
                    }
                    Input::Changed | Input::Cancel | Input::None => {}
                }
                app.pending_g = false;
                app.pending_d = false;
            }
        }
    }

    Ok(())
}

enum InlineEdit {
    Continue,
    Submit,
    Cancel,
}

fn edit_inline_buffer(buffer: &mut String, key_event: KeyEvent) -> InlineEdit {
    if key_event.modifiers.contains(KeyModifiers::CONTROL) {
        match key_event.code {
            KeyCode::Char('c') => return InlineEdit::Cancel,
            KeyCode::Char('u') => buffer.clear(),
            KeyCode::Char('w') => {
                let trimmed = buffer.trim_end();
                if let Some(pos) =
                    trimmed.rfind(|c: char| c.is_whitespace() || c == '-' || c == '_')
                {
                    buffer.truncate(pos);
                } else {
                    buffer.clear();
                }
            }
            KeyCode::Char('h') => {
                buffer.pop();
            }
            _ => {}
        }
        return InlineEdit::Continue;
    }
    match key_event.code {
        KeyCode::Enter => InlineEdit::Submit,
        KeyCode::Esc => InlineEdit::Cancel,
        KeyCode::Backspace => {
            buffer.pop();
            InlineEdit::Continue
        }
        KeyCode::Char(character) => {
            buffer.push(character);
            InlineEdit::Continue
        }
        _ => InlineEdit::Continue,
    }
}

enum KillOutcome {
    Executed(String),
    Confirm(String, String),
}

fn kill_item_quick(socket: Option<&str>, item: &TreeItem<'_>) -> KillOutcome {
    match item {
        TreeItem::Window { window, .. } => {
            let _ = execute_nav_tmux(socket, &format_kill_command(item));
            KillOutcome::Executed(format!("Closed window '{}'", window.name))
        }
        TreeItem::Pane { pane, .. } => {
            let _ = execute_nav_tmux(socket, &format_kill_command(item));
            KillOutcome::Executed(format!("Closed pane '{}'", pane.id))
        }
        TreeItem::Session(session) => KillOutcome::Confirm(
            format!("Kill session '{}'? (y/n)", session.name),
            format_kill_command(item),
        ),
    }
}

fn apply_kill_outcome(
    app: &mut NavigatorApp,
    socket: Option<&str>,
    outcome: KillOutcome,
    requested_pane: &mut String,
    generation: &mut u64,
    sent: &mut bool,
) {
    match outcome {
        KillOutcome::Executed(message) => {
            refresh(app, socket, requested_pane, generation, sent);
            app.status_message = Some(message);
        }
        KillOutcome::Confirm(prompt, command) => {
            app.confirm_action = Some((prompt, command));
        }
    }
}

fn refresh(
    app: &mut NavigatorApp,
    socket: Option<&str>,
    requested_pane: &mut String,
    generation: &mut u64,
    sent: &mut bool,
) {
    if let Ok(sessions) = fetch_tmux_snapshot(socket) {
        app.update_sessions(sessions);
        requested_pane.clear();
        *generation = generation.wrapping_add(1);
        *sent = false;
    }
}
