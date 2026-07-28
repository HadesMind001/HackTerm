use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::OnceLock;

/// A launcher command can be written as a single program name or as a list of
/// program plus arguments (e.g. `["firefox", "--private-window"]`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum AppCommand {
    Single(String),
    Args(Vec<String>),
}

impl AppCommand {
    pub fn program(&self) -> Option<&str> {
        match self {
            AppCommand::Single(s) => Some(s.as_str()),
            AppCommand::Args(v) => v.first().map(|s| s.as_str()),
        }
    }

    pub fn args(&self) -> Vec<&str> {
        match self {
            AppCommand::Single(_) => Vec::new(),
            AppCommand::Args(v) => v.iter().skip(1).map(|s| s.as_str()).collect(),
        }
    }
}

/// Launcher preferences read from `~/.config/cyberterm/launcher.json`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LauncherConfig {
    /// Command to use for opening URLs. If unset the system default
    /// (`xdg-open`, `open`, `start`) is used.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_browser: Option<AppCommand>,

    /// Map of app aliases to the command that should be launched.
    /// Example: `{ "browser": "firefox", "editor": ["code", "--new-window"] }`
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub preferred_apps: HashMap<String, AppCommand>,
}

static CACHE: OnceLock<LauncherConfig> = OnceLock::new();

impl LauncherConfig {
    /// Load the launcher config from disk, caching the result for the lifetime
    /// of the process. Parse errors are logged and fall back to defaults.
    pub fn load() -> &'static Self {
        CACHE.get_or_init(|| {
            let path = Self::config_path();
            if let Ok(content) = fs::read_to_string(&path) {
                serde_json::from_str(&content).unwrap_or_else(|e| {
                    log::warn!("Failed to parse launcher config {}: {}", path.display(), e);
                    Self::default()
                })
            } else {
                Self::default()
            }
        })
    }

    pub fn config_path() -> PathBuf {
        dirs::home_dir()
            .unwrap_or_else(|| PathBuf::from("/"))
            .join(".config")
            .join("cyberterm")
            .join("launcher.json")
    }

    /// Resolve an app name to a preferred command if one exists.
    pub fn resolve_app(&self, name: &str) -> Option<&AppCommand> {
        self.preferred_apps.get(name)
    }
}
