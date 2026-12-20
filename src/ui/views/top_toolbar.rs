//! Floating Noir glass TopToolbar — 1:1 visual parity with original `TopToolbar.tsx`.

use gpui::{
    div, prelude::*, px, AnyElement, Context, FontWeight, MouseButton, SharedString, Window,
};

use crate::core::models::AppView;
use crate::state::app_store::RefreshScopes;
use crate::ui::assets::{differ_logo, icon};
use crate::ui::components::widgets::{
    button_base, button_with_icon, icon_button, kbd_badge, pill, ButtonSize, ButtonTone,
};
use crate::ui::root::{ActiveModal, DifferApp, ToolbarPopover};
use crate::ui::theme::ThemeMode;

pub fn render_top_toolbar(
    app: &mut DifferApp,
    window: &mut Window,
    cx: &mut Context<DifferApp>,
) -> AnyElement {
    let store = app.store.read(cx);
    let theme = store.theme;
    let repo = store.repo.clone();
    let active_view = store.active_view;
    let sync = store.sync_status.clone();
    let push_busy = store.push_busy;
    let fetch_busy = store.fetch_busy;
    let sidebar_open = store.prefs.settings.sidebar_open;
    let detail_open = store.prefs.settings.detail_open;
    let effective_remote = store.effective_remote();
    let has_github = repo
        .as_ref()
        .is_some_and(|r| r.github_owner.is_some() && r.github_repo.is_some());

    let search_input = app.search_input.clone();
    let active_popover = app.toolbar_popover;

    let brand_title = repo
        .as_ref()
        .map(|r| r.name.clone())
        .unwrap_or_else(|| "Differ".to_string());
    let brand_sub = match &repo {
        Some(r) if has_github => format!(
            "{}/{}",
            r.github_owner.as_deref().unwrap_or(""),
            r.github_repo.as_deref().unwrap_or("")
        ),
        Some(r) => r.current_branch.clone(),
        None => "Git ve Diff Stüdyosu".to_string(),
    };

    // Left cluster: Brand + Open Repo + Segmented view switcher
    let mut left_group = div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(6.0))
        .min_w_0()
        .child(
            div()
                .id("toolbar-brand")
                .flex()
                .flex_row()
                .items_center()
                .gap(px(10.0))
                .px(px(8.0))
                .py(px(4.0))
                .rounded(px(8.0))
                .cursor_pointer()
                .hover(move |s| s.bg(theme.hover_bg))
                .on_click(cx.listener(|this, _ev, window, cx| {
                    this.toolbar_popover = None;
                    if this.store.read(cx).repo.is_some() {
                        this.store.update(cx, |s, cx| s.close_repo(cx));
                    } else {
                        this.pick_repo_dialog(window, cx);
                    }
                }))
                .child(differ_logo(22.0, theme.mode, theme.bright))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .min_w_0()
                        .max_w(px(165.0))
                        .child(
                            div()
                                .text_size(px(13.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.bright)
                                .line_height(px(16.0))
                                .truncate()
                                .child(brand_title),
                        )
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(theme.dim)
                                .line_height(px(14.0))
                                .truncate()
                                .child(brand_sub),
                        ),
                ),
        );

    if repo.is_some() {
        left_group = left_group.child(
            icon_button("toolbar-open-repo", "folder-open", ButtonTone::Quiet, theme).on_click(
                cx.listener(|this, _ev, window, cx| {
                    this.pick_repo_dialog(window, cx);
                }),
            ),
        );
    }

    // Segmented control for History / Sorunlar / PR / İşlemler (matching @noirlang/components Segmented)
    if repo.is_some() && has_github {
        let views = [
            (AppView::History, "history", "Geçmiş"),
            (AppView::Issues, "circle-dot", "Sorunlar"),
            (AppView::Prs, "git-pull-request", "PR"),
            (AppView::Actions, "zap", "İşlemler"),
        ];
        left_group = left_group.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(2.0))
                .p(px(3.0))
                .rounded(px(11.0))
                .bg(theme.sunk)
                .border_1()
                .border_color(theme.line)
                .children(views.into_iter().map(|(v, iname, label)| {
                    let active = active_view == v;
                    let id: SharedString = format!("nav-tab-{:?}", v).into();
                    let fg = if active { theme.bright } else { theme.dim };
                    div()
                        .id(id)
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(6.0))
                        .h(px(26.0))
                        .px(px(10.0))
                        .rounded(px(8.0))
                        .bg(if active {
                            theme.raised
                        } else {
                            gpui::transparent_black()
                        })
                        .text_size(px(12.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(fg)
                        .cursor_pointer()
                        .hover(move |s| s.text_color(theme.bright))
                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                            this.toolbar_popover = None;
                            this.store.update(cx, |s, cx| {
                                s.active_view = v;
                                cx.notify();
                            });
                        }))
                        .child(icon(iname, 13.0, fg))
                        .child(label)
                })),
        );
    }

    // Trailing cluster: Pill Search + Branch + Remote + Fetch + Push + Utility icons
    let mut right_group = div()
        .flex()
        .flex_row()
        .items_center()
        .justify_end()
        .gap(px(6.0))
        .flex_1()
        .min_w_0();

    if let Some(ref r) = repo {
        if active_view == AppView::History {
            right_group =
                right_group.child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(6.0))
                        .flex_1()
                        .max_w(px(300.0))
                        .min_w(px(160.0))
                        .h(px(34.0))
                        .px(px(10.0))
                        .rounded(px(999.0))
                        .bg(theme.sunk)
                        .border_1()
                        .border_color(theme.line)
                        .child(icon("search", 14.0, theme.dim))
                        .child(div().flex_1().min_w_0().child(search_input.update(
                            cx,
                            |input, cx| {
                                input
                                    .render_borderless(theme, window, cx)
                                    .into_any_element()
                            },
                        )))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(2.0))
                                .child(kbd_badge("Ctrl", theme))
                                .child(kbd_badge("F", theme)),
                        ),
                );
        }

        // Branch selector button
        right_group = right_group
            .child(
                button_with_icon(
                    "toolbar-branch-btn",
                    "git-branch",
                    r.current_branch.clone(),
                    if active_popover == Some(ToolbarPopover::Branches) {
                        ButtonTone::Primary
                    } else {
                        ButtonTone::Secondary
                    },
                    ButtonSize::Sm,
                    theme,
                )
                .child(icon(
                    "chevron-down",
                    13.0,
                    if active_popover == Some(ToolbarPopover::Branches) {
                        theme.on_accent
                    } else {
                        theme.dim
                    },
                ))
                .on_click(cx.listener(|this, _ev, _window, cx| {
                    this.toolbar_popover = if this.toolbar_popover == Some(ToolbarPopover::Branches)
                    {
                        None
                    } else {
                        Some(ToolbarPopover::Branches)
                    };
                    cx.notify();
                })),
            )
            // Remote selector
            .child(
                button_with_icon(
                    "toolbar-remote-btn",
                    "globe",
                    effective_remote.clone().unwrap_or_else(|| "remote".into()),
                    if active_popover == Some(ToolbarPopover::Remotes) {
                        ButtonTone::Primary
                    } else {
                        ButtonTone::Secondary
                    },
                    ButtonSize::Sm,
                    theme,
                )
                .on_click(cx.listener(|this, _ev, _window, cx| {
                    this.toolbar_popover = if this.toolbar_popover == Some(ToolbarPopover::Remotes)
                    {
                        None
                    } else {
                        Some(ToolbarPopover::Remotes)
                    };
                    cx.notify();
                })),
            )
            // Fetch
            .child(
                icon_button(
                    "toolbar-fetch-btn",
                    "refresh-cw",
                    if fetch_busy {
                        ButtonTone::Primary
                    } else {
                        ButtonTone::Quiet
                    },
                    theme,
                )
                .on_click(cx.listener(|this, _ev, _window, cx| {
                    this.store
                        .update(cx, |s, cx| s.fetch_active_remote(None, cx));
                })),
            );

        // Push button with unpushed badge
        let unpushed = sync.as_ref().map(|s| s.unpushed_count).unwrap_or(0);
        let push_label = if push_busy {
            "Gönderiliyor...".to_string()
        } else if unpushed > 0 {
            format!("Push ({})", unpushed)
        } else {
            "Push".to_string()
        };
        right_group = right_group
            .child(
                button_with_icon(
                    "toolbar-push-btn",
                    "arrow-up-from-line",
                    push_label,
                    if unpushed > 0 {
                        ButtonTone::Primary
                    } else {
                        ButtonTone::Secondary
                    },
                    ButtonSize::Sm,
                    theme,
                )
                .on_click(cx.listener(|this, _ev, _window, cx| {
                    this.store.update(cx, |s, cx| s.push_active_remote(cx));
                })),
            )
            .child(
                icon_button(
                    "toolbar-toggle-sidebar",
                    "panel-left",
                    if sidebar_open {
                        ButtonTone::Secondary
                    } else {
                        ButtonTone::Quiet
                    },
                    theme,
                )
                .on_click(cx.listener(|this, _ev, _window, cx| {
                    this.toggle_sidebar(cx);
                })),
            )
            .child(
                icon_button(
                    "toolbar-toggle-detail",
                    "panel-right",
                    if detail_open {
                        ButtonTone::Secondary
                    } else {
                        ButtonTone::Quiet
                    },
                    theme,
                )
                .on_click(cx.listener(|this, _ev, _window, cx| {
                    this.toggle_detail(cx);
                })),
            );
    }

    right_group = right_group
        .child(
            icon_button("toolbar-palette", "command", ButtonTone::Quiet, theme).on_click(
                cx.listener(|this, _ev, _window, cx| {
                    this.open_modal(ActiveModal::CommandPalette, cx);
                }),
            ),
        )
        .child(
            icon_button(
                "toolbar-theme",
                match theme.mode {
                    ThemeMode::Dark => "moon",
                    ThemeMode::Light => "sun",
                },
                ButtonTone::Quiet,
                theme,
            )
            .on_click(cx.listener(|this, _ev, _window, cx| {
                this.store.update(cx, |s, cx| {
                    let next = match s.prefs.theme_mode {
                        ThemeMode::Dark => ThemeMode::Light,
                        ThemeMode::Light => ThemeMode::Dark,
                    };
                    s.set_theme_mode(next, cx);
                });
            })),
        )
        .child(
            icon_button("toolbar-shortcuts", "keyboard", ButtonTone::Quiet, theme).on_click(
                cx.listener(|this, _ev, _window, cx| {
                    this.open_modal(ActiveModal::Shortcuts, cx);
                }),
            ),
        )
        .child(
            icon_button("toolbar-settings", "settings", ButtonTone::Quiet, theme).on_click(
                cx.listener(|this, _ev, _window, cx| {
                    this.open_settings(cx);
                }),
            ),
        );

    // Floating glass toolbar wrapper (matching .app-chrome-bar + .nc-toolbar.app-toolbar)
    let bar = div()
        .w_full()
        .px(px(14.0))
        .pt(px(10.0))
        .pb(px(8.0))
        .flex_shrink_0()
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(10.0))
                .w_full()
                .min_h(px(54.0))
                .px(px(14.0))
                .py(px(6.0))
                .rounded(px(22.0))
                .bg(theme.glass_bg)
                .border_1()
                .border_color(theme.glass_border)
                .child(left_group)
                .child(right_group),
        );

    div()
        .relative()
        .w_full()
        .flex()
        .flex_col()
        .child(bar)
        .into_any_element()
}

/// Renders the active toolbar popover (Branches or Remotes) above the entire workspace
/// with a click-outside backdrop so sibling panes never occlude it.
pub fn render_toolbar_popover(
    app: &mut DifferApp,
    window: &mut Window,
    cx: &mut Context<DifferApp>,
) -> Option<AnyElement> {
    let active_popover = app.toolbar_popover?;
    let card = match active_popover {
        ToolbarPopover::Branches => render_branch_popover(app, cx),
        ToolbarPopover::Remotes => render_remote_popover(app, window, cx),
    };

    Some(
        div()
            .id("toolbar-popover-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _ev, _window, cx| {
                    this.toolbar_popover = None;
                    cx.notify();
                }),
            )
            .child(card)
            .into_any_element(),
    )
}

fn render_branch_popover(app: &mut DifferApp, cx: &mut Context<DifferApp>) -> AnyElement {
    let store = app.store.read(cx);
    let theme = store.theme;
    let branches = store.branches.clone();
    let active_filter = store.selected_branch_filter.clone();

    let mut rows: Vec<AnyElement> = Vec::new();
    for (idx, b) in branches.iter().take(60).enumerate() {
        let name = b.name.clone();
        let name_filter = b.name.clone();
        let name_rename = b.name.clone();
        let name_del = b.name.clone();
        let is_remote = b.is_remote;
        let is_head = b.is_head;
        let is_tag = b.is_tag;
        let is_filtered = active_filter.as_deref() == Some(b.name.as_str());

        let row_id: SharedString = format!("branch-row-{}", idx).into();
        let filter_id: SharedString = format!("branch-filter-{}", idx).into();
        let rename_id: SharedString = format!("branch-rename-{}", idx).into();
        let del_id: SharedString = format!("branch-del-{}", idx).into();

        let lead_icon = if is_tag {
            icon("tag", 13.0, theme.yellow)
        } else if is_remote {
            icon("globe", 13.0, theme.dim)
        } else {
            icon(
                "git-branch",
                13.0,
                if is_head { theme.green } else { theme.cyan },
            )
        };

        rows.push(
            div()
                .id(row_id)
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(6.0))
                .px(px(8.0))
                .py(px(6.0))
                .rounded(px(10.0))
                .cursor_pointer()
                .bg(if is_head {
                    theme.selection_bg
                } else {
                    gpui::transparent_black()
                })
                .hover(move |s| s.bg(theme.raised))
                .on_click(cx.listener(move |this, _ev, _window, cx| {
                    this.toolbar_popover = None;
                    if !is_tag && !is_head {
                        this.store
                            .update(cx, |s, cx| s.checkout_branch(name.clone(), is_remote, cx));
                    }
                    cx.notify();
                }))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(6.0))
                        .min_w_0()
                        .flex_1()
                        .child(lead_icon)
                        .child(
                            div()
                                .text_size(px(13.0))
                                .text_color(if is_head { theme.green } else { theme.bright })
                                .font_weight(if is_head {
                                    FontWeight::SEMIBOLD
                                } else {
                                    FontWeight::NORMAL
                                })
                                .truncate()
                                .child(b.name.clone()),
                        )
                        .when(is_head, |el| {
                            el.child(pill("HEAD", theme.green, theme.green_soft))
                        }),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(2.0))
                        .child(
                            div()
                                .id(filter_id)
                                .px(px(6.0))
                                .py(px(2.0))
                                .rounded(px(6.0))
                                .text_size(px(11.5))
                                .text_color(if is_filtered { theme.cyan } else { theme.dim })
                                .hover(move |s| s.bg(theme.sunk))
                                .on_click(cx.listener(move |this, _ev, _window, cx| {
                                    cx.stop_propagation();
                                    this.toolbar_popover = None;
                                    this.store.update(cx, |s, cx| {
                                        s.selected_branch_filter =
                                            if s.selected_branch_filter.as_deref()
                                                == Some(name_filter.as_str())
                                            {
                                                None
                                            } else {
                                                Some(name_filter.clone())
                                            };
                                        s.refresh_repo_data(RefreshScopes::ALL, cx);
                                    });
                                }))
                                .child("Filtre"),
                        )
                        .when(!is_remote && !is_tag, |el| {
                            el.child(
                                icon_button(rename_id, "pencil", ButtonTone::Quiet, theme)
                                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                                        cx.stop_propagation();
                                        this.toolbar_popover = None;
                                        this.open_modal(
                                            ActiveModal::BranchRename(name_rename.clone()),
                                            cx,
                                        );
                                    })),
                            )
                            .when(!is_head, |el2| {
                                el2.child(
                                    icon_button(del_id, "trash-2", ButtonTone::Danger, theme)
                                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                                            cx.stop_propagation();
                                            this.toolbar_popover = None;
                                            this.open_modal(
                                                ActiveModal::DeleteBranchConfirm {
                                                    name: name_del.clone(),
                                                    force: false,
                                                },
                                                cx,
                                            );
                                        })),
                                )
                            })
                        }),
                )
                .into_any_element(),
        );
    }

    div()
        .id("branch-popover-card")
        .absolute()
        .top(px(64.0))
        .right(px(220.0))
        .w(px(360.0))
        .max_h(px(460.0))
        .p(px(12.0))
        .rounded(px(18.0))
        .bg(theme.surface)
        .border_1()
        .border_color(theme.glass_border)
        .shadow_lg()
        .occlude()
        .on_mouse_down(MouseButton::Left, |_ev, _window, cx| {
            cx.stop_propagation();
        })
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(11.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.dim)
                        .child(format!("DALLAR ({})", branches.len())),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(px(6.0))
                        .child(
                            button_with_icon(
                                "popover-new-branch",
                                "plus",
                                "Yeni Dal",
                                ButtonTone::Secondary,
                                ButtonSize::Sm,
                                theme,
                            )
                            .on_click(cx.listener(
                                |this, _ev, _window, cx| {
                                    this.toolbar_popover = None;
                                    this.open_modal(ActiveModal::BranchCreate, cx);
                                },
                            )),
                        )
                        .child(
                            button_with_icon(
                                "popover-merge-branch",
                                "git-merge",
                                "Birleştir",
                                ButtonTone::Secondary,
                                ButtonSize::Sm,
                                theme,
                            )
                            .on_click(cx.listener(
                                |this, _ev, _window, cx| {
                                    this.toolbar_popover = None;
                                    this.open_modal(ActiveModal::Merge, cx);
                                },
                            )),
                        ),
                ),
        )
        .child(
            div()
                .id("branch-popover-scroll")
                .flex()
                .flex_col()
                .gap(px(2.0))
                .overflow_y_scroll()
                .max_h(px(340.0))
                .children(rows),
        )
        .into_any_element()
}

fn render_remote_popover(
    app: &mut DifferApp,
    window: &mut Window,
    cx: &mut Context<DifferApp>,
) -> AnyElement {
    let store = app.store.read(cx);
    let theme = store.theme;
    let remotes = store.remotes.clone();
    let selected = store.selected_remote.clone();
    let name_in = app.remote_name_input.clone();
    let url_in = app.remote_url_input.clone();

    let mut rows: Vec<AnyElement> = Vec::new();
    for (idx, rem) in remotes.iter().enumerate() {
        let rname = rem.name.clone();
        let rname_fetch = rem.name.clone();
        let is_sel = selected.as_deref() == Some(rem.name.as_str());
        let id: SharedString = format!("remote-row-{}", idx).into();
        let fetch_id: SharedString = format!("remote-fetch-{}", idx).into();

        rows.push(
            div()
                .id(id)
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .px(px(8.0))
                .py(px(6.0))
                .rounded(px(10.0))
                .cursor_pointer()
                .bg(if is_sel {
                    theme.selection_bg
                } else {
                    gpui::transparent_black()
                })
                .hover(move |s| s.bg(theme.raised))
                .on_click(cx.listener(move |this, _ev, _window, cx| {
                    this.toolbar_popover = None;
                    this.store.update(cx, |s, cx| {
                        s.selected_remote = Some(rname.clone());
                        if let Some(repo) = s.repo.as_ref() {
                            let path = repo.path.clone();
                            s.prefs.set_repo_remote(&path, Some(rname.clone()));
                            s.persist_prefs(cx);
                        }
                        s.refresh_repo_data(RefreshScopes::ALL, cx);
                    });
                }))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(8.0))
                        .min_w_0()
                        .flex_1()
                        .child(icon("server", 14.0, theme.dim))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .min_w_0()
                                .flex_1()
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.bright)
                                        .child(rem.name.clone()),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.5))
                                        .text_color(theme.dim)
                                        .truncate()
                                        .child(rem.url.clone()),
                                ),
                        ),
                )
                .child(
                    button_base(fetch_id, "Fetch", ButtonTone::Secondary, theme).on_click(
                        cx.listener(move |this, _ev, _window, cx| {
                            cx.stop_propagation();
                            this.toolbar_popover = None;
                            this.store.update(cx, |s, cx| {
                                s.fetch_active_remote(Some(rname_fetch.clone()), cx);
                            });
                        }),
                    ),
                )
                .into_any_element(),
        );
    }

    div()
        .id("remote-popover-card")
        .absolute()
        .top(px(64.0))
        .right(px(120.0))
        .w(px(340.0))
        .max_h(px(460.0))
        .p(px(12.0))
        .rounded(px(18.0))
        .bg(theme.surface)
        .border_1()
        .border_color(theme.glass_border)
        .shadow_lg()
        .occlude()
        .on_mouse_down(MouseButton::Left, |_ev, _window, cx| {
            cx.stop_propagation();
        })
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(
            div()
                .text_size(px(11.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.dim)
                .child("UZAK DEPOLAR"),
        )
        .children(rows)
        .child(
            div()
                .pt(px(8.0))
                .border_t_1()
                .border_color(theme.line)
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(name_in.update(cx, |i, cx| {
                    i.render_themed(theme, 32.0, window, cx).into_any_element()
                }))
                .child(url_in.update(cx, |i, cx| {
                    i.render_themed(theme, 32.0, window, cx).into_any_element()
                }))
                .child(
                    button_with_icon(
                        "remote-add-submit",
                        "plus",
                        "Remote Ekle",
                        ButtonTone::Primary,
                        ButtonSize::Sm,
                        theme,
                    )
                    .on_click(cx.listener(|this, _ev, _window, cx| {
                        this.submit_add_remote(cx);
                    })),
                ),
        )
        .into_any_element()
}
