//! Interactive event loop and action dispatching for the which-key popup.

use super::view::{prompt_confirm_with_theme, render_menu_with_theme};
use crate::keymap::{KeyAction, build_default_keymap};
use crate::tmux::execute_tmux;
use crate::tui::RawModeGuard;
use crate::ui::theme::Theme;
use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};

/// Runs the interactive which-key loop inside a tmux popup.
pub fn run_which_key(prefix_str: &str, socket: Option<&str>) -> Result<(), String> {
    let theme = Theme::load(socket);
    let root = build_default_keymap();
    let prefix_tokens: Vec<&str> = prefix_str.split_whitespace().collect();

    let (mut history_stack, mut current_node) = root
        .resolve_path_with_ancestors(&prefix_tokens)
        .unwrap_or_else(|| (Vec::new(), &root));

    let _guard = RawModeGuard::new()?;
    let mut status_message: Option<String> = None;

    loop {
        render_menu_with_theme(
            current_node,
            &history_stack,
            prefix_str,
            status_message.as_deref(),
            &theme,
        )?;
        status_message = None;

        if let Event::Key(key_event) = event::read().map_err(|e| e.to_string())? {
            if key_event.kind != KeyEventKind::Press {
                continue;
            }

            // Alt-m: toggle/exit modal completely
            if key_event.modifiers.contains(KeyModifiers::ALT)
                && key_event.code == KeyCode::Char('m')
            {
                let _ = execute_tmux(socket, &["set-option", "key-table", "root"]);
                let _ = execute_tmux(socket, &["refresh-client", "-S"]);
                break;
            }

            let key_str = match key_event.code {
                KeyCode::Char(' ') => "Space".to_string(),
                KeyCode::Char(c) => c.to_string(),
                KeyCode::Esc => "Escape".to_string(),
                KeyCode::Backspace => "Backspace".to_string(),
                KeyCode::Enter => "Enter".to_string(),
                KeyCode::Tab => "Tab".to_string(),
                _ => continue,
            };

            // Escape / Backspace (and q inside submenus) step back to the parent menu
            if (key_str == "Escape" || key_str == "Backspace" || key_str == "q")
                && let Some(prev) = history_stack.pop()
            {
                current_node = prev;
                continue;
            }

            // Look up key in children
            if let Some(child) = current_node.find_child(&key_str) {
                if !child.children.is_empty() {
                    // Navigate down to child submenu
                    history_stack.push(current_node);
                    current_node = child;
                    continue;
                }

                if let Some(action) = &child.action {
                    match action {
                        KeyAction::Feature(action) => {
                            crate::actions::run(*action, socket)?;
                            break;
                        }
                        KeyAction::Tmux(cmd) => {
                            if cmd.contains("choose-tree") {
                                let _ = execute_tmux(socket, &["set-option", "key-table", "root"]);
                                let _ = execute_tmux(socket, &["refresh-client", "-S"]);
                                let _ = execute_shell_tmux(socket, cmd);
                                break;
                            } else if cmd.contains("command-prompt") {
                                crate::tmux::launch_tmux_after_popup(socket, cmd)?;
                                break;
                            } else {
                                let _ = execute_shell_tmux(socket, cmd);
                                if current_node.sticky {
                                    status_message = Some(format!("Executed: {}", child.label));
                                    continue;
                                } else {
                                    break;
                                }
                            }
                        }
                        KeyAction::SwitchTable(table) => {
                            let _ = execute_tmux(socket, &["set-option", "key-table", table]);
                            let _ = execute_tmux(socket, &["refresh-client", "-S"]);
                            break;
                        }
                        KeyAction::Rename(target) => {
                            let bin = std::env::current_exe().map_err(|e| e.to_string())?;
                            let color = crate::ui::status::tmux_color;
                            let inner = format!("fg={},bg={}", color(theme.fg), color(theme.bg));
                            let border = format!("fg={},bg=default", color(theme.info));
                            let mut cmd = format!(
                                "{} rename {}",
                                crate::tmux::shell_quote(&bin.to_string_lossy()),
                                target.as_str()
                            );
                            if let Some(socket) = socket {
                                cmd.push_str(&format!(
                                    " --socket {}",
                                    crate::tmux::shell_quote(socket)
                                ));
                            }
                            let popup_cmd = format!(
                                "display-popup -E -w 66 -h 10 -x C -y C -b rounded -T \" Mox: {} \" -s \"{inner}\" -S \"{border}\" {}",
                                target.title(),
                                crate::tmux::quote(&cmd)
                            );
                            crate::tmux::launch_tmux_after_popup(socket, &popup_cmd)?;
                            break;
                        }
                        KeyAction::Confirm { prompt, command } => {
                            let expanded = expand_confirm_prompt(prompt, socket);
                            if prompt_confirm_with_theme(&expanded, &theme)? {
                                let _ = execute_shell_tmux(socket, command);
                                if current_node.sticky {
                                    status_message = Some(format!("Confirmed: {}", command));
                                    continue;
                                } else {
                                    break;
                                }
                            } else {
                                status_message = Some("Cancelled".into());
                                continue;
                            }
                        }
                        KeyAction::Flash(cfg) => {
                            let bin = std::env::current_exe().map_err(|e| e.to_string())?;
                            let command = crate::flash::build_flash_command(
                                &bin.to_string_lossy(),
                                cfg,
                                socket,
                            );
                            launch_after_menu(socket, &format!("{command} --launch-popup"))?;
                            break;
                        }
                        KeyAction::Extract => {
                            let bin = std::env::current_exe().map_err(|e| e.to_string())?;
                            let mut command = format!("'{}' extract --launch-popup", bin.display());
                            if let Some(socket) = socket {
                                command.push_str(&format!(" --socket '{socket}'"));
                            }
                            launch_after_menu(socket, &command)?;
                            break;
                        }
                        KeyAction::CopyMode => {
                            let _ = execute_tmux(socket, &["set-option", "key-table", "root"]);
                            let _ = execute_tmux(socket, &["refresh-client", "-S"]);
                            let _ = execute_tmux(socket, &["copy-mode"]);
                            break;
                        }
                        KeyAction::TeaTimer => {
                            crate::tea::run_tea_timer()?;
                            break;
                        }
                        KeyAction::Navigator => {
                            let _ = execute_tmux(socket, &["set-option", "key-table", "root"]);
                            let _ = execute_tmux(socket, &["refresh-client", "-S"]);
                            crate::nav::run_navigator(socket)?;
                            break;
                        }

                        KeyAction::AgentToggle => {
                            let _ = crate::agent::toggle_agent_window(socket);
                            break;
                        }
                        KeyAction::AgentCreate => {
                            let _ = crate::agent::create_agent_window(socket);
                            break;
                        }
                        KeyAction::AppsPanel => {
                            let _ = execute_tmux(socket, &["set-option", "key-table", "root"]);
                            let _ = execute_tmux(socket, &["refresh-client", "-S"]);
                            crate::apps::run_apps_panel(socket, None)?;
                            break;
                        }
                        KeyAction::FloaxToggle => {
                            let _ = execute_tmux(socket, &["set-option", "key-table", "root"]);
                            let _ = execute_tmux(socket, &["refresh-client", "-S"]);
                            let _ = crate::apps::toggle_floax(
                                socket,
                                &crate::apps::floax::FloaxConfig::default(),
                                None,
                            );
                            break;
                        }
                        KeyAction::TrackToggle => {
                            let _ = execute_tmux(socket, &["set-option", "key-table", "root"]);
                            let _ = execute_tmux(socket, &["refresh-client", "-S"]);
                            let _ = crate::apps::toggle_tracked_window(socket, None);
                            break;
                        }
                        KeyAction::TrackCurrentToggle => {
                            let _ = execute_tmux(socket, &["set-option", "key-table", "root"]);
                            let _ = execute_tmux(socket, &["refresh-client", "-S"]);
                            if let Ok(tracked) = crate::apps::toggle_current_window_tracking(socket)
                            {
                                let win_info = execute_tmux(
                                    socket,
                                    &["display-message", "-p", "#{window_name} (#{window_id})"],
                                )
                                .unwrap_or_default();
                                let msg = if tracked {
                                    format!("Tracked window {}", win_info.trim())
                                } else {
                                    format!("Untracked window {}", win_info.trim())
                                };
                                let _ = execute_tmux(socket, &["display-message", &msg]);
                            }
                            break;
                        }
                        KeyAction::WhichKey => {
                            continue;
                        }

                        KeyAction::ExitModal => {
                            let _ = execute_tmux(socket, &["set-option", "key-table", "root"]);
                            let _ = execute_tmux(socket, &["refresh-client", "-S"]);
                            break;
                        }
                    }
                }
            } else if key_str == "Escape" || key_str == "q" || key_str == "Backspace" {
                let _ = execute_tmux(socket, &["set-option", "key-table", "root"]);
                let _ = execute_tmux(socket, &["refresh-client", "-S"]);
                break;
            }
        }
    }

    Ok(())
}

fn expand_confirm_prompt(prompt: &str, socket: Option<&str>) -> String {
    if !prompt.contains("#W") && !prompt.contains("#S") {
        return prompt.to_string();
    }
    let Ok(info) = execute_tmux(
        socket,
        &["display-message", "-p", "#{window_name}\t#{session_name}"],
    ) else {
        return prompt.to_string();
    };
    let (win, sess) = info.split_once('\t').unwrap_or((info.as_str(), ""));
    prompt.replace("#W", win).replace("#S", sess)
}

fn execute_shell_tmux(socket: Option<&str>, cmd_str: &str) -> Result<(), String> {
    crate::tmux::apply_tmux_commands(socket, &[cmd_str.into()])
}

/// The background job survives closing the menu; tmux does not support nested popups.
fn launch_after_menu(socket: Option<&str>, command: &str) -> Result<(), String> {
    crate::tmux::launch_after_popup(socket, command)
}
