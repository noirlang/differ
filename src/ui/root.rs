//! Root GPUI view (`DifferApp`) orchestrating layout, keyboard shortcuts, background tasks,
//! modals, GitHub panels, diff loading, and toast notifications.

use std::collections::HashSet;
use std::sync::Arc;

use gpui::{
    div, prelude::*, px, AnyElement, Context, Entity, FocusHandle, Focusable, IntoElement,
    KeyDownEvent, PathPromptOptions, Render, Window,
};

use crate::core;
use crate::core::diff_engine::{build_flat_diff_rows, compute_diff_stats, DiffStats, FlatDiffRow};
use crate::core::format::{humanize_backend_error, parse_co_author_line};
use crate::core::models::{
    AiProvider, AppView, CommitInfo, DiffFile, DiffViewMode, FileTreeEntry, GhAuthStatus,
    GithubAction, GithubIssue, GithubPr, GithubPrCommit, LmStudioInfo, MergeMethod, SmtpSettings,
    SystemInfo,
};
use crate::core::secrets::SecretStatus;
use crate::state::app_store::{AppStore, RefreshScopes, ToastKind};
use crate::state::composer::with_co_authors;
use crate::ui::components::text_input::{TextInput, TextInputEvent};
use crate::ui::theme::ThemeMode;
use crate::ui::views::{
    detail_pane::render_detail_pane,
    github_panels::render_github_panels,
    history_pane::render_history_pane,
    modals::render_active_modal,
    sidebar_pane::render_sidebar_pane,
    top_toolbar::{render_toolbar_popover, render_top_toolbar},
    welcome_view::render_welcome_view,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolbarPopover {
    Branches,
    Remotes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DetailTab {
    Diff,
    Files,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsTab {
    General,
    Ai,
    Smtp,
    Update,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActiveModal {
    BranchCreate,
    BranchRename(String),
    DeleteBranchConfirm { name: String, force: bool },
    InitRepoConfirm(String),
    Merge,
    Conflict,
    Contributors,
    CreatePr,
    Shortcuts,
    CommandPalette,
    Settings,
}

pub struct DifferApp {
    pub store: Entity<AppStore>,
    pub focus_handle: FocusHandle,

    // Inputs
    pub search_input: Entity<TextInput>,
    pub commit_message_input: Entity<TextInput>,
    pub co_author_input: Entity<TextInput>,
    pub diff_filter_input: Entity<TextInput>,
    pub remote_name_input: Entity<TextInput>,
    pub remote_url_input: Entity<TextInput>,
    pub modal_input_primary: Entity<TextInput>,
    pub modal_input_secondary: Entity<TextInput>,

    // Settings inputs
    pub git_name_input: Entity<TextInput>,
    pub git_email_input: Entity<TextInput>,
    pub git_signing_key_input: Entity<TextInput>,
    pub git_gpg_sign_enabled: bool,
    pub ai_model_input: Entity<TextInput>,
    pub gemini_key_input: Entity<TextInput>,
    pub smtp_host_input: Entity<TextInput>,
    pub smtp_port_input: Entity<TextInput>,
    pub smtp_user_input: Entity<TextInput>,
    pub smtp_pass_input: Entity<TextInput>,
    pub smtp_from_input: Entity<TextInput>,
    pub smtp_to_input: Entity<TextInput>,
    pub smtp_enabled_draft: bool,
    pub smtp_tls_draft: bool,

    // Overlays
    pub toolbar_popover: Option<ToolbarPopover>,
    pub active_modal: Option<ActiveModal>,
    pub settings_tab: SettingsTab,

    // Detail pane state (precomputed off-thread for 120fps uniform_list)
    pub detail_tab: DetailTab,
    pub detail_diff_files: Arc<Vec<DiffFile>>,
    pub detail_flat_rows: Arc<Vec<FlatDiffRow>>,
    pub detail_diff_stats: DiffStats,
    pub detail_diff_loading: bool,
    pub detail_diff_error: Option<String>,
    pub collapsed_diff_files: HashSet<String>,
    pub detail_file_tree: Vec<FileTreeEntry>,
    pub detail_tree_loading: bool,
    pub detail_selected_file_path: Option<String>,
    pub detail_selected_file_content: String,
    pub expanded_tree_dirs: HashSet<String>,
    last_loaded_diff_key: Option<String>,
    diff_rebuild_seq: u64,

    // Unmerged / cherry-pick state
    pub unmerged_expanded: bool,
    pub unmerged_target_branch: Option<String>,
    pub unmerged_commits: Vec<CommitInfo>,

    // Branch / Merge / Conflict / PR modal states
    pub branch_create_checkout: bool,
    pub merge_source_branch: Option<String>,
    pub conflict_files: Vec<String>,
    pub conflict_selected_file: Option<String>,
    pub conflict_diff: Option<DiffFile>,
    pub pr_base_branch: String,
    pub pr_head_branch: String,
    pub pr_is_draft: bool,

    // GitHub panel states
    pub gh_auth: Option<GhAuthStatus>,
    pub gh_loading: bool,
    pub gh_issue_filter: &'static str,
    pub gh_issues: Vec<GithubIssue>,
    pub gh_selected_issue: Option<GithubIssue>,
    pub gh_pr_filter: &'static str,
    pub gh_prs: Vec<GithubPr>,
    pub gh_selected_pr: Option<GithubPr>,
    pub gh_pr_commits: Vec<GithubPrCommit>,
    pub gh_pr_diff_files: Arc<Vec<DiffFile>>,
    pub gh_pr_detail_loading: bool,
    pub gh_actions: Vec<GithubAction>,
    pub gh_selected_action: Option<GithubAction>,
    pub gh_action_log: String,
    pub gh_log_loading: bool,
    last_gh_view: Option<AppView>,

    // AI / Secrets / Update states
    pub ai_system_info: Option<SystemInfo>,
    pub ai_lm_studio_info: Option<LmStudioInfo>,
    pub ai_gemini_models: Vec<String>,
    pub ai_gemini_models_loading: bool,
    pub ai_gemini_error: Option<String>,
    pub secret_status: Option<SecretStatus>,
    pub update_checking: bool,
    pub update_installing: bool,
    pub update_installed_version: Option<String>,
}

impl Focusable for DifferApp {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl DifferApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let store = cx.new(AppStore::new);
        if let Ok(theme_env) = std::env::var("DIFFER_THEME") {
            let mode = match theme_env.to_ascii_lowercase().as_str() {
                "dark" => Some(ThemeMode::Dark),
                "light" => Some(ThemeMode::Light),
                _ => None,
            };
            if let Some(mode) = mode {
                store.update(cx, |s, _| {
                    s.prefs.theme_mode = mode;
                    s.theme = crate::ui::theme::Theme::from_mode(mode);
                });
            }
        }
        if let Some(arg_path) = std::env::args().nth(1) {
            let candidate = std::path::PathBuf::from(&arg_path);
            let resolved = candidate
                .canonicalize()
                .unwrap_or(candidate)
                .to_string_lossy()
                .to_string();
            store.update(cx, |s, cx| {
                s.open_repo_at_path(resolved, false, cx);
            });
        }
        let scale = store.read(cx).prefs.settings.ui_scale;
        window.set_rem_size(px(16.0 * scale));

        cx.observe(&store, |this, store, cx| {
            let pending_init = store.update(cx, |s, _| s.pending_init_path.take());
            if let Some(p) = pending_init {
                this.active_modal = Some(ActiveModal::InitRepoConfirm(p));
            }
            this.sync_detail_diff_if_needed(cx);
            this.sync_github_view_if_needed(cx);
            cx.notify();
        })
        .detach();

        let search_input =
            cx.new(|cx| TextInput::new("Commit ara (author:, path:, hash:)", false, cx));
        cx.subscribe(&search_input, |this, _input, event, cx| {
            let (TextInputEvent::Submitted(q) | TextInputEvent::Changed(q)) = event;
            this.store.update(cx, |s, cx| {
                if s.search_query != *q {
                    s.search_query = q.clone();
                    s.refresh_repo_data(
                        RefreshScopes {
                            commits: true,
                            branches: false,
                            worktree: false,
                            sync: false,
                            remotes: false,
                        },
                        cx,
                    );
                }
            });
        })
        .detach();

        let commit_message_input = cx.new(|cx| TextInput::new("Commit mesajı...", true, cx));
        cx.subscribe(&commit_message_input, |this, _input, event, cx| {
            if let TextInputEvent::Changed(msg) = event {
                this.store.update(cx, |s, cx| {
                    if let Some(c) = s.current_composer_mut() {
                        c.message = msg.clone();
                    }
                    s.save_current_draft(cx);
                });
            }
        })
        .detach();

        let co_author_input =
            cx.new(|cx| TextInput::new("Co-author: Ad <email@ornek.com>", false, cx));
        let diff_filter_input = cx.new(|cx| TextInput::new("Dosya filtrele...", false, cx));
        cx.subscribe(&diff_filter_input, |this, _in, _ev, cx| {
            this.rebuild_detail_flat_rows(cx);
        })
        .detach();

        let remote_name_input = cx.new(|cx| {
            let mut i = TextInput::new("Remote adı (örn. origin)", false, cx);
            i.value = "origin".to_string();
            i.cursor = i.value.len();
            i
        });
        let remote_url_input =
            cx.new(|cx| TextInput::new("https://github.com/kullanici/depo.git", false, cx));
        let modal_input_primary = cx.new(|cx| TextInput::new("", false, cx));
        cx.subscribe(&modal_input_primary, |_this, _in, _ev, cx| cx.notify())
            .detach();
        let modal_input_secondary = cx.new(|cx| TextInput::new("Açıklama...", true, cx));

        let git_name_input = cx.new(|cx| TextInput::new("Git kullanıcı adı", false, cx));
        let git_email_input = cx.new(|cx| TextInput::new("Git e-posta", false, cx));
        let git_signing_key_input =
            cx.new(|cx| TextInput::new("GPG imza anahtarı (opsiyonel)", false, cx));
        let ai_model_input = cx.new(|cx| TextInput::new("Model adı", false, cx));
        let gemini_key_input = cx.new(|cx| TextInput::new("AIza...", false, cx).masked());

        let smtp_host_input =
            cx.new(|cx| TextInput::new("SMTP sunucu (smtp.ornek.com)", false, cx));
        let smtp_port_input = cx.new(|cx| TextInput::new("Port (587)", false, cx));
        let smtp_user_input = cx.new(|cx| TextInput::new("Kullanıcı adı", false, cx));
        let smtp_pass_input = cx.new(|cx| TextInput::new("Şifre", false, cx).masked());
        let smtp_from_input = cx.new(|cx| TextInput::new("Gönderen e-posta", false, cx));
        let smtp_to_input = cx.new(|cx| TextInput::new("Alıcı e-posta", false, cx));

        Self {
            store,
            focus_handle: cx.focus_handle(),
            search_input,
            commit_message_input,
            co_author_input,
            diff_filter_input,
            remote_name_input,
            remote_url_input,
            modal_input_primary,
            modal_input_secondary,
            git_name_input,
            git_email_input,
            git_signing_key_input,
            git_gpg_sign_enabled: false,
            ai_model_input,
            gemini_key_input,
            smtp_host_input,
            smtp_port_input,
            smtp_user_input,
            smtp_pass_input,
            smtp_from_input,
            smtp_to_input,
            smtp_enabled_draft: false,
            smtp_tls_draft: true,
            toolbar_popover: None,
            active_modal: None,
            settings_tab: SettingsTab::General,
            detail_tab: DetailTab::Diff,
            detail_diff_files: Arc::new(Vec::new()),
            detail_flat_rows: Arc::new(Vec::new()),
            detail_diff_stats: DiffStats::default(),
            detail_diff_loading: false,
            detail_diff_error: None,
            collapsed_diff_files: HashSet::new(),
            detail_file_tree: Vec::new(),
            detail_tree_loading: false,
            detail_selected_file_path: None,
            detail_selected_file_content: String::new(),
            expanded_tree_dirs: HashSet::new(),
            last_loaded_diff_key: None,
            diff_rebuild_seq: 0,
            unmerged_expanded: false,
            unmerged_target_branch: None,
            unmerged_commits: Vec::new(),
            branch_create_checkout: true,
            merge_source_branch: None,
            conflict_files: Vec::new(),
            conflict_selected_file: None,
            conflict_diff: None,
            pr_base_branch: "main".to_string(),
            pr_head_branch: String::new(),
            pr_is_draft: false,
            gh_auth: None,
            gh_loading: false,
            gh_issue_filter: "open",
            gh_issues: Vec::new(),
            gh_selected_issue: None,
            gh_pr_filter: "open",
            gh_prs: Vec::new(),
            gh_selected_pr: None,
            gh_pr_commits: Vec::new(),
            gh_pr_diff_files: Arc::new(Vec::new()),
            gh_pr_detail_loading: false,
            gh_actions: Vec::new(),
            gh_selected_action: None,
            gh_action_log: String::new(),
            gh_log_loading: false,
            last_gh_view: None,
            ai_system_info: None,
            ai_lm_studio_info: None,
            ai_gemini_models: Vec::new(),
            ai_gemini_models_loading: false,
            ai_gemini_error: None,
            secret_status: None,
            update_checking: false,
            update_installing: false,
            update_installed_version: None,
        }
    }

    pub fn pick_repo_dialog(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Git Deposu Aç".into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await {
                if let Some(first) = paths.into_iter().next() {
                    let path_str = first.to_string_lossy().to_string();
                    let _ = this.update(cx, |app, cx| {
                        app.store.update(cx, |s, cx| {
                            s.open_repo_at_path(path_str, false, cx);
                        });
                    });
                }
            }
        })
        .detach();
    }

    pub fn open_modal(&mut self, modal: ActiveModal, cx: &mut Context<Self>) {
        self.toolbar_popover = None;
        match &modal {
            ActiveModal::BranchCreate => {
                self.modal_input_primary.update(cx, |i, cx| {
                    i.placeholder = "feature/yeni-ozellik".into();
                    i.set_value("", cx);
                });
                self.branch_create_checkout = true;
            }
            ActiveModal::BranchRename(old) => {
                let old_str = old.clone();
                self.modal_input_primary.update(cx, |i, cx| {
                    i.placeholder = "Yeni dal adı".into();
                    i.set_value(old_str, cx);
                });
            }
            ActiveModal::CommandPalette => {
                self.modal_input_primary.update(cx, |i, cx| {
                    i.placeholder = "Komut ara...".into();
                    i.set_value("", cx);
                });
            }
            ActiveModal::Conflict => {
                self.load_conflicts(cx);
            }
            ActiveModal::CreatePr => {
                self.modal_input_primary.update(cx, |i, cx| {
                    i.placeholder = "PR Başlığı".into();
                    i.set_value("", cx);
                });
                self.modal_input_secondary.update(cx, |i, cx| {
                    i.placeholder = "PR Açıklaması (Markdown)...".into();
                    i.set_value("", cx);
                });
                self.pr_is_draft = false;
                self.load_pr_create_context(cx);
            }
            _ => {}
        }
        self.active_modal = Some(modal);
        cx.notify();
    }

    pub fn close_modal(&mut self, cx: &mut Context<Self>) {
        self.active_modal = None;
        cx.notify();
    }

    pub fn open_settings(&mut self, cx: &mut Context<Self>) {
        self.settings_tab = SettingsTab::General;
        self.sync_settings_inputs(cx);
        self.active_modal = Some(ActiveModal::Settings);
        cx.notify();
    }

    fn sync_settings_inputs(&mut self, cx: &mut Context<Self>) {
        let gs = self.store.read(cx).git_settings.clone();
        if let Some(g) = gs {
            self.git_name_input
                .update(cx, |i, cx| i.set_value(g.current_name, cx));
            self.git_email_input
                .update(cx, |i, cx| i.set_value(g.current_email, cx));
            self.git_signing_key_input
                .update(cx, |i, cx| i.set_value(g.current_signing_key, cx));
            self.git_gpg_sign_enabled = g.gpg_sign_enabled;
        }
        self.sync_ai_model_input(cx);

        let bg = cx.background_executor().spawn(async move {
            (
                core::get_smtp_settings().ok(),
                core::get_secret_status().ok(),
            )
        });
        cx.spawn(async move |this, cx| {
            let (smtp, secrets) = bg.await;
            let _ = this.update(cx, |app, cx| {
                app.secret_status = secrets;
                if let Some(s) = smtp {
                    app.smtp_enabled_draft = s.enabled;
                    app.smtp_tls_draft = s.use_tls;
                    app.smtp_host_input
                        .update(cx, |i, cx| i.set_value(s.host, cx));
                    app.smtp_port_input
                        .update(cx, |i, cx| i.set_value(s.port.to_string(), cx));
                    app.smtp_user_input
                        .update(cx, |i, cx| i.set_value(s.username, cx));
                    app.smtp_pass_input.update(cx, |i, cx| i.set_value("", cx));
                    app.smtp_from_input
                        .update(cx, |i, cx| i.set_value(s.from_email, cx));
                    app.smtp_to_input
                        .update(cx, |i, cx| i.set_value(s.to_email, cx));
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn sync_ai_model_input(&mut self, cx: &mut Context<Self>) {
        let s = self.store.read(cx).prefs.settings.clone();
        let val = match s.ai_provider {
            AiProvider::Ollama => s.ai_model,
            AiProvider::Lmstudio => s.lm_studio_model,
            AiProvider::Gemini => s.gemini_model,
        };
        self.ai_model_input.update(cx, |i, cx| i.set_value(val, cx));
    }

    pub fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        self.store.update(cx, |s, cx| {
            let mut next = s.prefs.settings.clone();
            next.sidebar_open = !next.sidebar_open;
            s.update_settings(next, cx);
        });
    }

    pub fn toggle_detail(&mut self, cx: &mut Context<Self>) {
        self.store.update(cx, |s, cx| {
            let mut next = s.prefs.settings.clone();
            next.detail_open = !next.detail_open;
            s.update_settings(next, cx);
        });
    }

    pub fn toggle_diff_view_mode(&mut self, cx: &mut Context<Self>) {
        self.store.update(cx, |s, cx| {
            let mut next = s.prefs.settings.clone();
            next.diff_view_mode = match next.diff_view_mode {
                DiffViewMode::Unified => DiffViewMode::Split,
                DiffViewMode::Split => DiffViewMode::Unified,
            };
            s.update_settings(next, cx);
        });
        self.rebuild_detail_flat_rows(cx);
    }

    pub fn toggle_diff_file_collapsed(&mut self, path: String, cx: &mut Context<Self>) {
        if !self.collapsed_diff_files.remove(&path) {
            self.collapsed_diff_files.insert(path);
        }
        self.rebuild_detail_flat_rows(cx);
    }

    pub fn rebuild_detail_flat_rows(&mut self, cx: &mut Context<Self>) {
        self.diff_rebuild_seq += 1;
        let seq = self.diff_rebuild_seq;
        let files = self.detail_diff_files.clone();
        let store = self.store.read(cx);
        let mode = store.prefs.settings.diff_view_mode;
        let dark = store.theme.mode == ThemeMode::Dark;
        let collapsed = self.collapsed_diff_files.clone();
        let filter = self
            .diff_filter_input
            .read(cx)
            .text()
            .trim()
            .to_ascii_lowercase();

        let bg = cx
            .background_executor()
            .spawn(async move { build_flat_diff_rows(&files, mode, dark, &collapsed, &filter) });
        cx.spawn(async move |this, cx| {
            let rows = bg.await;
            let _ = this.update(cx, |app, cx| {
                if app.diff_rebuild_seq != seq {
                    return;
                }
                app.detail_flat_rows = Arc::new(rows);
                cx.notify();
            });
        })
        .detach();
    }

    pub fn select_commit(&mut self, commit_id: String, cx: &mut Context<Self>) {
        self.detail_tab = DetailTab::Diff;
        self.store.update(cx, |s, cx| {
            s.worktree_preview_path = None;
            s.selected_commit_id = Some(commit_id);
            cx.notify();
        });
    }

    pub fn preview_worktree_file(&mut self, path: Option<String>, cx: &mut Context<Self>) {
        self.detail_tab = DetailTab::Diff;
        self.store.update(cx, |s, cx| {
            s.worktree_preview_path = path;
            cx.notify();
        });
    }

    fn sync_detail_diff_if_needed(&mut self, cx: &mut Context<Self>) {
        let store = self.store.read(cx);
        if store.repo.is_none() {
            self.last_loaded_diff_key = None;
            self.detail_diff_files = Arc::new(Vec::new());
            self.detail_flat_rows = Arc::new(Vec::new());
            self.detail_diff_stats = DiffStats::default();
            return;
        }
        let mode = store.prefs.settings.diff_view_mode;
        let dark = store.theme.mode == ThemeMode::Dark;
        let key = if let Some(ref p) = store.worktree_preview_path {
            format!("wt:{}:{}:{:?}:{}", p, store.worktree_rev, mode, dark)
        } else if let Some(ref cid) = store.selected_commit_id {
            format!("commit:{}:{:?}:{}", cid, mode, dark)
        } else {
            return;
        };
        if self.last_loaded_diff_key.as_deref() == Some(key.as_str()) {
            return;
        }
        self.last_loaded_diff_key = Some(key.clone());
        self.detail_diff_loading = true;
        self.detail_diff_error = None;
        self.collapsed_diff_files.clear();

        let backend = store.backend.clone();
        let wt_path = store.worktree_preview_path.clone();
        let cid = store.selected_commit_id.clone();
        let filter = self
            .diff_filter_input
            .read(cx)
            .text()
            .trim()
            .to_ascii_lowercase();

        let bg = cx.background_executor().spawn(async move {
            let files = if let Some(p) = wt_path {
                core::get_worktree_diff(Some(p), &backend)?
            } else if let Some(id) = cid {
                core::get_commit_diff(id, &backend)?
            } else {
                Vec::new()
            };
            let stats = compute_diff_stats(&files);
            let rows = build_flat_diff_rows(&files, mode, dark, &HashSet::new(), &filter);
            Ok::<_, String>((files, stats, rows))
        });

        cx.spawn(async move |this, cx| {
            let res = bg.await;
            let _ = this.update(cx, |app, cx| {
                if app.last_loaded_diff_key.as_deref() != Some(key.as_str()) {
                    return;
                }
                app.detail_diff_loading = false;
                match res {
                    Ok((files, stats, rows)) => {
                        app.detail_diff_files = Arc::new(files);
                        app.detail_diff_stats = stats;
                        app.detail_flat_rows = Arc::new(rows);
                    }
                    Err(e) => {
                        app.detail_diff_error = Some(humanize_backend_error(&e));
                        app.detail_flat_rows = Arc::new(Vec::new());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn load_selected_commit_tree(&mut self, cx: &mut Context<Self>) {
        let store = self.store.read(cx);
        let cid = store.selected_commit_id.clone();
        let backend = store.backend.clone();
        self.detail_tree_loading = true;
        self.detail_selected_file_path = None;
        self.detail_selected_file_content.clear();
        cx.notify();

        let bg = cx
            .background_executor()
            .spawn(async move { core::get_file_tree(cid, &backend) });
        cx.spawn(async move |this, cx| {
            let res = bg.await;
            let _ = this.update(cx, |app, cx| {
                app.detail_tree_loading = false;
                if let Ok(tree) = res {
                    app.detail_file_tree = tree;
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn load_tree_file_content(&mut self, file_path: String, cx: &mut Context<Self>) {
        let store = self.store.read(cx);
        let Some(cid) = store.selected_commit_id.clone() else {
            return;
        };
        let backend = store.backend.clone();
        let p_clone = file_path.clone();
        self.detail_selected_file_path = Some(file_path);
        self.detail_selected_file_content = "Yükleniyor...".to_string();
        cx.notify();

        let bg = cx
            .background_executor()
            .spawn(async move { core::get_file_content(cid, p_clone, &backend) });
        cx.spawn(async move |this, cx| {
            let res = bg.await;
            let _ = this.update(cx, |app, cx| {
                app.detail_selected_file_content =
                    res.unwrap_or_else(|e| format!("Dosya okunamadı: {}", e));
                cx.notify();
            });
        })
        .detach();
    }

    pub fn start_amend_commit(&mut self, commit: CommitInfo, cx: &mut Context<Self>) {
        self.store.update(cx, |s, cx| {
            if let Some(c) = s.current_composer_mut() {
                c.start_amend(commit);
            }
            cx.notify();
        });
        if let Some(msg) = self
            .store
            .read(cx)
            .current_composer()
            .map(|c| c.message.clone())
        {
            self.commit_message_input
                .update(cx, |i, cx| i.set_value(msg, cx));
        }
    }

    pub fn cancel_amend(&mut self, cx: &mut Context<Self>) {
        self.store.update(cx, |s, cx| {
            if let Some(c) = s.current_composer_mut() {
                c.cancel_amend();
            }
            cx.notify();
        });
        let msg = self
            .store
            .read(cx)
            .current_composer()
            .map(|c| c.message.clone())
            .unwrap_or_default();
        self.commit_message_input
            .update(cx, |i, cx| i.set_value(msg, cx));
    }

    pub fn add_co_author_from_input(&mut self, cx: &mut Context<Self>) {
        let raw = self.co_author_input.read(cx).text().trim().to_string();
        if raw.is_empty() {
            return;
        }
        let line = if raw.to_ascii_lowercase().starts_with("co-authored-by:") {
            raw
        } else {
            format!("Co-authored-by: {}", raw)
        };
        if let Some(ca) = parse_co_author_line(&line) {
            self.store.update(cx, |s, cx| {
                if let Some(c) = s.current_composer_mut() {
                    c.co_authors.push(ca);
                }
                s.save_current_draft(cx);
                cx.notify();
            });
            self.co_author_input.update(cx, |i, cx| i.set_value("", cx));
        } else {
            self.store.update(cx, |s, cx| {
                s.push_toast(ToastKind::Error, "Biçim: Ad Soyad <email@ornek.com>", cx);
            });
        }
    }

    pub fn submit_commit(&mut self, cx: &mut Context<Self>) {
        let store = self.store.read(cx);
        if store.commit_busy || store.repo.is_none() {
            return;
        }
        let composer = store.current_composer().cloned().unwrap_or_default();
        let selected: Vec<String> = composer
            .selected_files(&store.worktree)
            .into_iter()
            .collect();
        let raw_msg = self.commit_message_input.read(cx).text().to_string();
        let full_msg = with_co_authors(&raw_msg, &composer.co_authors);
        let is_amend = composer.amend.is_some();
        let signed_off_by = store.prefs.settings.signed_off_by;
        let sign_commit = composer.sign_commit;
        let gpg_key = composer.gpg_key.clone();
        let backend = store.backend.clone();

        self.store.update(cx, |s, cx| {
            s.commit_busy = true;
            cx.notify();
        });

        let selected_clone = selected.clone();
        let bg = cx.background_executor().spawn(async move {
            core::commit_changes_with_options(
                selected_clone,
                full_msg,
                None,
                None,
                gpg_key,
                sign_commit,
                Some(signed_off_by),
                Some(is_amend),
                &backend,
            )
        });

        cx.spawn(async move |this, cx| {
            let res = bg.await;
            let _ = this.update(cx, |app, cx| {
                app.store.update(cx, |s, cx| {
                    s.commit_busy = false;
                    match res {
                        Ok(_) => {
                            if let Some(c) = s.current_composer_mut() {
                                c.finish_commit(&selected);
                            }
                            s.save_current_draft(cx);
                            s.push_toast(ToastKind::Success, "Commit oluşturuldu.", cx);
                            s.refresh_repo_data(RefreshScopes::ALL, cx);
                        }
                        Err(e) => s.push_toast(ToastKind::Error, humanize_backend_error(&e), cx),
                    }
                    cx.notify();
                });
                let next_msg = app
                    .store
                    .read(cx)
                    .current_composer()
                    .map(|c| c.message.clone())
                    .unwrap_or_default();
                app.commit_message_input
                    .update(cx, |i, cx| i.set_value(next_msg, cx));
            });
        })
        .detach();
    }

    pub fn generate_ai_commit_message(&mut self, cx: &mut Context<Self>) {
        let store = self.store.read(cx);
        if store.ai_busy || store.repo.is_none() {
            return;
        }
        let composer = store.current_composer().cloned().unwrap_or_default();
        let paths: Vec<String> = composer
            .selected_files(&store.worktree)
            .into_iter()
            .collect();
        let settings = store.prefs.settings.clone();
        let backend = store.backend.clone();

        self.store.update(cx, |s, cx| {
            s.ai_busy = true;
            cx.notify();
        });

        let bg = cx.background_executor().spawn(async move {
            match settings.ai_provider {
                AiProvider::Ollama => core::generate_ai_commit_message(
                    None,
                    Some(paths),
                    if settings.ai_model.is_empty() {
                        None
                    } else {
                        Some(settings.ai_model)
                    },
                    &backend,
                ),
                AiProvider::Lmstudio => core::generate_ai_commit_message_lm_studio(
                    None,
                    Some(paths),
                    if settings.lm_studio_model.is_empty() {
                        None
                    } else {
                        Some(settings.lm_studio_model)
                    },
                    &backend,
                ),
                AiProvider::Gemini => core::generate_ai_commit_message_gemini(
                    None,
                    Some(paths),
                    Some(settings.gemini_model),
                    None,
                    &backend,
                ),
            }
        });

        cx.spawn(async move |this, cx| {
            let res = bg.await;
            let _ = this.update(cx, |app, cx| {
                app.store.update(cx, |s, cx| {
                    s.ai_busy = false;
                    cx.notify();
                });
                match res {
                    Ok(msg) => {
                        app.commit_message_input
                            .update(cx, |i, cx| i.set_value(msg.clone(), cx));
                        app.store.update(cx, |s, cx| {
                            if let Some(c) = s.current_composer_mut() {
                                c.message = msg;
                            }
                            s.save_current_draft(cx);
                            s.push_toast(ToastKind::Success, "AI commit mesajı üretildi.", cx);
                        });
                    }
                    Err(e) => {
                        app.store.update(cx, |s, cx| {
                            s.push_toast(ToastKind::Error, humanize_backend_error(&e), cx);
                        });
                    }
                }
            });
        })
        .detach();
    }

    pub fn send_patch_email(&mut self, cx: &mut Context<Self>) {
        let backend = self.store.read(cx).backend.clone();
        self.store.update(cx, |s, cx| {
            s.smtp_busy = true;
            cx.notify();
        });
        let bg = cx
            .background_executor()
            .spawn(async move { core::send_patch_email(&backend) });
        cx.spawn(async move |this, cx| {
            let res = bg.await;
            let _ = this.update(cx, |app, cx| {
                app.store.update(cx, |s, cx| {
                    s.smtp_busy = false;
                    match res {
                        Ok(msg) => s.push_toast(ToastKind::Success, msg, cx),
                        Err(e) => s.push_toast(ToastKind::Error, humanize_backend_error(&e), cx),
                    }
                    cx.notify();
                });
            });
        })
        .detach();
    }

    pub fn open_in_editor(&mut self, editor_id: String, cx: &mut Context<Self>) {
        let backend = self.store.read(cx).backend.clone();
        let bg = cx
            .background_executor()
            .spawn(async move { core::open_in_editor(editor_id, &backend) });
        cx.spawn(async move |this, cx| {
            if let Err(e) = bg.await {
                let _ = this.update(cx, |app, cx| {
                    app.store.update(cx, |s, cx| {
                        s.push_toast(ToastKind::Error, humanize_backend_error(&e), cx);
                    });
                });
            }
        })
        .detach();
    }

    pub fn filter_by_author(&mut self, author: String, cx: &mut Context<Self>) {
        let query = if author.contains(' ') {
            format!("author:\"{}\"", author)
        } else {
            format!("author:{}", author)
        };
        self.search_input
            .update(cx, |i, cx| i.set_value(query.clone(), cx));
        self.store.update(cx, |s, cx| {
            s.active_view = AppView::History;
            s.search_query = query;
            s.refresh_repo_data(RefreshScopes::ALL, cx);
        });
    }

    pub fn submit_add_remote(&mut self, cx: &mut Context<Self>) {
        let name = self.remote_name_input.read(cx).text().trim().to_string();
        let url = self.remote_url_input.read(cx).text().trim().to_string();
        let backend = self.store.read(cx).backend.clone();
        self.toolbar_popover = None;

        let bg = cx
            .background_executor()
            .spawn(async move { core::add_git_remote(&backend, name, url) });
        cx.spawn(async move |this, cx| {
            let res = bg.await;
            let _ = this.update(cx, |app, cx| {
                app.store.update(cx, |s, cx| match res {
                    Ok(_) => {
                        s.push_toast(ToastKind::Success, "Uzak depo eklendi.", cx);
                        s.refresh_repo_data(RefreshScopes::ALL, cx);
                    }
                    Err(e) => s.push_toast(ToastKind::Error, humanize_backend_error(&e), cx),
                });
            });
        })
        .detach();
    }

    pub fn submit_create_branch(&mut self, cx: &mut Context<Self>) {
        let name = self.modal_input_primary.read(cx).text().trim().to_string();
        let checkout = self.branch_create_checkout;
        let backend = self.store.read(cx).backend.clone();
        self.close_modal(cx);

        let bg = cx
            .background_executor()
            .spawn(async move { core::create_branch(&backend, name, None, checkout) });
        cx.spawn(async move |this, cx| {
            let res = bg.await;
            let _ = this.update(cx, |app, cx| {
                app.store.update(cx, |s, cx| match res {
                    Ok(_) => {
                        s.push_toast(ToastKind::Success, "Yeni dal oluşturuldu.", cx);
                        s.refresh_repo_data(RefreshScopes::ALL, cx);
                    }
                    Err(e) => s.push_toast(ToastKind::Error, humanize_backend_error(&e), cx),
                });
            });
        })
        .detach();
    }

    pub fn submit_rename_branch(&mut self, old_name: String, cx: &mut Context<Self>) {
        let new_name = self.modal_input_primary.read(cx).text().trim().to_string();
        let backend = self.store.read(cx).backend.clone();
        self.close_modal(cx);

        let bg = cx
            .background_executor()
            .spawn(async move { core::rename_branch(&backend, old_name, new_name) });
        cx.spawn(async move |this, cx| {
            let res = bg.await;
            let _ = this.update(cx, |app, cx| {
                app.store.update(cx, |s, cx| match res {
                    Ok(_) => {
                        s.push_toast(ToastKind::Success, "Dal yeniden adlandırıldı.", cx);
                        s.refresh_repo_data(RefreshScopes::ALL, cx);
                    }
                    Err(e) => s.push_toast(ToastKind::Error, humanize_backend_error(&e), cx),
                });
            });
        })
        .detach();
    }

    pub fn submit_delete_branch(&mut self, name: String, force: bool, cx: &mut Context<Self>) {
        let backend = self.store.read(cx).backend.clone();
        let name_clone = name.clone();
        self.close_modal(cx);

        let bg = cx
            .background_executor()
            .spawn(async move { core::delete_branch(&backend, name_clone, force) });
        cx.spawn(async move |this, cx| {
            let res = bg.await;
            let _ = this.update(cx, |app, cx| match res {
                Ok(_) => {
                    app.store.update(cx, |s, cx| {
                        s.push_toast(ToastKind::Success, format!("'{}' dalı silindi.", name), cx);
                        s.refresh_repo_data(RefreshScopes::ALL, cx);
                    });
                }
                Err(e) if !force && e.contains("not fully merged") => {
                    app.open_modal(ActiveModal::DeleteBranchConfirm { name, force: true }, cx);
                }
                Err(e) => {
                    app.store.update(cx, |s, cx| {
                        s.push_toast(ToastKind::Error, humanize_backend_error(&e), cx);
                    });
                }
            });
        })
        .detach();
    }

    pub fn submit_merge(&mut self, source: String, target: String, cx: &mut Context<Self>) {
        let backend = self.store.read(cx).backend.clone();
        self.close_modal(cx);

        let bg = cx
            .background_executor()
            .spawn(async move { core::merge_branches(&backend, source, target) });
        cx.spawn(async move |this, cx| {
            let res = bg.await;
            let _ = this.update(cx, |app, cx| match res {
                Ok(msg) => {
                    app.store.update(cx, |s, cx| {
                        s.push_toast(ToastKind::Success, msg, cx);
                        s.refresh_repo_data(RefreshScopes::ALL, cx);
                    });
                }
                Err(e) => {
                    app.store.update(cx, |s, cx| {
                        s.push_toast(ToastKind::Error, humanize_backend_error(&e), cx);
                        s.refresh_repo_data(RefreshScopes::ALL, cx);
                    });
                    if e.to_ascii_lowercase().contains("conflict") {
                        app.open_modal(ActiveModal::Conflict, cx);
                    }
                }
            });
        })
        .detach();
    }

    pub fn load_conflicts(&mut self, cx: &mut Context<Self>) {
        let backend = self.store.read(cx).backend.clone();
        let bg = cx
            .background_executor()
            .spawn(async move { core::get_merge_conflicts(&backend) });
        cx.spawn(async move |this, cx| {
            if let Ok(files) = bg.await {
                let first = files.first().cloned();
                let _ = this.update(cx, |app, cx| {
                    app.conflict_files = files;
                    app.conflict_selected_file = first.clone();
                    app.conflict_diff = None;
                    if let Some(f) = first {
                        app.select_conflict_file(f, cx);
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn select_conflict_file(&mut self, file: String, cx: &mut Context<Self>) {
        self.conflict_selected_file = Some(file.clone());
        let backend = self.store.read(cx).backend.clone();
        let bg = cx
            .background_executor()
            .spawn(async move { core::get_conflict_diff(&backend, file) });
        cx.spawn(async move |this, cx| {
            if let Ok(diff) = bg.await {
                let _ = this.update(cx, |app, cx| {
                    app.conflict_diff = Some(diff);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn resolve_conflicts(&mut self, side: &'static str, cx: &mut Context<Self>) {
        let backend = self.store.read(cx).backend.clone();
        let side_str = side.to_string();
        let bg = cx
            .background_executor()
            .spawn(async move { core::resolve_conflicts(&backend, side_str) });
        cx.spawn(async move |this, cx| {
            let res = bg.await;
            let _ = this.update(cx, |app, cx| {
                app.close_modal(cx);
                app.store.update(cx, |s, cx| match res {
                    Ok(msg) => {
                        s.push_toast(ToastKind::Success, msg, cx);
                        s.refresh_repo_data(RefreshScopes::ALL, cx);
                    }
                    Err(e) => s.push_toast(ToastKind::Error, humanize_backend_error(&e), cx),
                });
            });
        })
        .detach();
    }

    pub fn abort_in_progress(&mut self, cx: &mut Context<Self>) {
        let backend = self.store.read(cx).backend.clone();
        let bg = cx
            .background_executor()
            .spawn(async move { core::abort_in_progress(&backend) });
        cx.spawn(async move |this, cx| {
            let res = bg.await;
            let _ = this.update(cx, |app, cx| {
                app.close_modal(cx);
                app.store.update(cx, |s, cx| match res {
                    Ok(msg) => {
                        s.push_toast(ToastKind::Info, msg, cx);
                        s.refresh_repo_data(RefreshScopes::ALL, cx);
                    }
                    Err(e) => s.push_toast(ToastKind::Error, humanize_backend_error(&e), cx),
                });
            });
        })
        .detach();
    }

    pub fn load_unmerged_commits(&mut self, source_branch: String, cx: &mut Context<Self>) {
        let store = self.store.read(cx);
        let Some(current) = store.repo.as_ref().map(|r| r.current_branch.clone()) else {
            return;
        };
        let backend = store.backend.clone();
        self.unmerged_target_branch = Some(source_branch.clone());

        let bg = cx.background_executor().spawn(async move {
            core::get_unmerged_commits(&backend, current, Some(source_branch))
        });
        cx.spawn(async move |this, cx| {
            if let Ok(list) = bg.await {
                let _ = this.update(cx, |app, cx| {
                    app.unmerged_commits = list;
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn cherry_pick_commit(&mut self, commit_id: String, cx: &mut Context<Self>) {
        let backend = self.store.read(cx).backend.clone();
        let bg = cx
            .background_executor()
            .spawn(async move { core::cherry_pick_commit(&backend, commit_id, None) });
        cx.spawn(async move |this, cx| {
            let res = bg.await;
            let _ = this.update(cx, |app, cx| {
                app.store.update(cx, |s, cx| match res {
                    Ok(_) => {
                        s.push_toast(ToastKind::Success, "Cherry-pick tamamlandı.", cx);
                        s.refresh_repo_data(RefreshScopes::ALL, cx);
                    }
                    Err(e) => s.push_toast(ToastKind::Error, humanize_backend_error(&e), cx),
                });
            });
        })
        .detach();
    }

    fn sync_github_view_if_needed(&mut self, cx: &mut Context<Self>) {
        let view = self.store.read(cx).active_view;
        if view == AppView::History {
            self.last_gh_view = None;
            return;
        }
        if self.last_gh_view != Some(view) {
            self.last_gh_view = Some(view);
            self.refresh_github_view(cx);
        }
    }

    pub fn refresh_github_view(&mut self, cx: &mut Context<Self>) {
        let store = self.store.read(cx);
        let view = store.active_view;
        let backend = store.backend.clone();
        let issue_filter = self.gh_issue_filter.to_string();
        let pr_filter = self.gh_pr_filter.to_string();
        self.gh_loading = true;
        cx.notify();

        let bg = cx.background_executor().spawn(async move {
            let auth = core::check_gh_auth(&backend).ok();
            let issues = if view == AppView::Issues {
                core::get_github_issues(&backend, Some(issue_filter), Some(50)).ok()
            } else {
                None
            };
            let prs = if view == AppView::Prs {
                core::get_github_prs(&backend, Some(pr_filter), Some(50)).ok()
            } else {
                None
            };
            let actions = if view == AppView::Actions {
                core::get_github_actions(&backend, Some(35), None).ok()
            } else {
                None
            };
            (auth, issues, prs, actions)
        });

        cx.spawn(async move |this, cx| {
            let (auth, issues, prs, actions) = bg.await;
            let _ = this.update(cx, |app, cx| {
                app.gh_loading = false;
                if let Some(a) = auth {
                    app.gh_auth = Some(a);
                }
                if let Some(list) = issues {
                    app.gh_issues = list;
                }
                if let Some(list) = prs {
                    app.gh_prs = list;
                }
                if let Some(list) = actions {
                    app.gh_actions = list;
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn select_github_pr(&mut self, pr: GithubPr, cx: &mut Context<Self>) {
        let num = pr.number;
        self.gh_selected_pr = Some(pr);
        self.gh_pr_detail_loading = true;
        self.gh_pr_commits.clear();
        self.gh_pr_diff_files = Arc::new(Vec::new());
        cx.notify();

        let backend = self.store.read(cx).backend.clone();
        let bg = cx.background_executor().spawn(async move {
            let commits = core::get_pr_commits(&backend, num).unwrap_or_default();
            let raw_diff = core::get_pr_diff(&backend, num).unwrap_or_default();
            let diff_files = core::diff_engine::parse_unified_diff(&raw_diff);
            (commits, diff_files)
        });
        cx.spawn(async move |this, cx| {
            let (commits, diff_files) = bg.await;
            let _ = this.update(cx, |app, cx| {
                app.gh_pr_detail_loading = false;
                app.gh_pr_commits = commits;
                app.gh_pr_diff_files = Arc::new(diff_files);
                cx.notify();
            });
        })
        .detach();
    }

    pub fn merge_github_pr(&mut self, pr_number: u64, method: MergeMethod, cx: &mut Context<Self>) {
        let backend = self.store.read(cx).backend.clone();
        let method_str = method.as_str().to_string();
        let bg = cx
            .background_executor()
            .spawn(async move { core::merge_github_pr(&backend, pr_number, Some(method_str)) });
        cx.spawn(async move |this, cx| {
            let res = bg.await;
            let _ = this.update(cx, |app, cx| {
                app.store.update(cx, |s, cx| match res {
                    Ok(msg) => s.push_toast(ToastKind::Success, msg, cx),
                    Err(e) => s.push_toast(ToastKind::Error, humanize_backend_error(&e), cx),
                });
                app.refresh_github_view(cx);
            });
        })
        .detach();
    }

    pub fn load_pr_create_context(&mut self, cx: &mut Context<Self>) {
        let backend = self.store.read(cx).backend.clone();
        let bg = cx
            .background_executor()
            .spawn(async move { core::get_pr_create_context(&backend) });
        cx.spawn(async move |this, cx| {
            if let Ok(ctx) = bg.await {
                let _ = this.update(cx, |app, cx| {
                    app.pr_base_branch = ctx.default_branch;
                    app.pr_head_branch = ctx.current_branch;
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn submit_create_pr(&mut self, cx: &mut Context<Self>) {
        let title = self.modal_input_primary.read(cx).text().trim().to_string();
        let body = self.modal_input_secondary.read(cx).text().to_string();
        let base = self.pr_base_branch.clone();
        let head = self.pr_head_branch.clone();
        let draft = self.pr_is_draft;
        let backend = self.store.read(cx).backend.clone();
        self.close_modal(cx);

        let bg = cx
            .background_executor()
            .spawn(async move { core::create_github_pr(&backend, base, head, title, body, draft) });
        cx.spawn(async move |this, cx| {
            let res = bg.await;
            let _ = this.update(cx, |app, cx| {
                app.store.update(cx, |s, cx| match res {
                    Ok(url) => {
                        s.push_toast(ToastKind::Success, format!("PR oluşturuldu: {}", url), cx)
                    }
                    Err(e) => s.push_toast(ToastKind::Error, humanize_backend_error(&e), cx),
                });
                app.refresh_github_view(cx);
            });
        })
        .detach();
    }

    pub fn select_github_action(&mut self, action: GithubAction, cx: &mut Context<Self>) {
        let run_id = action.id;
        self.gh_selected_action = Some(action);
        self.gh_log_loading = true;
        self.gh_action_log.clear();
        cx.notify();

        let backend = self.store.read(cx).backend.clone();
        let bg = cx
            .background_executor()
            .spawn(async move { core::get_action_log(&backend, run_id) });
        cx.spawn(async move |this, cx| {
            let res = bg.await;
            let _ = this.update(cx, |app, cx| {
                app.gh_log_loading = false;
                app.gh_action_log = res.unwrap_or_else(|e| format!("Log alınamadı: {}", e));
                cx.notify();
            });
        })
        .detach();
    }

    pub fn save_git_settings(&mut self, cx: &mut Context<Self>) {
        let name = self.git_name_input.read(cx).text().trim().to_string();
        let email = self.git_email_input.read(cx).text().trim().to_string();
        let signing_key = self
            .git_signing_key_input
            .read(cx)
            .text()
            .trim()
            .to_string();
        let gpg_sign = self.git_gpg_sign_enabled;
        let backend = self.store.read(cx).backend.clone();

        let bg = cx.background_executor().spawn(async move {
            core::save_git_settings(&backend, name, email, signing_key, gpg_sign)
        });
        cx.spawn(async move |this, cx| {
            let res = bg.await;
            let _ = this.update(cx, |app, cx| {
                app.store.update(cx, |s, cx| match res {
                    Ok(msg) => {
                        s.push_toast(ToastKind::Success, msg, cx);
                        s.reload_git_settings(cx);
                    }
                    Err(e) => s.push_toast(ToastKind::Error, humanize_backend_error(&e), cx),
                });
            });
        })
        .detach();
    }

    pub fn load_ai_status(&mut self, cx: &mut Context<Self>) {
        let bg = cx.background_executor().spawn(async move {
            (
                core::check_ollama_status().ok(),
                core::check_lm_studio_status().ok(),
                core::get_secret_status().ok(),
            )
        });
        cx.spawn(async move |this, cx| {
            let (sys, lm, sec) = bg.await;
            let _ = this.update(cx, |app, cx| {
                app.ai_system_info = sys;
                app.ai_lm_studio_info = lm;
                app.secret_status = sec;
                cx.notify();
            });
        })
        .detach();
    }

    pub fn install_ollama(&mut self, cx: &mut Context<Self>) {
        let bg = cx
            .background_executor()
            .spawn(async move { core::install_ollama() });
        cx.spawn(async move |this, cx| {
            let res = bg.await;
            let _ = this.update(cx, |app, cx| {
                app.store.update(cx, |s, cx| match res {
                    Ok(msg) => s.push_toast(ToastKind::Success, msg, cx),
                    Err(e) => s.push_toast(ToastKind::Error, e, cx),
                });
                app.load_ai_status(cx);
            });
        })
        .detach();
    }

    pub fn pull_ollama_model(&mut self, model: String, cx: &mut Context<Self>) {
        self.store.update(cx, |s, cx| {
            s.push_toast(ToastKind::Info, format!("'{}' indiriliyor...", model), cx);
        });
        let bg = cx
            .background_executor()
            .spawn(async move { core::pull_ollama_model(model) });
        cx.spawn(async move |this, cx| {
            let res = bg.await;
            let _ = this.update(cx, |app, cx| {
                app.store.update(cx, |s, cx| match res {
                    Ok(msg) => s.push_toast(ToastKind::Success, msg, cx),
                    Err(e) => s.push_toast(ToastKind::Error, e, cx),
                });
                app.load_ai_status(cx);
            });
        })
        .detach();
    }

    pub fn save_gemini_api_key(&mut self, cx: &mut Context<Self>) {
        let key = self.gemini_key_input.read(cx).text().trim().to_string();
        if key.is_empty() {
            self.store.update(cx, |s, cx| {
                s.push_toast(
                    ToastKind::Error,
                    "Kaydetmek için bir Gemini API anahtarı girin.",
                    cx,
                );
            });
            return;
        }
        let bg = cx
            .background_executor()
            .spawn(async move { core::save_gemini_api_key(key) });
        cx.spawn(async move |this, cx| {
            let res = bg.await;
            let _ = this.update(cx, |app, cx| {
                app.gemini_key_input.update(cx, |i, cx| i.set_value("", cx));
                app.ai_gemini_error = None;
                app.store.update(cx, |s, cx| match res {
                    Ok(_) => {
                        s.push_toast(ToastKind::Success, "Gemini API anahtarı kaydedildi.", cx)
                    }
                    Err(e) => s.push_toast(ToastKind::Error, e, cx),
                });
                app.load_ai_status(cx);
            });
        })
        .detach();
    }

    pub fn clear_gemini_api_key(&mut self, cx: &mut Context<Self>) {
        let bg = cx
            .background_executor()
            .spawn(async move { core::save_gemini_api_key(String::new()) });
        cx.spawn(async move |this, cx| {
            let res = bg.await;
            let _ = this.update(cx, |app, cx| {
                app.ai_gemini_models.clear();
                app.store.update(cx, |s, cx| match res {
                    Ok(_) => s.push_toast(ToastKind::Info, "Gemini API anahtarı silindi.", cx),
                    Err(e) => s.push_toast(ToastKind::Error, e, cx),
                });
                app.load_ai_status(cx);
            });
        })
        .detach();
    }

    pub fn load_gemini_models(&mut self, cx: &mut Context<Self>) {
        if self.ai_gemini_models_loading {
            return;
        }
        self.ai_gemini_models_loading = true;
        self.ai_gemini_error = None;
        cx.notify();

        let key = self.gemini_key_input.read(cx).text().trim().to_string();
        let opt_key = if key.is_empty() { None } else { Some(key) };
        let bg = cx
            .background_executor()
            .spawn(async move { core::list_gemini_models(opt_key) });
        cx.spawn(async move |this, cx| {
            let res = bg.await;
            let _ = this.update(cx, |app, cx| {
                app.ai_gemini_models_loading = false;
                match res {
                    Ok(models) => {
                        let count = models.len();
                        app.ai_gemini_models = models;
                        app.ai_gemini_error = None;
                        app.store.update(cx, |s, cx| {
                            s.push_toast(
                                ToastKind::Success,
                                format!("{} Gemini modeli yüklendi.", count),
                                cx,
                            );
                        });
                    }
                    Err(e) => {
                        let msg = humanize_backend_error(&e);
                        app.ai_gemini_error = Some(msg.clone());
                        app.store.update(cx, |s, cx| {
                            s.push_toast(ToastKind::Error, msg, cx);
                        });
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn save_ai_model(&mut self, cx: &mut Context<Self>) {
        let model = self.ai_model_input.read(cx).text().trim().to_string();
        self.store.update(cx, |s, cx| {
            let mut next = s.prefs.settings.clone();
            match next.ai_provider {
                AiProvider::Ollama => next.ai_model = model,
                AiProvider::Lmstudio => next.lm_studio_model = model,
                AiProvider::Gemini => next.gemini_model = model,
            }
            s.update_settings(next, cx);
            s.push_toast(ToastKind::Success, "AI model tercihi kaydedildi.", cx);
        });
    }

    pub fn save_smtp_settings(&mut self, cx: &mut Context<Self>) {
        let port: u16 = self
            .smtp_port_input
            .read(cx)
            .text()
            .trim()
            .parse()
            .unwrap_or(587);
        let settings = SmtpSettings {
            enabled: self.smtp_enabled_draft,
            host: self.smtp_host_input.read(cx).text().trim().to_string(),
            port,
            username: self.smtp_user_input.read(cx).text().trim().to_string(),
            password: self.smtp_pass_input.read(cx).text().to_string(),
            has_password: false,
            from_email: self.smtp_from_input.read(cx).text().trim().to_string(),
            to_email: self.smtp_to_input.read(cx).text().trim().to_string(),
            use_tls: self.smtp_tls_draft,
        };
        let enabled_flag = settings.enabled;
        let bg = cx
            .background_executor()
            .spawn(async move { core::save_smtp_settings(settings, Some(false)) });
        cx.spawn(async move |this, cx| {
            let res = bg.await;
            let _ = this.update(cx, |app, cx| {
                app.store.update(cx, |s, cx| match res {
                    Ok(msg) => {
                        s.smtp_enabled = enabled_flag;
                        s.push_toast(ToastKind::Success, msg, cx);
                    }
                    Err(e) => s.push_toast(ToastKind::Error, e, cx),
                });
            });
        })
        .detach();
    }

    pub fn check_for_updates(&mut self, cx: &mut Context<Self>) {
        if self.update_checking {
            return;
        }
        self.update_checking = true;
        cx.notify();
        let backend = self.store.read(cx).backend.clone();
        let bg = cx
            .background_executor()
            .spawn(async move { core::check_app_update(&backend) });
        cx.spawn(async move |this, cx| {
            let res = bg.await;
            let _ = this.update(cx, |app, cx| {
                app.update_checking = false;
                match res {
                    Ok(info) => {
                        app.store.update(cx, |s, cx| {
                            s.update_info = Some(info);
                            cx.notify();
                        });
                    }
                    Err(e) => {
                        app.store.update(cx, |s, cx| {
                            s.push_toast(ToastKind::Error, e, cx);
                        });
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn install_app_update(&mut self, cx: &mut Context<Self>) {
        if self.update_installing {
            return;
        }
        self.update_installing = true;
        cx.notify();
        let bg = cx
            .background_executor()
            .spawn(async move { core::install_update(|_| {}) });
        cx.spawn(async move |this, cx| {
            let res = bg.await;
            let _ = this.update(cx, |app, cx| {
                app.update_installing = false;
                match res {
                    Ok(ver) => {
                        app.update_installed_version = Some(ver.clone());
                        app.store.update(cx, |s, cx| {
                            s.push_toast(
                                ToastKind::Success,
                                format!("v{} indirildi ve doğrulandı.", ver),
                                cx,
                            );
                        });
                    }
                    Err(e) => {
                        app.store.update(cx, |s, cx| {
                            s.push_toast(ToastKind::Error, e, cx);
                        });
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn restart_application(&mut self, cx: &mut Context<Self>) {
        if core::spawn_restart().is_ok() {
            cx.quit();
        }
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        let mod_key = event.keystroke.modifiers.control || event.keystroke.modifiers.platform;
        let shift = event.keystroke.modifiers.shift;

        if key == "escape" {
            if self.active_modal.is_some() {
                self.close_modal(cx);
                return;
            }
            if self.toolbar_popover.is_some() {
                self.toolbar_popover = None;
                cx.notify();
                return;
            }
        }

        if mod_key {
            match key {
                "k" | "K" => {
                    if self.active_modal == Some(ActiveModal::CommandPalette) {
                        self.close_modal(cx);
                    } else {
                        self.open_modal(ActiveModal::CommandPalette, cx);
                    }
                    return;
                }
                "o" | "O" => {
                    self.pick_repo_dialog(window, cx);
                    return;
                }
                "," => {
                    self.open_settings(cx);
                    return;
                }
                "b" | "B" if self.store.read(cx).repo.is_some() => {
                    self.toggle_sidebar(cx);
                    return;
                }
                "\\" if self.store.read(cx).repo.is_some() => {
                    self.toggle_detail(cx);
                    return;
                }
                "d" | "D" if shift && self.store.read(cx).repo.is_some() => {
                    self.toggle_diff_view_mode(cx);
                    return;
                }
                "f" | "F" if self.store.read(cx).repo.is_some() => {
                    self.store.update(cx, |s, cx| {
                        s.active_view = AppView::History;
                        cx.notify();
                    });
                    let handle = self.search_input.read(cx).focus_handle.clone();
                    handle.focus(window, cx);
                    return;
                }
                _ => {}
            }
        }

        if !mod_key && self.active_modal.is_none() && self.store.read(cx).repo.is_some() {
            match key {
                "?" => self.open_modal(ActiveModal::Shortcuts, cx),
                "j" => self.store.update(cx, |s, cx| s.select_next_commit(1, cx)),
                "k" => self.store.update(cx, |s, cx| s.select_next_commit(-1, cx)),
                _ => {}
            }
        }
    }

    fn render_toasts(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let store = self.store.read(cx);
        if store.toasts.is_empty() {
            return None;
        }
        let theme = store.theme;
        let items: Vec<AnyElement> = store
            .toasts
            .iter()
            .map(|t| {
                let accent = match t.kind {
                    ToastKind::Success => theme.green,
                    ToastKind::Error => theme.red,
                    ToastKind::Info => theme.cyan,
                };
                div()
                    .px(px(12.0))
                    .py(px(8.0))
                    .rounded(px(10.0))
                    .bg(theme.surface)
                    .border_1()
                    .border_color(accent)
                    .text_xs()
                    .text_color(theme.bright)
                    .child(t.message.clone())
                    .into_any_element()
            })
            .collect();

        Some(
            div()
                .absolute()
                .bottom(px(16.0))
                .right(px(16.0))
                .flex()
                .flex_col()
                .gap(px(6.0))
                .max_w(px(360.0))
                .children(items)
                .into_any_element(),
        )
    }
}

impl Render for DifferApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let store = self.store.read(cx);
        let theme = store.theme;
        let has_repo = store.repo.is_some();
        let active_view = store.active_view;
        let sidebar_open = store.prefs.settings.sidebar_open;
        let detail_open = store.prefs.settings.detail_open;
        let store_entity = self.store.clone();

        let toolbar = render_top_toolbar(self, window, cx);

        let workspace: AnyElement = if !has_repo {
            render_welcome_view(&store_entity, window, cx)
        } else {
            let mut row = div()
                .flex()
                .flex_row()
                .flex_1()
                .min_h_0()
                .w_full()
                .px(px(14.0))
                .pb(px(12.0))
                .gap(px(8.0));
            if sidebar_open {
                row = row.child(render_sidebar_pane(self, window, cx));
            }
            if active_view == AppView::History {
                row = row.child(render_history_pane(self, window, cx));
                if detail_open {
                    row = row.child(render_detail_pane(self, window, cx));
                }
            } else {
                row = row.child(render_github_panels(self, window, cx));
            }
            row.into_any_element()
        };

        let toolbar_popover = render_toolbar_popover(self, window, cx);
        let modal = render_active_modal(self, window, cx);
        let toasts = self.render_toasts(cx);

        div()
            .relative()
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::on_key_down))
            .flex()
            .flex_col()
            .size_full()
            .font_family(crate::ui::assets::FONT_SANS)
            .bg(theme.bg)
            .text_color(theme.fg)
            .child(toolbar)
            .child(workspace)
            .children(toolbar_popover)
            .children(modal)
            .children(toasts)
    }
}
