use crate::keymap::RenameTarget;
use crate::tmux::execute_tmux;
use crate::ui::render::{display_width, truncate_or_pad, truncate_str};
use crate::ui::theme::Theme;
use crossterm::{
    cursor,
    event::{self, Event, KeyCode, KeyEventKind, KeyModifiers},
    execute, queue,
    style::{Attribute, Print, ResetColor, SetAttribute, SetBackgroundColor, SetForegroundColor},
    terminal::{self, Clear, ClearType},
};
use std::io::{Write, stdout};

pub fn input(title: &str) -> Result<Option<String>, String> {
    let _guard = crate::tui::RawModeGuard::new()?;
    let mut text = String::new();
    let mut out = stdout();
    loop {
        execute!(out, Clear(ClearType::All), cursor::MoveTo(0, 0)).map_err(|e| e.to_string())?;
        super::render_prompt(
            &mut out,
            title,
            &text,
            None,
            terminal::size().map_err(|e| e.to_string())?.0 as usize,
            &Theme::default(),
        )
        .map_err(|e| e.to_string())?;
        out.flush().map_err(|e| e.to_string())?;
        if let Event::Key(key) = event::read().map_err(|e| e.to_string())? {
            if key.kind != KeyEventKind::Press {
                continue;
            }
            match key.code {
                KeyCode::Esc => return Ok(None),
                KeyCode::Enter => return Ok(Some(text)),
                KeyCode::Backspace => {
                    text.pop();
                }
                KeyCode::Char(ch) => text.push(ch),
                _ => {}
            }
        }
    }
}

/// Interactive confirmation owns terminal mode when invoked directly from CLI.
pub fn confirm(message: &str) -> Result<bool, String> {
    let _guard = crate::tui::TuiGuard::enter().map_err(|e| e.to_string())?;
    crate::ui::view::prompt_confirm(message)
}

pub fn toast(message: &str, error: bool) -> Result<(), String> {
    let _guard = crate::tui::TuiGuard::enter().map_err(|e| e.to_string())?;
    let mut out = stdout();
    let (width, _) = terminal::size().map_err(|e| e.to_string())?;
    execute!(out, cursor::MoveTo(0, 0)).map_err(|e| e.to_string())?;
    crate::ui::render_toast(&mut out, message, error, width as usize, &Theme::default())
        .map_err(|e| e.to_string())?;
    out.flush().map_err(|e| e.to_string())?;
    if event::poll(std::time::Duration::from_millis(1500)).map_err(|e| e.to_string())? {
        let _ = event::read().map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Renders the styled Mox rename input box into any writer (used directly by tests).
#[allow(clippy::too_many_arguments)]
pub fn render_rename_box<W: Write>(
    out: &mut W,
    target: RenameTarget,
    current_name: &str,
    buffer: &str,
    cursor_char: usize,
    selected_all: bool,
    error: Option<&str>,
    cols: usize,
    rows: usize,
    theme: &Theme,
) -> std::io::Result<()> {
    queue!(
        out,
        cursor::Hide,
        SetBackgroundColor(theme.bg),
        Clear(ClearType::All),
        cursor::MoveTo(0, 0),
    )?;

    let content_rows = 7usize;
    let top_pad = rows.saturating_sub(content_rows) / 2;
    let pad_x = if cols >= 44 { 2usize } else { 1usize };
    let box_width = cols.saturating_sub(pad_x * 2).max(16);
    let inner_w = box_width.saturating_sub(4); // │ + space + content + space + │
    let left_pad = " ".repeat(pad_x);

    // Header row: colored scope badge + muted current name
    let y_header = top_pad as u16;
    queue!(
        out,
        cursor::MoveTo(pad_x as u16, y_header),
        SetBackgroundColor(theme.accent),
        SetForegroundColor(theme.bg),
        SetAttribute(Attribute::Bold),
        Print(format!(" {} ", target.badge())),
        SetAttribute(Attribute::Reset),
        SetBackgroundColor(theme.bg),
        SetForegroundColor(theme.muted),
        Print("  current: "),
        SetForegroundColor(theme.info),
        Print(truncate_str(
            current_name,
            cols.saturating_sub(pad_x * 2 + display_width(target.badge()) + 14)
        )),
        ResetColor,
    )?;

    // Inner rounded input box
    let border_color = if error.is_some() {
        theme.error
    } else {
        theme.accent
    };
    let bar = "─".repeat(box_width.saturating_sub(2));
    let y_box = (top_pad + 2) as u16;

    queue!(
        out,
        cursor::MoveTo(pad_x as u16, y_box),
        SetBackgroundColor(theme.bg),
        SetForegroundColor(border_color),
        Print(format!("╭{bar}╮")),
    )?;

    queue!(
        out,
        cursor::MoveTo(pad_x as u16, y_box + 1),
        SetBackgroundColor(theme.bg),
        SetForegroundColor(border_color),
        Print("│ "),
    )?;

    let chars: Vec<char> = buffer.chars().collect();
    let cursor_char = cursor_char.min(chars.len());
    if selected_all && !buffer.is_empty() {
        let shown = truncate_str(buffer, inner_w);
        let fill = " ".repeat(inner_w.saturating_sub(display_width(&shown)));
        queue!(
            out,
            SetBackgroundColor(theme.selection_bg),
            SetForegroundColor(theme.selection_fg),
            SetAttribute(Attribute::Bold),
            Print(&shown),
            SetAttribute(Attribute::Reset),
            SetBackgroundColor(theme.bg),
            Print(&fill),
        )?;
    } else {
        // Horizontal window keeping the cursor visible on narrow inputs
        let mut start = 0;
        let mut prefix_w: usize = chars[..cursor_char]
            .iter()
            .map(|c| unicode_width::UnicodeWidthChar::width(*c).unwrap_or(0))
            .sum();
        while start < cursor_char && prefix_w >= inner_w {
            let cw = unicode_width::UnicodeWidthChar::width(chars[start]).unwrap_or(0);
            prefix_w = prefix_w.saturating_sub(cw);
            start += 1;
        }
        let mut before = String::new();
        for &c in &chars[start..cursor_char] {
            before.push(c);
        }
        let cursor_glyph = chars.get(cursor_char).copied().unwrap_or(' ');
        let after_start = (cursor_char + 1).min(chars.len());
        let after_raw: String = chars[after_start..].iter().collect();
        let used = display_width(&before)
            + unicode_width::UnicodeWidthChar::width(cursor_glyph).unwrap_or(1);
        let after_avail = inner_w.saturating_sub(used);
        let after = truncate_str(&after_raw, after_avail);
        let trailing = " ".repeat(inner_w.saturating_sub(used + display_width(&after)));

        queue!(
            out,
            SetBackgroundColor(theme.bg),
            SetForegroundColor(theme.fg),
            Print(&before),
            SetBackgroundColor(theme.accent),
            SetForegroundColor(theme.bg),
            Print(cursor_glyph),
            SetBackgroundColor(theme.bg),
            SetForegroundColor(theme.fg),
            Print(&after),
            Print(&trailing),
        )?;
    }

    queue!(
        out,
        SetBackgroundColor(theme.bg),
        SetForegroundColor(border_color),
        Print(" │"),
    )?;

    queue!(
        out,
        cursor::MoveTo(pad_x as u16, y_box + 2),
        SetBackgroundColor(theme.bg),
        SetForegroundColor(border_color),
        Print(format!("╰{bar}╯")),
        ResetColor,
    )?;

    // Optional inline validation error
    if let Some(err) = error {
        queue!(
            out,
            cursor::MoveTo(0, y_box + 3),
            SetBackgroundColor(theme.bg),
            SetForegroundColor(theme.error),
            Print(&left_pad),
            Print(truncate_or_pad(
                &format!("✖ {err}"),
                cols.saturating_sub(pad_x)
            )),
            ResetColor,
        )?;
    }

    // Bottom hints
    let hints = if selected_all && !buffer.is_empty() {
        "[type] replace  [←/→] edit  [Enter] save  [Esc] cancel"
    } else {
        "[Enter] save  [Ctrl+u] clear  [Ctrl+w] word  [Esc] cancel"
    };
    let y_hints = (y_box + 4).min(rows.saturating_sub(1) as u16);
    queue!(
        out,
        cursor::MoveTo(pad_x as u16, y_hints),
        SetBackgroundColor(theme.bg),
        SetForegroundColor(theme.muted),
        Print(truncate_str(hints, cols.saturating_sub(pad_x * 2))),
        ResetColor,
    )?;

    out.flush()
}

/// Runs the interactive rename prompt and returns `Ok(Some(new_name))` or `Ok(None)` if cancelled.
pub fn rename_prompt(
    target: RenameTarget,
    current_name: &str,
    theme: &Theme,
) -> Result<Option<String>, String> {
    let mut buffer = current_name.to_string();
    let mut cursor_char = buffer.chars().count();
    let mut selected_all = !buffer.is_empty();
    let mut error: Option<String> = None;
    let mut out = stdout();

    loop {
        let (cols, rows) = terminal::size().unwrap_or((66, 10));
        render_rename_box(
            &mut out,
            target,
            current_name,
            &buffer,
            cursor_char,
            selected_all,
            error.as_deref(),
            cols as usize,
            rows as usize,
            theme,
        )
        .map_err(|e| e.to_string())?;

        let Event::Key(key) = event::read().map_err(|e| e.to_string())? else {
            continue;
        };
        if key.kind != KeyEventKind::Press {
            continue;
        }

        if key.modifiers.contains(KeyModifiers::CONTROL) {
            match key.code {
                KeyCode::Char('c') => {
                    let _ = execute!(out, cursor::Show);
                    return Ok(None);
                }
                KeyCode::Char('u') => {
                    buffer.clear();
                    cursor_char = 0;
                    selected_all = false;
                    error = None;
                }
                KeyCode::Char('w') => {
                    selected_all = false;
                    let mut chars: Vec<char> = buffer.chars().collect();
                    let mut end = cursor_char.min(chars.len());
                    while end > 0 && chars[end - 1].is_whitespace() {
                        end -= 1;
                    }
                    while end > 0 && !chars[end - 1].is_whitespace() {
                        end -= 1;
                    }
                    chars.drain(end..cursor_char.min(chars.len()));
                    cursor_char = end;
                    buffer = chars.into_iter().collect();
                    error = None;
                }
                KeyCode::Char('a') => {
                    cursor_char = 0;
                    selected_all = false;
                }
                KeyCode::Char('e') => {
                    cursor_char = buffer.chars().count();
                    selected_all = false;
                }
                _ => {}
            }
            continue;
        }

        match key.code {
            KeyCode::Esc => {
                let _ = execute!(out, cursor::Show);
                return Ok(None);
            }
            KeyCode::Enter => {
                let trimmed = buffer.trim();
                if trimmed.is_empty() {
                    error = Some("Name cannot be empty".to_string());
                    continue;
                }
                let _ = execute!(out, cursor::Show);
                return Ok(Some(trimmed.to_string()));
            }
            KeyCode::Left => {
                if selected_all {
                    selected_all = false;
                } else {
                    cursor_char = cursor_char.saturating_sub(1);
                }
            }
            KeyCode::Right => {
                if selected_all {
                    selected_all = false;
                    cursor_char = buffer.chars().count();
                } else {
                    cursor_char = (cursor_char + 1).min(buffer.chars().count());
                }
            }
            KeyCode::Home => {
                selected_all = false;
                cursor_char = 0;
            }
            KeyCode::End => {
                selected_all = false;
                cursor_char = buffer.chars().count();
            }
            KeyCode::Backspace => {
                if selected_all {
                    buffer.clear();
                    cursor_char = 0;
                    selected_all = false;
                } else if cursor_char > 0 {
                    let mut chars: Vec<char> = buffer.chars().collect();
                    chars.remove(cursor_char - 1);
                    cursor_char -= 1;
                    buffer = chars.into_iter().collect();
                }
                error = None;
            }
            KeyCode::Delete => {
                if selected_all {
                    buffer.clear();
                    cursor_char = 0;
                    selected_all = false;
                } else {
                    let mut chars: Vec<char> = buffer.chars().collect();
                    if cursor_char < chars.len() {
                        chars.remove(cursor_char);
                        buffer = chars.into_iter().collect();
                    }
                }
                error = None;
            }
            KeyCode::Char(ch) if !ch.is_control() => {
                if selected_all {
                    buffer.clear();
                    cursor_char = 0;
                    selected_all = false;
                }
                let mut chars: Vec<char> = buffer.chars().collect();
                chars.insert(cursor_char, ch);
                cursor_char += 1;
                buffer = chars.into_iter().collect();
                error = None;
            }
            _ => {}
        }
    }
}

/// Opens the interactive rename UI for the active (or specified) tmux window or session.
pub fn run_rename(
    socket: Option<&str>,
    target: RenameTarget,
    target_id: Option<&str>,
) -> Result<(), String> {
    let format = match target {
        RenameTarget::Window => "#{window_name}",
        RenameTarget::Session => "#{session_name}",
    };
    let mut query_args = vec!["display-message", "-p"];
    if let Some(id) = target_id {
        query_args.extend(["-t", id]);
    }
    query_args.push(format);
    let current = execute_tmux(socket, &query_args)?;

    let theme = Theme::load(socket);
    let new_name = {
        let _guard = crate::tui::RawModeGuard::new()?;
        rename_prompt(target, &current, &theme)?
    };
    let Some(new_name) = new_name else {
        return Ok(());
    };
    if new_name == current {
        return Ok(());
    }

    let verb = match target {
        RenameTarget::Window => "rename-window",
        RenameTarget::Session => "rename-session",
    };
    let mut rename_args = vec![verb];
    if let Some(id) = target_id {
        rename_args.extend(["-t", id]);
    }
    rename_args.extend(["--", &new_name]);
    execute_tmux(socket, &rename_args)?;
    let _ = execute_tmux(socket, &["refresh-client", "-S"]);
    Ok(())
}
