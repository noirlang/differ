//! GPUI UI & state transition tests using `#[gpui::test]`.

use gpui::{AppContext, TestAppContext};

use crate::core::models::{CommitInfo, DiffViewMode};
use crate::state::app_store::{AppStore, ToastKind};
use crate::ui::theme::ThemeMode;

#[gpui::test]
fn test_app_store_theme_and_settings_transitions(cx: &mut TestAppContext) {
    let store = cx.update(|cx| cx.new(AppStore::new));

    store.update(cx, |s, cx| {
        s.set_theme_mode(ThemeMode::Light, cx);
        assert_eq!(s.theme.mode, ThemeMode::Light);
        assert_eq!(s.prefs.theme_mode, ThemeMode::Light);

        let mut next = s.prefs.settings.clone();
        next.diff_view_mode = DiffViewMode::Split;
        next.ui_scale = 1.15;
        s.update_settings(next, cx);
        assert_eq!(s.prefs.settings.diff_view_mode, DiffViewMode::Split);
        assert!((s.prefs.settings.ui_scale - 1.15).abs() < 0.001);
    });
}

#[gpui::test]
fn test_app_store_commit_navigation_and_toasts(cx: &mut TestAppContext) {
    let store = cx.update(|cx| cx.new(AppStore::new));

    store.update(cx, |s, cx| {
        s.commits = std::sync::Arc::new(vec![
            CommitInfo {
                id: "aaa111".into(),
                short_id: "aaa111".into(),
                message: "first".into(),
                author_name: "Melih".into(),
                author_email: "m@n.tr".into(),
                timestamp: 100,
                parent_ids: vec![],
                is_unpushed: false,
            },
            CommitInfo {
                id: "bbb222".into(),
                short_id: "bbb222".into(),
                message: "second".into(),
                author_name: "Melih".into(),
                author_email: "m@n.tr".into(),
                timestamp: 200,
                parent_ids: vec!["aaa111".into()],
                is_unpushed: true,
            },
        ]);
        s.selected_commit_id = Some("aaa111".into());
        s.select_next_commit(1, cx);
        assert_eq!(s.selected_commit_id.as_deref(), Some("bbb222"));

        s.select_next_commit(-1, cx);
        assert_eq!(s.selected_commit_id.as_deref(), Some("aaa111"));

        s.push_toast(ToastKind::Success, "Test bildirimi", cx);
        assert_eq!(s.toasts.len(), 1);
    });
}
