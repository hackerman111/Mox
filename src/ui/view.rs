//! Which-key popup UI layout, grid formatting, and terminal rendering.

use crate::keymap::KeyNode;
use crate::ui::render::{render_confirm, render_hints, render_toast};
use crate::ui::status::{Mode, render_status_badge};
use crate::ui::theme::Theme;
use crossterm::{
    cursor,
    event::{self, Event, KeyCode, KeyEventKind},
    execute,
    style::{Attribute, Print, ResetColor, SetAttribute, SetForegroundColor},
    terminal::{self, Clear, ClearType},
};
use std::io::{Write, stdout};

/// Semantic category for color-coding entries inside the which-key menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    Action,
    Branch,
    Sticky,
    Danger,
}

/// A single rendered entry in a which-key menu group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayEntry {
    pub key: String,
    pub label: String,
    pub kind: EntryKind,
}

/// A titled section of entries in a which-key menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayGroup {
    pub title: String,
    pub entries: Vec<DisplayEntry>,
}

/// Builds grouped, alias-aware display sections directly from a [`KeyNode`].
pub fn build_grouped_display(node: &KeyNode) -> Vec<DisplayGroup> {
    let has_digits = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"]
        .iter()
        .all(|d| node.children.iter().any(|c| c.key == *d));

    let mut groups: Vec<DisplayGroup> = Vec::new();
    let mut digit_group: Option<String> = None;

    for child in &node.children {
        if has_digits && child.key.len() == 1 && child.key.chars().all(|ch| ch.is_ascii_digit()) {
            if digit_group.is_none() {
                digit_group = Some(
                    child
                        .group
                        .clone()
                        .unwrap_or_else(|| "Navigate".to_string()),
                );
            }
            continue;
        }

        if child.hidden {
            continue;
        }

        let group_title = child.group.as_deref().unwrap_or("Actions");

        let kind = if !child.children.is_empty() {
            if child.sticky {
                EntryKind::Sticky
            } else {
                EntryKind::Branch
            }
        } else if child.is_dangerous() {
            EntryKind::Danger
        } else {
            EntryKind::Action
        };

        let label = match kind {
            EntryKind::Branch => format!("+{}", child.label),
            EntryKind::Sticky => format!("+{} *", child.label),
            EntryKind::Action | EntryKind::Danger => child.label.clone(),
        };

        let entry = DisplayEntry {
            key: child.display_key(),
            label,
            kind,
        };

        if let Some(group) = groups.iter_mut().find(|g| g.title == group_title) {
            group.entries.push(entry);
        } else {
            groups.push(DisplayGroup {
                title: group_title.to_string(),
                entries: vec![entry],
            });
        }
    }

    if has_digits {
        let target = digit_group.unwrap_or_else(|| "Navigate".to_string());
        let entry = DisplayEntry {
            key: "0-9".to_string(),
            label: "select window".to_string(),
            kind: EntryKind::Action,
        };
        if let Some(group) = groups.iter_mut().find(|g| g.title == target) {
            group.entries.push(entry);
        } else {
            groups.push(DisplayGroup {
                title: target,
                entries: vec![entry],
            });
        }
    }

    groups
}

/// Flattens grouped display entries into `(key, label)` pairs for callers/tests.
pub fn build_display_items(node: &KeyNode) -> Vec<(String, String)> {
    build_grouped_display(node)
        .into_iter()
        .flat_map(|g| g.entries)
        .map(|e| (e.key, e.label))
        .collect()
}

/// Computes `(width, height)` for a tmux popup so every label fits without truncation.
pub fn estimate_menu_size(node: &KeyNode, max_width: usize) -> (usize, usize) {
    let groups = build_grouped_display(node);
    let max_group_len = groups.iter().map(|g| g.entries.len()).max().unwrap_or(0);
    let key_w = groups
        .iter()
        .flat_map(|g| &g.entries)
        .map(|e| super::render::display_width(&e.key))
        .max()
        .unwrap_or(1)
        .clamp(2, 5);
    let max_label_w = groups
        .iter()
        .flat_map(|g| &g.entries)
        .map(|e| super::render::display_width(&e.label))
        .max()
        .unwrap_or(8);

    // Cell = "  " (2) + key (key_w) + " · " (3) + label (max_label_w) + trailing pad (1)
    let min_col_w = 2 + key_w + 3 + max_label_w + 1;
    let desired_cols = if max_group_len >= 3 {
        3
    } else if max_group_len >= 2 {
        2
    } else {
        1
    };
    let width = (min_col_w * desired_cols + 4).clamp(64, max_width);
    let height = estimate_menu_height(node, width.saturating_sub(2));
    (width, height)
}

/// Computes the popup inner height needed to render a node cleanly.
pub fn estimate_menu_height(node: &KeyNode, width: usize) -> usize {
    let groups = build_grouped_display(node);
    let cols = column_count_for(
        width,
        groups.iter().map(|g| g.entries.len()).max().unwrap_or(0),
    );
    let mut rows = 2; // header badge + blank line
    for (idx, group) in groups.iter().enumerate() {
        if idx > 0 {
            rows += 1; // spacer between groups
        }
        rows += 1; // group title
        rows += group.entries.len().div_ceil(cols);
    }
    rows += 2; // blank line + footer hints
    rows.clamp(8, 28)
}

fn column_count_for(width: usize, item_count: usize) -> usize {
    if width >= 68 && item_count >= 3 {
        3
    } else if width >= 44 && item_count >= 2 {
        2
    } else {
        1
    }
}

pub fn render_menu(
    node: &KeyNode,
    history: &[&KeyNode],
    prefix_str: &str,
    status_msg: Option<&str>,
) -> Result<(), String> {
    render_menu_with_theme(node, history, prefix_str, status_msg, &Theme::load(None))
}

pub fn render_menu_with_theme(
    node: &KeyNode,
    history: &[&KeyNode],
    prefix_str: &str,
    status_msg: Option<&str>,
    theme: &Theme,
) -> Result<(), String> {
    let mut out = std::io::BufWriter::new(stdout());
    let cols = terminal::size()
        .ok()
        .map(|(c, _)| c as usize)
        .filter(|&c| c > 0)
        .unwrap_or(86);
    render_menu_to_writer(&mut out, node, history, prefix_str, status_msg, cols, theme)
}

/// Renders the which-key menu into any [`Write`] target with an explicit column width.
pub fn render_menu_to_writer<W: Write>(
    out: &mut W,
    node: &KeyNode,
    history: &[&KeyNode],
    _prefix_str: &str,
    status_msg: Option<&str>,
    cols: usize,
    theme: &Theme,
) -> Result<(), String> {
    crossterm::queue!(out, Clear(ClearType::All), cursor::MoveTo(0, 0))
        .map_err(|e| format!("Render error: {e}"))?;

    let cols = cols.max(1);

    let mode_name = if node.label.is_empty() {
        "NORMAL"
    } else {
        &node.label
    };

    let mode = match mode_name.to_uppercase().as_str() {
        "NORMAL" => Mode::Normal,
        "PREFIX" => Mode::Prefix,
        "COPY" => Mode::Copy,
        "VISUAL" => Mode::Visual,
        "RESIZE" => Mode::Resize,
        "SYNC" => Mode::Sync,
        "SUSPEND" => Mode::Suspend,
        "AGENT" => Mode::Agent,
        _ => Mode::Normal,
    };

    let is_root = history.is_empty() && node.key.is_empty();

    // Header badge + breadcrumbs
    crossterm::queue!(out, Print("  ")).map_err(|e| e.to_string())?;
    if is_root {
        render_status_badge(out, mode, node.sticky, theme).map_err(|e| e.to_string())?;
        crossterm::queue!(
            out,
            SetForegroundColor(theme.muted),
            Print("  which-key"),
            ResetColor,
            Print("\r\n\r\n")
        )
        .map_err(|e| e.to_string())?;
    } else {
        let root_sticky = history.first().is_some_and(|n| n.sticky);
        render_status_badge(out, Mode::Normal, root_sticky, theme).map_err(|e| e.to_string())?;
        for ancestor in history {
            if ancestor.key.is_empty() {
                continue;
            }
            crossterm::queue!(
                out,
                SetForegroundColor(theme.muted),
                Print(" › "),
                SetForegroundColor(theme.warning),
                Print(&ancestor.key),
                SetForegroundColor(theme.muted),
                Print(format!(" {}", ancestor.label)),
                ResetColor
            )
            .map_err(|e| e.to_string())?;
        }
        crossterm::queue!(
            out,
            SetForegroundColor(theme.muted),
            Print(" › "),
            SetForegroundColor(theme.warning),
            SetAttribute(Attribute::Bold),
            Print(&node.key),
            SetAttribute(Attribute::Reset),
            SetForegroundColor(theme.accent),
            SetAttribute(Attribute::Bold),
            Print(format!(" {}", node.label)),
            SetAttribute(Attribute::Reset),
            ResetColor
        )
        .map_err(|e| e.to_string())?;
        if node.sticky {
            crossterm::queue!(
                out,
                SetForegroundColor(theme.warning),
                Print(" [STICKY]"),
                ResetColor
            )
            .map_err(|e| e.to_string())?;
        }
        crossterm::queue!(out, Print("\r\n\r\n")).map_err(|e| e.to_string())?;
    }

    let groups = build_grouped_display(node);
    let max_group_len = groups.iter().map(|g| g.entries.len()).max().unwrap_or(0);
    let num_columns = column_count_for(cols, max_group_len);
    let col_w = (cols.saturating_sub(2) / num_columns).max(22);
    let key_w = groups
        .iter()
        .flat_map(|g| &g.entries)
        .map(|e| super::render::display_width(&e.key))
        .max()
        .unwrap_or(1)
        .clamp(2, 5);

    for (idx, group) in groups.iter().enumerate() {
        if idx > 0 {
            crossterm::queue!(out, Print("\r\n")).map_err(|e| e.to_string())?;
        }
        let header_color = if group.title.eq_ignore_ascii_case("Danger") {
            theme.error
        } else {
            theme.info
        };
        crossterm::queue!(
            out,
            Print("  "),
            SetForegroundColor(header_color),
            SetAttribute(Attribute::Bold),
            Print(&group.title),
            SetAttribute(Attribute::Reset),
            ResetColor,
            Print("\r\n")
        )
        .map_err(|e| e.to_string())?;

        for chunk in group.entries.chunks(num_columns) {
            for entry in chunk {
                let (key_color, label_color) = match entry.kind {
                    EntryKind::Branch => (theme.accent, theme.accent),
                    EntryKind::Sticky => (theme.warning, theme.warning),
                    EntryKind::Danger => (theme.error, theme.error),
                    EntryKind::Action => (theme.warning, theme.fg),
                };
                let max_label_len = col_w.saturating_sub(key_w + 5).max(8);
                crossterm::queue!(
                    out,
                    Print("  "),
                    SetForegroundColor(key_color),
                    SetAttribute(Attribute::Bold),
                    Print(super::render::truncate_or_pad(&entry.key, key_w)),
                    SetAttribute(Attribute::Reset),
                    SetForegroundColor(theme.muted),
                    Print(" · "),
                    SetForegroundColor(label_color),
                    Print(super::render::truncate_or_pad(&entry.label, max_label_len)),
                    ResetColor
                )
                .map_err(|e| e.to_string())?;
            }
            crossterm::queue!(out, Print("\r\n")).map_err(|e| e.to_string())?;
        }
    }

    if let Some(msg) = status_msg {
        crossterm::queue!(out, Print("\r\n")).map_err(|e| e.to_string())?;
        render_toast(out, msg, false, cols, theme).map_err(|e| e.to_string())?;
        crossterm::queue!(out, Print("\r\n")).map_err(|e| e.to_string())?;
    } else {
        let hints = if is_root {
            "[key] run    [Space] palette    [q/Esc/i] insert"
        } else {
            "[key] run    [Esc/Bksp] back    [i/M-m] insert"
        };
        crossterm::queue!(out, Print("\r\n")).map_err(|e| e.to_string())?;
        render_hints(out, hints, cols, theme).map_err(|e| e.to_string())?;
        crossterm::queue!(out, Print("\r\n")).map_err(|e| e.to_string())?;
    }

    out.flush().map_err(|e| e.to_string())?;
    Ok(())
}

pub fn prompt_confirm(prompt: &str) -> Result<bool, String> {
    prompt_confirm_with_theme(prompt, &Theme::load(None))
}

pub fn prompt_confirm_with_theme(prompt: &str, theme: &Theme) -> Result<bool, String> {
    let mut out = stdout();
    let trimmed = prompt.trim_end();
    let clean = trimmed
        .strip_suffix("(y/n)")
        .map(str::trim_end)
        .unwrap_or(trimmed);
    execute!(out, cursor::MoveToNextLine(1)).map_err(|e| e.to_string())?;
    render_confirm(&mut out, clean, theme).map_err(|e| e.to_string())?;
    execute!(out, Print(" (y/n) ")).map_err(|e| e.to_string())?;
    out.flush().map_err(|e| e.to_string())?;

    loop {
        if let Event::Key(key) = event::read().map_err(|e| e.to_string())?
            && key.kind == KeyEventKind::Press
        {
            match key.code {
                KeyCode::Char('y') | KeyCode::Char('Y') => return Ok(true),
                KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => return Ok(false),
                _ => {}
            }
        }
    }
}
