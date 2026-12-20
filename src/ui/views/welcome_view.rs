//! Welcome screen — 1:1 visual parity with original `WelcomeView.tsx` + Noir design tokens.

use gpui::{div, prelude::*, px, AnyElement, Context, Entity, FontWeight, SharedString, Window};

use crate::core::format::format_relative_time;
use crate::state::app_store::AppStore;
use crate::ui::assets::{differ_logo, icon, FONT_DISPLAY, FONT_MONO};
use crate::ui::components::widgets::{
    button_with_icon, empty_state_with_icon, icon_button, ButtonSize, ButtonTone,
};
use crate::ui::root::DifferApp;

pub fn render_welcome_view(
    store_entity: &Entity<AppStore>,
    _window: &mut Window,
    cx: &mut Context<DifferApp>,
) -> AnyElement {
    let store = store_entity.read(cx);
    let theme = store.theme;
    let version = store.app_version.clone();
    let busy = store.open_repo_busy;
    let recent = store.prefs.recent_repos.clone();

    let mut recent_items: Vec<AnyElement> = Vec::with_capacity(recent.len());
    for (idx, repo) in recent.iter().enumerate() {
        let open_path = repo.path.clone();
        let remove_path = repo.path.clone();
        let time_str = if repo.last_opened > 0 {
            format_relative_time(repo.last_opened / 1000)
        } else {
            String::new()
        };
        let row_id: SharedString = format!("recent-repo-{}", idx).into();
        let del_id: SharedString = format!("remove-recent-{}", idx).into();

        recent_items.push(
            div()
                .id(row_id)
                .flex()
                .flex_row()
                .items_center()
                .gap(px(12.0))
                .min_h(px(54.0))
                .px(px(14.0))
                .py(px(9.0))
                .when(idx > 0, |el| el.border_t_1().border_color(theme.line))
                .cursor_pointer()
                .hover(move |s| s.bg(theme.hover_bg))
                .on_click(cx.listener(move |this, _ev, _window, cx| {
                    this.store.update(cx, |s, cx| {
                        s.open_repo_at_path(open_path.clone(), false, cx);
                    });
                }))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .w(px(28.0))
                        .h(px(28.0))
                        .rounded(px(8.0))
                        .bg(theme.green)
                        .flex_shrink_0()
                        .child(icon("folder-git-2", 15.0, theme.on_accent)),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(1.0))
                        .min_w_0()
                        .flex_1()
                        .child(
                            div()
                                .text_size(px(14.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.bright)
                                .truncate()
                                .child(repo.name.clone()),
                        )
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(theme.dim)
                                .truncate()
                                .child(repo.path.clone()),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(8.0))
                        .flex_shrink_0()
                        .when(!time_str.is_empty(), |el| {
                            el.child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(theme.dim)
                                    .child(time_str),
                            )
                        })
                        .child(
                            icon_button(del_id, "trash-2", ButtonTone::Quiet, theme).on_click(
                                cx.listener(move |this, _ev, _window, cx| {
                                    cx.stop_propagation();
                                    this.store.update(cx, |s, cx| {
                                        s.prefs.remove_recent_repo(&remove_path);
                                        s.persist_prefs(cx);
                                        cx.notify();
                                    });
                                }),
                            ),
                        )
                        .child(icon("chevron-right", 14.0, theme.muted)),
                )
                .into_any_element(),
        );
    }

    div()
        .id("welcome-stage-scroll")
        .flex()
        .flex_col()
        .flex_1()
        .size_full()
        .items_center()
        .justify_center()
        .p(px(28.0))
        .overflow_y_scroll()
        .bg(theme.bg)
        .child(
            div()
                .flex()
                .flex_col()
                .w(px(680.0))
                .max_w_full()
                .gap(px(20.0))
                // Hero card
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_start()
                        .gap(px(12.0))
                        .p(px(28.0))
                        .rounded(px(22.0))
                        .bg(theme.surface)
                        .border_1()
                        .border_color(theme.line)
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(12.0))
                                .child(differ_logo(34.0, theme.mode, theme.bright))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .child(
                                            div()
                                                .font_family(FONT_DISPLAY)
                                                .text_size(px(26.0))
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(theme.bright)
                                                .line_height(px(30.0))
                                                .child("Differ"),
                                        )
                                        .child(
                                            div()
                                                .font_family(FONT_MONO)
                                                .text_size(px(12.0))
                                                .text_color(theme.dim)
                                                .child(format!("v{}", version)),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(14.0))
                                .line_height(px(22.0))
                                .text_color(theme.fg)
                                .max_w(px(520.0))
                                .child("Git geçmişini, dal çizelgesini, satır içi değişiklikleri ve GitHub akışlarını tek pencereden net biçimde yönetin."),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(10.0))
                                .mt(px(4.0))
                                .child(
                                    button_with_icon(
                                        "welcome-open-repo",
                                        "folder-open",
                                        if busy {
                                            "Depo Açılıyor..."
                                        } else {
                                            "Git Deposu Aç"
                                        },
                                        ButtonTone::Primary,
                                        ButtonSize::Lg,
                                        theme,
                                    )
                                    .on_click(cx.listener(|this, _ev, window, cx| {
                                        this.pick_repo_dialog(window, cx);
                                    })),
                                ),
                        ),
                )
                // Recent repositories list
                .child(if !recent_items.is_empty() {
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .child(
                            div()
                                .px(px(14.0))
                                .text_size(px(12.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.dim)
                                .child("Son Depolar"),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .rounded(px(16.0))
                                .bg(theme.surface)
                                .border_1()
                                .border_color(theme.line)
                                .overflow_hidden()
                                .children(recent_items),
                        )
                        .child(
                            div()
                                .px(px(14.0))
                                .text_size(px(12.0))
                                .text_color(theme.dim)
                                .child("Bir depoya tıklayarak geçmişi, çalışma alanını ve GitHub durumunu yükleyin."),
                        )
                        .into_any_element()
                } else {
                    empty_state_with_icon(
                        "git-branch",
                        "Henüz açılmış bir depo yok",
                        "Başlamak için bilgisayarınızdaki bir Git klasörünü açın veya yeni bir depo başlatın.",
                        theme,
                    )
                }),
        )
        .into_any_element()
}
