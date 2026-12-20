//! Per-repository commit composer state, draft persistence, amend handling and co-author trailers.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::core::format::parse_co_author_line;
use crate::core::models::{CoAuthor, CommitInfo, WorktreeFile};
use crate::state::settings::{UiPreferences, DRAFTS_KEY};

#[derive(Clone, Debug, Default)]
pub struct ComposerState {
    pub message: String,
    pub co_authors: Vec<CoAuthor>,
    pub identity: String,
    pub sign_commit: Option<bool>,
    pub gpg_key: Option<String>,
    pub choices: HashMap<String, bool>,
    pub amend: Option<CommitInfo>,
    pub before_amend: Option<(String, Vec<CoAuthor>)>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
struct Draft {
    message: String,
    #[serde(default)]
    co_authors: Vec<CoAuthor>,
    #[serde(default)]
    identity: String,
}

impl ComposerState {
    pub fn load_for_repo(prefs: &UiPreferences, repo_path: &str) -> Self {
        let drafts: HashMap<String, Draft> = prefs
            .raw_get(DRAFTS_KEY)
            .and_then(|s| serde_json::from_str(s).ok())
            .unwrap_or_default();
        if let Some(d) = drafts.get(repo_path) {
            Self {
                message: d.message.clone(),
                co_authors: d.co_authors.clone(),
                identity: d.identity.clone(),
                ..Default::default()
            }
        } else {
            Self::default()
        }
    }

    pub fn save_draft(&self, prefs: &mut UiPreferences, repo_path: &str) {
        let mut drafts: HashMap<String, Draft> = prefs
            .raw_get(DRAFTS_KEY)
            .and_then(|s| serde_json::from_str(s).ok())
            .unwrap_or_default();
        let (msg, co_authors) = match &self.before_amend {
            Some((m, ca)) => (m.clone(), ca.clone()),
            None => (self.message.clone(), self.co_authors.clone()),
        };
        if msg.is_empty() && co_authors.is_empty() && self.identity.is_empty() {
            drafts.remove(repo_path);
        } else {
            drafts.insert(
                repo_path.to_string(),
                Draft {
                    message: msg,
                    co_authors,
                    identity: self.identity.clone(),
                },
            );
        }
        if let Ok(json) = serde_json::to_string(&drafts) {
            prefs.raw_set(DRAFTS_KEY, json);
        }
    }

    pub fn start_amend(&mut self, commit: CommitInfo) {
        let mut co_authors = Vec::new();
        let mut kept = Vec::new();
        for line in commit.message.lines() {
            if let Some(ca) = parse_co_author_line(line) {
                co_authors.push(ca);
            } else {
                kept.push(line);
            }
        }
        if self.before_amend.is_none() {
            self.before_amend = Some((self.message.clone(), self.co_authors.clone()));
        }
        let msg = kept.join("\n").trim().to_string();
        self.amend = Some(commit);
        self.message = msg;
        self.co_authors = co_authors;
    }

    pub fn cancel_amend(&mut self) {
        self.amend = None;
        if let Some((msg, ca)) = self.before_amend.take() {
            self.message = msg;
            self.co_authors = ca;
        }
    }

    pub fn finish_commit(&mut self, committed_paths: &[String]) {
        for p in committed_paths {
            self.choices.remove(p);
        }
        self.amend = None;
        if let Some((msg, ca)) = self.before_amend.take() {
            self.message = msg;
            self.co_authors = ca;
        } else {
            self.message.clear();
            self.co_authors.clear();
        }
    }

    pub fn selected_files(&self, worktree: &[WorktreeFile]) -> HashSet<String> {
        let any_staged = worktree.iter().any(|f| f.staged);
        worktree
            .iter()
            .filter(|f| {
                self.choices
                    .get(&f.path)
                    .copied()
                    .unwrap_or(!f.conflicted && if any_staged { f.staged } else { true })
            })
            .map(|f| f.path.clone())
            .collect()
    }
}

pub fn with_co_authors(message: &str, co_authors: &[CoAuthor]) -> String {
    let base = message.trim();
    let trailers: Vec<String> = co_authors
        .iter()
        .map(|ca| format!("Co-authored-by: {} <{}>", ca.name, ca.email))
        .filter(|line| !base.contains(line.as_str()))
        .collect();
    if trailers.is_empty() {
        return base.to_string();
    }
    let last_line = base.lines().last().unwrap_or("");
    let joins_block = base.lines().count() > 1
        && last_line.split_once(": ").is_some_and(|(key, _)| {
            key.to_ascii_lowercase().ends_with("-by")
                && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        });
    format!(
        "{}{}{}",
        base,
        if joins_block { "\n" } else { "\n\n" },
        trailers.join("\n")
    )
}
