//! Keymap domain types and node structure.

/// Target entity for Mox's interactive rename popup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenameTarget {
    Window,
    Session,
}

impl RenameTarget {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Window => "window",
            Self::Session => "session",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Window => "Rename Window",
            Self::Session => "Rename Session",
        }
    }

    pub fn badge(self) -> &'static str {
        match self {
            Self::Window => "◆ WINDOW",
            Self::Session => "◆ SESSION",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "window" | "win" | "w" => Some(Self::Window),
            "session" | "sess" | "s" => Some(Self::Session),
            _ => None,
        }
    }
}

/// The action to be executed when a leaf key in the keymap is pressed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyAction {
    Feature(crate::actions::FeatureAction),
    /// A raw tmux command string (e.g. `select-pane -L`).
    Tmux(String),
    /// Switch to a designated tmux key-table (e.g. "mox_r", "mox_w", "mox").
    SwitchTable(String),
    /// Interactive styled rename popup for the current window or session.
    Rename(RenameTarget),
    /// Dangerous operation requiring user confirmation before execution.
    Confirm {
        prompt: String,
        command: String,
    },
    /// Enter tmux copy/scroll mode with Vim navigation.
    CopyMode,
    /// Interactive Flash overlay, also dispatched from which-key menus.
    Flash(crate::flash::FlashConfig),
    /// Categorized token picker.
    Extract,
    /// Launch the which-key help popup.
    WhichKey,
    /// Launch the built-in tea timer.
    TeaTimer,
    /// Launch the unified Vim-like fuzzy tree navigator.
    Navigator,
    /// Toggle between work window and AI agent window.
    AgentToggle,
    /// Create a new AI agent window.
    AgentCreate,
    /// Launch the interactive apps and scratchpads panel.
    AppsPanel,
    /// Toggle native floax persistent scratchpad terminal.
    FloaxToggle,
    /// Toggle tracked tmux window.
    TrackToggle,
    /// Toggle whether the current window is tracked.
    TrackCurrentToggle,
    /// Exit modal mode back to normal tmux root input.
    ExitModal,
}

/// A node in the hierarchical keymap tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyNode {
    /// The canonical key trigger (e.g. "h", "w", "M-m", "Escape").
    pub key: String,
    /// Alternative trigger keys bound to the exact same action.
    pub aliases: Vec<String>,
    /// Short human-readable label shown in which-key menus.
    pub label: String,
    /// Optional section heading used to group entries in which-key menus.
    pub group: Option<String>,
    /// The action executed when this node is triggered, or `None` if it is an intermediate branch.
    pub action: Option<KeyAction>,
    /// Child keys accessible under this prefix.
    pub children: Vec<KeyNode>,
    /// Whether this node represents a sticky mode that remains active after actions.
    pub sticky: bool,
    /// Whether this node should be omitted from the main which-key grid (e.g. exits or digit ranges).
    pub hidden: bool,
}

/// Trait for types that can match a key string (e.g. `&str`, `char`, `String`).
pub trait KeyMatcher {
    /// Returns true if this matcher matches `key`.
    fn matches_key(&self, key: &str) -> bool;
}

impl KeyMatcher for &str {
    #[inline]
    fn matches_key(&self, key: &str) -> bool {
        *self == key
    }
}

impl KeyMatcher for &String {
    #[inline]
    fn matches_key(&self, key: &str) -> bool {
        self.as_str() == key
    }
}

impl KeyMatcher for String {
    #[inline]
    fn matches_key(&self, key: &str) -> bool {
        self.as_str() == key
    }
}

impl KeyMatcher for char {
    #[inline]
    fn matches_key(&self, key: &str) -> bool {
        key.len() == self.len_utf8() && key.starts_with(*self)
    }
}

impl KeyMatcher for &char {
    #[inline]
    fn matches_key(&self, key: &str) -> bool {
        key.len() == self.len_utf8() && key.starts_with(**self)
    }
}

impl KeyNode {
    /// Create a leaf node with an action.
    pub fn new_action(key: impl Into<String>, label: impl Into<String>, action: KeyAction) -> Self {
        Self {
            key: key.into(),
            aliases: Vec::new(),
            label: label.into(),
            group: None,
            action: Some(action),
            children: Vec::new(),
            sticky: false,
            hidden: false,
        }
    }

    /// Create an intermediate branch node with children.
    pub fn new_branch(
        key: impl Into<String>,
        label: impl Into<String>,
        children: Vec<KeyNode>,
    ) -> Self {
        Self {
            key: key.into(),
            aliases: Vec::new(),
            label: label.into(),
            group: None,
            action: None,
            children,
            sticky: false,
            hidden: false,
        }
    }

    /// Create a sticky branch node that remains active after executions.
    pub fn new_sticky(
        key: impl Into<String>,
        label: impl Into<String>,
        children: Vec<KeyNode>,
    ) -> Self {
        Self {
            key: key.into(),
            aliases: Vec::new(),
            label: label.into(),
            group: None,
            action: None,
            children,
            sticky: true,
            hidden: false,
        }
    }

    /// Attach a single alias trigger key.
    pub fn with_alias(mut self, alias: impl Into<String>) -> Self {
        self.aliases.push(alias.into());
        self
    }

    /// Attach multiple alias trigger keys.
    pub fn with_aliases<I, S>(mut self, aliases: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.aliases.extend(aliases.into_iter().map(Into::into));
        self
    }

    /// Assign a menu section group name.
    pub fn with_group(mut self, group: impl Into<String>) -> Self {
        self.group = Some(group.into());
        self
    }

    /// Hide this node from the main which-key grid.
    pub fn with_hidden(mut self) -> Self {
        self.hidden = true;
        self
    }

    /// Yield the canonical key followed by all alias keys.
    pub fn all_keys(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.key.as_str()).chain(self.aliases.iter().map(String::as_str))
    }

    /// Format the key and its aliases compactly (e.g. `"v/["`).
    pub fn display_key(&self) -> String {
        fn format_single(k: &str) -> &str {
            match k {
                "Space" => "␣",
                other => other,
            }
        }
        let mut out = format_single(&self.key).to_string();
        for alias in &self.aliases {
            out.push('/');
            out.push_str(format_single(alias));
        }
        out
    }

    /// Returns true if this node performs a destructive kill/confirmation action.
    pub fn is_dangerous(&self) -> bool {
        match &self.action {
            Some(KeyAction::Confirm { .. }) => true,
            Some(KeyAction::Tmux(cmd)) => {
                cmd.contains("kill-pane")
                    || cmd.contains("kill-window")
                    || cmd.contains("kill-session")
            }
            _ => false,
        }
    }

    /// Look up an immediate child by canonical key or any alias.
    pub fn find_child<K: KeyMatcher>(&self, key: K) -> Option<&KeyNode> {
        self.children
            .iter()
            .find(|c| key.matches_key(&c.key) || c.aliases.iter().any(|a| key.matches_key(a)))
    }

    /// Recursively resolve a path of keys (e.g. `["w", "s"]`), returning the target node.
    pub fn resolve_path(&self, path: &[&str]) -> Option<&KeyNode> {
        let mut current = self;
        for &step in path {
            if step.is_empty() {
                continue;
            }
            current = current.find_child(step)?;
        }
        Some(current)
    }

    /// Recursively resolve a path and return ancestor nodes along with the target.
    pub fn resolve_path_with_ancestors<'a>(
        &'a self,
        path: &[&str],
    ) -> Option<(Vec<&'a KeyNode>, &'a KeyNode)> {
        let mut current = self;
        let mut ancestors = Vec::new();
        for &step in path {
            if step.is_empty() {
                continue;
            }
            let next = current.find_child(step)?;
            ancestors.push(current);
            current = next;
        }
        Some((ancestors, current))
    }
}
