//! Virtualized commit history pane — 1:1 visual parity with original `HistoryPane.tsx` + `CommitGraphSvg.tsx`.

use std::rc::Rc;

use gpui::{
    canvas, div, point, prelude::*, px, uniform_list, AnyElement, Bounds, Context, FontWeight,
    PathBuilder, Point, SharedString, Window,
};

use crate::core::format::{format_relative_time, parse_commit_message};
use crate::core::graph::GraphNode;
use crate::state::app_store::{RefreshScopes, MAX_COMMITS, PAGE_SIZE};
use crate::ui::assets::{icon, FONT_MONO};
use crate::ui::components::widgets::{
    button_base, button_with_icon, empty_state_with_icon, pill, pill_with_icon, ButtonSize,
    ButtonTone,
};
use crate::ui::root::{ActiveModal, DifferApp};
use crate::ui::theme::Theme;

const LANE_WIDTH: f32 = 11.0;
const PAD_LEFT: f32 = 12.0;
const PAD_RIGHT: f32 = 10.0;
const MAX_LANES: usize = 12;
const ROW_H: f32 = 52.0;

pub fn render_history_pane(
    app: &mut DifferApp,
    _window: &mut Window,
    cx: &mut Context<DifferApp>,
) -> AnyElement {
    let store = app.store.read(cx);
    let theme = store.theme;
    let commits_rc = store.commits.clone();
    let branches = &store.branches;
    let graph_rc = store.commit_graph.clone();
    let ref_map = store.commit_refs.clone();
    let selected_id = store.selected_commit_id.clone();
    let loading = store.commits_loading;
    let conflict_count = store.conflict_count();
    let branch_filter = store.selected_branch_filter.clone();
    let search_query = store.search_query.clone();
    let commit_limit = store.commit_limit;
    let current_branch = store
        .repo
        .as_ref()
        .map(|r| r.current_branch.clone())
        .unwrap_or_default();

    let head_commit_id = branches
        .iter()
        .find(|b| b.is_head)
        .map(|b| b.commit_id.clone());

    let total_commits = commits_rc.len();
    let can_load_more = total_commits >= commit_limit && commit_limit < MAX_COMMITS;

    let mut header_banners: Vec<AnyElement> = Vec::new();

    if conflict_count > 0 {
        header_banners.push(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .px(px(12.0))
                .py(px(9.0))
                .rounded(px(11.0))
                .bg(theme.red_soft)
                .border_1()
                .border_color(theme.red)
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(8.0))
                        .child(icon("alert-triangle", 15.0, theme.red))
                        .child(
                            div()
                                .text_size(px(13.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.red)
                                .child(format!(
                                    "{} dosyada birleştirme çakışması var",
                                    conflict_count
                                )),
                        ),
                )
                .child(
                    button_base(
                        "banner-open-conflicts",
                        "Çakışmaları Çöz",
                        ButtonTone::Danger,
                        theme,
                    )
                    .on_click(cx.listener(|this, _ev, _window, cx| {
                        this.open_modal(ActiveModal::Conflict, cx);
                    })),
                )
                .into_any_element(),
        );
    }

    if branch_filter.is_some() || !search_query.trim().is_empty() {
        let mut chips = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(8.0))
            .px(px(12.0))
            .py(px(8.0))
            .rounded(px(11.0))
            .bg(theme.surface)
            .border_1()
            .border_color(theme.line);

        if let Some(ref bf) = branch_filter {
            chips = chips
                .child(pill_with_icon(
                    "git-branch",
                    bf.clone(),
                    theme.cyan,
                    theme.cyan_soft,
                ))
                .child(
                    button_with_icon(
                        "clear-branch-filter",
                        "x",
                        "Filtreyi kaldır",
                        ButtonTone::Quiet,
                        ButtonSize::Sm,
                        theme,
                    )
                    .on_click(cx.listener(|this, _ev, _window, cx| {
                        this.store.update(cx, |s, cx| {
                            s.selected_branch_filter = None;
                            s.refresh_repo_data(RefreshScopes::ALL, cx);
                        });
                    })),
                );
        }
        if !search_query.trim().is_empty() {
            chips = chips
                .child(pill_with_icon(
                    "search",
                    search_query.trim().to_string(),
                    theme.yellow,
                    theme.yellow_soft,
                ))
                .child(
                    button_with_icon(
                        "clear-search-filter",
                        "x",
                        "Temizle",
                        ButtonTone::Quiet,
                        ButtonSize::Sm,
                        theme,
                    )
                    .on_click(cx.listener(|this, _ev, _window, cx| {
                        this.search_input.update(cx, |i, cx| i.set_value("", cx));
                        this.store.update(cx, |s, cx| {
                            s.search_query.clear();
                            s.refresh_repo_data(RefreshScopes::ALL, cx);
                        });
                    })),
                );
        }
        header_banners.push(chips.into_any_element());
    }

    // Unmerged commits banner strip
    let unmerged_expanded = app.unmerged_expanded;
    let unmerged_commits = app.unmerged_commits.clone();
    let local_other_branches: Vec<String> = branches
        .iter()
        .filter(|b| !b.is_remote && !b.is_tag && b.name != current_branch)
        .map(|b| b.name.clone())
        .collect();

    if !local_other_branches.is_empty() {
        let compare_target = app
            .unmerged_target_branch
            .clone()
            .filter(|t| local_other_branches.contains(t))
            .unwrap_or_else(|| local_other_branches[0].clone());

        let mut bar = div()
            .flex()
            .flex_col()
            .rounded(px(11.0))
            .bg(theme.surface)
            .border_1()
            .border_color(theme.line)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .px(px(12.0))
                    .py(px(8.0))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(8.0))
                            .child(icon("git-merge", 14.0, theme.dim))
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.fg)
                                    .child(format!(
                                        "Birleştirilmemiş commitler ({} → {})",
                                        compare_target, current_branch
                                    )),
                            )
                            .when(!unmerged_commits.is_empty(), |el| {
                                el.child(pill(
                                    format!("{}", unmerged_commits.len()),
                                    theme.orange,
                                    theme.orange_soft,
                                ))
                            }),
                    )
                    .child(
                        button_base(
                            "toggle-unmerged-bar",
                            if unmerged_expanded {
                                "Gizle"
                            } else {
                                "Göster"
                            },
                            ButtonTone::Quiet,
                            theme,
                        )
                        .on_click(cx.listener(
                            move |this, _ev, _window, cx| {
                                this.unmerged_expanded = !this.unmerged_expanded;
                                if this.unmerged_expanded {
                                    this.load_unmerged_commits(compare_target.clone(), cx);
                                }
                                cx.notify();
                            },
                        )),
                    ),
            );

        if unmerged_expanded {
            let mut list_box = div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .px(px(10.0))
                .pb(px(10.0))
                .max_h(px(160.0))
                .id("unmerged-scroll")
                .overflow_y_scroll();

            if unmerged_commits.is_empty() {
                list_box = list_box.child(
                    div()
                        .text_size(px(12.0))
                        .text_color(theme.dim)
                        .child("Bu daldan alınacak birleştirilmemiş commit yok."),
                );
            } else {
                for (i, c) in unmerged_commits.iter().enumerate() {
                    let cid = c.id.clone();
                    let subject = parse_commit_message(&c.message).subject;
                    let btn_id: SharedString = format!("cherry-pick-{}", i).into();
                    list_box = list_box.child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap(px(8.0))
                            .px(px(8.0))
                            .py(px(5.0))
                            .rounded(px(8.0))
                            .bg(theme.sunk)
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(8.0))
                                    .min_w_0()
                                    .flex_1()
                                    .child(
                                        div()
                                            .font_family(FONT_MONO)
                                            .text_size(px(11.5))
                                            .text_color(theme.cyan)
                                            .child(c.short_id.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.5))
                                            .text_color(theme.bright)
                                            .truncate()
                                            .child(subject),
                                    ),
                            )
                            .child(
                                button_base(btn_id, "Cherry-Pick", ButtonTone::Secondary, theme)
                                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                                        this.cherry_pick_commit(cid.clone(), cx);
                                    })),
                            ),
                    );
                }
            }
            bar = bar.child(list_box);
        }
        header_banners.push(bar.into_any_element());
    }

    let list_body: AnyElement = if loading && total_commits == 0 {
        div()
            .p(px(20.0))
            .child(empty_state_with_icon(
                "history",
                "Commit geçmişi yükleniyor...",
                "Git deposu taranıyor.",
                theme,
            ))
            .into_any_element()
    } else if total_commits == 0 {
        div()
            .p(px(20.0))
            .child(empty_state_with_icon(
                "git-commit-horizontal",
                "Gösterilecek commit yok",
                "Bu filtreyle eşleşen commit bulunamadı veya depo henüz boş.",
                theme,
            ))
            .into_any_element()
    } else {
        let selected_rc = Rc::new(selected_id);
        let head_rc = Rc::new(head_commit_id);

        uniform_list(
            "commit-history-list",
            total_commits,
            cx.processor(move |_this, range: std::ops::Range<usize>, _window, cx| {
                let mut items = Vec::with_capacity(range.len());
                for idx in range {
                    let commit = &commits_rc[idx];
                    let is_selected = selected_rc.as_deref() == Some(commit.id.as_str());
                    let is_head = head_rc.as_deref() == Some(commit.id.as_str());
                    let node = graph_rc.get(&commit.id).cloned();
                    let refs = ref_map.get(&commit.id).cloned().unwrap_or_default();
                    let parsed = parse_commit_message(&commit.message);
                    let rel_time = format_relative_time(commit.timestamp);

                    let commit_id_click = commit.id.clone();
                    let commit_for_amend = commit.clone();
                    let row_id: SharedString = format!("commit-row-{}", idx).into();
                    let amend_id: SharedString = format!("commit-amend-{}", idx).into();

                    let cols = node
                        .as_ref()
                        .map(|n| n.total_cols.min(MAX_LANES))
                        .unwrap_or(1)
                        .max(1);
                    let graph_width = PAD_LEFT + ((cols - 1) as f32) * LANE_WIDTH + PAD_RIGHT;
                    let graph_canvas = render_graph_cell(node, is_head, theme, graph_width);

                    let mut badges = div().flex().flex_row().items_center().gap(px(4.0));
                    for b in refs.iter().take(3) {
                        let (iname, fg, bg) = if b.is_head {
                            ("git-branch", theme.green, theme.green_soft)
                        } else if b.is_tag {
                            ("tag", theme.yellow, theme.yellow_soft)
                        } else if b.is_remote {
                            ("globe", theme.dim, theme.sunk)
                        } else {
                            ("git-branch", theme.cyan, theme.cyan_soft)
                        };
                        badges = badges.child(pill_with_icon(iname, b.name.clone(), fg, bg));
                    }
                    if commit.is_unpushed {
                        badges = badges.child(pill_with_icon(
                            "arrow-up",
                            "yerel",
                            theme.orange,
                            theme.orange_soft,
                        ));
                    }

                    let row = div()
                        .id(row_id)
                        .relative()
                        .flex()
                        .flex_row()
                        .items_center()
                        .w_full()
                        .h(px(ROW_H))
                        .pr(px(10.0))
                        .pl(px(6.0))
                        .gap(px(6.0))
                        .border_b_1()
                        .border_color(theme.line_subtle)
                        .bg(if is_selected {
                            theme.selection_bg
                        } else {
                            theme.bg
                        })
                        .cursor_pointer()
                        .hover(move |s| if is_selected { s } else { s.bg(theme.hover_bg) })
                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                            this.select_commit(commit_id_click.clone(), cx);
                        }))
                        // Left 3px accent bar on selected commit (matching .commit-row[data-selected='true']::before)
                        .when(is_selected, |el| {
                            el.child(
                                div()
                                    .absolute()
                                    .left_0()
                                    .top(px(4.0))
                                    .bottom(px(4.0))
                                    .w(px(3.0))
                                    .rounded_r(px(3.0))
                                    .bg(theme.accent),
                            )
                        })
                        .child(graph_canvas)
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .justify_center()
                                .flex_1()
                                .min_w_0()
                                .gap(px(3.0))
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap(px(6.0))
                                        .min_w_0()
                                        .child(badges)
                                        .child(
                                            div()
                                                .text_size(px(13.5))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(theme.bright)
                                                .truncate()
                                                .flex_1()
                                                .child(parsed.subject),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap(px(8.0))
                                        .text_size(px(11.5))
                                        .text_color(theme.dim)
                                        // Distinct Noir .commit-sha pill box
                                        .child(
                                            div()
                                                .font_family(FONT_MONO)
                                                .text_size(px(11.5))
                                                .text_color(theme.fg)
                                                .bg(theme.sunk)
                                                .border_1()
                                                .border_color(theme.line)
                                                .rounded(px(5.0))
                                                .px(px(6.0))
                                                .py(px(1.0))
                                                .child(commit.short_id.clone()),
                                        )
                                        .child(div().truncate().child(commit.author_name.clone()))
                                        .child(div().child(rel_time)),
                                ),
                        )
                        .when(is_head, |el| {
                            el.child(
                                button_with_icon(
                                    amend_id,
                                    "pencil",
                                    "Amend",
                                    ButtonTone::Secondary,
                                    ButtonSize::Sm,
                                    theme,
                                )
                                .on_click(cx.listener(
                                    move |this, _ev, _window, cx| {
                                        cx.stop_propagation();
                                        this.start_amend_commit(commit_for_amend.clone(), cx);
                                    },
                                )),
                            )
                        });

                    items.push(row);
                }
                items
            }),
        )
        .flex_1()
        .size_full()
        .into_any_element()
    };

    // Rounded .panel-main container
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .h_full()
        .rounded(px(16.0))
        .bg(theme.bg)
        .border_1()
        .border_color(theme.line)
        .overflow_hidden()
        .when(!header_banners.is_empty(), |el| {
            el.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .px(px(12.0))
                    .pt(px(10.0))
                    .pb(px(6.0))
                    .children(header_banners),
            )
        })
        .child(div().flex_1().min_h_0().w_full().child(list_body))
        .when(can_load_more, |el| {
            el.child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .p(px(8.0))
                    .border_t_1()
                    .border_color(theme.line)
                    .child(
                        button_base(
                            "history-load-more",
                            format!("Daha fazla yükle (+{})", PAGE_SIZE),
                            ButtonTone::Secondary,
                            theme,
                        )
                        .on_click(cx.listener(|this, _ev, _window, cx| {
                            this.store.update(cx, |s, cx| {
                                s.commit_limit = (s.commit_limit + PAGE_SIZE).min(MAX_COMMITS);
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
                            });
                        })),
                    ),
            )
        })
        .into_any_element()
}

fn render_graph_cell(
    node: Option<GraphNode>,
    is_head: bool,
    theme: Theme,
    width: f32,
) -> AnyElement {
    canvas(
        |_bounds, _window, _cx| (),
        move |bounds: Bounds<gpui::Pixels>, _, window, _cx| {
            let Some(ref n) = node else {
                return;
            };
            let x_of = |col: usize| -> gpui::Pixels {
                bounds.origin.x + px(PAD_LEFT + (col.min(MAX_LANES - 1) as f32) * LANE_WIDTH)
            };
            let top_y = bounds.origin.y;
            let mid_y = bounds.origin.y + bounds.size.height * 0.5;
            let bot_y = bounds.origin.y + bounds.size.height;

            let draw_curve = |window: &mut Window,
                              from: Point<gpui::Pixels>,
                              to: Point<gpui::Pixels>,
                              color: gpui::Hsla| {
                let mut pb = PathBuilder::stroke(px(2.0));
                pb.move_to(from);
                if (from.x - to.x).abs() < px(0.5) {
                    pb.line_to(to);
                } else {
                    let cy = (from.y + to.y) * 0.5;
                    pb.cubic_bezier_to(to, point(from.x, cy), point(to.x, cy));
                }
                if let Ok(path) = pb.build() {
                    window.paint_path(path, color);
                }
            };

            for link in &n.passing {
                let c = theme.graph_lane_color(link.color_index);
                draw_curve(
                    window,
                    point(x_of(link.from_col), top_y),
                    point(x_of(link.to_col), bot_y),
                    c,
                );
            }
            for link in &n.incoming {
                let c = theme.graph_lane_color(link.color_index);
                draw_curve(
                    window,
                    point(x_of(link.from_col), top_y),
                    point(x_of(link.to_col), mid_y),
                    c,
                );
            }
            for link in &n.outgoing {
                let c = theme.graph_lane_color(link.color_index);
                draw_curve(
                    window,
                    point(x_of(link.from_col), mid_y),
                    point(x_of(link.to_col), bot_y),
                    c,
                );
            }

            let cx_pt = x_of(n.col);
            let node_color = theme.graph_lane_color(n.color_index);

            let paint_circle_fill = |window: &mut Window, radius: f32, color: gpui::Hsla| {
                let r = px(radius);
                let mut p = PathBuilder::fill();
                p.move_to(point(cx_pt - r, mid_y));
                p.arc_to(point(r, r), px(0.0), false, true, point(cx_pt + r, mid_y));
                p.arc_to(point(r, r), px(0.0), false, true, point(cx_pt - r, mid_y));
                if let Ok(path) = p.build() {
                    window.paint_path(path, color);
                }
            };

            let paint_circle_stroke =
                |window: &mut Window, radius: f32, stroke_w: f32, color: gpui::Hsla| {
                    let r = px(radius);
                    let mut p = PathBuilder::stroke(px(stroke_w));
                    p.move_to(point(cx_pt - r, mid_y));
                    p.arc_to(point(r, r), px(0.0), false, true, point(cx_pt + r, mid_y));
                    p.arc_to(point(r, r), px(0.0), false, true, point(cx_pt - r, mid_y));
                    if let Ok(path) = p.build() {
                        window.paint_path(path, color);
                    }
                };

            // HEAD outer halo ring (r=7, accent 65%)
            if is_head {
                let mut halo = theme.accent;
                halo.a = 0.65;
                paint_circle_stroke(window, 7.0, 1.6, halo);
            }

            if n.is_merge {
                paint_circle_fill(window, 4.6, theme.bg);
                paint_circle_stroke(window, 4.6, 2.2, node_color);
                paint_circle_fill(window, 1.8, node_color);
            } else {
                paint_circle_fill(window, 5.2, theme.bg);
                paint_circle_fill(window, 4.0, node_color);
            }
        },
    )
    .w(px(width))
    .h_full()
    .flex_shrink_0()
    .into_any_element()
}
