<div align="center">

<img src="assets/mox-logo.png" width="210" alt="Mox mascot logo" />

<h1>Mox</h1>

<p><strong>Vim-style modal control, which-key hints, flash navigation, and native workflows for tmux — in a single Rust binary.</strong></p>

<p>
  <a href="https://github.com/hackerman111/Mox/releases"><img src="https://img.shields.io/github/v/release/hackerman111/Mox?style=flat-square&color=72b043&labelColor=13221c" alt="Release" /></a>
  <img src="https://img.shields.io/badge/Rust-2024-72b043?style=flat-square&logo=rust&logoColor=b9f27c&labelColor=13221c" alt="Rust 2024" />
  <img src="https://img.shields.io/badge/tmux-modal%20TUI-4ea854?style=flat-square&logo=tmux&logoColor=b9f27c&labelColor=13221c" alt="tmux" />
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-3b7a4a?style=flat-square&labelColor=13221c" alt="MIT License" /></a>
</p>

<p>
  <a href="#features">Features</a> ·
  <a href="#quick-start">Quick Start</a> ·
  <a href="#keybindings">Keybindings</a> ·
  <a href="#configuration">Configuration</a> ·
  <a href="#documentation">Documentation</a>
</p>

</div>

---

Press a single key (`M-m`) to enter modal mode, then navigate panes, manage windows and sessions, jump directly to visible text, extract paths or hashes, open projects, or launch tools — with contextual **which-key** hints whenever you need them. Mox compiles to a single standalone Rust binary and runs **no background daemon**.

## Features

<table>
  <tr>
    <td width="50%" valign="top">
      <h3>Modal Key Tables &amp; Which-Key</h3>
      <p>Native tmux key tables with grouped which-key popups, sticky window (<code>w</code>) and resize (<code>r</code>) modes, styled rename prompts, and a client suspend toggle (<code>M-z</code>) for nested sessions.</p>
    </td>
    <td width="50%" valign="top">
      <h3>Flash Jump &amp; Smart Extract</h3>
      <p>Jump anywhere in the current pane (<code>s</code>) or across all panes (<code>S</code>), quick-yank entities and hashes (<code>y f</code>, <code>y h</code>), quick-open paths and URLs (<code>g f</code>, <code>g u</code>), or fuzzy-pick tokens (<code>e</code>).</p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <h3>Fuzzy Tree Navigator &amp; Projects</h3>
      <p>Hierarchical tmux tree navigator (<code>Enter</code>) with live previews, session/window views, and inline create/rename/kill. Switch projects (<code>g o</code>) with pinned favorites (<code>Ctrl+f</code>) and <code>zoxide</code> integration.</p>
    </td>
    <td width="50%" valign="top">
      <h3>Palette, Snippets &amp; Scratchpad</h3>
      <p>Command palette (<code>Space</code>), interactive navi-style command snippets with parameter prompts (<code>g c</code>), floating Floax scratchpad (<code>a p</code>), built-in LazyGit/btop launchers, and AI agent window toggling.</p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <h3>Neovim Bridge &amp; Persistence</h3>
      <p>Seamless <code>C-h/j/k/l</code> navigation across tmux panes and Neovim splits, open files/git diffs/ripgrep results straight in a running Neovim pane, plus automatic session layout save &amp; restore.</p>
    </td>
    <td width="50%" valign="top">
      <h3>Themes, Status Bar &amp; Tea Timer</h3>
      <p>Built-in <code>nord</code>, <code>catppuccin-mocha</code>, <code>tokyo-night</code>, <code>gruvbox</code>, <code>dracula</code>, and <code>custom</code> themes with configurable status segments — plus a built-in Gongfu Cha tea timer (<code>g t</code>).</p>
    </td>
  </tr>
</table>

## Quick Start

**Requirements:** `tmux` and Rust/Cargo (or a prebuilt release binary via TPM).

### 1. Install with Cargo (recommended)

```sh
git clone https://github.com/hackerman111/Mox.git
cd Mox
cargo install --path .
```

Make sure `~/.cargo/bin` is on `PATH` for both your shell and the tmux server.

### 2. Enable in `~/.tmux.conf`

```tmux
run-shell 'mox init --apply'
```

Reload your tmux configuration:

```sh
tmux source-file ~/.tmux.conf
```

> [!TIP]
> The default modal entry key is `M-m`. To use another key or theme right away, pass flags to `mox init`:
>
> ```tmux
> run-shell 'mox init --apply --entry-key M-x --theme catppuccin-mocha'
> ```

<details>
<summary><strong>Alternative installation: TPM or local source checkout</strong></summary>

#### TPM (Tmux Plugin Manager)

Add Mox to `~/.tmux.conf` **after** any theme plugin that sets `status-left` so Mox can attach its mode indicator:

```tmux
set -g @mox_entry_key M-m
set -g @plugin 'hackerman111/Mox'
```

Reload tmux and press your TPM install key (typically `prefix` + `I`). The loader downloads a matching prebuilt binary (Linux x86-64/ARM64, macOS Intel/Apple Silicon) and falls back to `cargo build --release` when needed.

#### Local checkout without TPM

```sh
git clone https://github.com/hackerman111/Mox.git
cd Mox
cargo build --release
```

Then add the absolute path to `~/.tmux.conf`:

```tmux
set -g @mox_entry_key M-m
run-shell "/path/to/Mox/plugin.tmux"
```

</details>

## Keybindings

Press `M-m` to enter modal `NORMAL` mode. Press `?` at any time to open the which-key popup. Press `q` or `Esc` to step back from a submenu, and `i`, `q`, `Esc`, or `M-m` from `NORMAL` mode to return to normal typing.

### Modal Root (`M-m`)

| Keys | Group | Action |
| :--- | :--- | :--- |
| `h` `j` `k` `l` | Navigate | Move between panes (`h`/`l` switch windows when only one pane is open) |
| `H` / `L` / `Tab` / `0`–`9` | Navigate | Previous window / next window / last window / jump to window `0`–`9` |
| `Enter` | Navigate | Open fuzzy hierarchical tmux tree navigator |
| `s` / `S` | Jump & Copy | Flash jump in current pane / across all panes |
| `e` | Jump & Copy | Open interactive entity & token extract picker |
| `v` or `[` | Jump & Copy | Enter Vim-style copy & visual selection mode |
| `c` / `z` / `,` / `:` | Quick | New window / toggle zoom / styled rename window / tmux command prompt |
| `Space` / `?` | Quick | Command palette / which-key help |
| `w` | Submenu *(sticky)* | Window & pane management (splits, navigation, tracking, kill) |
| `r` | Submenu *(sticky)* | Pane resizing (`h/j/k/l` step 2, `H/J/K/L` step 10, `=` equalize, `z` zoom) |
| `W` | Submenu | Sessions (switch, create, rename, detach, save/restore snapshots) |
| `g` | Submenu | Go & open (files, URLs, projects, Neovim files, snippets, tea timer) |
| `y` | Submenu | Yank & extract (entity labels, hashes, remote flash yank, paste) |
| `a` | Submenu | Apps & agents (apps panel, LazyGit, btop, Floax scratchpad, AI agents) |

<details>
<summary><strong>Full submenu, global, and prefix key reference</strong></summary>

#### Window & Pane Mode (`M-m` → `w`, sticky)

| Keys | Action |
| :--- | :--- |
| `h` `j` `k` `l` / `H` `L` / `o` / `0`–`9` | Navigate panes and windows |
| `s` / `v` / `c` | Split horizontal / split vertical / new window (in current path) |
| `z` / `r` | Toggle zoom / enter sticky resize mode |
| `,` / `t` / `T` / `W` | Rename window / switch tracked window / track current window / sessions menu |
| `x` / `X` / `K` | Kill pane / kill window *(confirm)* / kill other windows *(confirm)* |

#### Sessions (`M-m` → `W`)

| Keys | Action |
| :--- | :--- |
| `h` / `l` / `s` | Previous session / next session / tree navigator |
| `c` / `r` / `d` | New session / rename session / detach client |
| `w` / `R` | Save session snapshot / restore session snapshot |
| `x` / `K` | Kill session *(confirm)* / kill other windows *(confirm)* |

#### Go / Open (`M-m` → `g`)

| Keys | Action |
| :--- | :--- |
| `f` / `u` *(or `x`)* | Quick-open file path / URL via Flash labels |
| `o` / `F` | Project switcher / pick file and open in Neovim |
| `c` / `t` / `s` | Command snippets cheatsheet / Gongfu tea timer / tree navigator |
| `h` / `l` | Jump to top-left / bottom-right pane |

#### Yank & Extract (`M-m` → `y`)

| Keys | Action |
| :--- | :--- |
| `f` / `h` / `s` | Quick entity yank / quick hash yank / remote flash yank |
| `e` / `p` | Interactive extract picker / paste tmux buffer |

#### Apps & Agents (`M-m` → `a`)

| Keys | Action |
| :--- | :--- |
| `a` / `g` / `b` / `p` | Apps panel / LazyGit / btop / Floax floating scratchpad |
| `A` / `t` | Create AI agent window / toggle between work and agent window |

#### Global & Prefix Shortcuts

| Keys | Action |
| :--- | :--- |
| `C-h` `C-j` `C-k` `C-l` | Smart pane navigation (forwards to Neovim splits automatically) |
| `M-z` | Suspend / resume Mox global bindings for the current client |
| `<prefix> C-f` / `<prefix> /` | Pick changed Git files / ripgrep search → open in Neovim |
| `<prefix> C-s` / `<prefix> C-r` | Save / restore tmux session snapshot |

</details>

## Configuration

Generate a starter configuration file at `~/.config/mox/config.toml` (or `$XDG_CONFIG_HOME/mox/config.toml`):

```sh
mkdir -p ~/.config/mox
mox config default > ~/.config/mox/config.toml
```

Inspect the resolved configuration (including tmux option overrides) with `mox config show`.

```toml
# Built-in themes: "nord", "catppuccin-mocha", "tokyo-night", "gruvbox", "dracula", "custom"
theme = "nord"

[status]
enable = true
position = "bottom"          # "bottom" or "top"
separator_style = "powerline" # "powerline", "rounded", "slanted", "flat", "none"
```

You can also customize snippets in `~/.config/mox/snippets.toml`, configure project roots via `MOX_PROJECT_ROOTS`, or override options directly in `~/.tmux.conf` (`@mox_theme`, `@mox_separator_style`, `@mox_status_position`, `@mox_autosave_interval`, `@mox_autorestore`).

## Documentation

- [Native Workflows](docs/native-workflows.md) — Neovim file bridge setup, project picker, session snapshots, and prefix shortcuts
- [Visual Navigation Guide](docs/tmux-visual-navigation.md) — Flash jump, Extract picker, and Vim copy/visual modes
- [Modal Command Map](docs/tmux-modal-parity.md) — Full modal parity and action map
- [UI Toolkit](docs/ui-toolkit.md) — Popups, themes, and TUI components

## Development

```sh
cargo test --workspace
cargo build
python3 tests/tmux_popup_smoke.py
```

The popup smoke check requires Python 3 and `tmux`. It runs against a private tmux server with a fake clipboard daemon and does not touch active sessions.

> [!NOTE]
> The release workflow builds prebuilt binaries for Linux (`x86_64`, `aarch64`) and macOS (`x86_64`, `aarch64`) whenever a `v*` tag matching `Cargo.toml` (for example `v0.1.0`) is pushed.

## License

Mox is licensed under the [MIT License](LICENSE).
