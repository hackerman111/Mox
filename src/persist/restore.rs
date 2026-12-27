use super::{Pane, Snapshot};
use crate::tmux::{execute_tmux, shell_quote};
use std::collections::HashMap;

fn start_command(pane: &Pane, commands: bool) -> Option<String> {
    if !commands {
        return None;
    }
    // Never reconstruct argv from a foreground process name. Restore only captured,
    // explicitly supported programs, with every argument individually shell-quoted.
    let name = std::path::Path::new(pane.argv.first()?)
        .file_name()?
        .to_str()?;
    if !matches!(name, "nvim" | "lazygit") {
        return None;
    }
    Some(
        pane.argv
            .iter()
            .map(|arg| shell_quote(arg))
            .collect::<Vec<_>>()
            .join(" "),
    )
}

/// Substitute pane IDs in leaf cells and recompute the tmux layout checksum.
/// Supports both legacy tmux layout strings and tmux 3.8+ JSON layouts.
pub fn remap_layout(layout: &str, ids: &HashMap<String, String>) -> Result<String, String> {
    if layout.trim_start().starts_with('{') {
        return remap_json_layout(layout, ids);
    }
    fn number<'a>(body: &'a str, offset: &mut usize) -> Result<&'a str, String> {
        let start = *offset;
        while body.as_bytes().get(*offset).is_some_and(u8::is_ascii_digit) {
            *offset += 1;
        }
        if start == *offset {
            return Err("Malformed layout number".into());
        }
        Ok(&body[start..*offset])
    }
    fn punctuation(body: &str, offset: &mut usize, expected: u8) -> Result<(), String> {
        if body.as_bytes().get(*offset) != Some(&expected) {
            return Err("Malformed layout separator".into());
        }
        *offset += 1;
        Ok(())
    }
    fn cell(
        body: &str,
        offset: &mut usize,
        out: &mut String,
        ids: &HashMap<String, String>,
        depth: usize,
    ) -> Result<(), String> {
        if depth > 64 {
            return Err("Layout nesting limit exceeded".into());
        }
        let start = *offset;
        number(body, offset)?;
        punctuation(body, offset, b'x')?;
        number(body, offset)?;
        punctuation(body, offset, b',')?;
        number(body, offset)?;
        punctuation(body, offset, b',')?;
        number(body, offset)?;
        out.push_str(&body[start..*offset]);
        match body.as_bytes().get(*offset).copied() {
            Some(open @ (b'[' | b'{')) => {
                *offset += 1;
                out.push(open as char);
                cell(body, offset, out, ids, depth + 1)?;
                while body.as_bytes().get(*offset) == Some(&b',') {
                    *offset += 1;
                    out.push(',');
                    cell(body, offset, out, ids, depth + 1)?;
                }
                let close = if open == b'[' { b']' } else { b'}' };
                punctuation(body, offset, close)?;
                out.push(close as char);
            }
            Some(b',') => {
                *offset += 1;
                let id = number(body, offset)?;
                let mapped = ids
                    .get(&format!("%{id}"))
                    .ok_or_else(|| format!("Layout references missing pane %{id}"))?;
                out.push(',');
                out.push_str(mapped.trim_start_matches('%'));
            }
            _ => return Err("Malformed layout leaf".into()),
        }
        Ok(())
    }
    let (_, body) = layout.split_once(',').ok_or("Malformed layout")?;
    let mut result = String::new();
    let mut offset = 0;
    cell(body, &mut offset, &mut result, ids, 0)?;
    if offset != body.len() {
        return Err("Trailing layout data".into());
    }
    let mut checksum: u16 = 0;
    for byte in result.bytes() {
        checksum = checksum.rotate_right(1).wrapping_add(byte as u16);
    }
    Ok(format!("{checksum:04x},{result}"))
}

fn remap_json_layout(layout: &str, ids: &HashMap<String, String>) -> Result<String, String> {
    fn walk(
        node: &mut serde_json::Value,
        ids: &HashMap<String, String>,
        depth: usize,
    ) -> Result<(), String> {
        if depth > 64 {
            return Err("Layout nesting limit exceeded".into());
        }
        let obj = node.as_object_mut().ok_or("Malformed JSON layout node")?;
        let kind = obj
            .get("t")
            .and_then(serde_json::Value::as_str)
            .ok_or("Malformed JSON layout node type")?;
        match kind {
            "p" => {
                let pane_id = obj
                    .get("I")
                    .and_then(serde_json::Value::as_str)
                    .ok_or("Malformed JSON layout leaf")?;
                let mapped = ids
                    .get(pane_id)
                    .ok_or_else(|| format!("Layout references missing pane {pane_id}"))?;
                obj.insert("I".into(), serde_json::Value::String(mapped.clone()));
                Ok(())
            }
            "h" | "v" => {
                let children = obj
                    .get_mut("c")
                    .and_then(serde_json::Value::as_array_mut)
                    .ok_or("Malformed JSON layout container")?;
                if children.is_empty() {
                    return Err("Malformed JSON layout container".into());
                }
                for child in children {
                    walk(child, ids, depth + 1)?;
                }
                Ok(())
            }
            _ => Err("Malformed JSON layout node type".into()),
        }
    }

    let mut value: serde_json::Value =
        serde_json::from_str(layout).map_err(|_| "Malformed JSON layout")?;
    let root = value
        .as_object_mut()
        .and_then(|obj| obj.get_mut("L"))
        .ok_or("Malformed JSON layout root")?;
    walk(root, ids, 0)?;
    serde_json::to_string(&value).map_err(|e| e.to_string())
}

fn resolve_restore_cwd(cwd: &std::path::Path) -> std::path::PathBuf {
    if cwd.is_dir() {
        return cwd.to_path_buf();
    }
    let mut current = cwd.parent();
    while let Some(parent) = current {
        if parent.is_dir() {
            return parent.to_path_buf();
        }
        current = parent.parent();
    }
    if let Some(home) = std::env::var_os("HOME").map(std::path::PathBuf::from)
        && home.is_dir()
    {
        return home;
    }
    std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("/"))
}

pub fn apply(socket: Option<&str>, snapshot: &Snapshot, commands: bool) -> Result<(), String> {
    let existing = execute_tmux(
        socket,
        &["list-sessions", "-F", "#{session_name}\t#{session_id}"],
    )
    .or_else(|error| {
        if error.contains("no server running") || error.contains("No such file or directory") {
            Ok(String::new())
        } else {
            Err(error)
        }
    })?;
    let existing_sessions: HashMap<&str, &str> = existing
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .collect();
    for session in &snapshot.sessions {
        if existing_sessions.contains_key(session.name.as_str()) {
            continue;
        }
        for window in &session.windows {
            let ids = window
                .panes
                .iter()
                .map(|p| (p.id.clone(), p.id.clone()))
                .collect();
            remap_layout(&window.layout, &ids)?;
        }
    }
    let mut shared = HashMap::<String, String>::new();
    for session in &snapshot.sessions {
        let existing_id = existing_sessions.get(session.name.as_str()).copied();
        let is_existing = existing_id.is_some();
        let mut live_windows = HashMap::<u32, String>::new();
        if let Some(sid) = existing_id {
            let live_win_raw = execute_tmux(
                socket,
                &[
                    "list-windows",
                    "-t",
                    sid,
                    "-F",
                    "#{window_index}\t#{window_id}",
                ],
            )
            .unwrap_or_default();
            for line in live_win_raw.lines() {
                if let Some((idx_raw, wid)) = line.split_once('\t')
                    && let Ok(idx) = idx_raw.trim().parse::<u32>()
                {
                    live_windows.insert(idx, wid.trim().to_string());
                }
            }
            if session
                .windows
                .iter()
                .all(|w| live_windows.contains_key(&w.index))
            {
                for w in &session.windows {
                    if let (Some(first_pane), Some(wid)) =
                        (w.panes.first(), live_windows.get(&w.index))
                    {
                        shared.insert(first_pane.id.clone(), wid.clone());
                    }
                }
                continue;
            }
        }

        let first = &session.windows[0];
        let pane = &first.panes[0];
        let cwd_buf = resolve_restore_cwd(&pane.cwd);
        let cwd = cwd_buf.to_str().ok_or("Non-UTF8 cwd")?;

        let (session_id, is_new_session) = if let Some(sid) = existing_id {
            (sid.to_string(), false)
        } else {
            let mut args = vec![
                "new-session",
                "-d",
                "-P",
                "-F",
                "#{session_id}",
                "-s",
                &session.name,
                "-c",
                cwd,
            ];
            let command = start_command(pane, commands);
            if let Some(command) = &command {
                args.push(command);
            }
            let id = execute_tmux(socket, &args)?;
            (id.trim().to_string(), true)
        };

        struct Rollback<'a> {
            socket: Option<&'a str>,
            session: String,
            should_kill: bool,
            committed: bool,
        }
        impl Drop for Rollback<'_> {
            fn drop(&mut self) {
                if !self.committed && self.should_kill {
                    let _ = execute_tmux(self.socket, &["kill-session", "-t", &self.session]);
                }
            }
        }
        let mut rollback = Rollback {
            socket,
            session: session_id.clone(),
            should_kill: is_new_session,
            committed: false,
        };

        execute_tmux(
            socket,
            &["set-option", "-t", &session_id, "renumber-windows", "off"],
        )?;
        let mut created = Vec::new();
        for (position, window) in session.windows.iter().enumerate() {
            if is_existing && live_windows.contains_key(&window.index) {
                continue;
            }
            if let Some(linked) = shared.get(&window.panes[0].id) {
                let index = if position == 0 && is_new_session {
                    execute_tmux(
                        socket,
                        &[
                            "display-message",
                            "-p",
                            "-t",
                            &session_id,
                            "#{window_index}",
                        ],
                    )?
                } else {
                    (10000 + position).to_string()
                };
                execute_tmux(
                    socket,
                    &[
                        "link-window",
                        "-k",
                        "-s",
                        linked,
                        "-t",
                        &format!("{session_id}:{index}"),
                    ],
                )?;
                created.push((window, linked.clone()));
                continue;
            }
            let window_id = if position == 0 && is_new_session {
                execute_tmux(
                    socket,
                    &["display-message", "-p", "-t", &session_id, "#{window_id}"],
                )?
            } else {
                let cwd_buf = resolve_restore_cwd(&window.panes[0].cwd);
                let cwd = cwd_buf.to_str().ok_or("Non-UTF8 cwd")?;
                let mut args = vec![
                    "new-window",
                    "-d",
                    "-P",
                    "-F",
                    "#{window_id}",
                    "-t",
                    &session_id,
                    "-c",
                    cwd,
                ];
                let command = start_command(&window.panes[0], commands);
                if let Some(command) = &command {
                    args.push(command);
                }
                execute_tmux(socket, &args)?
            };
            execute_tmux(socket, &["rename-window", "-t", &window_id, &window.name])?;
            let first_id = execute_tmux(
                socket,
                &["display-message", "-p", "-t", &window_id, "#{pane_id}"],
            )?;
            let mut ids = HashMap::new();
            ids.insert(window.panes[0].id.clone(), first_id);
            for pane in &window.panes[1..] {
                let cwd_buf = resolve_restore_cwd(&pane.cwd);
                let cwd = cwd_buf.to_str().ok_or("Non-UTF8 cwd")?;
                let mut args = vec![
                    "split-window",
                    "-d",
                    "-P",
                    "-F",
                    "#{pane_id}",
                    "-t",
                    &window_id,
                    "-c",
                    cwd,
                ];
                let command = start_command(pane, commands);
                if let Some(command) = &command {
                    args.push(command);
                }
                let id = execute_tmux(socket, &args)?;
                ids.insert(pane.id.clone(), id);
                execute_tmux(socket, &["select-layout", "-t", &window_id, "tiled"])?;
            }
            let layout = remap_layout(&window.layout, &ids)?;
            execute_tmux(socket, &["select-layout", "-t", &window_id, &layout])?;
            if let Some(pane) = window.panes.iter().find(|p| p.active) {
                execute_tmux(
                    socket,
                    &[
                        "select-pane",
                        "-t",
                        ids.get(&pane.id).ok_or("Missing pane mapping")?,
                    ],
                )?;
            }
            if window.zoom {
                execute_tmux(socket, &["resize-pane", "-Z", "-t", &window_id])?;
            }
            shared.insert(window.panes[0].id.clone(), window_id.clone());
            created.push((window, window_id));
        }
        // Move via temporary high indexes to avoid collisions, then set saved indexes.
        for (i, (_, id)) in created.iter().enumerate() {
            execute_tmux(
                socket,
                &[
                    "move-window",
                    "-s",
                    &format!("{session_id}:{id}"),
                    "-t",
                    &format!("{session_id}:{}", 100000 + i),
                ],
            )?;
        }
        for (window, id) in &created {
            execute_tmux(
                socket,
                &[
                    "move-window",
                    "-s",
                    &format!("{session_id}:{id}"),
                    "-t",
                    &format!("{session_id}:{}", window.index),
                ],
            )?;
        }
        execute_tmux(
            socket,
            &["set-option", "-u", "-t", &session_id, "renumber-windows"],
        )?;
        if let Some((_, id)) = created.iter().find(|(w, _)| w.active) {
            execute_tmux(
                socket,
                &["select-window", "-t", &format!("{session_id}:{id}")],
            )?;
        }
        rollback.committed = true;
    }
    if let Some(name) = &snapshot.active_session {
        let sessions = execute_tmux(
            socket,
            &["list-sessions", "-F", "#{session_name}\t#{session_id}"],
        )?;
        if let Some(id) = sessions
            .lines()
            .filter_map(|line| line.split_once('\t'))
            .find_map(|(session, id)| (session == name).then_some(id))
        {
            let _ = execute_tmux(socket, &["switch-client", "-t", id]);
        }
    }
    Ok(())
}
