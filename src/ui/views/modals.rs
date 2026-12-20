//! All application modals: BranchCreate, BranchRename, DeleteBranchConfirm, InitRepoConfirm,
//! Merge, Conflict resolution, Contributors, CreatePr, Shortcuts, and CommandPalette.

use gpui::{div, prelude::*, px, AnyElement, Context, FontWeight, SharedString, Window};

use crate::core::format::compute_contributors;
use crate::core::models::DiffViewMode;
use crate::ui::components::widgets::{button_base, pill, ButtonTone};
use crate::ui::root::{ActiveModal, DifferApp};
use crate::ui::theme::ThemeMode;
use crate::ui::views::detail_pane::render_diff_file_block;

pub fn render_active_modal(
    app: &mut DifferApp,
    window: &mut Window,
    cx: &mut Context<DifferApp>,
) -> Option<AnyElement> {
    let modal = app.active_modal.clone()?;
    let theme = app.store.read(cx).theme;

    let card: AnyElement = match modal {
        ActiveModal::BranchCreate => render_branch_create(app, window, cx),
        ActiveModal::BranchRename(old_name) => render_branch_rename(app, old_name, window, cx),
        ActiveModal::DeleteBranchConfirm { name, force } => {
            render_delete_branch_confirm(app, name, force, cx)
        }
        ActiveModal::InitRepoConfirm(path) => render_init_repo_confirm(app, path, cx),
        ActiveModal::Merge => render_merge_modal(app, cx),
        ActiveModal::Conflict => render_conflict_modal(app, cx),
        ActiveModal::Contributors => render_contributors_modal(app, cx),
        ActiveModal::CreatePr => render_create_pr_modal(app, window, cx),
        ActiveModal::Shortcuts => render_shortcuts_modal(app, cx),
        ActiveModal::CommandPalette => render_command_palette(app, window, cx),
        ActiveModal::Settings => {
            return Some(crate::ui::views::settings_dialog::render_settings_dialog(
                app, window, cx,
            ));
        }
    };

    Some(
        div()
            .id("modal-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .bg(theme.scrim)
            .p(px(24.0))
            .on_click(cx.listener(|this, _ev, _window, cx| {
                this.close_modal(cx);
            }))
            .child(
                div()
                    .id("modal-card-wrap")
                    .occlude()
                    .on_click(|_ev, _window, cx| cx.stop_propagation())
                    .child(card),
            )
            .into_any_element(),
    )
}

fn modal_shell(
    title: impl Into<SharedString>,
    width: f32,
    theme: crate::ui::theme::Theme,
    cx: &mut Context<DifferApp>,
    body: AnyElement,
) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .w(px(width))
        .max_h(px(640.0))
        .p(px(22.0))
        .gap(px(14.0))
        .rounded(px(22.0))
        .bg(theme.surface)
        .border_1()
        .border_color(theme.glass_border)
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .font_family(crate::ui::assets::FONT_DISPLAY)
                        .text_size(px(18.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.bright)
                        .child(title.into()),
                )
                .child(
                    crate::ui::components::widgets::icon_button(
                        "modal-close-x",
                        "x",
                        ButtonTone::Quiet,
                        theme,
                    )
                    .on_click(cx.listener(|this, _ev, _window, cx| this.close_modal(cx))),
                ),
        )
        .child(body)
        .into_any_element()
}

fn render_branch_create(
    app: &mut DifferApp,
    window: &mut Window,
    cx: &mut Context<DifferApp>,
) -> AnyElement {
    let theme = app.store.read(cx).theme;
    let input = app.modal_input_primary.clone();
    let checkout = app.branch_create_checkout;

    let body = div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(
            div()
                .text_xs()
                .text_color(theme.dim)
                .child("Yeni dal adı (mevcut HEAD üzerinden oluşturulur):"),
        )
        .child(input.update(cx, |i, cx| {
            i.render_themed(theme, 34.0, window, cx).into_any_element()
        }))
        .child(
            button_base(
                "branch-create-checkout-toggle",
                if checkout {
                    "✓ Oluşturduktan sonra bu dala geç"
                } else {
                    "Oluşturduktan sonra bu dala geç"
                },
                if checkout {
                    ButtonTone::Primary
                } else {
                    ButtonTone::Secondary
                },
                theme,
            )
            .on_click(cx.listener(|this, _ev, _window, cx| {
                this.branch_create_checkout = !this.branch_create_checkout;
                cx.notify();
            })),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .justify_end()
                .gap(px(8.0))
                .child(
                    button_base(
                        "branch-create-cancel",
                        "İptal",
                        ButtonTone::Secondary,
                        theme,
                    )
                    .on_click(cx.listener(|this, _ev, _window, cx| this.close_modal(cx))),
                )
                .child(
                    button_base(
                        "branch-create-ok",
                        "Dal Oluştur",
                        ButtonTone::Primary,
                        theme,
                    )
                    .on_click(cx.listener(|this, _ev, _window, cx| {
                        this.submit_create_branch(cx);
                    })),
                ),
        )
        .into_any_element();

    modal_shell("Yeni Dal Oluştur", 420.0, theme, cx, body)
}

fn render_branch_rename(
    app: &mut DifferApp,
    old_name: String,
    window: &mut Window,
    cx: &mut Context<DifferApp>,
) -> AnyElement {
    let theme = app.store.read(cx).theme;
    let input = app.modal_input_primary.clone();
    let old_clone = old_name.clone();

    let body = div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(
            div()
                .text_xs()
                .text_color(theme.dim)
                .child(format!("'{}' dalı için yeni ad:", old_name)),
        )
        .child(input.update(cx, |i, cx| {
            i.render_themed(theme, 34.0, window, cx).into_any_element()
        }))
        .child(
            div()
                .flex()
                .flex_row()
                .justify_end()
                .gap(px(8.0))
                .child(
                    button_base(
                        "branch-rename-cancel",
                        "İptal",
                        ButtonTone::Secondary,
                        theme,
                    )
                    .on_click(cx.listener(|this, _ev, _window, cx| this.close_modal(cx))),
                )
                .child(
                    button_base(
                        "branch-rename-ok",
                        "Yeniden Adlandır",
                        ButtonTone::Primary,
                        theme,
                    )
                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                        this.submit_rename_branch(old_clone.clone(), cx);
                    })),
                ),
        )
        .into_any_element();

    modal_shell("Dalı Yeniden Adlandır", 420.0, theme, cx, body)
}

fn render_delete_branch_confirm(
    app: &mut DifferApp,
    name: String,
    force: bool,
    cx: &mut Context<DifferApp>,
) -> AnyElement {
    let theme = app.store.read(cx).theme;
    let name_ok = name.clone();
    let title = if force {
        format!("\"{}\" zorla silinsin mi?", name)
    } else {
        format!("\"{}\" dalı silinsin mi?", name)
    };

    let body = div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(
            div()
                .text_sm()
                .text_color(theme.fg)
                .child(if force {
                    "Bu dal henüz tam birleştirilmemiş. Zorla silme işlemi yerel dal referansını kalıcı olarak kaldırır."
                } else {
                    "Bu işlem yerel dal referansını kaldırır."
                }),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .justify_end()
                .gap(px(8.0))
                .child(
                    button_base("del-branch-cancel", "Vazgeç", ButtonTone::Secondary, theme)
                        .on_click(cx.listener(|this, _ev, _window, cx| this.close_modal(cx))),
                )
                .child(
                    button_base(
                        "del-branch-confirm",
                        if force { "Zorla Sil" } else { "Dalı Sil" },
                        ButtonTone::Danger,
                        theme,
                    )
                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                        this.submit_delete_branch(name_ok.clone(), force, cx);
                    })),
                ),
        )
        .into_any_element();

    modal_shell(title, 420.0, theme, cx, body)
}

fn render_init_repo_confirm(
    app: &mut DifferApp,
    path: String,
    cx: &mut Context<DifferApp>,
) -> AnyElement {
    let theme = app.store.read(cx).theme;
    let path_ok = path.clone();

    let body = div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(div().text_sm().text_color(theme.fg).child(format!(
            "{} klasöründe Git deposu yok. Yeni bir Git deposu başlatılsın mı (git init)?",
            path
        )))
        .child(
            div()
                .flex()
                .flex_row()
                .justify_end()
                .gap(px(8.0))
                .child(
                    button_base("init-cancel", "İptal", ButtonTone::Secondary, theme)
                        .on_click(cx.listener(|this, _ev, _window, cx| this.close_modal(cx))),
                )
                .child(
                    button_base(
                        "init-confirm",
                        "Git Deposu Başlat",
                        ButtonTone::Primary,
                        theme,
                    )
                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                        this.close_modal(cx);
                        this.store.update(cx, |s, cx| {
                            s.open_repo_at_path(path_ok.clone(), true, cx);
                        });
                    })),
                ),
        )
        .into_any_element();

    modal_shell("Bu klasörde Git deposu yok", 440.0, theme, cx, body)
}

fn render_merge_modal(app: &mut DifferApp, cx: &mut Context<DifferApp>) -> AnyElement {
    let store = app.store.read(cx);
    let theme = store.theme;
    let current = store
        .repo
        .as_ref()
        .map(|r| r.current_branch.clone())
        .unwrap_or_default();
    let local_branches: Vec<String> = store
        .branches
        .iter()
        .filter(|b| !b.is_remote && !b.is_tag && b.name != current)
        .map(|b| b.name.clone())
        .collect();
    let selected_source = app
        .merge_source_branch
        .clone()
        .or_else(|| local_branches.first().cloned())
        .unwrap_or_default();

    let body = div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(div().text_xs().text_color(theme.dim).child(format!(
            "Hedef dal: {} (seçilen kaynak dal buraya birleştirilir)",
            current
        )))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .max_h(px(220.0))
                .id("merge-source-list")
                .overflow_y_scroll()
                .children(local_branches.iter().enumerate().map(|(i, name)| {
                    let n = name.clone();
                    let is_sel = selected_source == *name;
                    let id: SharedString = format!("merge-src-{}", i).into();
                    div()
                        .id(id)
                        .px(px(10.0))
                        .py(px(6.0))
                        .rounded(px(6.0))
                        .bg(if is_sel {
                            theme.selection_bg
                        } else {
                            theme.sunk
                        })
                        .border_1()
                        .border_color(if is_sel { theme.accent } else { theme.line })
                        .text_xs()
                        .text_color(theme.bright)
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                            this.merge_source_branch = Some(n.clone());
                            cx.notify();
                        }))
                        .child(name.clone())
                })),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .justify_end()
                .gap(px(8.0))
                .child(
                    button_base("merge-cancel", "İptal", ButtonTone::Secondary, theme)
                        .on_click(cx.listener(|this, _ev, _window, cx| this.close_modal(cx))),
                )
                .child(
                    button_base("merge-submit", "Birleştir", ButtonTone::Primary, theme).on_click(
                        cx.listener(move |this, _ev, _window, cx| {
                            if !selected_source.is_empty() {
                                this.submit_merge(selected_source.clone(), current.clone(), cx);
                            }
                        }),
                    ),
                ),
        )
        .into_any_element();

    modal_shell("Dalları Birleştir (Merge)", 460.0, theme, cx, body)
}

fn render_conflict_modal(app: &mut DifferApp, cx: &mut Context<DifferApp>) -> AnyElement {
    let theme = app.store.read(cx).theme;
    let files = app.conflict_files.clone();
    let selected = app.conflict_selected_file.clone();
    let diff = app.conflict_diff.clone();

    let body = div()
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
                        .text_xs()
                        .text_color(theme.dim)
                        .child(format!("{} çakışan dosya bulundu.", files.len())),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(px(6.0))
                        .child(
                            button_base(
                                "conflict-ours",
                                "Bizimkini Seç (Ours)",
                                ButtonTone::Secondary,
                                theme,
                            )
                            .on_click(cx.listener(
                                |this, _ev, _window, cx| {
                                    this.resolve_conflicts("ours", cx);
                                },
                            )),
                        )
                        .child(
                            button_base(
                                "conflict-theirs",
                                "Onlarınkini Seç (Theirs)",
                                ButtonTone::Secondary,
                                theme,
                            )
                            .on_click(cx.listener(
                                |this, _ev, _window, cx| {
                                    this.resolve_conflicts("theirs", cx);
                                },
                            )),
                        )
                        .child(
                            button_base(
                                "conflict-abort",
                                "Birleştirmeyi İptal Et",
                                ButtonTone::Danger,
                                theme,
                            )
                            .on_click(cx.listener(
                                |this, _ev, _window, cx| {
                                    this.abort_in_progress(cx);
                                },
                            )),
                        ),
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .gap(px(8.0))
                .h(px(360.0))
                .child(
                    div()
                        .id("conflict-file-list")
                        .flex()
                        .flex_col()
                        .w(px(200.0))
                        .h_full()
                        .gap(px(4.0))
                        .overflow_y_scroll()
                        .children(files.iter().enumerate().map(|(i, f)| {
                            let f_clone = f.clone();
                            let is_sel = selected.as_deref() == Some(f.as_str());
                            let id: SharedString = format!("conflict-file-{}", i).into();
                            div()
                                .id(id)
                                .px(px(8.0))
                                .py(px(5.0))
                                .rounded(px(6.0))
                                .bg(if is_sel {
                                    theme.selection_bg
                                } else {
                                    theme.sunk
                                })
                                .text_xs()
                                .text_color(theme.red)
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _ev, _window, cx| {
                                    this.select_conflict_file(f_clone.clone(), cx);
                                }))
                                .child(f.clone())
                        })),
                )
                .child(
                    div()
                        .id("conflict-diff-scroll")
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .overflow_y_scroll()
                        .child(if let Some(ref df) = diff {
                            render_diff_file_block(
                                df,
                                9000,
                                DiffViewMode::Unified,
                                false,
                                theme,
                                cx,
                            )
                        } else {
                            div()
                                .text_xs()
                                .text_color(theme.dim)
                                .child("Çakışma farkını görmek için soldan bir dosya seçin.")
                                .into_any_element()
                        }),
                ),
        )
        .into_any_element();

    modal_shell("Birleştirme Çakışmaları", 760.0, theme, cx, body)
}

fn render_contributors_modal(app: &mut DifferApp, cx: &mut Context<DifferApp>) -> AnyElement {
    let store = app.store.read(cx);
    let theme = store.theme;
    let contributors = store
        .history_stats
        .as_ref()
        .map(|s| s.contributors.clone())
        .unwrap_or_else(|| compute_contributors(&store.commits));

    let body = div()
        .id("contributors-modal-scroll")
        .flex()
        .flex_col()
        .gap(px(4.0))
        .max_h(px(420.0))
        .overflow_y_scroll()
        .children(contributors.iter().enumerate().map(|(i, c)| {
            let name = c.name.clone();
            let id: SharedString = format!("contrib-modal-row-{}", i).into();
            div()
                .id(id)
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .px(px(10.0))
                .py(px(6.0))
                .rounded(px(8.0))
                .bg(theme.sunk)
                .cursor_pointer()
                .hover(move |s| s.bg(theme.raised))
                .on_click(cx.listener(move |this, _ev, _window, cx| {
                    this.close_modal(cx);
                    this.filter_by_author(name.clone(), cx);
                }))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.bright)
                                .child(c.name.clone()),
                        )
                        .child(div().text_xs().text_color(theme.dim).child(c.email.clone())),
                )
                .child(pill(
                    format!("{} commit", c.count),
                    theme.cyan,
                    theme.raised,
                ))
        }))
        .into_any_element();

    modal_shell(
        format!("Katkıda Bulunanlar ({})", contributors.len()),
        480.0,
        theme,
        cx,
        body,
    )
}

fn render_create_pr_modal(
    app: &mut DifferApp,
    window: &mut Window,
    cx: &mut Context<DifferApp>,
) -> AnyElement {
    let theme = app.store.read(cx).theme;
    let title_in = app.modal_input_primary.clone();
    let body_in = app.modal_input_secondary.clone();
    let base_branch = app.pr_base_branch.clone();
    let head_branch = app.pr_head_branch.clone();
    let draft = app.pr_is_draft;

    let body = div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(
            div()
                .text_xs()
                .text_color(theme.cyan)
                .child(format!("{} → {}", head_branch, base_branch)),
        )
        .child(title_in.update(cx, |i, cx| {
            i.render_themed(theme, 34.0, window, cx).into_any_element()
        }))
        .child(body_in.update(cx, |i, cx| {
            i.render_themed(theme, 110.0, window, cx).into_any_element()
        }))
        .child(
            button_base(
                "pr-draft-toggle",
                if draft {
                    "✓ Taslak PR (Draft)"
                } else {
                    "Taslak PR (Draft)"
                },
                if draft {
                    ButtonTone::Primary
                } else {
                    ButtonTone::Secondary
                },
                theme,
            )
            .on_click(cx.listener(|this, _ev, _window, cx| {
                this.pr_is_draft = !this.pr_is_draft;
                cx.notify();
            })),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .justify_end()
                .gap(px(8.0))
                .child(
                    button_base("pr-create-cancel", "İptal", ButtonTone::Secondary, theme)
                        .on_click(cx.listener(|this, _ev, _window, cx| this.close_modal(cx))),
                )
                .child(
                    button_base("pr-create-ok", "PR Oluştur", ButtonTone::Primary, theme).on_click(
                        cx.listener(|this, _ev, _window, cx| {
                            this.submit_create_pr(cx);
                        }),
                    ),
                ),
        )
        .into_any_element();

    modal_shell("Yeni Pull Request Oluştur", 520.0, theme, cx, body)
}

fn render_shortcuts_modal(app: &mut DifferApp, cx: &mut Context<DifferApp>) -> AnyElement {
    let theme = app.store.read(cx).theme;
    let rows = [
        ("Ctrl/Cmd + K", "Komut paletini aç"),
        ("Ctrl/Cmd + O", "Git deposu aç"),
        ("Ctrl/Cmd + ,", "Ayarları aç"),
        ("Ctrl/Cmd + B", "Sol paneli aç/kapat"),
        ("Ctrl/Cmd + \\", "Detay panelini aç/kapat"),
        ("Ctrl/Cmd + Shift + D", "Unified / Split diff geçişi"),
        ("Ctrl/Cmd + F", "Commit aramaya odaklan"),
        ("j / k", "Sonraki / önceki commit"),
        ("?", "Klavye kısayollarını göster"),
        ("Esc", "Aktif modal veya menüyü kapat"),
    ];

    let body = div()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .children(rows.into_iter().map(|(k, desc)| {
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .px(px(10.0))
                .py(px(6.0))
                .rounded(px(6.0))
                .bg(theme.sunk)
                .child(div().text_xs().text_color(theme.fg).child(desc))
                .child(pill(k, theme.bright, theme.raised))
        }))
        .into_any_element();

    modal_shell("Klavye Kısayolları", 440.0, theme, cx, body)
}

fn render_command_palette(
    app: &mut DifferApp,
    window: &mut Window,
    cx: &mut Context<DifferApp>,
) -> AnyElement {
    let store = app.store.read(cx);
    let theme = store.theme;
    let has_repo = store.repo.is_some();
    let input = app.modal_input_primary.clone();
    let q = input.read(cx).text().trim().to_ascii_lowercase();

    let mut commands: Vec<(&'static str, &'static str)> = vec![
        ("open", "Git Deposu Aç (Ctrl+O)"),
        ("theme", "Tema Değiştir (Koyu / Açık)"),
        ("settings", "Ayarları Aç (Ctrl+,)"),
        ("shortcuts", "Klavye Kısayolları (?)"),
    ];
    if has_repo {
        commands.extend([
            ("refresh", "Depoyu Yenile"),
            ("push", "Uzak Depoya Gönder (Push)"),
            ("fetch", "Uzak Depodan Al (Fetch)"),
            ("new_branch", "Yeni Dal Oluştur"),
            ("merge", "Dalları Birleştir (Merge)"),
            ("diff_mode", "Diff Görünümü: Unified / Split"),
            ("sidebar", "Sol Paneli Aç / Kapat (Ctrl+B)"),
            ("detail", "Detay Panelini Aç / Kapat (Ctrl+\\)"),
        ]);
    }

    let filtered: Vec<_> = commands
        .into_iter()
        .filter(|(_, label)| q.is_empty() || label.to_ascii_lowercase().contains(&q))
        .collect();

    let body = div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(input.update(cx, |i, cx| {
            i.render_themed(theme, 36.0, window, cx).into_any_element()
        }))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(3.0))
                .max_h(px(320.0))
                .id("palette-list-scroll")
                .overflow_y_scroll()
                .children(filtered.into_iter().map(|(cmd_id, label)| {
                    let id: SharedString = format!("cmd-pal-{}", cmd_id).into();
                    div()
                        .id(id)
                        .px(px(10.0))
                        .py(px(8.0))
                        .rounded(px(8.0))
                        .bg(theme.sunk)
                        .text_sm()
                        .text_color(theme.bright)
                        .cursor_pointer()
                        .hover(move |s| s.bg(theme.raised))
                        .on_click(cx.listener(move |this, _ev, window, cx| {
                            this.close_modal(cx);
                            match cmd_id {
                                "open" => this.pick_repo_dialog(window, cx),
                                "theme" => this.store.update(cx, |s, cx| {
                                    let next = match s.prefs.theme_mode {
                                        ThemeMode::Dark => ThemeMode::Light,
                                        ThemeMode::Light => ThemeMode::Dark,
                                    };
                                    s.set_theme_mode(next, cx);
                                }),
                                "settings" => this.open_settings(cx),
                                "shortcuts" => this.open_modal(ActiveModal::Shortcuts, cx),
                                "refresh" => this.store.update(cx, |s, cx| {
                                    s.refresh_repo_data(
                                        crate::state::app_store::RefreshScopes::ALL,
                                        cx,
                                    )
                                }),
                                "push" => this.store.update(cx, |s, cx| s.push_active_remote(cx)),
                                "fetch" => this
                                    .store
                                    .update(cx, |s, cx| s.fetch_active_remote(None, cx)),
                                "new_branch" => this.open_modal(ActiveModal::BranchCreate, cx),
                                "merge" => this.open_modal(ActiveModal::Merge, cx),
                                "diff_mode" => this.toggle_diff_view_mode(cx),
                                "sidebar" => this.toggle_sidebar(cx),
                                "detail" => this.toggle_detail(cx),
                                _ => {}
                            }
                        }))
                        .child(label)
                })),
        )
        .into_any_element();

    modal_shell("Komut Paleti", 500.0, theme, cx, body)
}
