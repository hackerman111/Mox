use mox::keymap::{KeyAction, build_default_keymap};

#[test]
fn test_root_keymap_completeness() {
    let root = build_default_keymap();

    // Check essential navigation
    for k in ["h", "j", "k", "l", "H", "L", "Tab", "Enter"] {
        assert!(root.find_child(k).is_some(), "missing root key '{k}'");
    }

    // Check jump, copy & quick actions
    for k in ["s", "S", "e", "v", "[", "c", "z", ",", ":", "Space", "?"] {
        assert!(root.find_child(k).is_some(), "missing root key '{k}'");
    }

    // Check submenus
    for k in ["r", "w", "W", "g", "y", "a"] {
        assert!(root.find_child(k).is_some(), "missing root submenu '{k}'");
    }

    // Check moved tools live inside their canonical submenus
    let apps = root.find_child("a").expect("apps menu missing");
    assert_eq!(
        apps.find_child("a").unwrap().action,
        Some(KeyAction::AppsPanel)
    );
    assert_eq!(
        apps.find_child("p").unwrap().action,
        Some(KeyAction::FloaxToggle)
    );
    assert_eq!(
        apps.find_child("A").unwrap().action,
        Some(KeyAction::AgentCreate)
    );
    assert_eq!(
        apps.find_child("t").unwrap().action,
        Some(KeyAction::AgentToggle)
    );
    assert_eq!(
        apps.find_child("g").unwrap().action,
        Some(KeyAction::Feature(mox::actions::FeatureAction::LazyGit))
    );
    assert_eq!(
        apps.find_child("N").unwrap().action,
        Some(KeyAction::Feature(mox::actions::FeatureAction::LazyGit))
    );
    assert_eq!(
        apps.find_child("b").unwrap().action,
        Some(KeyAction::Feature(mox::actions::FeatureAction::Btop))
    );

    let goto = root.find_child("g").expect("goto menu missing");
    assert_eq!(
        goto.find_child("o").unwrap().action,
        Some(KeyAction::Feature(mox::actions::FeatureAction::Projects))
    );
    assert_eq!(
        goto.find_child("F").unwrap().action,
        Some(KeyAction::Feature(mox::actions::FeatureAction::Files))
    );
    assert_eq!(
        goto.find_child("c").unwrap().action,
        Some(KeyAction::Feature(mox::actions::FeatureAction::Snippets))
    );

    let window = root.find_child("w").expect("window menu missing");
    assert_eq!(
        window.find_child("t").unwrap().action,
        Some(KeyAction::TrackToggle)
    );
    assert_eq!(
        window.find_child("T").unwrap().action,
        Some(KeyAction::TrackCurrentToggle)
    );

    assert_eq!(
        root.find_child("[").unwrap().action,
        Some(KeyAction::CopyMode)
    );
    assert_eq!(
        root.find_child("?").unwrap().action,
        Some(KeyAction::WhichKey)
    );
    for k in ["q", "Escape", "M-m", "i"] {
        assert_eq!(
            root.find_child(k).unwrap().action,
            Some(KeyAction::ExitModal)
        );
    }
}

#[test]
fn test_sticky_window_and_resize_modes() {
    let root = build_default_keymap();

    let window_node = root.find_child("w").expect("Window mode missing");
    assert!(window_node.sticky, "Window mode must be sticky");
    let split_h = window_node
        .find_child("s")
        .expect("split horizontal missing in window mode");
    assert_eq!(split_h.label, "split horizontal");
    assert_eq!(
        split_h.action,
        Some(KeyAction::Tmux(
            "split-window -v -c \"#{pane_current_path}\"".into()
        ))
    );

    let resize_node = root.find_child("r").expect("Resize mode missing");
    assert!(resize_node.sticky, "Resize mode must be sticky");

    // Check resize steps
    assert!(resize_node.find_child("h").is_some());
    assert!(resize_node.find_child("H").is_some());
    assert!(resize_node.find_child("=").is_some());
}

#[test]
fn test_nested_path_resolution() {
    let root = build_default_keymap();

    // g -> w (tree navigator)
    let goto_w = root.resolve_path(&["g", "w"]);
    assert!(goto_w.is_some());
    assert_eq!(goto_w.unwrap().action, Some(KeyAction::Navigator));

    // g -> s (tree navigator)
    let goto_s = root.resolve_path(&["g", "s"]);
    assert!(goto_s.is_some());
    assert_eq!(goto_s.unwrap().action, Some(KeyAction::Navigator));
}

#[test]
fn test_confirmations_for_dangerous_operations() {
    let root = build_default_keymap();

    // kill window confirmation in window mode (X)
    let window_node = root.find_child("w").unwrap();
    let kill_window = window_node.find_child("X").unwrap();
    match &kill_window.action {
        Some(KeyAction::Confirm { prompt, command }) => {
            assert!(prompt.contains("kill-window"));
            assert!(!prompt.contains("(y/n)"));
            assert_eq!(command, "kill-window");
        }
        _ => panic!("Expected Confirm action for kill window"),
    }

    // kill other windows confirmation in window mode (K)
    let kill_others = window_node.find_child("K").unwrap();
    match &kill_others.action {
        Some(KeyAction::Confirm { prompt, command }) => {
            assert!(prompt.contains("kill other windows"));
            assert!(!prompt.contains("(y/n)"));
            assert_eq!(command, "kill-window -a");
        }
        _ => panic!("Expected Confirm action for kill other windows"),
    }

    // kill session confirmation in sessions menu (W x)
    let session_node = root.find_child("W").unwrap();
    let kill_session = session_node.find_child("x").unwrap();
    match &kill_session.action {
        Some(KeyAction::Confirm { prompt, command }) => {
            assert!(prompt.contains("kill-session"));
            assert!(!prompt.contains("(y/n)"));
            assert_eq!(command, "kill-session");
        }
        _ => panic!("Expected Confirm action for kill session"),
    }
}

#[test]
fn test_guarded_kill_pane_protects_single_pane() {
    let root = build_default_keymap();

    // In window mode, x kills pane only when window_panes > 1
    let window_node = root.find_child("w").unwrap();
    let node = window_node
        .find_child("x")
        .expect("window kill-pane key missing");
    match &node.action {
        Some(KeyAction::Tmux(cmd)) => {
            assert!(cmd.contains("#{>:#{window_panes},1}"));
            assert!(cmd.contains("kill-pane"));
            assert!(cmd.contains("Cannot kill last pane"));
        }
        _ => panic!("Expected guarded Tmux action for window key x"),
    }
}

#[test]
fn test_clean_status_left() {
    use mox::tmux::clean_status_left;

    let original = "#[fg=black,bg=blue,bold] #S #[default]";
    assert_eq!(clean_status_left(original), original);

    let injected_mox = format!(
        "#{{?#{{==:#{{key-table}},mox}},NORMAL,#{{?#{{==:#{{key-table}},mox_r}},RESIZE,}}}}{original}"
    );
    assert_eq!(clean_status_left(&injected_mox), original);

    let injected_moch = format!(
        "#{{?#{{==:#{{key-table}},moch}},NORMAL,#{{?#{{==:#{{key-table}},moch_r}},RESIZE,}}}}{original}"
    );
    assert_eq!(clean_status_left(&injected_moch), original);

    let old_mox = format!("#{{E:@mox_indicator}}{original}");
    assert_eq!(clean_status_left(&old_mox), original);

    let old_moch = format!("#{{E:@moch_indicator}}{original}");
    assert_eq!(clean_status_left(&old_moch), original);
}

#[test]
fn test_navigator_exits_modal_mode() {
    use mox::tmux::generate_init_script;

    let root = build_default_keymap();
    let script = generate_init_script(&root, "M-m", "mox", None);

    for key in ["s", "t"] {
        let binding = script
            .iter()
            .find(|l| l.contains(&format!("bind-key -T mox_W {key} ")))
            .unwrap_or_else(|| panic!("mox_W {key} binding missing"));
        assert!(
            binding.contains("set-option key-table root"),
            "navigator must exit to root key-table: {binding}"
        );
        assert!(
            binding.contains("nav"),
            "must contain nav command: {binding}"
        );
    }

    let mox_a_a = script
        .iter()
        .find(|l| l.contains("bind-key -T mox_a a "))
        .expect("mox_a a binding missing");
    assert!(mox_a_a.contains("apps"), "must contain apps: {mox_a_a}");

    let mox_root_enter = script
        .iter()
        .find(|l| l.contains("bind-key -T mox Enter "))
        .expect("mox Enter binding missing");
    assert!(
        mox_root_enter.contains("nav"),
        "must contain nav command: {mox_root_enter}"
    );

    let mox_w_t = script
        .iter()
        .find(|l| l.contains("bind-key -T mox_w t "))
        .expect("mox_w t binding missing");
    assert!(
        mox_w_t.contains("track switch"),
        "must contain track switch: {mox_w_t}"
    );

    let mox_w_shift_t = script
        .iter()
        .find(|l| l.contains("bind-key -T mox_w T "))
        .expect("mox_w T binding missing");
    assert!(
        mox_w_shift_t.contains("track toggle"),
        "must contain track toggle: {mox_w_shift_t}"
    );
}

#[test]
fn test_popup_border_style_clean_background() {
    use mox::tmux::generate_init_script;

    let root = build_default_keymap();
    let script = generate_init_script(&root, "M-m", "mox", None);

    let popups: Vec<_> = script
        .iter()
        .filter(|l| l.contains("display-popup"))
        .collect();
    assert!(
        !popups.is_empty(),
        "No display-popup commands found in script"
    );

    for p in popups {
        assert!(
            p.contains("-S \"fg=#81a1c1,bg=default\"") || p.contains("-S 'fg=#81a1c1,bg=default'"),
            "Popup must use transparent border background (-S with bg=default): {p}"
        );
        assert!(
            p.contains("-s \"fg=#eceff4,bg=#2e3440\"") || p.contains("-s 'fg=#eceff4,bg=#2e3440'"),
            "Popup must use solid inner background (-s with bg=#2e3440): {p}"
        );
    }
}

#[test]
fn test_popup_titles_capitalized_mox() {
    use mox::tmux::generate_init_script;

    let root = build_default_keymap();
    let script = generate_init_script(&root, "M-m", "mox", None);

    let popups: Vec<_> = script
        .iter()
        .filter(|l| l.contains("display-popup"))
        .collect();

    for p in popups {
        assert!(
            !p.contains(" mox: "),
            "Popup title must not contain lowercase ' mox: ': {p}"
        );
        assert!(
            !p.contains(" moch: "),
            "Popup title must not contain legacy ' moch: ': {p}"
        );
        if !p.contains("Tea Timer") {
            assert!(
                p.contains(" Mox: "),
                "Popup title must contain capitalized ' Mox: ': {p}"
            );
        }
    }
}

#[test]
fn test_modal_space_o_f_bindings_trigger_features() {
    use mox::actions::FeatureAction;

    let root = build_default_keymap();

    let space_child = root.find_child("Space").expect("Space must be mapped");
    assert_eq!(
        space_child.action,
        Some(KeyAction::Feature(FeatureAction::Palette))
    );

    let o_child = root.resolve_path(&["g", "o"]).expect("g o must be mapped");
    assert_eq!(
        o_child.action,
        Some(KeyAction::Feature(FeatureAction::Projects))
    );

    let f_child = root.resolve_path(&["g", "F"]).expect("g F must be mapped");
    assert_eq!(
        f_child.action,
        Some(KeyAction::Feature(FeatureAction::Files))
    );

    let tab_child = root.find_child("Tab").expect("Tab must be mapped");
    assert_eq!(
        tab_child.action,
        Some(KeyAction::Tmux("last-window".into()))
    );

    let qmark_child = root.find_child("?").expect("? must be mapped");
    assert_eq!(qmark_child.action, Some(KeyAction::WhichKey));
}

#[test]
fn test_init_script_modal_bindings_and_no_prefix_hijack() {
    use mox::tmux::generate_init_script;

    let root = build_default_keymap();
    let script = generate_init_script(&root, "M-m", "mox", None);

    // Modal table 'mox' must bind Space to palette; 'mox_g' binds o and F
    let mox_space = script
        .iter()
        .find(|l| l.contains("bind-key -T mox Space"))
        .expect("mox Space binding missing");
    assert!(mox_space.contains("action palette"));

    let mox_g_o = script
        .iter()
        .find(|l| l.contains("bind-key -T mox_g o "))
        .expect("mox_g o binding missing");
    assert!(mox_g_o.contains("action projects"));

    let mox_g_f = script
        .iter()
        .find(|l| l.contains("bind-key -T mox_g F "))
        .expect("mox_g F binding missing");
    assert!(mox_g_f.contains("action files"));

    // Confirm bindings in tmux must include (y/n) exactly once
    for line in script.iter().filter(|l| l.contains("confirm-before")) {
        assert_eq!(
            line.matches("(y/n)").count(),
            1,
            "confirm-before must include (y/n) once: {line}"
        );
    }

    // Prefix table must NOT bind Space, o, f, or N
    assert!(
        !script
            .iter()
            .any(|l| l.contains("bind-key -T prefix Space")),
        "prefix Space must not be bound"
    );
    assert!(
        !script.iter().any(|l| l.contains("bind-key -T prefix o")),
        "prefix o must not be bound"
    );
    assert!(
        !script.iter().any(|l| l.contains("bind-key -T prefix f ")),
        "prefix f must not be bound"
    );
    assert!(
        !script.iter().any(|l| l.contains("bind-key -T prefix N ")),
        "prefix N must not be bound"
    );
}

#[test]
fn test_aliases_groups_and_no_hidden_distinct_actions() {
    use mox::actions::FeatureAction;
    use mox::ui::view::{EntryKind, build_display_items, build_grouped_display};

    let root = build_default_keymap();

    // LazyGit lives in 'a' with canonical key 'g' and alias 'N'
    let apps = root.find_child("a").expect("a menu missing");
    assert_eq!(
        apps.find_child("g").unwrap().action,
        Some(KeyAction::Feature(FeatureAction::LazyGit))
    );
    assert_eq!(
        apps.find_child("N").unwrap().action,
        Some(KeyAction::Feature(FeatureAction::LazyGit))
    );
    let apps_items = build_display_items(apps);
    assert!(
        apps_items.iter().any(|(k, l)| k == "g/N" && l == "LazyGit"),
        "display items must show alias pair 'g/N' -> 'LazyGit': {apps_items:?}"
    );
    assert!(!apps_items.iter().any(|(k, _)| k == "N"));

    // Distinct actions in 'w' must NEVER be merged or hidden!
    let window = root.find_child("w").expect("w menu missing");
    let win_groups = build_grouped_display(window);
    let win_items = build_display_items(window);
    assert!(
        win_items
            .iter()
            .any(|(k, l)| k == "t" && l.contains("toggle tracked")),
        "t must appear distinctly: {win_items:?}"
    );
    assert!(
        win_items
            .iter()
            .any(|(k, l)| k == "T" && l.contains("track current")),
        "T must appear distinctly: {win_items:?}"
    );
    assert!(
        win_items.iter().any(|(k, l)| k == "x" && l == "kill pane"),
        "x must appear distinctly: {win_items:?}"
    );
    assert!(
        win_items
            .iter()
            .any(|(k, l)| k == "X" && l == "kill window"),
        "X must appear distinctly: {win_items:?}"
    );
    assert!(
        win_items
            .iter()
            .any(|(k, l)| k == "K" && l == "kill other windows"),
        "K must appear distinctly: {win_items:?}"
    );

    let danger = win_groups
        .iter()
        .find(|g| g.title == "Danger")
        .expect("window menu must have Danger group");
    assert!(danger.entries.iter().all(|e| e.kind == EntryKind::Danger));

    // resolve_path_with_ancestors must populate breadcrumb trail
    let (ancestors, target) = root
        .resolve_path_with_ancestors(&["w"])
        .expect("w must resolve");
    assert_eq!(ancestors.len(), 1);
    assert_eq!(ancestors[0].label, "NORMAL");
    assert_eq!(target.key, "w");
    assert!(target.sticky);
}

#[test]
fn test_which_key_renders_breadcrumbs_groups_and_colors() {
    use mox::ui::theme::Theme;
    use mox::ui::view::render_menu_to_writer;

    let root = build_default_keymap();
    let (ancestors, window) = root.resolve_path_with_ancestors(&["w"]).unwrap();
    let mut buf = Vec::new();
    render_menu_to_writer(&mut buf, window, &ancestors, "w", None, 86, &Theme::nord())
        .expect("render must succeed");
    let out = String::from_utf8_lossy(&buf);

    assert!(out.contains("NORMAL"), "missing root badge: {out}");
    assert!(out.contains("›"), "missing breadcrumb separator: {out}");
    assert!(
        out.contains("window & pane"),
        "missing current label: {out}"
    );
    assert!(out.contains("Navigate"), "missing Navigate group: {out}");
    assert!(out.contains("Layout"), "missing Layout group: {out}");
    assert!(out.contains("Danger"), "missing Danger group: {out}");
    assert!(
        out.contains("Esc/Bksp] back"),
        "missing submenu footer hint: {out}"
    );
}

#[test]
fn test_all_which_key_labels_fit_without_truncation() {
    use mox::ui::theme::Theme;
    use mox::ui::view::{build_grouped_display, estimate_menu_size, render_menu_to_writer};

    let root = build_default_keymap();
    let mut nodes: Vec<(Vec<&mox::keymap::KeyNode>, &mox::keymap::KeyNode)> = vec![(vec![], &root)];
    for child in &root.children {
        if !child.children.is_empty() {
            nodes.push((vec![&root], child));
        }
    }

    for (ancestors, node) in nodes {
        let (w, _h) = estimate_menu_size(node, 96);
        let mut buf = Vec::new();
        render_menu_to_writer(
            &mut buf,
            node,
            &ancestors,
            &node.key,
            None,
            w.saturating_sub(2),
            &Theme::nord(),
        )
        .expect("render must succeed");
        let out = String::from_utf8_lossy(&buf);
        for group in build_grouped_display(node) {
            for entry in group.entries {
                assert!(
                    out.contains(&entry.label),
                    "menu '{}' (w={w}) truncated label '{}'",
                    node.label,
                    entry.label
                );
            }
        }
    }
}
