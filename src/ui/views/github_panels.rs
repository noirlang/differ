//! GitHub integration panels (Issues, Pull Requests with diff/commits/merge/create, and Actions logs).

use gpui::{div, prelude::*, px, AnyElement, Context, FontWeight, SharedString, Window};

use crate::core::format::format_iso_relative_time;
use crate::core::models::{AppView, DiffViewMode, MergeMethod};
use crate::ui::components::markdown::render_markdown;
use crate::ui::components::widgets::{button_base, empty_state, pill, ButtonTone};
use crate::ui::root::{ActiveModal, DifferApp};
use crate::ui::views::detail_pane::render_diff_file_block;

pub fn render_github_panels(
    app: &mut DifferApp,
    _window: &mut Window,
    cx: &mut Context<DifferApp>,
) -> AnyElement {
    let store = app.store.read(cx);
    let theme = store.theme;
    let mode = store.active_view;
    let merge_method = store.prefs.settings.merge_method;

    let auth = app.gh_auth.clone();
    let loading = app.gh_loading;

    if let Some(ref a) = auth {
        if !a.authenticated {
            return div()
                .flex()
                .flex_col()
                .flex_1()
                .items_center()
                .justify_center()
                .p(px(24.0))
                .child(empty_state(
                    "GitHub CLI (gh) oturumu açık değil",
                    "Terminalde `gh auth login` komutunu çalıştırıp ardından Yenile butonuna basın.",
                    theme,
                ))
                .child(
                    div().pt(px(10.0)).child(
                        button_base("gh-retry-auth", "Tekrar Kontrol Et", ButtonTone::Primary, theme)
                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                this.refresh_github_view(cx);
                            })),
                    ),
                )
                .into_any_element();
        }
    }

    let panel_inner = match mode {
        AppView::Issues => render_issues_panel(app, loading, theme, cx),
        AppView::Prs => render_prs_panel(app, loading, merge_method, theme, cx),
        AppView::Actions => render_actions_panel(app, loading, theme, cx),
        AppView::History => div().into_any_element(),
    };

    div()
        .flex()
        .flex_row()
        .flex_1()
        .min_w_0()
        .h_full()
        .rounded(px(16.0))
        .bg(theme.surface)
        .border_1()
        .border_color(theme.line)
        .overflow_hidden()
        .child(panel_inner)
        .into_any_element()
}

fn render_issues_panel(
    app: &mut DifferApp,
    loading: bool,
    theme: crate::ui::theme::Theme,
    cx: &mut Context<DifferApp>,
) -> AnyElement {
    let filter = app.gh_issue_filter;
    let issues = app.gh_issues.clone();
    let selected = app.gh_selected_issue.clone();

    let filter_bar = div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .p(px(10.0))
        .border_b_1()
        .border_color(theme.line)
        .bg(theme.surface)
        .child(div().flex().flex_row().gap(px(4.0)).children(
            ["open", "closed", "all"].into_iter().map(|f| {
                let active = filter == f;
                let id: SharedString = format!("issue-filter-{}", f).into();
                button_base(
                    id,
                    match f {
                        "open" => "Açık",
                        "closed" => "Kapalı",
                        _ => "Tümü",
                    },
                    if active {
                        ButtonTone::Primary
                    } else {
                        ButtonTone::Quiet
                    },
                    theme,
                )
                .on_click(cx.listener(move |this, _ev, _window, cx| {
                    this.gh_issue_filter = f;
                    this.refresh_github_view(cx);
                }))
            }),
        ))
        .child(
            button_base("issue-refresh", "Yenile", ButtonTone::Secondary, theme).on_click(
                cx.listener(|this, _ev, _window, cx| {
                    this.refresh_github_view(cx);
                }),
            ),
        );

    let list_col = div()
        .id("gh-issues-list")
        .flex()
        .flex_col()
        .w(px(340.0))
        .h_full()
        .border_r_1()
        .border_color(theme.line)
        .overflow_y_scroll()
        .child(filter_bar)
        .child(if loading && issues.is_empty() {
            div()
                .p(px(16.0))
                .child(empty_state("Issues yükleniyor...", "", theme))
        } else if issues.is_empty() {
            div()
                .p(px(16.0))
                .child(empty_state("Issue bulunamadı", "", theme))
        } else {
            div()
                .flex()
                .flex_col()
                .children(issues.iter().enumerate().map(|(i, iss)| {
                    let iss_clone = iss.clone();
                    let is_sel = selected.as_ref().is_some_and(|s| s.number == iss.number);
                    let id: SharedString = format!("gh-issue-row-{}", i).into();
                    div()
                        .id(id)
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .p(px(10.0))
                        .border_b_1()
                        .border_color(theme.line)
                        .bg(if is_sel { theme.selection_bg } else { theme.bg })
                        .cursor_pointer()
                        .hover(move |s| s.bg(theme.hover_bg))
                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                            this.gh_selected_issue = Some(iss_clone.clone());
                            cx.notify();
                        }))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.bright)
                                .child(format!("#{} {}", iss.number, iss.title)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(6.0))
                                .text_xs()
                                .text_color(theme.dim)
                                .child(iss.author.clone())
                                .child(format_iso_relative_time(&iss.updated_at)),
                        )
                }))
        });

    let detail_col = div()
        .id("gh-issue-detail")
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .h_full()
        .p(px(16.0))
        .gap(px(12.0))
        .overflow_y_scroll()
        .child(if let Some(iss) = selected {
            let url = iss.url.clone();
            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_base()
                                .font_weight(FontWeight::BOLD)
                                .text_color(theme.bright)
                                .child(format!("#{} {}", iss.number, iss.title)),
                        )
                        .child(
                            button_base(
                                "open-issue-url",
                                "GitHub'da Aç ↗",
                                ButtonTone::Secondary,
                                theme,
                            )
                            .on_click(cx.listener(
                                move |_this, _ev, _window, cx| {
                                    cx.open_url(&url);
                                },
                            )),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(px(6.0))
                        .child(pill(iss.state.clone(), theme.green, theme.diff_add_bg))
                        .child(div().text_xs().text_color(theme.dim).child(iss.author)),
                )
                .child(render_markdown(&iss.body, theme))
        } else {
            div().child(empty_state(
                "Issue seçilmedi",
                "Soldan bir issue seçin.",
                theme,
            ))
        });

    div()
        .flex()
        .flex_row()
        .flex_1()
        .min_w_0()
        .h_full()
        .child(list_col)
        .child(detail_col)
        .into_any_element()
}

fn render_prs_panel(
    app: &mut DifferApp,
    loading: bool,
    merge_method: MergeMethod,
    theme: crate::ui::theme::Theme,
    cx: &mut Context<DifferApp>,
) -> AnyElement {
    let filter = app.gh_pr_filter;
    let prs = app.gh_prs.clone();
    let selected = app.gh_selected_pr.clone();
    let pr_commits = app.gh_pr_commits.clone();
    let pr_diff_files = app.gh_pr_diff_files.clone();
    let pr_detail_loading = app.gh_pr_detail_loading;

    let filter_bar = div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .p(px(10.0))
        .border_b_1()
        .border_color(theme.line)
        .bg(theme.surface)
        .child(div().flex().flex_row().gap(px(4.0)).children(
            ["open", "merged", "closed", "all"].into_iter().map(|f| {
                let active = filter == f;
                let id: SharedString = format!("pr-filter-{}", f).into();
                button_base(
                    id,
                    match f {
                        "open" => "Açık",
                        "merged" => "Birleşmiş",
                        "closed" => "Kapalı",
                        _ => "Tümü",
                    },
                    if active {
                        ButtonTone::Primary
                    } else {
                        ButtonTone::Quiet
                    },
                    theme,
                )
                .on_click(cx.listener(move |this, _ev, _window, cx| {
                    this.gh_pr_filter = f;
                    this.refresh_github_view(cx);
                }))
            }),
        ))
        .child(
            button_base("pr-create-btn", "+ Yeni PR", ButtonTone::Primary, theme).on_click(
                cx.listener(|this, _ev, _window, cx| {
                    this.open_modal(ActiveModal::CreatePr, cx);
                }),
            ),
        );

    let list_col = div()
        .id("gh-prs-list")
        .flex()
        .flex_col()
        .w(px(340.0))
        .h_full()
        .border_r_1()
        .border_color(theme.line)
        .overflow_y_scroll()
        .child(filter_bar)
        .child(if loading && prs.is_empty() {
            div()
                .p(px(16.0))
                .child(empty_state("PR listesi yükleniyor...", "", theme))
        } else if prs.is_empty() {
            div()
                .p(px(16.0))
                .child(empty_state("Pull Request bulunamadı", "", theme))
        } else {
            div()
                .flex()
                .flex_col()
                .children(prs.iter().enumerate().map(|(i, pr)| {
                    let pr_clone = pr.clone();
                    let is_sel = selected.as_ref().is_some_and(|s| s.number == pr.number);
                    let id: SharedString = format!("gh-pr-row-{}", i).into();
                    div()
                        .id(id)
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .p(px(10.0))
                        .border_b_1()
                        .border_color(theme.line)
                        .bg(if is_sel { theme.selection_bg } else { theme.bg })
                        .cursor_pointer()
                        .hover(move |s| s.bg(theme.hover_bg))
                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                            this.select_github_pr(pr_clone.clone(), cx);
                        }))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.bright)
                                .child(format!("#{} {}", pr.number, pr.title)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(6.0))
                                .text_xs()
                                .text_color(theme.dim)
                                .child(format!("{} → {}", pr.head_ref, pr.base_ref)),
                        )
                }))
        });

    let detail_col = div()
        .id("gh-pr-detail")
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .h_full()
        .p(px(16.0))
        .gap(px(12.0))
        .overflow_y_scroll()
        .child(if let Some(pr) = selected {
            let url = pr.url.clone();
            let pr_num = pr.number;
            let diff_blocks: Vec<AnyElement> = pr_diff_files
                .iter()
                .enumerate()
                .map(|(i, f)| {
                    render_diff_file_block(f, i + 1000, DiffViewMode::Unified, false, theme, cx)
                })
                .collect();

            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        .child(
                            div()
                                .text_base()
                                .font_weight(FontWeight::BOLD)
                                .text_color(theme.bright)
                                .child(format!("#{} {}", pr.number, pr.title)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .gap(px(6.0))
                                .when(pr.state.eq_ignore_ascii_case("OPEN"), |el| {
                                    el.child(
                                        button_base(
                                            "gh-pr-merge-btn",
                                            format!("Birleştir ({})", merge_method.as_str()),
                                            ButtonTone::Primary,
                                            theme,
                                        )
                                        .on_click(
                                            cx.listener(move |this, _ev, _window, cx| {
                                                this.merge_github_pr(pr_num, merge_method, cx);
                                            }),
                                        ),
                                    )
                                })
                                .child(
                                    button_base(
                                        "open-pr-url",
                                        "GitHub'da Aç ↗",
                                        ButtonTone::Secondary,
                                        theme,
                                    )
                                    .on_click(cx.listener(
                                        move |_this, _ev, _window, cx| {
                                            cx.open_url(&url);
                                        },
                                    )),
                                ),
                        ),
                )
                .child(render_markdown(&pr.body, theme))
                .when(!pr_commits.is_empty(), |el| {
                    el.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .p(px(10.0))
                            .rounded(px(8.0))
                            .bg(theme.surface)
                            .border_1()
                            .border_color(theme.line)
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.dim)
                                    .child(format!("COMMITLER ({})", pr_commits.len())),
                            )
                            .children(pr_commits.iter().map(|c| {
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap(px(8.0))
                                    .text_xs()
                                    .child(
                                        div()
                                            .text_color(theme.cyan)
                                            .child(c.oid.chars().take(7).collect::<String>()),
                                    )
                                    .child(
                                        div()
                                            .text_color(theme.bright)
                                            .child(c.message_headline.clone()),
                                    )
                            })),
                    )
                })
                .child(if pr_detail_loading {
                    div()
                        .text_xs()
                        .text_color(theme.dim)
                        .child("PR diff yükleniyor...")
                } else {
                    div().flex().flex_col().gap(px(8.0)).children(diff_blocks)
                })
        } else {
            div().child(empty_state(
                "Pull Request seçilmedi",
                "Soldan bir PR seçin veya yeni PR oluşturun.",
                theme,
            ))
        });

    div()
        .flex()
        .flex_row()
        .flex_1()
        .min_w_0()
        .h_full()
        .child(list_col)
        .child(detail_col)
        .into_any_element()
}

fn render_actions_panel(
    app: &mut DifferApp,
    loading: bool,
    theme: crate::ui::theme::Theme,
    cx: &mut Context<DifferApp>,
) -> AnyElement {
    let actions = app.gh_actions.clone();
    let selected = app.gh_selected_action.clone();
    let log = app.gh_action_log.clone();
    let log_loading = app.gh_log_loading;

    let list_col = div()
        .id("gh-actions-list")
        .flex()
        .flex_col()
        .w(px(340.0))
        .h_full()
        .border_r_1()
        .border_color(theme.line)
        .overflow_y_scroll()
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .p(px(10.0))
                .border_b_1()
                .border_color(theme.line)
                .bg(theme.surface)
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.dim)
                        .child("GITHUB ACTIONS"),
                )
                .child(
                    button_base("actions-refresh", "Yenile", ButtonTone::Secondary, theme)
                        .on_click(cx.listener(|this, _ev, _window, cx| {
                            this.refresh_github_view(cx);
                        })),
                ),
        )
        .child(if loading && actions.is_empty() {
            div()
                .p(px(16.0))
                .child(empty_state("İş akışları yükleniyor...", "", theme))
        } else if actions.is_empty() {
            div()
                .p(px(16.0))
                .child(empty_state("Action kaydı yok", "", theme))
        } else {
            div()
                .flex()
                .flex_col()
                .children(actions.iter().enumerate().map(|(i, act)| {
                    let act_clone = act.clone();
                    let is_sel = selected.as_ref().is_some_and(|s| s.id == act.id);
                    let color = match act.conclusion.as_str() {
                        "success" => theme.green,
                        "failure" => theme.red,
                        _ => theme.yellow,
                    };
                    let id: SharedString = format!("gh-act-row-{}", i).into();
                    div()
                        .id(id)
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .p(px(10.0))
                        .border_b_1()
                        .border_color(theme.line)
                        .bg(if is_sel { theme.selection_bg } else { theme.bg })
                        .cursor_pointer()
                        .hover(move |s| s.bg(theme.hover_bg))
                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                            this.select_github_action(act_clone.clone(), cx);
                        }))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(6.0))
                                .child(pill(
                                    if act.conclusion.is_empty() {
                                        act.status.clone()
                                    } else {
                                        act.conclusion.clone()
                                    },
                                    color,
                                    theme.raised,
                                ))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.bright)
                                        .truncate()
                                        .child(act.workflow_name.clone()),
                                ),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.dim)
                                .truncate()
                                .child(format!("{} • {}", act.branch, act.head_commit_message)),
                        )
                }))
        });

    let log_col = div()
        .id("gh-action-log")
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .h_full()
        .p(px(14.0))
        .gap(px(10.0))
        .overflow_y_scroll()
        .child(if let Some(act) = selected {
            let url = act.url.clone();
            div()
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
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.bright)
                                .child(format!("{} (#{})", act.workflow_name, act.id)),
                        )
                        .child(
                            button_base(
                                "open-act-url",
                                "GitHub'da Aç ↗",
                                ButtonTone::Secondary,
                                theme,
                            )
                            .on_click(cx.listener(
                                move |_this, _ev, _window, cx| {
                                    cx.open_url(&url);
                                },
                            )),
                        ),
                )
                .child(if log_loading {
                    div()
                        .text_xs()
                        .text_color(theme.dim)
                        .child("Loglar indiriliyor...")
                } else {
                    div()
                        .p(px(10.0))
                        .rounded(px(8.0))
                        .bg(theme.sunk)
                        .text_xs()
                        .text_color(theme.fg)
                        .child(if log.is_empty() {
                            "Log içeriği boş.".to_string()
                        } else {
                            log
                        })
                })
        } else {
            div().child(empty_state(
                "İş akışı seçilmedi",
                "Logları görmek için soldan bir çalışma seçin.",
                theme,
            ))
        });

    div()
        .flex()
        .flex_row()
        .flex_1()
        .min_w_0()
        .h_full()
        .child(list_col)
        .child(log_col)
        .into_any_element()
}
