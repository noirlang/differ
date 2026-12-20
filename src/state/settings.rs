//! Persistent UI settings, recent repositories, and theme preferences backed by `~/.config/differ/ui-state.json`.

use std::collections::HashMap;

use crate::core::models::{DifferSettings, RecentRepo};
use crate::core::ui_state::{load_ui_state, save_ui_state};
use crate::ui::theme::ThemeMode;

pub const THEME_KEY: &str = "differ-theme";
pub const RECENT_REPOS_KEY: &str = "differ.recentRepos";
pub const SETTINGS_KEY: &str = "differ.settings";
pub const REPO_REMOTES_KEY: &str = "differ.repoRemotes";
pub const DRAFTS_KEY: &str = "differ.drafts";
const MAX_RECENT: usize = 12;

#[derive(Clone, Debug)]
pub struct UiPreferences {
    raw: HashMap<String, String>,
    pub theme_mode: ThemeMode,
    pub settings: DifferSettings,
    pub recent_repos: Vec<RecentRepo>,
    pub repo_remotes: HashMap<String, String>,
}

impl Default for UiPreferences {
    fn default() -> Self {
        Self {
            raw: HashMap::new(),
            theme_mode: ThemeMode::Dark,
            settings: DifferSettings::default(),
            recent_repos: Vec::new(),
            repo_remotes: HashMap::new(),
        }
    }
}

pub fn normalize_repo_key(path: &str) -> String {
    if path.len() > 1 {
        path.trim_end_matches(['/', '\\']).to_string()
    } else {
        path.to_string()
    }
}

impl UiPreferences {
    pub fn load() -> Self {
        let raw = load_ui_state().unwrap_or_default();
        let theme_mode = match raw.get(THEME_KEY).map(String::as_str) {
            Some("light") => ThemeMode::Light,
            _ => ThemeMode::Dark,
        };

        let mut settings: DifferSettings = raw
            .get(SETTINGS_KEY)
            .and_then(|s| serde_json::from_str(s).ok())
            .unwrap_or_default();
        settings.ui_scale = settings.ui_scale.clamp(0.85, 1.25);
        settings.sidebar_width = settings.sidebar_width.clamp(240.0, 440.0);
        settings.detail_width = settings.detail_width.clamp(360.0, 820.0);

        let recent_repos = parse_recent_repos(raw.get(RECENT_REPOS_KEY));
        let repo_remotes: HashMap<String, String> = raw
            .get(REPO_REMOTES_KEY)
            .and_then(|s| serde_json::from_str(s).ok())
            .unwrap_or_default();

        Self {
            raw,
            theme_mode,
            settings,
            recent_repos,
            repo_remotes,
        }
    }

    pub fn raw_get(&self, key: &str) -> Option<&str> {
        self.raw.get(key).map(String::as_str)
    }

    pub fn raw_set(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.raw.insert(key.into(), value.into());
    }

    pub fn set_theme_mode(&mut self, mode: ThemeMode) {
        self.theme_mode = mode;
        self.raw.insert(
            THEME_KEY.to_string(),
            match mode {
                ThemeMode::Dark => "dark".to_string(),
                ThemeMode::Light => "light".to_string(),
            },
        );
    }

    pub fn set_settings(&mut self, mut next: DifferSettings) {
        next.ui_scale = next.ui_scale.clamp(0.85, 1.25);
        next.sidebar_width = next.sidebar_width.clamp(240.0, 440.0);
        next.detail_width = next.detail_width.clamp(360.0, 820.0);
        self.settings = next;
        if let Ok(json) = serde_json::to_string(&self.settings) {
            self.raw.insert(SETTINGS_KEY.to_string(), json);
        }
    }

    pub fn add_recent_repo(&mut self, path: &str, name: &str) {
        let key = normalize_repo_key(path);
        self.recent_repos.retain(|r| r.path != key);
        self.recent_repos.insert(
            0,
            RecentRepo {
                path: key,
                name: name.to_string(),
                last_opened: chrono::Utc::now().timestamp_millis(),
            },
        );
        self.recent_repos.truncate(MAX_RECENT);
        if let Ok(json) = serde_json::to_string(&self.recent_repos) {
            self.raw.insert(RECENT_REPOS_KEY.to_string(), json);
        }
    }

    pub fn remove_recent_repo(&mut self, path: &str) {
        let key = normalize_repo_key(path);
        self.recent_repos.retain(|r| r.path != key);
        if let Ok(json) = serde_json::to_string(&self.recent_repos) {
            self.raw.insert(RECENT_REPOS_KEY.to_string(), json);
        }
    }

    pub fn repo_remote(&self, path: &str) -> Option<String> {
        self.repo_remotes.get(&normalize_repo_key(path)).cloned()
    }

    pub fn set_repo_remote(&mut self, path: &str, remote: Option<String>) {
        let key = normalize_repo_key(path);
        match remote {
            Some(r) if !r.is_empty() => {
                self.repo_remotes.insert(key, r);
            }
            _ => {
                self.repo_remotes.remove(&key);
            }
        }
        if let Ok(json) = serde_json::to_string(&self.repo_remotes) {
            self.raw.insert(REPO_REMOTES_KEY.to_string(), json);
        }
    }

    pub fn snapshot_for_save(&self) -> HashMap<String, String> {
        self.raw.clone()
    }

    pub fn persist_sync(&self) -> Result<(), String> {
        save_ui_state(self.raw.clone())
    }
}

fn parse_recent_repos(raw: Option<&String>) -> Vec<RecentRepo> {
    let Some(text) = raw else {
        return Vec::new();
    };
    let Ok(val) = serde_json::from_str::<serde_json::Value>(text) else {
        return Vec::new();
    };
    let Some(arr) = val.as_array() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for item in arr {
        let (path_opt, name_opt, last_opened) = if let Some(s) = item.as_str() {
            (Some(s.to_string()), None, 0)
        } else if let Some(obj) = item.as_object() {
            let p = obj.get("path").and_then(|v| v.as_str()).map(str::to_string);
            let n = obj.get("name").and_then(|v| v.as_str()).map(str::to_string);
            let t = obj.get("lastOpened").and_then(|v| v.as_i64()).unwrap_or(0);
            (p, n, t)
        } else {
            (None, None, 0)
        };
        let Some(p) = path_opt.filter(|s| !s.trim().is_empty()) else {
            continue;
        };
        let key = normalize_repo_key(&p);
        if !seen.insert(key.clone()) {
            continue;
        }
        let fallback_name = std::path::Path::new(&key)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(&key)
            .to_string();
        out.push(RecentRepo {
            path: key,
            name: name_opt.filter(|s| !s.is_empty()).unwrap_or(fallback_name),
            last_opened,
        });
        if out.len() >= MAX_RECENT {
            break;
        }
    }
    out
}
