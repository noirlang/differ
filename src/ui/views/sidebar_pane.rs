//! Left rail sidebar pane — 1:1 visual parity with original `SidebarPane.tsx` + Noir `.panel-rail`.

use gpui::{div, prelude::*, px, AnyElement, Context, FontWeight, SharedString, Window};

use crate::ui::assets::{editor_brand_icon, file_type_icon, icon};
use crate::ui::components::widgets::{
    button_base, button_with_icon, icon_button, pill, section_label, ButtonSize, ButtonTone,
};
use crate::ui::root::{ActiveModal, DifferApp};

pub fn render_sidebar_pane(
    app: &mut DifferApp,
    window: &mut Window,
    cx: &mut Context<DifferApp>,
) -> AnyElement {
    let store = app.store.read(cx);
    let theme = store.theme;
    let width = store.prefs.settings.sidebar_width;
    let worktree = store.worktree.clone();
    let worktree_preview = store.worktree_preview_path.clone();
    let composer = store.current_composer().cloned().unwrap_or_default();
    let selected_set = composer.selected_files(&worktree);
    let ai_busy = store.ai_busy;
    let commit_busy = store.commit_busy;
    let smtp_enabled = store.smtp_enabled;
    let smtp_busy = store.smtp_busy;
    let editors = store.editors.clone();
    let signed_off_by = store.prefs.settings.signed_off_by;
    let git_sign_default = store
        .git_settings
        .as_ref()
        .map(|g| g.gpg_sign_enabled)
        .unwrap_or(false);
    let sign_active = composer.sign_commit.unwrap_or(git_sign_default);
    let contributors = store.contributors.clone();

    let commit_msg_input = app.commit_message_input.clone();
    let co_author_input = app.co_author_input.clone();

    let mut file_rows: Vec<AnyElement> = Vec::with_capacity(worktree.len());
    for (idx, file) in worktree.iter().enumerate() {
        let checked = selected_set.contains(&file.path);
        let is_preview = worktree_preview.as_deref() == Some(file.path.as_str());
        let path_toggle = file.path.clone();
        let path_preview = file.path.clone();

        let dot_color = match file.status.as_str() {
            "added" | "untracked" => theme.green,
            "deleted" => theme.red,
            "renamed" => theme.cyan,
            "conflicted" => theme.red,
            _ => theme.orange,
        };

        let check_id: SharedString = format!("wt-check-{}", idx).into();
        let row_id: SharedString = format!("wt-row-{}", idx).into();

        file_rows.push(
            div()
                .id(row_id)
                .flex()
                .flex_row()
                .items_center()
                .gap(px(7.0))
                .px(px(6.0))
                .py(px(5.0))
                .rounded(px(8.0))
                .bg(if is_preview {
                    theme.selection_bg
                } else {
                    gpui::transparent_black()
                })
                .cursor_pointer()
                .hover(move |s| s.bg(theme.raised))
                .on_click(cx.listener(move |this, _ev, _window, cx| {
                    this.preview_worktree_file(Some(path_preview.clone()), cx);
                }))
                // Noir circular checkbox
                .child(
                    div()
                        .id(check_id)
                        .w(px(18.0))
                        .h(px(18.0))
                        .rounded(px(999.0))
                        .border_2()
                        .border_color(if checked { theme.accent } else { theme.muted })
                        .bg(if checked {
                            theme.accent
                        } else {
                            gpui::transparent_black()
                        })
                        .flex()
                        .items_center()
                        .justify_center()
                        .flex_shrink_0()
                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                            cx.stop_propagation();
                            this.store.update(cx, |s, cx| {
                                if let Some(c) = s.current_composer_mut() {
                                    c.choices.insert(path_toggle.clone(), !checked);
                                }
                                cx.notify();
                            });
                        }))
                        .when(checked, |el| el.child(icon("check", 11.0, theme.on_accent))),
                )
                // 7px status dot
                .child(
                    div()
                        .w(px(7.0))
                        .h(px(7.0))
                        .rounded(px(999.0))
                        .bg(dot_color)
                        .flex_shrink_0(),
                )
                .child(file_type_icon(&file.path, 14.0, theme))
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(if file.conflicted { theme.red } else { theme.fg })
                        .truncate()
                        .flex_1()
                        .child(file.path.clone()),
                )
                .into_any_element(),
        );
    }

    let mut co_author_chips: Vec<AnyElement> = Vec::new();
    for (idx, ca) in composer.co_authors.iter().enumerate() {
        let rm_id: SharedString = format!("coauthor-rm-{}", idx).into();
        co_author_chips.push(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(5.0))
                .px(px(8.0))
                .py(px(3.0))
                .rounded(px(999.0))
                .bg(theme.selection_bg)
                .border_1()
                .border_color(theme.line)
                .text_size(px(11.5))
                .text_color(theme.bright)
                .child(format!("{} <{}>", ca.name, ca.email))
                .child(
                    div()
                        .id(rm_id)
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                            this.store.update(cx, |s, cx| {
                                if let Some(c) = s.current_composer_mut() {
                                    if idx < c.co_authors.len() {
                                        c.co_authors.remove(idx);
                                    }
                                }
                                s.save_current_draft(cx);
                                cx.notify();
                            });
                        }))
                        .child(icon("x", 11.0, theme.dim)),
                )
                .into_any_element(),
        );
    }

    let mut editor_buttons: Vec<AnyElement> = Vec::new();
    for (idx, ed) in editors.iter().take(4).enumerate() {
        let ed_id = ed.id.clone();
        let btn_id: SharedString = format!("open-editor-{}", idx).into();
        editor_buttons.push(
            div()
                .id(btn_id)
                .flex()
                .flex_row()
                .items_center()
                .gap(px(5.0))
                .h(px(28.0))
                .px(px(9.0))
                .rounded(px(8.0))
                .bg(theme.surface)
                .border_1()
                .border_color(theme.line)
                .text_size(px(12.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.fg)
                .cursor_pointer()
                .hover(move |s| {
                    s.bg(theme.raised)
                        .border_color(theme.muted)
                        .text_color(theme.bright)
                })
                .on_click(cx.listener(move |this, _ev, _window, cx| {
                    this.open_in_editor(ed_id.clone(), cx);
                }))
                .child(editor_brand_icon(&ed.id, 14.0, theme))
                .child(ed.name.clone())
                .into_any_element(),
        );
    }

    // Rounded .panel-rail container
    div()
        .id("sidebar-scroll")
        .flex()
        .flex_col()
        .w(px(width))
        .h_full()
        .flex_shrink_0()
        .rounded(px(16.0))
        .bg(theme.sunk)
        .border_1()
        .border_color(theme.line)
        .overflow_y_scroll()
        // Section 1: Working tree
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .px(px(14.0))
                .py(px(12.0))
                .border_b_1()
                .border_color(theme.line)
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .child(section_label(
                            format!("DEĞİŞİKLİKLER ({})", worktree.len()),
                            theme,
                        ))
                        .when(!worktree.is_empty(), |el| {
                            el.child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap(px(2.0))
                                    .child(
                                        button_base(
                                            "wt-select-all",
                                            "Tümü",
                                            ButtonTone::Quiet,
                                            theme,
                                        )
                                        .on_click(
                                            cx.listener(|this, _ev, _window, cx| {
                                                this.store.update(cx, |s, cx| {
                                                    let paths: Vec<String> = s
                                                        .worktree
                                                        .iter()
                                                        .filter(|f| !f.conflicted)
                                                        .map(|f| f.path.clone())
                                                        .collect();
                                                    if let Some(c) = s.current_composer_mut() {
                                                        for p in paths {
                                                            c.choices.insert(p, true);
                                                        }
                                                    }
                                                    cx.notify();
                                                });
                                            }),
                                        ),
                                    )
                                    .child(
                                        button_base(
                                            "wt-select-none",
                                            "Hiçbiri",
                                            ButtonTone::Quiet,
                                            theme,
                                        )
                                        .on_click(
                                            cx.listener(|this, _ev, _window, cx| {
                                                this.store.update(cx, |s, cx| {
                                                    let paths: Vec<String> = s
                                                        .worktree
                                                        .iter()
                                                        .map(|f| f.path.clone())
                                                        .collect();
                                                    if let Some(c) = s.current_composer_mut() {
                                                        for p in paths {
                                                            c.choices.insert(p, false);
                                                        }
                                                    }
                                                    cx.notify();
                                                });
                                            }),
                                        ),
                                    ),
                            )
                        }),
                )
                .child(if file_rows.is_empty() {
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(8.0))
                        .p(px(10.0))
                        .rounded(px(10.0))
                        .bg(theme.surface)
                        .border_1()
                        .border_color(theme.line)
                        .text_size(px(12.5))
                        .text_color(theme.dim)
                        .child(icon("check-circle-2", 15.0, theme.green))
                        .child("Çalışma alanı temiz.")
                        .into_any_element()
                } else {
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .max_h(px(210.0))
                        .id("wt-files-scroll")
                        .overflow_y_scroll()
                        .children(file_rows)
                        .into_any_element()
                }),
        )
        // Section 2: Commit Composer
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .px(px(14.0))
                .py(px(12.0))
                .border_b_1()
                .border_color(theme.line)
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .child(section_label(
                            if composer.amend.is_some() {
                                "COMMIT DÜZENLE (AMEND)"
                            } else {
                                "COMMIT OLUŞTUR"
                            },
                            theme,
                        ))
                        .child(
                            button_with_icon(
                                "composer-ai-btn",
                                "sparkles",
                                if ai_busy {
                                    "Üretiliyor..."
                                } else {
                                    "AI Mesaj"
                                },
                                ButtonTone::Secondary,
                                ButtonSize::Sm,
                                theme,
                            )
                            .on_click(cx.listener(
                                |this, _ev, _window, cx| {
                                    this.generate_ai_commit_message(cx);
                                },
                            )),
                        ),
                )
                .when_some(composer.amend.as_ref(), |el, amend_commit| {
                    el.child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .px(px(10.0))
                            .py(px(6.0))
                            .rounded(px(8.0))
                            .bg(theme.yellow_soft)
                            .border_1()
                            .border_color(theme.yellow)
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(theme.yellow)
                                    .child(format!("Amend: {}", amend_commit.short_id)),
                            )
                            .child(
                                button_base("cancel-amend-btn", "İptal", ButtonTone::Quiet, theme)
                                    .on_click(cx.listener(|this, _ev, _window, cx| {
                                        this.cancel_amend(cx);
                                    })),
                            ),
                    )
                })
                .child(commit_msg_input.update(cx, |i, cx| {
                    i.render_themed(theme, 86.0, window, cx).into_any_element()
                }))
                .when(!co_author_chips.is_empty(), |el| {
                    el.child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(5.0))
                            .children(co_author_chips),
                    )
                })
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(6.0))
                        .child(div().flex_1().child(co_author_input.update(cx, |i, cx| {
                            i.render_themed(theme, 32.0, window, cx).into_any_element()
                        })))
                        .child(
                            icon_button(
                                "add-coauthor-btn",
                                "user-plus",
                                ButtonTone::Secondary,
                                theme,
                            )
                            .on_click(cx.listener(
                                |this, _ev, _window, cx| {
                                    this.add_co_author_from_input(cx);
                                },
                            )),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            button_with_icon(
                                "toggle-gpg-sign",
                                "key-round",
                                "GPG",
                                if sign_active {
                                    ButtonTone::Primary
                                } else {
                                    ButtonTone::Secondary
                                },
                                ButtonSize::Sm,
                                theme,
                            )
                            .on_click(cx.listener(
                                move |this, _ev, _window, cx| {
                                    this.store.update(cx, |s, cx| {
                                        if let Some(c) = s.current_composer_mut() {
                                            c.sign_commit = Some(!sign_active);
                                        }
                                        cx.notify();
                                    });
                                },
                            )),
                        )
                        .child(
                            button_with_icon(
                                "toggle-signed-off",
                                "file-signature",
                                "Signed-off-by",
                                if signed_off_by {
                                    ButtonTone::Primary
                                } else {
                                    ButtonTone::Secondary
                                },
                                ButtonSize::Sm,
                                theme,
                            )
                            .on_click(cx.listener(
                                |this, _ev, _window, cx| {
                                    this.store.update(cx, |s, cx| {
                                        let mut next = s.prefs.settings.clone();
                                        next.signed_off_by = !next.signed_off_by;
                                        s.update_settings(next, cx);
                                    });
                                },
                            )),
                        ),
                )
                .child(
                    button_with_icon(
                        "commit-submit-btn",
                        "git-commit-horizontal",
                        if commit_busy {
                            "Kaydediliyor...".to_string()
                        } else if composer.amend.is_some() {
                            format!("Amend Et ({})", selected_set.len())
                        } else {
                            format!("Commit Oluştur ({})", selected_set.len())
                        },
                        ButtonTone::Primary,
                        ButtonSize::Md,
                        theme,
                    )
                    .w_full()
                    .on_click(cx.listener(|this, _ev, _window, cx| {
                        this.submit_commit(cx);
                    })),
                )
                .when(smtp_enabled, |el| {
                    el.child(
                        button_with_icon(
                            "send-patch-email-btn",
                            "mail",
                            if smtp_busy {
                                "Gönderiliyor..."
                            } else {
                                "Patch Mail Gönder"
                            },
                            ButtonTone::Secondary,
                            ButtonSize::Sm,
                            theme,
                        )
                        .w_full()
                        .on_click(cx.listener(|this, _ev, _window, cx| {
                            this.send_patch_email(cx);
                        })),
                    )
                }),
        )
        // Section 3: External Editors
        .when(!editor_buttons.is_empty(), |el| {
            el.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .px(px(14.0))
                    .py(px(12.0))
                    .border_b_1()
                    .border_color(theme.line)
                    .child(section_label("EDİTÖRDE AÇ", theme))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(6.0))
                            .children(editor_buttons),
                    ),
            )
        })
        // Section 4: Contributors
        .when(!contributors.is_empty(), |el| {
            el.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .px(px(14.0))
                    .py(px(12.0))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(section_label(
                                format!("KATKIDA BULUNANLAR ({})", contributors.len()),
                                theme,
                            ))
                            .child(
                                button_with_icon(
                                    "open-contributors-modal",
                                    "users",
                                    "Tümü",
                                    ButtonTone::Quiet,
                                    ButtonSize::Sm,
                                    theme,
                                )
                                .on_click(cx.listener(
                                    |this, _ev, _window, cx| {
                                        this.open_modal(ActiveModal::Contributors, cx);
                                    },
                                )),
                            ),
                    )
                    .children(contributors.iter().take(4).enumerate().map(|(i, c)| {
                        let author_name = c.name.clone();
                        let cid: SharedString = format!("contrib-short-{}", i).into();
                        div()
                            .id(cid)
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .px(px(8.0))
                            .py(px(5.0))
                            .rounded(px(8.0))
                            .cursor_pointer()
                            .hover(move |s| s.bg(theme.raised))
                            .on_click(cx.listener(move |this, _ev, _window, cx| {
                                this.filter_by_author(author_name.clone(), cx);
                            }))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(6.0))
                                    .min_w_0()
                                    .child(icon("user", 13.0, theme.dim))
                                    .child(
                                        div()
                                            .text_size(px(12.5))
                                            .text_color(theme.bright)
                                            .truncate()
                                            .child(c.name.clone()),
                                    ),
                            )
                            .child(pill(format!("{}", c.count), theme.dim, theme.surface))
                    })),
            )
        })
        .into_any_element()
}
