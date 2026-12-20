//! Right detail pane — 120fps virtualized (`uniform_list` + `StyledText`) diff viewer
//! with off-thread syntax highlighting & word-level LCS diff, Worktree preview, and FileTreeView.

use std::collections::HashSet;

use gpui::{
    div, prelude::*, px, rgba, uniform_list, AnyElement, ClipboardItem, Context, FontWeight,
    HighlightStyle, SharedString, StyledText, Window,
};

use crate::core::diff_engine::{build_flat_diff_rows, FlatDiffRow, PreparedCodeCell};
use crate::core::format::{format_full_date, parse_commit_message};
use crate::core::models::{DiffFile, DiffViewMode, FileTreeEntry};
use crate::ui::assets::{file_type_icon, icon, FONT_MONO};
use crate::ui::components::widgets::{
    button_with_icon, empty_state_with_icon, icon_button, pill, ButtonSize, ButtonTone,
};
use crate::ui::root::{DetailTab, DifferApp};
use crate::ui::theme::{Theme, ThemeMode};

const DIFF_ROW_H: f32 = 24.0;

pub fn render_detail_pane(
    app: &mut DifferApp,
    window: &mut Window,
    cx: &mut Context<DifferApp>,
) -> AnyElement {
    let store = app.store.read(cx);
    let theme = store.theme;
    let width = store.prefs.settings.detail_width;
    let diff_mode = store.prefs.settings.diff_view_mode;
    let worktree_preview = store.worktree_preview_path.clone();
    let commit = store.selected_commit().cloned();

    let tab = app.detail_tab;
    let stats = app.detail_diff_stats;
    let flat_rows = app.detail_flat_rows.clone();
    let diff_loading = app.detail_diff_loading;
    let diff_error = app.detail_diff_error.clone();
    let file_tree = app.detail_file_tree.clone();
    let tree_loading = app.detail_tree_loading;
    let selected_tree_file = app.detail_selected_file_path.clone();
    let selected_file_content = app.detail_selected_file_content.clone();
    let expanded_dirs = app.expanded_tree_dirs.clone();
    let filter_input = app.diff_filter_input.clone();

    let header: AnyElement = if let Some(ref wt_path) = worktree_preview {
        div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .px(px(16.0))
            .py(px(12.0))
            .border_b_1()
            .border_color(theme.line)
            .bg(theme.surface)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .min_w_0()
                    .flex_1()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(6.0))
                            .child(icon("eye", 13.0, theme.orange))
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.orange)
                                    .child("ÇALIŞMA ALANI ÖNİZLEME"),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(14.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.bright)
                            .truncate()
                            .child(wt_path.clone()),
                    ),
            )
            .child(
                button_with_icon(
                    "exit-wt-preview",
                    "arrow-left",
                    "Commit'e Dön",
                    ButtonTone::Secondary,
                    ButtonSize::Sm,
                    theme,
                )
                .on_click(cx.listener(|this, _ev, _window, cx| {
                    this.preview_worktree_file(None, cx);
                })),
            )
            .into_any_element()
    } else if let Some(ref c) = commit {
        let parsed = parse_commit_message(&c.message);
        let full_date = format_full_date(c.timestamp);
        let sha_copy = c.id.clone();

        let mut parent_buttons: Vec<AnyElement> = Vec::new();
        for (i, pid) in c.parent_ids.iter().enumerate() {
            let target_id = pid.clone();
            let short: String = pid.chars().take(7).collect();
            let btn_id: SharedString = format!("parent-nav-{}", i).into();
            parent_buttons.push(
                button_with_icon(
                    btn_id,
                    "corner-up-left",
                    short,
                    ButtonTone::Quiet,
                    ButtonSize::Sm,
                    theme,
                )
                .on_click(cx.listener(move |this, _ev, _window, cx| {
                    this.select_commit(target_id.clone(), cx);
                }))
                .into_any_element(),
            );
        }

        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .px(px(16.0))
            .pt(px(14.0))
            .pb(px(10.0))
            .border_b_1()
            .border_color(theme.line)
            .bg(theme.surface)
            .child(
                div()
                    .text_size(px(14.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.bright)
                    .child(parsed.subject),
            )
            .when(!parsed.body.is_empty(), |el| {
                el.child(
                    div()
                        .text_size(px(12.5))
                        .text_color(theme.fg)
                        .child(parsed.body),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.0))
                    .text_size(px(12.0))
                    .text_color(theme.dim)
                    .child(
                        button_with_icon(
                            "copy-commit-sha",
                            "copy",
                            c.short_id.clone(),
                            ButtonTone::Secondary,
                            ButtonSize::Sm,
                            theme,
                        )
                        .font_family(FONT_MONO)
                        .on_click(cx.listener(
                            move |this, _ev, _window, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(sha_copy.clone()));
                                this.store.update(cx, |s, cx| {
                                    s.push_toast(
                                        crate::state::app_store::ToastKind::Info,
                                        "Commit SHA panoya kopyalandı.",
                                        cx,
                                    );
                                });
                            },
                        )),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(4.0))
                            .child(icon("user", 12.0, theme.dim))
                            .child(div().text_color(theme.bright).child(c.author_name.clone())),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(4.0))
                            .child(icon("clock", 12.0, theme.dim))
                            .child(full_date),
                    )
                    .children(parent_buttons),
            )
            .into_any_element()
    } else {
        return div()
            .flex()
            .flex_col()
            .w(px(width))
            .h_full()
            .flex_shrink_0()
            .rounded(px(16.0))
            .bg(theme.surface)
            .border_1()
            .border_color(theme.line)
            .p(px(20.0))
            .justify_center()
            .child(empty_state_with_icon(
                "file-diff",
                "Commit seçilmedi",
                "Detayları görmek için soldaki listeden bir commit veya dosya seçin.",
                theme,
            ))
            .into_any_element();
    };

    let controls_bar = div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .px(px(14.0))
        .py(px(8.0))
        .bg(theme.surface)
        .border_b_1()
        .border_color(theme.line)
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(6.0))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(2.0))
                        .p(px(2.0))
                        .rounded(px(10.0))
                        .bg(theme.sunk)
                        .border_1()
                        .border_color(theme.line)
                        .child(
                            button_with_icon(
                                "detail-tab-diff",
                                "file-diff",
                                format!("Diff ({})", stats.files),
                                if tab == DetailTab::Diff {
                                    ButtonTone::Secondary
                                } else {
                                    ButtonTone::Quiet
                                },
                                ButtonSize::Sm,
                                theme,
                            )
                            .on_click(cx.listener(
                                |this, _ev, _window, cx| {
                                    this.detail_tab = DetailTab::Diff;
                                    cx.notify();
                                },
                            )),
                        )
                        .when(worktree_preview.is_none(), |el| {
                            el.child(
                                button_with_icon(
                                    "detail-tab-files",
                                    "folder-tree",
                                    "Dosyalar",
                                    if tab == DetailTab::Files {
                                        ButtonTone::Secondary
                                    } else {
                                        ButtonTone::Quiet
                                    },
                                    ButtonSize::Sm,
                                    theme,
                                )
                                .on_click(cx.listener(
                                    |this, _ev, _window, cx| {
                                        this.detail_tab = DetailTab::Files;
                                        this.load_selected_commit_tree(cx);
                                        cx.notify();
                                    },
                                )),
                            )
                        }),
                )
                .child(pill(
                    format!("+{}", stats.additions),
                    theme.green,
                    theme.green_soft,
                ))
                .child(pill(
                    format!("-{}", stats.deletions),
                    theme.red,
                    theme.red_soft,
                )),
        )
        .when(tab == DetailTab::Diff, |el| {
            el.child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(6.0))
                    .child(div().w(px(136.0)).child(filter_input.update(cx, |i, cx| {
                        i.render_themed(theme, 30.0, window, cx).into_any_element()
                    })))
                    .child(
                        button_with_icon(
                            "detail-toggle-diff-mode",
                            match diff_mode {
                                DiffViewMode::Unified => "rows-3",
                                DiffViewMode::Split => "columns-2",
                            },
                            match diff_mode {
                                DiffViewMode::Unified => "Unified",
                                DiffViewMode::Split => "Split",
                            },
                            ButtonTone::Secondary,
                            ButtonSize::Sm,
                            theme,
                        )
                        .on_click(cx.listener(|this, _ev, _window, cx| {
                            this.toggle_diff_view_mode(cx);
                        })),
                    ),
            )
        });

    let body: AnyElement = match tab {
        DetailTab::Diff => {
            if diff_loading {
                div()
                    .p(px(20.0))
                    .child(empty_state_with_icon(
                        "file-diff",
                        "Diff yükleniyor...",
                        "Değişiklikler arka planda hazırlanıyor.",
                        theme,
                    ))
                    .into_any_element()
            } else if let Some(err) = diff_error {
                div()
                    .p(px(20.0))
                    .child(empty_state_with_icon(
                        "alert-triangle",
                        "Diff alınamadı",
                        err,
                        theme,
                    ))
                    .into_any_element()
            } else if flat_rows.is_empty() {
                div()
                    .p(px(20.0))
                    .child(empty_state_with_icon(
                        "file-diff",
                        "Değişiklik yok",
                        "Bu görünümde gösterilecek diff satırı bulunamadı.",
                        theme,
                    ))
                    .into_any_element()
            } else {
                let row_count = flat_rows.len();
                uniform_list(
                    "detail-diff-uniform-list",
                    row_count,
                    cx.processor(move |_this, range: std::ops::Range<usize>, _window, cx| {
                        let mut items = Vec::with_capacity(range.len());
                        for idx in range {
                            items.push(render_flat_diff_row(&flat_rows[idx], idx, theme, cx));
                        }
                        items
                    }),
                )
                .flex_1()
                .size_full()
                .bg(theme.sunk)
                .into_any_element()
            }
        }
        DetailTab::Files => {
            if tree_loading {
                div()
                    .p(px(20.0))
                    .child(empty_state_with_icon(
                        "folder-tree",
                        "Dosya ağacı yükleniyor...",
                        "",
                        theme,
                    ))
                    .into_any_element()
            } else {
                let mut tree_rows = Vec::new();
                flatten_tree_rows(&file_tree, 0, &expanded_dirs, &mut tree_rows);
                let tree_el = div()
                    .id("file-tree-scroll")
                    .flex()
                    .flex_col()
                    .w(px(210.0))
                    .h_full()
                    .border_r_1()
                    .border_color(theme.line)
                    .p(px(8.0))
                    .gap(px(2.0))
                    .overflow_y_scroll()
                    .children(
                        tree_rows
                            .into_iter()
                            .enumerate()
                            .map(|(i, (entry, depth))| {
                                let path = entry.path.clone();
                                let is_dir = entry.is_dir;
                                let is_exp = expanded_dirs.contains(&path);
                                let is_sel = selected_tree_file.as_deref() == Some(path.as_str());
                                let row_id: SharedString = format!("tree-node-{}", i).into();

                                div()
                                    .id(row_id)
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(6.0))
                                    .pl(px((depth as f32) * 12.0 + 6.0))
                                    .pr(px(6.0))
                                    .py(px(5.0))
                                    .rounded(px(8.0))
                                    .cursor_pointer()
                                    .bg(if is_sel {
                                        theme.selection_bg
                                    } else {
                                        gpui::transparent_black()
                                    })
                                    .hover(move |s| s.bg(theme.raised))
                                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                                        if is_dir {
                                            if !this.expanded_tree_dirs.remove(&path) {
                                                this.expanded_tree_dirs.insert(path.clone());
                                            }
                                            cx.notify();
                                        } else {
                                            this.load_tree_file_content(path.clone(), cx);
                                        }
                                    }))
                                    .child(if is_dir {
                                        icon(
                                            if is_exp { "folder-open" } else { "folder" },
                                            14.0,
                                            theme.cyan,
                                        )
                                    } else {
                                        file_type_icon(&entry.path, 14.0, theme)
                                    })
                                    .child(
                                        div()
                                            .text_size(px(12.5))
                                            .text_color(if is_sel {
                                                theme.bright
                                            } else {
                                                theme.fg
                                            })
                                            .truncate()
                                            .child(entry.name.clone()),
                                    )
                            }),
                    );

                let viewer_el = div()
                    .id("file-content-scroll")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .p(px(12.0))
                    .overflow_y_scroll()
                    .child(if let Some(ref p) = selected_tree_file {
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(file_type_icon(p, 14.0, theme))
                                    .child(
                                        div()
                                            .font_family(FONT_MONO)
                                            .text_size(px(12.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(theme.bright)
                                            .child(p.clone()),
                                    ),
                            )
                            .child(
                                div()
                                    .p(px(12.0))
                                    .rounded(px(10.0))
                                    .bg(theme.sunk)
                                    .border_1()
                                    .border_color(theme.line)
                                    .font_family(FONT_MONO)
                                    .text_size(px(12.0))
                                    .line_height(px(19.0))
                                    .text_color(theme.fg)
                                    .child(selected_file_content.clone()),
                            )
                    } else {
                        div()
                            .text_size(px(12.5))
                            .text_color(theme.dim)
                            .child("İçeriğini görmek için ağaçtan bir dosya seçin.")
                    });

                div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(tree_el)
                    .child(viewer_el)
                    .into_any_element()
            }
        }
    };

    div()
        .flex()
        .flex_col()
        .w(px(width))
        .h_full()
        .flex_shrink_0()
        .rounded(px(16.0))
        .bg(theme.surface)
        .border_1()
        .border_color(theme.line)
        .overflow_hidden()
        .child(header)
        .child(controls_bar)
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .w_full()
                .child(body),
        )
        .into_any_element()
}

fn render_flat_diff_row(
    row: &FlatDiffRow,
    row_idx: usize,
    theme: Theme,
    cx: &mut Context<DifferApp>,
) -> AnyElement {
    match row {
        FlatDiffRow::FileHeader {
            file_idx,
            path,
            status,
            additions,
            deletions,
            collapsed,
        } => {
            let toggle_path = path.clone();
            let copy_path = path.clone();
            let head_id: SharedString = format!("diff-file-head-{}-{}", file_idx, row_idx).into();
            let copy_id: SharedString = format!("diff-file-copy-{}-{}", file_idx, row_idx).into();
            let (status_color, status_bg, status_text) = match status.as_str() {
                "added" => (theme.green, theme.green_soft, "A"),
                "deleted" => (theme.red, theme.red_soft, "D"),
                "renamed" => (theme.cyan, theme.cyan_soft, "R"),
                _ => (theme.orange, theme.orange_soft, "M"),
            };

            div()
                .id(head_id)
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .w_full()
                .h(px(DIFF_ROW_H))
                .px(px(10.0))
                .bg(theme.surface)
                .border_t_1()
                .border_b_1()
                .border_color(theme.line)
                .cursor_pointer()
                .hover(move |s| s.bg(theme.raised))
                .on_click(cx.listener(move |this, _ev, _window, cx| {
                    this.toggle_diff_file_collapsed(toggle_path.clone(), cx);
                }))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(6.0))
                        .min_w_0()
                        .flex_1()
                        .child(icon(
                            if *collapsed {
                                "chevron-right"
                            } else {
                                "chevron-down"
                            },
                            13.0,
                            theme.dim,
                        ))
                        .child(file_type_icon(path, 13.0, theme))
                        .child(pill(status_text, status_color, status_bg))
                        .child(
                            div()
                                .font_family(FONT_MONO)
                                .text_size(px(12.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.bright)
                                .truncate()
                                .child(path.clone()),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            div()
                                .font_family(FONT_MONO)
                                .text_size(px(11.0))
                                .text_color(theme.green)
                                .child(format!("+{}", additions)),
                        )
                        .child(
                            div()
                                .font_family(FONT_MONO)
                                .text_size(px(11.0))
                                .text_color(theme.red)
                                .child(format!("-{}", deletions)),
                        )
                        .child(
                            icon_button(copy_id, "copy", ButtonTone::Quiet, theme).on_click(
                                cx.listener(move |this, _ev, _window, cx| {
                                    cx.stop_propagation();
                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                        copy_path.clone(),
                                    ));
                                    this.store.update(cx, |s, cx| {
                                        s.push_toast(
                                            crate::state::app_store::ToastKind::Info,
                                            "Dosya yolu kopyalandı.",
                                            cx,
                                        );
                                    });
                                }),
                            ),
                        ),
                )
                .into_any_element()
        }
        FlatDiffRow::HunkHeader { header } => div()
            .flex()
            .items_center()
            .w_full()
            .h(px(DIFF_ROW_H))
            .px(px(12.0))
            .bg(theme.diff_hunk_bg)
            .border_b_1()
            .border_color(theme.line_subtle)
            .font_family(FONT_MONO)
            .text_size(px(11.5))
            .text_color(theme.cyan)
            .truncate()
            .child(header.clone())
            .into_any_element(),
        FlatDiffRow::UnifiedLine(cell) => render_unified_cell(cell, theme),
        FlatDiffRow::SplitLine { left, right } => div()
            .flex()
            .flex_row()
            .w_full()
            .h(px(DIFF_ROW_H))
            .child(match left {
                Some(c) => render_split_side(c, theme),
                None => div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .bg(theme.bg)
                    .into_any_element(),
            })
            .child(div().w(px(1.0)).h_full().bg(theme.line))
            .child(match right {
                Some(c) => render_split_side(c, theme),
                None => div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .bg(theme.bg)
                    .into_any_element(),
            })
            .into_any_element(),
    }
}

fn render_unified_cell(cell: &PreparedCodeCell, theme: Theme) -> AnyElement {
    let (bg, marker, marker_color, word_bg) = match cell.line_type.as_str() {
        "add" => (theme.diff_add_bg, "+", theme.green, theme.diff_add_word_bg),
        "delete" => (theme.diff_del_bg, "-", theme.red, theme.diff_del_word_bg),
        _ => (
            gpui::transparent_black(),
            " ",
            theme.dim,
            gpui::transparent_black(),
        ),
    };
    let old_no = cell.old_lineno.map(|n| n.to_string()).unwrap_or_default();
    let new_no = cell.new_lineno.map(|n| n.to_string()).unwrap_or_default();

    div()
        .flex()
        .flex_row()
        .items_center()
        .w_full()
        .h(px(DIFF_ROW_H))
        .bg(bg)
        .font_family(FONT_MONO)
        .text_size(px(12.0))
        .child(
            div()
                .w(px(38.0))
                .px(px(5.0))
                .border_r_1()
                .border_color(theme.line_subtle)
                .text_color(marker_color)
                .flex_shrink_0()
                .child(old_no),
        )
        .child(
            div()
                .w(px(38.0))
                .px(px(5.0))
                .border_r_1()
                .border_color(theme.line_subtle)
                .text_color(marker_color)
                .flex_shrink_0()
                .child(new_no),
        )
        .child(
            div()
                .w(px(18.0))
                .flex()
                .justify_center()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(marker_color)
                .flex_shrink_0()
                .child(marker),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .pr(px(10.0))
                .overflow_hidden()
                .whitespace_nowrap()
                .text_color(theme.bright)
                .child(build_styled_text(cell, word_bg)),
        )
        .into_any_element()
}

fn render_split_side(cell: &PreparedCodeCell, theme: Theme) -> AnyElement {
    let (bg, gutter_color, word_bg) = match cell.line_type.as_str() {
        "add" => (theme.diff_add_bg, theme.green, theme.diff_add_word_bg),
        "delete" => (theme.diff_del_bg, theme.red, theme.diff_del_word_bg),
        _ => (
            gpui::transparent_black(),
            theme.dim,
            gpui::transparent_black(),
        ),
    };
    let ln = cell
        .new_lineno
        .or(cell.old_lineno)
        .map(|n| n.to_string())
        .unwrap_or_default();

    div()
        .flex()
        .flex_row()
        .items_center()
        .flex_1()
        .min_w_0()
        .h_full()
        .bg(bg)
        .font_family(FONT_MONO)
        .text_size(px(12.0))
        .child(
            div()
                .w(px(34.0))
                .px(px(5.0))
                .border_r_1()
                .border_color(theme.line_subtle)
                .text_color(gutter_color)
                .flex_shrink_0()
                .child(ln),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .px(px(6.0))
                .overflow_hidden()
                .whitespace_nowrap()
                .text_color(theme.bright)
                .child(build_styled_text(cell, word_bg)),
        )
        .into_any_element()
}

fn build_styled_text(cell: &PreparedCodeCell, word_bg: gpui::Hsla) -> StyledText {
    if cell.spans.is_empty() {
        return StyledText::new(cell.text.clone());
    }
    let runs: Vec<(std::ops::Range<usize>, HighlightStyle)> = cell
        .spans
        .iter()
        .map(|s| {
            let style = HighlightStyle {
                color: s.fg_rgba.map(|c| rgba(c).into()),
                background_color: s.bg_word_highlight.then_some(word_bg),
                ..Default::default()
            };
            (s.range.clone(), style)
        })
        .collect();
    StyledText::new(cell.text.clone()).with_highlights(runs)
}

/// Lightweight renderer used by secondary modals (Conflict dialog, PR diff preview).
pub fn render_diff_file_block(
    file: &DiffFile,
    _file_idx: usize,
    mode: DiffViewMode,
    _is_collapsed: bool,
    theme: Theme,
    cx: &mut Context<DifferApp>,
) -> AnyElement {
    let dark = theme.mode == ThemeMode::Dark;
    let rows = build_flat_diff_rows(std::slice::from_ref(file), mode, dark, &HashSet::new(), "");
    div()
        .flex()
        .flex_col()
        .w_full()
        .rounded(px(10.0))
        .border_1()
        .border_color(theme.line)
        .bg(theme.sunk)
        .overflow_hidden()
        .children(
            rows.iter()
                .take(200)
                .enumerate()
                .map(|(i, r)| render_flat_diff_row(r, i, theme, cx)),
        )
        .into_any_element()
}

fn flatten_tree_rows<'a>(
    entries: &'a [FileTreeEntry],
    depth: usize,
    expanded: &HashSet<String>,
    out: &mut Vec<(&'a FileTreeEntry, usize)>,
) {
    for e in entries {
        out.push((e, depth));
        if e.is_dir && expanded.contains(&e.path) {
            flatten_tree_rows(&e.children, depth + 1, expanded, out);
        }
    }
}
