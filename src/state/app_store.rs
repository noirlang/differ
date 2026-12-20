//! Central GPUI state entity (`AppStore`) managing repository data, async background I/O,
//! polling, composer state, settings persistence, and toast notifications.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gpui::{Context, SharedString};

use crate::core;
use crate::core::format::{compute_contributors, humanize_backend_error};
use crate::core::graph::{build_commit_graph, GraphNode};
use crate::core::models::{
    AppUpdateInfo, AppView, BranchInfo, CommitInfo, ContributorStats, DifferSettings,
    GitRemoteInfo, GitSettings, HistoryStats, InstalledEditor, RepoInfo, SyncStatus, WorktreeFile,
};
use crate::core::query::{has_search_query, parse_search_query};
use crate::state::composer::ComposerState;
use crate::state::settings::UiPreferences;
use crate::ui::theme::{Theme, ThemeMode};

pub const PAGE_SIZE: usize = 500;
pub const MAX_COMMITS: usize = 10_000;
pub const POLL_SECS: u64 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Error,
}

#[derive(Clone, Debug)]
pub struct ToastItem {
    pub id: u64,
    pub kind: ToastKind,
    pub message: SharedString,
}

#[derive(Clone, Copy, Debug)]
pub struct RefreshScopes {
    pub commits: bool,
    pub branches: bool,
    pub worktree: bool,
    pub sync: bool,
    pub remotes: bool,
}

impl RefreshScopes {
    pub const ALL: Self = Self {
        commits: true,
        branches: true,
        worktree: true,
        sync: true,
        remotes: true,
    };
}

pub struct AppStore {
    pub backend: Arc<Mutex<core::AppState>>,
    pub prefs: UiPreferences,
    pub theme: Theme,
    pub app_version: String,

    // Active repository state (Arc-wrapped for O(1) zero-copy render snapshots)
    pub repo: Option<RepoInfo>,
    pub active_view: AppView,
    pub branches: Vec<BranchInfo>,
    pub commits: Arc<Vec<CommitInfo>>,
    pub commit_graph: Arc<HashMap<String, GraphNode>>,
    pub commit_refs: Arc<HashMap<String, Vec<BranchInfo>>>,
    pub contributors: Arc<Vec<ContributorStats>>,
    pub worktree: Vec<WorktreeFile>,
    pub worktree_rev: u64,
    pub remotes: Vec<GitRemoteInfo>,
    pub sync_status: Option<SyncStatus>,
    pub history_stats: Option<HistoryStats>,

    // Selection & filtering
    pub selected_commit_id: Option<String>,
    pub selected_branch_filter: Option<String>,
    pub selected_remote: Option<String>,
    pub search_query: String,
    pub commit_limit: usize,
    pub worktree_preview_path: Option<String>,

    // Environment & settings
    pub editors: Vec<InstalledEditor>,
    pub git_settings: Option<GitSettings>,
    pub smtp_enabled: bool,
    pub update_info: Option<AppUpdateInfo>,

    // Per-repo commit composer
    pub composers: HashMap<String, ComposerState>,

    // Busy states
    pub open_repo_busy: bool,
    pub commits_loading: bool,
    pub push_busy: bool,
    pub fetch_busy: bool,
    pub commit_busy: bool,
    pub ai_busy: bool,
    pub smtp_busy: bool,

    // Internal coordination
    pub repo_epoch: u64,
    pub last_fingerprint: String,
    pub pending_init_path: Option<String>,

    // Toast notifications
    pub toasts: Vec<ToastItem>,
    next_toast_id: u64,
}

impl AppStore {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let prefs = UiPreferences::load();
        let theme = Theme::from_mode(prefs.theme_mode);
        let mut store = Self {
            backend: Arc::new(Mutex::new(core::AppState::default())),
            prefs,
            theme,
            app_version: core::get_app_version(),
            repo: None,
            active_view: AppView::History,
            branches: Vec::new(),
            commits: Arc::new(Vec::new()),
            commit_graph: Arc::new(HashMap::new()),
            commit_refs: Arc::new(HashMap::new()),
            contributors: Arc::new(Vec::new()),
            worktree: Vec::new(),
            worktree_rev: 0,
            remotes: Vec::new(),
            sync_status: None,
            history_stats: None,
            selected_commit_id: None,
            selected_branch_filter: None,
            selected_remote: None,
            search_query: String::new(),
            commit_limit: PAGE_SIZE,
            worktree_preview_path: None,
            editors: Vec::new(),
            git_settings: None,
            smtp_enabled: false,
            update_info: None,
            composers: HashMap::new(),
            open_repo_busy: false,
            commits_loading: false,
            push_busy: false,
            fetch_busy: false,
            commit_busy: false,
            ai_busy: false,
            smtp_busy: false,
            repo_epoch: 0,
            last_fingerprint: String::new(),
            pending_init_path: None,
            toasts: Vec::new(),
            next_toast_id: 1,
        };
        store.load_startup_metadata(cx);
        store.start_fingerprint_poller(cx);
        store
    }

    pub fn push_toast(
        &mut self,
        kind: ToastKind,
        message: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) {
        let id = self.next_toast_id;
        self.next_toast_id += 1;
        self.toasts.push(ToastItem {
            id,
            kind,
            message: message.into(),
        });
        if self.toasts.len() > 4 {
            self.toasts.remove(0);
        }
        cx.notify();

        let timer = cx.background_executor().timer(Duration::from_secs(4));
        cx.spawn(async move |this, cx| {
            timer.await;
            let _ = this.update(cx, |store, cx| {
                let before = store.toasts.len();
                store.toasts.retain(|t| t.id != id);
                if store.toasts.len() != before {
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub fn persist_prefs(&self, cx: &mut Context<Self>) {
        let snapshot = self.prefs.snapshot_for_save();
        cx.background_executor()
            .spawn(async move {
                let _ = core::save_ui_state(snapshot);
            })
            .detach();
    }

    pub fn set_theme_mode(&mut self, mode: ThemeMode, cx: &mut Context<Self>) {
        if self.prefs.theme_mode == mode {
            return;
        }
        self.prefs.set_theme_mode(mode);
        self.theme = Theme::from_mode(mode);
        self.persist_prefs(cx);
        cx.notify();
    }

    pub fn update_settings(&mut self, next: DifferSettings, cx: &mut Context<Self>) {
        self.prefs.set_settings(next);
        self.persist_prefs(cx);
        cx.notify();
    }

    pub fn current_composer_mut(&mut self) -> Option<&mut ComposerState> {
        let path = self.repo.as_ref()?.path.clone();
        Some(
            self.composers
                .entry(path.clone())
                .or_insert_with(|| ComposerState::load_for_repo(&self.prefs, &path)),
        )
    }

    pub fn current_composer(&self) -> Option<&ComposerState> {
        let path = self.repo.as_ref()?.path.as_str();
        self.composers.get(path)
    }

    pub fn save_current_draft(&mut self, cx: &mut Context<Self>) {
        if let Some(path) = self.repo.as_ref().map(|r| r.path.clone()) {
            if let Some(composer) = self.composers.get(&path).cloned() {
                composer.save_draft(&mut self.prefs, &path);
                self.persist_prefs(cx);
            }
        }
    }

    pub fn effective_remote(&self) -> Option<String> {
        self.selected_remote
            .clone()
            .or_else(|| self.sync_status.as_ref().and_then(|s| s.remote.clone()))
    }

    pub fn conflict_count(&self) -> usize {
        self.worktree.iter().filter(|f| f.conflicted).count()
    }

    pub fn selected_commit(&self) -> Option<&CommitInfo> {
        let id = self.selected_commit_id.as_deref()?;
        self.commits.iter().find(|c| c.id == id)
    }

    fn load_startup_metadata(&mut self, cx: &mut Context<Self>) {
        let backend = self.backend.clone();
        let bg = cx.background_executor().spawn(async move {
            let editors = core::detect_installed_editors();
            let git_settings = core::get_git_settings(&backend).ok();
            let smtp_enabled = core::get_smtp_settings()
                .map(|s| s.enabled)
                .unwrap_or(false);
            (editors, git_settings, smtp_enabled)
        });
        cx.spawn(async move |this, cx| {
            let (editors, git_settings, smtp_enabled) = bg.await;
            let _ = this.update(cx, |store, cx| {
                store.editors = editors;
                store.git_settings = git_settings;
                store.smtp_enabled = smtp_enabled;
                cx.notify();
            });
        })
        .detach();
    }

    pub fn reload_git_settings(&mut self, cx: &mut Context<Self>) {
        let backend = self.backend.clone();
        let bg = cx
            .background_executor()
            .spawn(async move { core::get_git_settings(&backend).ok() });
        cx.spawn(async move |this, cx| {
            let gs = bg.await;
            let _ = this.update(cx, |store, cx| {
                store.git_settings = gs;
                cx.notify();
            });
        })
        .detach();
    }

    fn start_fingerprint_poller(&mut self, cx: &mut Context<Self>) {
        let backend = self.backend.clone();
        cx.spawn(async move |this, cx| loop {
            cx.background_executor()
                .timer(Duration::from_secs(POLL_SECS))
                .await;
            let has_repo = this
                .read_with(cx, |store, _| store.repo.is_some())
                .unwrap_or(false);
            if !has_repo {
                continue;
            }
            let b = backend.clone();
            let fp = cx
                .background_executor()
                .spawn(async move { core::get_repo_fingerprint(&b).ok() })
                .await;
            if let Some(fp) = fp {
                let _ = this.update(cx, |store, cx| {
                    if store.last_fingerprint.is_empty() {
                        store.last_fingerprint = fp;
                        return;
                    }
                    if fp != store.last_fingerprint {
                        let (prev_refs, prev_status) = split_fingerprint(&store.last_fingerprint);
                        let (next_refs, next_status) = split_fingerprint(&fp);
                        let refs_changed = prev_refs != next_refs;
                        let status_changed = prev_status != next_status;
                        store.last_fingerprint = fp;
                        store.refresh_repo_data(
                            RefreshScopes {
                                commits: refs_changed,
                                branches: refs_changed,
                                worktree: status_changed || refs_changed,
                                sync: refs_changed,
                                remotes: refs_changed,
                            },
                            cx,
                        );
                    }
                });
            }
        })
        .detach();
    }

    pub fn close_repo(&mut self, cx: &mut Context<Self>) {
        self.repo_epoch += 1;
        if let Ok(mut guard) = self.backend.lock() {
            guard.repo_path = None;
        }
        self.repo = None;
        self.active_view = AppView::History;
        self.branches.clear();
        self.commits = Arc::new(Vec::new());
        self.commit_graph = Arc::new(HashMap::new());
        self.commit_refs = Arc::new(HashMap::new());
        self.contributors = Arc::new(Vec::new());
        self.worktree.clear();
        self.remotes.clear();
        self.sync_status = None;
        self.history_stats = None;
        self.selected_commit_id = None;
        self.selected_branch_filter = None;
        self.selected_remote = None;
        self.search_query.clear();
        self.worktree_preview_path = None;
        self.last_fingerprint.clear();
        cx.notify();
    }

    pub fn open_repo_at_path(
        &mut self,
        path: String,
        init_if_needed: bool,
        cx: &mut Context<Self>,
    ) {
        self.open_repo_busy = true;
        cx.notify();

        let backend = self.backend.clone();
        let path_clone = path.clone();
        let bg = cx.background_executor().spawn(async move {
            if !init_if_needed {
                let is_git = core::is_git_repository(path_clone.clone())?;
                if !is_git {
                    return Ok(None);
                }
            }
            let info = if init_if_needed {
                core::init_repository(path_clone, &backend)?
            } else {
                core::open_repo(path_clone, &backend)?
            };
            let fp = core::get_repo_fingerprint(&backend).unwrap_or_default();
            Ok::<_, String>(Some((info, fp)))
        });

        cx.spawn(async move |this, cx| {
            let res = bg.await;
            let _ = this.update(cx, |store, cx| {
                store.open_repo_busy = false;
                match res {
                    Ok(None) => {
                        store.pending_init_path = Some(path);
                        cx.notify();
                    }
                    Ok(Some((info, fp))) => {
                        store.repo_epoch += 1;
                        let saved_remote = store.prefs.repo_remote(&info.path);
                        store.prefs.add_recent_repo(&info.path, &info.name);
                        store.persist_prefs(cx);

                        let repo_path = info.path.clone();
                        store.composers.entry(repo_path.clone()).or_insert_with(|| {
                            ComposerState::load_for_repo(&store.prefs, &repo_path)
                        });

                        store.repo = Some(info);
                        store.active_view = AppView::History;
                        store.selected_branch_filter = None;
                        store.selected_remote = saved_remote;
                        store.search_query.clear();
                        store.selected_commit_id = None;
                        store.worktree_preview_path = None;
                        store.commit_limit = PAGE_SIZE;
                        store.last_fingerprint = fp;
                        store.reload_git_settings(cx);
                        store.refresh_repo_data(RefreshScopes::ALL, cx);
                        cx.notify();
                    }
                    Err(err) => {
                        store.push_toast(ToastKind::Error, humanize_backend_error(&err), cx);
                    }
                }
            });
        })
        .detach();
    }

    pub fn refresh_repo_data(&mut self, scopes: RefreshScopes, cx: &mut Context<Self>) {
        if self.repo.is_none() {
            return;
        }
        let epoch = self.repo_epoch;
        let backend = self.backend.clone();
        let branch_filter = self.selected_branch_filter.clone();
        let remote_filter = self.selected_remote.clone();
        let query = self.search_query.clone();
        let limit = self.commit_limit;

        if scopes.commits {
            self.commits_loading = true;
            cx.notify();
        }

        let bg = cx.background_executor().spawn(async move {
            let commits_res = if scopes.commits {
                let parsed = parse_search_query(&query);
                let res = if has_search_query(&parsed) {
                    core::search_commits(&backend, parsed, branch_filter.clone(), Some(limit))
                } else {
                    core::get_commits(Some(limit), branch_filter.clone(), &backend)
                };
                Some(res)
            } else {
                None
            };

            let branches_res = if scopes.branches {
                Some(core::get_branches(&backend))
            } else {
                None
            };

            let worktree_res = if scopes.worktree {
                Some(core::get_worktree_status(&backend))
            } else {
                None
            };

            let sync_res = if scopes.sync {
                Some(core::get_sync_status(&backend, remote_filter))
            } else {
                None
            };

            let remotes_res = if scopes.remotes {
                Some(core::get_git_remotes(&backend))
            } else {
                None
            };

            let stats_res = if scopes.commits {
                core::get_history_stats(&backend).ok()
            } else {
                None
            };

            let head_id = branches_res
                .as_ref()
                .and_then(|r| r.as_ref().ok())
                .and_then(|bs| bs.iter().find(|b| b.is_head).map(|b| b.commit_id.clone()));

            let graph = commits_res
                .as_ref()
                .and_then(|r| r.as_ref().ok())
                .map(|cs| build_commit_graph(cs, head_id.as_deref()));

            (
                commits_res,
                branches_res,
                worktree_res,
                sync_res,
                remotes_res,
                stats_res,
                graph,
            )
        });

        cx.spawn(async move |this, cx| {
            let (commits_res, branches_res, worktree_res, sync_res, remotes_res, stats_res, graph) =
                bg.await;
            let _ = this.update(cx, |store, cx| {
                if store.repo_epoch != epoch {
                    return;
                }
                if let Some(res) = commits_res {
                    store.commits_loading = false;
                    match res {
                        Ok(list) => {
                            let still_exists = store
                                .selected_commit_id
                                .as_deref()
                                .is_some_and(|id| list.iter().any(|c| c.id == id));
                            if !still_exists {
                                store.selected_commit_id = list.first().map(|c| c.id.clone());
                            }
                            let fallback_contribs = compute_contributors(&list);
                            store.commits = Arc::new(list);
                            if store.history_stats.is_none() {
                                store.contributors = Arc::new(fallback_contribs);
                            }
                            if let Some(g) = graph {
                                store.commit_graph = Arc::new(g);
                            }
                        }
                        Err(e) => {
                            store.push_toast(ToastKind::Error, humanize_backend_error(&e), cx)
                        }
                    }
                }
                if let Some(Ok(branches)) = branches_res {
                    if let Some(head) = branches.iter().find(|b| b.is_head) {
                        if let Some(repo) = store.repo.as_mut() {
                            repo.current_branch = head.name.clone();
                        }
                    }
                    let mut rmap: HashMap<String, Vec<BranchInfo>> = HashMap::new();
                    for b in &branches {
                        rmap.entry(b.commit_id.clone()).or_default().push(b.clone());
                    }
                    store.commit_refs = Arc::new(rmap);
                    store.branches = branches;
                    let head_id = store
                        .branches
                        .iter()
                        .find(|b| b.is_head)
                        .map(|b| b.commit_id.as_str());
                    store.commit_graph = Arc::new(build_commit_graph(&store.commits, head_id));
                }
                if let Some(Ok(wt)) = worktree_res {
                    store.worktree = wt;
                    store.worktree_rev += 1;
                }
                if let Some(Ok(sync)) = sync_res {
                    store.sync_status = Some(sync);
                }
                if let Some(Ok(remotes)) = remotes_res {
                    if let Some(repo) = store.repo.as_mut() {
                        if let Some(gh) = remotes.iter().find(|r| r.is_github) {
                            repo.github_owner = gh.github_owner.clone();
                            repo.github_repo = gh.github_repo.clone();
                        }
                    }
                    store.remotes = remotes;
                }
                if let Some(stats) = stats_res {
                    store.contributors = Arc::new(stats.contributors.clone());
                    store.history_stats = Some(stats);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn push_active_remote(&mut self, cx: &mut Context<Self>) {
        if self.push_busy || self.repo.is_none() {
            return;
        }
        self.push_busy = true;
        cx.notify();

        let backend = self.backend.clone();
        let target = self.selected_remote.clone();
        let bg = cx
            .background_executor()
            .spawn(async move { core::push_origin(&backend, target) });

        cx.spawn(async move |this, cx| {
            let res = bg.await;
            let _ = this.update(cx, |store, cx| {
                store.push_busy = false;
                match res {
                    Ok(_) => {
                        store.push_toast(
                            ToastKind::Success,
                            "Değişiklikler uzak depoya gönderildi.",
                            cx,
                        );
                        store.refresh_repo_data(RefreshScopes::ALL, cx);
                    }
                    Err(e) => store.push_toast(ToastKind::Error, humanize_backend_error(&e), cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn fetch_active_remote(&mut self, remote_name: Option<String>, cx: &mut Context<Self>) {
        if self.fetch_busy || self.repo.is_none() {
            return;
        }
        let target = remote_name
            .or_else(|| self.effective_remote())
            .unwrap_or_else(|| "origin".to_string());
        self.fetch_busy = true;
        cx.notify();

        let backend = self.backend.clone();
        let target_clone = target.clone();
        let bg = cx
            .background_executor()
            .spawn(async move { core::fetch_remote(&backend, target_clone) });

        cx.spawn(async move |this, cx| {
            let res = bg.await;
            let _ = this.update(cx, |store, cx| {
                store.fetch_busy = false;
                match res {
                    Ok(_) => {
                        store.push_toast(
                            ToastKind::Success,
                            format!("'{}' uzak deposundan güncel veriler alındı.", target),
                            cx,
                        );
                        store.refresh_repo_data(RefreshScopes::ALL, cx);
                    }
                    Err(e) => store.push_toast(ToastKind::Error, humanize_backend_error(&e), cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn checkout_branch(&mut self, name: String, is_remote: bool, cx: &mut Context<Self>) {
        let backend = self.backend.clone();
        let name_clone = name.clone();
        let bg = cx
            .background_executor()
            .spawn(async move { core::checkout_branch(&backend, name_clone, is_remote) });

        cx.spawn(async move |this, cx| {
            let res = bg.await;
            let _ = this.update(cx, |store, cx| match res {
                Ok(_) => {
                    store.push_toast(
                        ToastKind::Success,
                        format!("'{}' dalına geçildi.", name),
                        cx,
                    );
                    store.refresh_repo_data(RefreshScopes::ALL, cx);
                }
                Err(e) => store.push_toast(ToastKind::Error, humanize_backend_error(&e), cx),
            });
        })
        .detach();
    }

    pub fn select_next_commit(&mut self, delta: isize, cx: &mut Context<Self>) {
        if self.commits.is_empty() {
            return;
        }
        let current_idx = self
            .selected_commit_id
            .as_deref()
            .and_then(|id| self.commits.iter().position(|c| c.id == id))
            .unwrap_or(0) as isize;
        let next_idx = (current_idx + delta).clamp(0, (self.commits.len() - 1) as isize) as usize;
        self.worktree_preview_path = None;
        self.selected_commit_id = Some(self.commits[next_idx].id.clone());
        cx.notify();
    }
}

fn split_fingerprint(fp: &str) -> (&str, &str) {
    match fp.find("status:") {
        Some(idx) => (&fp[..idx], &fp[idx..]),
        None => (fp, ""),
    }
}
