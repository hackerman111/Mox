//! Canonical default keymap definitions for `mox`.

use super::types::{KeyAction, KeyNode, RenameTarget};

/// Builds the canonical default keymap for `mox`.
pub fn build_default_keymap() -> KeyNode {
    // -------------------------------------------------------------
    // 1. Sticky Resize Mode ('r' from root or 'w r')
    // -------------------------------------------------------------
    let resize_children = vec![
        KeyNode::new_action("h", "left 2", KeyAction::Tmux("resize-pane -L 2".into()))
            .with_group("Step 2"),
        KeyNode::new_action("j", "down 2", KeyAction::Tmux("resize-pane -D 2".into()))
            .with_group("Step 2"),
        KeyNode::new_action("k", "up 2", KeyAction::Tmux("resize-pane -U 2".into()))
            .with_group("Step 2"),
        KeyNode::new_action("l", "right 2", KeyAction::Tmux("resize-pane -R 2".into()))
            .with_group("Step 2"),
        KeyNode::new_action("H", "left 10", KeyAction::Tmux("resize-pane -L 10".into()))
            .with_group("Step 10"),
        KeyNode::new_action("J", "down 10", KeyAction::Tmux("resize-pane -D 10".into()))
            .with_group("Step 10"),
        KeyNode::new_action("K", "up 10", KeyAction::Tmux("resize-pane -U 10".into()))
            .with_group("Step 10"),
        KeyNode::new_action("L", "right 10", KeyAction::Tmux("resize-pane -R 10".into()))
            .with_group("Step 10"),
        KeyNode::new_action(
            "=",
            "equalize panes",
            KeyAction::Tmux("select-layout -E".into()),
        )
        .with_alias("+")
        .with_group("Layout"),
        KeyNode::new_action("z", "zoom toggle", KeyAction::Tmux("resize-pane -Z".into()))
            .with_alias("m")
            .with_group("Layout"),
        KeyNode::new_action("?", "resize help", KeyAction::WhichKey)
            .with_group("Layout")
            .with_hidden(),
        KeyNode::new_action("q", "back to normal", KeyAction::SwitchTable("mox".into()))
            .with_aliases(["Escape", "Enter"])
            .with_hidden(),
        KeyNode::new_action("i", "exit to insert", KeyAction::ExitModal)
            .with_alias("M-m")
            .with_hidden(),
    ];

    // -------------------------------------------------------------
    // 2. Sessions Menu ('W' from root, or SwitchTable from 'w W')
    // -------------------------------------------------------------
    let session_children = vec![
        KeyNode::new_action(
            "h",
            "prev session",
            KeyAction::Tmux("switch-client -p".into()),
        )
        .with_group("Navigate"),
        KeyNode::new_action(
            "l",
            "next session",
            KeyAction::Tmux("switch-client -n".into()),
        )
        .with_group("Navigate"),
        KeyNode::new_action("s", "tree navigator", KeyAction::Navigator)
            .with_alias("t")
            .with_group("Navigate"),
        KeyNode::new_action("c", "new session", KeyAction::Tmux("new-session".into()))
            .with_alias("n")
            .with_group("Manage"),
        KeyNode::new_action(
            "r",
            "rename session",
            KeyAction::Rename(RenameTarget::Session),
        )
        .with_aliases(["$", ","])
        .with_group("Manage"),
        KeyNode::new_action(
            "d",
            "detach client",
            KeyAction::Tmux("detach-client".into()),
        )
        .with_group("Manage"),
        KeyNode::new_action(
            "w",
            "save sessions",
            KeyAction::Feature(crate::actions::FeatureAction::Save),
        )
        .with_alias("S")
        .with_group("Persist"),
        KeyNode::new_action(
            "R",
            "restore sessions",
            KeyAction::Feature(crate::actions::FeatureAction::Restore),
        )
        .with_group("Persist"),
        KeyNode::new_action(
            "x",
            "kill session",
            KeyAction::Confirm {
                prompt: "kill-session #S?".into(),
                command: "kill-session".into(),
            },
        )
        .with_group("Danger"),
        KeyNode::new_action(
            "K",
            "kill other windows",
            KeyAction::Confirm {
                prompt: "kill other windows in #S?".into(),
                command: "kill-window -a".into(),
            },
        )
        .with_group("Danger"),
        KeyNode::new_action("q", "back to normal", KeyAction::SwitchTable("mox".into()))
            .with_alias("Escape")
            .with_hidden(),
        KeyNode::new_action("i", "exit to insert", KeyAction::ExitModal)
            .with_alias("M-m")
            .with_hidden(),
    ];

    // -------------------------------------------------------------
    // 3. Sticky Window & Pane Mode ('w')
    // -------------------------------------------------------------
    let mut window_children = vec![
        KeyNode::new_action(
            "h",
            "pane left/prev",
            KeyAction::Tmux(
                "if-shell -F \"#{>:#{window_panes},1}\" \"select-pane -L\" \"select-window -t :-\""
                    .into(),
            ),
        )
        .with_group("Navigate"),
        KeyNode::new_action("j", "pane down", KeyAction::Tmux("select-pane -D".into()))
            .with_group("Navigate"),
        KeyNode::new_action("k", "pane up", KeyAction::Tmux("select-pane -U".into()))
            .with_group("Navigate"),
        KeyNode::new_action(
            "l",
            "pane right/next",
            KeyAction::Tmux(
                "if-shell -F \"#{>:#{window_panes},1}\" \"select-pane -R\" \"select-window -t :+\""
                    .into(),
            ),
        )
        .with_group("Navigate"),
        KeyNode::new_action("H", "prev window", KeyAction::Tmux("select-window -t :-".into()))
            .with_group("Navigate"),
        KeyNode::new_action("L", "next window", KeyAction::Tmux("select-window -t :+".into()))
            .with_group("Navigate"),
        KeyNode::new_action("o", "last window", KeyAction::Tmux("last-window".into()))
            .with_alias("Tab")
            .with_group("Navigate"),
        KeyNode::new_action(
            "s",
            "split horizontal",
            KeyAction::Tmux("split-window -v -c \"#{pane_current_path}\"".into()),
        )
        .with_group("Layout"),
        KeyNode::new_action(
            "v",
            "split vertical",
            KeyAction::Tmux("split-window -h -c \"#{pane_current_path}\"".into()),
        )
        .with_group("Layout"),
        KeyNode::new_action(
            "c",
            "new window",
            KeyAction::Tmux("new-window -c \"#{pane_current_path}\"".into()),
        )
        .with_group("Layout"),
        KeyNode::new_action("z", "zoom toggle", KeyAction::Tmux("resize-pane -Z".into()))
            .with_group("Layout"),
        KeyNode::new_action("r", "resize mode", KeyAction::SwitchTable("mox_r".into()))
            .with_group("Layout"),
        KeyNode::new_action(",", "rename window", KeyAction::Rename(RenameTarget::Window))
            .with_group("Manage"),
        KeyNode::new_action("t", "toggle tracked win", KeyAction::TrackToggle)
            .with_group("Manage"),
        KeyNode::new_action("T", "track current win", KeyAction::TrackCurrentToggle)
            .with_group("Manage"),
        KeyNode::new_action("W", "sessions menu", KeyAction::SwitchTable("mox_W".into()))
            .with_alias("S")
            .with_group("Manage"),
        KeyNode::new_action(
            "x",
            "kill pane",
            KeyAction::Tmux(
                "if-shell -F \"#{>:#{window_panes},1}\" \"kill-pane ; refresh-client -S\" \"display-message 'Cannot kill last pane (use X to kill window)'\""
                    .into(),
            ),
        )
        .with_group("Danger"),
        KeyNode::new_action(
            "X",
            "kill window",
            KeyAction::Confirm {
                prompt: "kill-window #W?".into(),
                command: "kill-window".into(),
            },
        )
        .with_group("Danger"),
        KeyNode::new_action(
            "K",
            "kill other windows",
            KeyAction::Confirm {
                prompt: "kill other windows in #S?".into(),
                command: "kill-window -a".into(),
            },
        )
        .with_group("Danger"),
        KeyNode::new_action("?", "window help", KeyAction::WhichKey).with_hidden(),
        KeyNode::new_action("q", "back to normal", KeyAction::SwitchTable("mox".into()))
            .with_alias("Escape")
            .with_hidden(),
        KeyNode::new_action("i", "exit to insert", KeyAction::ExitModal)
            .with_alias("M-m")
            .with_hidden(),
    ];
    for i in 0..=9 {
        window_children.push(
            KeyNode::new_action(
                i.to_string(),
                format!("window {i}"),
                KeyAction::Tmux(format!("select-window -t :{i}")),
            )
            .with_group("Navigate")
            .with_hidden(),
        );
    }

    // -------------------------------------------------------------
    // 4. Go / Open Submenu ('g')
    // -------------------------------------------------------------
    let goto_children = vec![
        KeyNode::new_action(
            "f",
            "quick file open",
            KeyAction::Flash(crate::flash::FlashConfig::new_quick_open(
                Some(crate::extract::EntityKind::Path),
                false,
            )),
        )
        .with_group("Open"),
        KeyNode::new_action(
            "u",
            "quick URL open",
            KeyAction::Flash(crate::flash::FlashConfig::new_quick_open(
                Some(crate::extract::EntityKind::Url),
                false,
            )),
        )
        .with_alias("x")
        .with_group("Open"),
        KeyNode::new_action(
            "o",
            "projects",
            KeyAction::Feature(crate::actions::FeatureAction::Projects),
        )
        .with_group("Open"),
        KeyNode::new_action(
            "F",
            "files → Neovim",
            KeyAction::Feature(crate::actions::FeatureAction::Files),
        )
        .with_group("Open"),
        KeyNode::new_action(
            "c",
            "snippets",
            KeyAction::Feature(crate::actions::FeatureAction::Snippets),
        )
        .with_group("Tools"),
        KeyNode::new_action("t", "tea timer", KeyAction::TeaTimer).with_group("Tools"),
        KeyNode::new_action("s", "tree navigator", KeyAction::Navigator)
            .with_alias("w")
            .with_group("Tools"),
        KeyNode::new_action(
            "h",
            "top-left pane",
            KeyAction::Tmux("select-pane -t :.top-left".into()),
        )
        .with_group("Jump"),
        KeyNode::new_action(
            "l",
            "bottom-right pane",
            KeyAction::Tmux("select-pane -t :.bottom-right".into()),
        )
        .with_group("Jump"),
        KeyNode::new_action("q", "back to normal", KeyAction::SwitchTable("mox".into()))
            .with_alias("Escape")
            .with_hidden(),
        KeyNode::new_action("i", "exit to insert", KeyAction::ExitModal)
            .with_alias("M-m")
            .with_hidden(),
    ];

    // -------------------------------------------------------------
    // 5. Yank & Extract Submenu ('y')
    // -------------------------------------------------------------
    let yank_children = vec![
        KeyNode::new_action(
            "f",
            "quick entity yank",
            KeyAction::Flash(crate::flash::FlashConfig::new_quick_yank(None, false)),
        )
        .with_group("Yank"),
        KeyNode::new_action(
            "h",
            "quick hash yank",
            KeyAction::Flash(crate::flash::FlashConfig::new_quick_yank(
                Some(crate::extract::EntityKind::Hash),
                false,
            )),
        )
        .with_group("Yank"),
        KeyNode::new_action(
            "s",
            "remote flash yank",
            KeyAction::Flash(crate::flash::FlashConfig::new_remote_yank(false)),
        )
        .with_group("Yank"),
        KeyNode::new_action("e", "extract picker", KeyAction::Extract).with_group("Extract"),
        KeyNode::new_action("p", "paste buffer", KeyAction::Tmux("paste-buffer".into()))
            .with_alias("y")
            .with_group("Extract"),
        KeyNode::new_action("q", "back to normal", KeyAction::SwitchTable("mox".into()))
            .with_alias("Escape")
            .with_hidden(),
        KeyNode::new_action("i", "exit to insert", KeyAction::ExitModal)
            .with_alias("M-m")
            .with_hidden(),
    ];

    // -------------------------------------------------------------
    // 6. Apps & Agents Submenu ('a')
    // -------------------------------------------------------------
    let apps_children = vec![
        KeyNode::new_action("a", "apps panel", KeyAction::AppsPanel).with_group("Apps"),
        KeyNode::new_action(
            "g",
            "LazyGit",
            KeyAction::Feature(crate::actions::FeatureAction::LazyGit),
        )
        .with_alias("N")
        .with_group("Apps"),
        KeyNode::new_action(
            "b",
            "btop",
            KeyAction::Feature(crate::actions::FeatureAction::Btop),
        )
        .with_group("Apps"),
        KeyNode::new_action("p", "floax scratchpad", KeyAction::FloaxToggle).with_group("Apps"),
        KeyNode::new_action("A", "create agent", KeyAction::AgentCreate).with_group("Agents"),
        KeyNode::new_action("t", "toggle agent", KeyAction::AgentToggle).with_group("Agents"),
        KeyNode::new_action("q", "back to normal", KeyAction::SwitchTable("mox".into()))
            .with_alias("Escape")
            .with_hidden(),
        KeyNode::new_action("i", "exit to insert", KeyAction::ExitModal)
            .with_alias("M-m")
            .with_hidden(),
    ];

    // -------------------------------------------------------------
    // 7. Root Modal Keymap ('mox' / NORMAL mode)
    // -------------------------------------------------------------
    let mut root_children =
        vec![
        // Navigate: smart move - if multiple panes, switch pane; if 1 pane, switch window!
        KeyNode::new_action(
            "h",
            "pane left/prev",
            KeyAction::Tmux(
                "if-shell -F \"#{>:#{window_panes},1}\" \"select-pane -L\" \"select-window -t :-\""
                    .into(),
            ),
        )
        .with_group("Navigate"),
        KeyNode::new_action("j", "pane down", KeyAction::Tmux("select-pane -D".into()))
            .with_group("Navigate"),
        KeyNode::new_action("k", "pane up", KeyAction::Tmux("select-pane -U".into()))
            .with_group("Navigate"),
        KeyNode::new_action(
            "l",
            "pane right/next",
            KeyAction::Tmux(
                "if-shell -F \"#{>:#{window_panes},1}\" \"select-pane -R\" \"select-window -t :+\""
                    .into(),
            ),
        )
        .with_group("Navigate"),
        KeyNode::new_action("H", "prev window", KeyAction::Tmux("select-window -t :-".into()))
            .with_group("Navigate"),
        KeyNode::new_action("L", "next window", KeyAction::Tmux("select-window -t :+".into()))
            .with_group("Navigate"),
        KeyNode::new_action("Tab", "last window", KeyAction::Tmux("last-window".into()))
            .with_group("Navigate"),
        KeyNode::new_action("Enter", "tree navigator", KeyAction::Navigator)
            .with_group("Navigate"),
        // Jump & Copy
        KeyNode::new_action(
            "s",
            "flash jump",
            KeyAction::Flash(crate::flash::FlashConfig::new_jump(false)),
        )
        .with_group("Jump & Copy"),
        KeyNode::new_action(
            "S",
            "multi-pane flash",
            KeyAction::Flash(crate::flash::FlashConfig::new_jump(true)),
        )
        .with_group("Jump & Copy"),
        KeyNode::new_action("e", "extract picker", KeyAction::Extract).with_group("Jump & Copy"),
        KeyNode::new_action("v", "copy mode", KeyAction::CopyMode)
            .with_alias("[")
            .with_group("Jump & Copy"),
        // Quick Actions
        KeyNode::new_action(
            "c",
            "new window",
            KeyAction::Tmux("new-window -c \"#{pane_current_path}\"".into()),
        )
        .with_group("Quick"),
        KeyNode::new_action("z", "zoom toggle", KeyAction::Tmux("resize-pane -Z".into()))
            .with_group("Quick"),
        KeyNode::new_action(",", "rename window", KeyAction::Rename(RenameTarget::Window))
            .with_group("Quick"),
        KeyNode::new_action(":", "command prompt", KeyAction::Tmux("command-prompt".into()))
            .with_group("Quick"),
        KeyNode::new_action(
            "Space",
            "palette",
            KeyAction::Feature(crate::actions::FeatureAction::Palette),
        )
        .with_group("Quick"),
        KeyNode::new_action("?", "which-key help", KeyAction::WhichKey).with_group("Quick"),
        // Submenus
        KeyNode::new_sticky("r", "resize", resize_children).with_group("Menus"),
        KeyNode::new_sticky("w", "window & pane", window_children).with_group("Menus"),
        KeyNode::new_branch("W", "sessions", session_children).with_group("Menus"),
        KeyNode::new_branch("g", "go / open", goto_children).with_group("Menus"),
        KeyNode::new_branch("y", "yank / extract", yank_children).with_group("Menus"),
        KeyNode::new_branch("a", "apps & agents", apps_children).with_group("Menus"),
        // Exits to Insert Mode (hidden from grid, surfaced in footer)
        KeyNode::new_action("i", "insert mode", KeyAction::ExitModal)
            .with_aliases(["Escape", "q", "M-m"])
            .with_hidden(),
    ];

    // Numbers 0..9 for direct window jumping in normal mode
    for i in 0..=9 {
        root_children.push(
            KeyNode::new_action(
                i.to_string(),
                format!("window {i}"),
                KeyAction::Tmux(format!("select-window -t :{i}")),
            )
            .with_group("Navigate")
            .with_hidden(),
        );
    }

    KeyNode {
        key: String::new(),
        aliases: Vec::new(),
        label: "NORMAL".into(),
        group: None,
        action: None,
        children: root_children,
        sticky: true,
        hidden: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_keymap_contains_snippets_and_session_bindings() {
        let keymap = build_default_keymap();

        let goto = keymap.find_child("g").expect("g menu missing");
        assert!(goto.find_child("c").is_some(), "g c must map to snippets");
        assert!(goto.find_child("o").is_some(), "g o must map to projects");
        assert!(goto.find_child("F").is_some(), "g F must map to files");
        assert!(goto.find_child("u").is_some(), "g u must map to URL open");
        assert!(
            goto.find_child("x").is_some(),
            "g x alias must resolve to URL open"
        );

        let sessions = keymap.find_child("W").expect("W sessions menu missing");
        for (k, label_part) in [
            ("c", "new session"),
            ("r", "rename session"),
            ("$", "rename session"),
            ("w", "save sessions"),
            ("R", "restore sessions"),
            ("x", "kill session"),
            ("K", "kill other windows"),
            ("d", "detach"),
        ] {
            let node = sessions
                .find_child(k)
                .unwrap_or_else(|| panic!("W {k} missing"));
            assert!(
                node.label.contains(label_part),
                "W {k} expected label containing '{label_part}', got '{}'",
                node.label
            );
        }

        let window_mode = keymap.find_child("w").expect("w menu missing");
        assert!(window_mode.find_child("x").unwrap().is_dangerous());
        assert!(window_mode.find_child("X").unwrap().is_dangerous());
        assert!(window_mode.find_child("K").unwrap().is_dangerous());
        assert!(window_mode.find_child(",").is_some());
        assert!(window_mode.find_child("t").is_some());
        assert!(window_mode.find_child("T").is_some());
        assert_ne!(
            window_mode.find_child("t").unwrap().action,
            window_mode.find_child("T").unwrap().action
        );
    }
}
