//! 4-tab Settings modal: General (Theme, UI Scale, Diff/Merge defaults, Git identity & GPG),
//! AI (Ollama, LM Studio, Gemini), SMTP (Patch mail), and Update (Check, Release notes, Self-Update).

use gpui::{div, prelude::*, px, AnyElement, Context, FontWeight, SharedString, Window};

use crate::core::models::{AiProvider, DiffViewMode, MergeMethod};
use crate::ui::components::markdown::render_markdown;
use crate::ui::components::widgets::{button_base, pill, section_label, ButtonTone};
use crate::ui::root::{DifferApp, SettingsTab};
use crate::ui::theme::ThemeMode;

pub fn render_settings_dialog(
    app: &mut DifferApp,
    window: &mut Window,
    cx: &mut Context<DifferApp>,
) -> AnyElement {
    let store = app.store.read(cx);
    let theme = store.theme;
    let tab = app.settings_tab;

    let tabs = [
        (SettingsTab::General, "Genel & Git"),
        (SettingsTab::Ai, "Yapay Zeka"),
        (SettingsTab::Smtp, "SMTP Patch"),
        (SettingsTab::Update, "Güncelleme"),
    ];

    let tab_bar = div()
        .flex()
        .flex_row()
        .gap(px(4.0))
        .pb(px(8.0))
        .border_b_1()
        .border_color(theme.line)
        .children(tabs.into_iter().map(|(t, label)| {
            let active = tab == t;
            let id: SharedString = format!("settings-tab-{:?}", t).into();
            button_base(
                id,
                label,
                if active {
                    ButtonTone::Primary
                } else {
                    ButtonTone::Quiet
                },
                theme,
            )
            .on_click(cx.listener(move |this, _ev, _window, cx| {
                this.settings_tab = t;
                if t == SettingsTab::Ai {
                    this.load_ai_status(cx);
                } else if t == SettingsTab::Update {
                    this.check_for_updates(cx);
                }
                cx.notify();
            }))
        }));

    let content: AnyElement = match tab {
        SettingsTab::General => render_general_tab(app, window, cx),
        SettingsTab::Ai => render_ai_tab(app, window, cx),
        SettingsTab::Smtp => render_smtp_tab(app, window, cx),
        SettingsTab::Update => render_update_tab(app, cx),
    };

    div()
        .id("settings-backdrop")
        .absolute()
        .inset_0()
        .occlude()
        .flex()
        .items_center()
        .justify_center()
        .bg(theme.scrim)
        .p(px(24.0))
        .on_click(cx.listener(|this, _ev, _window, cx| this.close_modal(cx)))
        .child(
            div()
                .id("settings-card")
                .occlude()
                .on_click(|_ev, _window, cx| cx.stop_propagation())
                .flex()
                .flex_col()
                .w(px(640.0))
                .max_h(px(660.0))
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
                                .child("Ayarlar"),
                        )
                        .child(
                            crate::ui::components::widgets::icon_button(
                                "settings-close-x",
                                "x",
                                ButtonTone::Quiet,
                                theme,
                            )
                            .on_click(cx.listener(
                                |this, _ev, _window, cx| {
                                    this.close_modal(cx);
                                },
                            )),
                        ),
                )
                .child(tab_bar)
                .child(
                    div()
                        .id("settings-body-scroll")
                        .flex()
                        .flex_col()
                        .flex_1()
                        .gap(px(12.0))
                        .overflow_y_scroll()
                        .child(content),
                ),
        )
        .into_any_element()
}

fn render_general_tab(
    app: &mut DifferApp,
    window: &mut Window,
    cx: &mut Context<DifferApp>,
) -> AnyElement {
    let store = app.store.read(cx);
    let theme = store.theme;
    let settings = store.prefs.settings.clone();
    let mode = store.prefs.theme_mode;
    let git_name = app.git_name_input.clone();
    let git_email = app.git_email_input.clone();
    let git_key = app.git_signing_key_input.clone();
    let gpg_sign = app.git_gpg_sign_enabled;

    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(section_label("GÖRÜNÜM VE ÖLÇEK", theme))
        .child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap(px(6.0))
                .child(
                    button_base(
                        "set-theme-dark",
                        "Koyu Tema",
                        if mode == ThemeMode::Dark {
                            ButtonTone::Primary
                        } else {
                            ButtonTone::Secondary
                        },
                        theme,
                    )
                    .on_click(cx.listener(|this, _ev, _window, cx| {
                        this.store
                            .update(cx, |s, cx| s.set_theme_mode(ThemeMode::Dark, cx));
                    })),
                )
                .child(
                    button_base(
                        "set-theme-light",
                        "Açık Tema",
                        if mode == ThemeMode::Light {
                            ButtonTone::Primary
                        } else {
                            ButtonTone::Secondary
                        },
                        theme,
                    )
                    .on_click(cx.listener(|this, _ev, _window, cx| {
                        this.store
                            .update(cx, |s, cx| s.set_theme_mode(ThemeMode::Light, cx));
                    })),
                )
                .children([0.85f32, 1.0, 1.15, 1.25].into_iter().map(|scale| {
                    let active = (settings.ui_scale - scale).abs() < 0.02;
                    let id: SharedString = format!("ui-scale-{:.2}", scale).into();
                    button_base(
                        id,
                        format!("{}%", (scale * 100.0).round() as i32),
                        if active {
                            ButtonTone::Primary
                        } else {
                            ButtonTone::Secondary
                        },
                        theme,
                    )
                    .on_click(cx.listener(move |this, _ev, window, cx| {
                        window.set_rem_size(px(16.0 * scale));
                        this.store.update(cx, |s, cx| {
                            let mut next = s.prefs.settings.clone();
                            next.ui_scale = scale;
                            s.update_settings(next, cx);
                        });
                    }))
                })),
        )
        .child(section_label(
            "DIFF VE PR BİRLEŞTİRME VARSAYILANLARI",
            theme,
        ))
        .child(
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap(px(6.0))
                .child(
                    button_base(
                        "set-diff-unified",
                        "Unified Diff",
                        if settings.diff_view_mode == DiffViewMode::Unified {
                            ButtonTone::Primary
                        } else {
                            ButtonTone::Secondary
                        },
                        theme,
                    )
                    .on_click(cx.listener(|this, _ev, _window, cx| {
                        this.store.update(cx, |s, cx| {
                            let mut next = s.prefs.settings.clone();
                            next.diff_view_mode = DiffViewMode::Unified;
                            s.update_settings(next, cx);
                        });
                    })),
                )
                .child(
                    button_base(
                        "set-diff-split",
                        "Split Diff",
                        if settings.diff_view_mode == DiffViewMode::Split {
                            ButtonTone::Primary
                        } else {
                            ButtonTone::Secondary
                        },
                        theme,
                    )
                    .on_click(cx.listener(|this, _ev, _window, cx| {
                        this.store.update(cx, |s, cx| {
                            let mut next = s.prefs.settings.clone();
                            next.diff_view_mode = DiffViewMode::Split;
                            s.update_settings(next, cx);
                        });
                    })),
                )
                .children(
                    [
                        (MergeMethod::Squash, "PR: Squash"),
                        (MergeMethod::Merge, "PR: Merge"),
                        (MergeMethod::Rebase, "PR: Rebase"),
                    ]
                    .into_iter()
                    .map(|(m, label)| {
                        let active = settings.merge_method == m;
                        let id: SharedString = format!("set-merge-{:?}", m).into();
                        button_base(
                            id,
                            label,
                            if active {
                                ButtonTone::Primary
                            } else {
                                ButtonTone::Secondary
                            },
                            theme,
                        )
                        .on_click(cx.listener(
                            move |this, _ev, _window, cx| {
                                this.store.update(cx, |s, cx| {
                                    let mut next = s.prefs.settings.clone();
                                    next.merge_method = m;
                                    s.update_settings(next, cx);
                                });
                            },
                        ))
                    }),
                ),
        )
        .child(section_label("GIT KİMLİK VE GPG İMZA", theme))
        .child(git_name.update(cx, |i, cx| {
            i.render_themed(theme, 34.0, window, cx).into_any_element()
        }))
        .child(git_email.update(cx, |i, cx| {
            i.render_themed(theme, 34.0, window, cx).into_any_element()
        }))
        .child(git_key.update(cx, |i, cx| {
            i.render_themed(theme, 34.0, window, cx).into_any_element()
        }))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    button_base(
                        "set-git-gpg-toggle",
                        if gpg_sign {
                            "✓ Commitleri GPG ile imzala"
                        } else {
                            "Commitleri GPG ile imzala"
                        },
                        if gpg_sign {
                            ButtonTone::Primary
                        } else {
                            ButtonTone::Secondary
                        },
                        theme,
                    )
                    .on_click(cx.listener(|this, _ev, _window, cx| {
                        this.git_gpg_sign_enabled = !this.git_gpg_sign_enabled;
                        cx.notify();
                    })),
                )
                .child(
                    button_base(
                        "save-git-settings-btn",
                        "Git Ayarlarını Kaydet",
                        ButtonTone::Primary,
                        theme,
                    )
                    .on_click(cx.listener(|this, _ev, _window, cx| {
                        this.save_git_settings(cx);
                    })),
                ),
        )
        .into_any_element()
}

fn render_ai_tab(
    app: &mut DifferApp,
    window: &mut Window,
    cx: &mut Context<DifferApp>,
) -> AnyElement {
    let store = app.store.read(cx);
    let theme = store.theme;
    let settings = store.prefs.settings.clone();
    let provider = settings.ai_provider;
    let sys_info = app.ai_system_info.clone();
    let lm_info = app.ai_lm_studio_info.clone();
    let gemini_models = app.ai_gemini_models.clone();
    let gemini_loading = app.ai_gemini_models_loading;
    let gemini_error = app.ai_gemini_error.clone();
    let active_gemini_model = settings.gemini_model.clone();
    let has_gemini_key = app.secret_status.as_ref().is_some_and(|s| s.gemini_api_key);

    let model_input = app.ai_model_input.clone();
    let gemini_key_input = app.gemini_key_input.clone();

    div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(section_label("YAPAY ZEKA SAĞLAYICISI", theme))
        .child(
            div()
                .flex()
                .flex_row()
                .gap(px(6.0))
                .children(
                    [
                        (AiProvider::Ollama, "Ollama (Yerel)"),
                        (AiProvider::Lmstudio, "LM Studio"),
                        (AiProvider::Gemini, "Google Gemini"),
                    ]
                    .into_iter()
                    .map(|(p, label)| {
                        let active = provider == p;
                        let id: SharedString = format!("ai-prov-{:?}", p).into();
                        button_base(
                            id,
                            label,
                            if active {
                                ButtonTone::Primary
                            } else {
                                ButtonTone::Secondary
                            },
                            theme,
                        )
                        .on_click(cx.listener(move |this, _ev, _window, cx| {
                            this.store.update(cx, |s, cx| {
                                let mut next = s.prefs.settings.clone();
                                next.ai_provider = p;
                                s.update_settings(next, cx);
                            });
                            this.sync_ai_model_input(cx);
                        }))
                    }),
                ),
        )
        .when_some(sys_info.as_ref().filter(|_| provider == AiProvider::Ollama), |el, info| {
            let rec = info.recommended_model.clone();
            el.child(
                div()
                    .p(px(10.0))
                    .rounded(px(8.0))
                    .bg(theme.sunk)
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.fg)
                            .child(format!(
                                "Sistem: {} • RAM: {:.1} GB • GPU: {} • Önerilen: {}",
                                info.distro, info.ram_gb, info.gpu_name, info.recommended_model
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(px(6.0))
                            .child(pill(
                                if info.ollama_running {
                                    "Ollama Çalışıyor"
                                } else if info.ollama_installed {
                                    "Ollama Kurulu (Kapalı)"
                                } else {
                                    "Ollama Kurulu Değil"
                                },
                                if info.ollama_running {
                                    theme.green
                                } else {
                                    theme.orange
                                },
                                theme.raised,
                            ))
                            .when(!info.ollama_installed, |b| {
                                b.child(
                                    button_base("ai-install-ollama", "Ollama Kur", ButtonTone::Secondary, theme)
                                        .on_click(cx.listener(|this, _ev, _window, cx| {
                                            this.install_ollama(cx);
                                        })),
                                )
                            })
                            .child(
                                button_base(
                                    "ai-pull-recommended",
                                    format!("Model Çek ({})", rec),
                                    ButtonTone::Secondary,
                                    theme,
                                )
                                .on_click(cx.listener(move |this, _ev, _window, cx| {
                                    this.pull_ollama_model(rec.clone(), cx);
                                })),
                            ),
                    ),
            )
        })
        .when_some(lm_info.as_ref().filter(|_| provider == AiProvider::Lmstudio), |el, info| {
            el.child(
                div()
                    .p(px(10.0))
                    .rounded(px(8.0))
                    .bg(theme.sunk)
                    .text_xs()
                    .text_color(if info.running { theme.green } else { theme.orange })
                    .child(if info.running {
                        format!("LM Studio aktif ({} model yüklü)", info.models.len())
                    } else {
                        "LM Studio yerel sunucusu (127.0.0.1:1234) algılanmadı.".to_string()
                    }),
            )
        })
        .when(provider == AiProvider::Gemini, |el| {
            el.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.dim)
                            .child(if has_gemini_key {
                                "Gemini API anahtarı anahtarlıkta kayıtlı (değiştirmek için yenisini girin):"
                            } else {
                                "Gemini API anahtarı (OS anahtarlığında güvenle saklanır):"
                            }),
                    )
                    .child(gemini_key_input.update(cx, |i, cx| {
                        i.render_themed(theme, 34.0, window, cx).into_any_element()
                    }))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap(px(6.0))
                            .child(
                                button_base("save-gemini-key", "API Anahtarını Kaydet", ButtonTone::Primary, theme)
                                    .on_click(cx.listener(|this, _ev, _window, cx| {
                                        this.save_gemini_api_key(cx);
                                    })),
                            )
                            .child(
                                button_base(
                                    "list-gemini-models",
                                    if gemini_loading {
                                        "Modeller Yükleniyor..."
                                    } else {
                                        "Modelleri Listele"
                                    },
                                    ButtonTone::Secondary,
                                    theme,
                                )
                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                    this.load_gemini_models(cx);
                                })),
                            )
                            .when(has_gemini_key, |b| {
                                b.child(
                                    button_base("clear-gemini-key", "Anahtarı Sil", ButtonTone::Danger, theme)
                                        .on_click(cx.listener(|this, _ev, _window, cx| {
                                            this.clear_gemini_api_key(cx);
                                        })),
                                )
                            }),
                    )
                    .when_some(gemini_error, |b, err| {
                        b.child(
                            div()
                                .p(px(8.0))
                                .rounded(px(8.0))
                                .bg(theme.red_soft)
                                .border_1()
                                .border_color(theme.red)
                                .text_xs()
                                .text_color(theme.red)
                                .child(err),
                        )
                    })
                    .when(!gemini_models.is_empty(), |m| {
                        m.child(
                            div()
                                .id("gemini-models-scroll")
                                .flex()
                                .flex_wrap()
                                .gap(px(4.0))
                                .max_h(px(150.0))
                                .p(px(6.0))
                                .rounded(px(10.0))
                                .bg(theme.sunk)
                                .border_1()
                                .border_color(theme.line)
                                .overflow_y_scroll()
                                .children(gemini_models.iter().enumerate().map(|(i, gm)| {
                                    let gname = gm.clone();
                                    let is_active = *gm == active_gemini_model;
                                    let id: SharedString = format!("pick-gemini-{}", i).into();
                                    button_base(
                                        id,
                                        gm.clone(),
                                        if is_active {
                                            ButtonTone::Primary
                                        } else {
                                            ButtonTone::Quiet
                                        },
                                        theme,
                                    )
                                    .on_click(cx.listener(move |this, _ev, _window, cx| {
                                        this.ai_model_input
                                            .update(cx, |inp, cx| inp.set_value(gname.clone(), cx));
                                        this.save_ai_model(cx);
                                    }))
                                })),
                        )
                    }),
            )
        })
        .child(section_label("AKTİF MODEL ADI", theme))
        .child(
            div()
                .flex()
                .flex_row()
                .gap(px(6.0))
                .child(div().flex_1().child(model_input.update(cx, |i, cx| {
                    i.render_themed(theme, 34.0, window, cx).into_any_element()
                })))
                .child(
                    button_base("save-ai-model-btn", "Modeli Kaydet", ButtonTone::Primary, theme)
                        .on_click(cx.listener(|this, _ev, _window, cx| {
                            this.save_ai_model(cx);
                        })),
                ),
        )
        .into_any_element()
}

fn render_smtp_tab(
    app: &mut DifferApp,
    window: &mut Window,
    cx: &mut Context<DifferApp>,
) -> AnyElement {
    let theme = app.store.read(cx).theme;
    let enabled = app.smtp_enabled_draft;
    let use_tls = app.smtp_tls_draft;
    let host = app.smtp_host_input.clone();
    let port = app.smtp_port_input.clone();
    let user = app.smtp_user_input.clone();
    let pass = app.smtp_pass_input.clone();
    let from = app.smtp_from_input.clone();
    let to = app.smtp_to_input.clone();

    div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(section_label("SMTP PATCH E-POSTA AYARLARI", theme))
        .child(
            div()
                .flex()
                .flex_row()
                .gap(px(6.0))
                .child(
                    button_base(
                        "smtp-enable-toggle",
                        if enabled {
                            "✓ SMTP Etkin"
                        } else {
                            "SMTP Devre Dışı"
                        },
                        if enabled {
                            ButtonTone::Primary
                        } else {
                            ButtonTone::Secondary
                        },
                        theme,
                    )
                    .on_click(cx.listener(|this, _ev, _window, cx| {
                        this.smtp_enabled_draft = !this.smtp_enabled_draft;
                        cx.notify();
                    })),
                )
                .child(
                    button_base(
                        "smtp-tls-toggle",
                        if use_tls {
                            "✓ STARTTLS / TLS"
                        } else {
                            "TLS Kapalı"
                        },
                        if use_tls {
                            ButtonTone::Primary
                        } else {
                            ButtonTone::Secondary
                        },
                        theme,
                    )
                    .on_click(cx.listener(|this, _ev, _window, cx| {
                        this.smtp_tls_draft = !this.smtp_tls_draft;
                        cx.notify();
                    })),
                ),
        )
        .child(host.update(cx, |i, cx| {
            i.render_themed(theme, 34.0, window, cx).into_any_element()
        }))
        .child(port.update(cx, |i, cx| {
            i.render_themed(theme, 34.0, window, cx).into_any_element()
        }))
        .child(user.update(cx, |i, cx| {
            i.render_themed(theme, 34.0, window, cx).into_any_element()
        }))
        .child(pass.update(cx, |i, cx| {
            i.render_themed(theme, 34.0, window, cx).into_any_element()
        }))
        .child(from.update(cx, |i, cx| {
            i.render_themed(theme, 34.0, window, cx).into_any_element()
        }))
        .child(to.update(cx, |i, cx| {
            i.render_themed(theme, 34.0, window, cx).into_any_element()
        }))
        .child(
            div().flex().justify_end().child(
                button_base(
                    "save-smtp-btn",
                    "SMTP Ayarlarını Kaydet",
                    ButtonTone::Primary,
                    theme,
                )
                .on_click(cx.listener(|this, _ev, _window, cx| {
                    this.save_smtp_settings(cx);
                })),
            ),
        )
        .into_any_element()
}

fn render_update_tab(app: &mut DifferApp, cx: &mut Context<DifferApp>) -> AnyElement {
    let store = app.store.read(cx);
    let theme = store.theme;
    let current = store.app_version.clone();
    let info = store.update_info.clone();
    let checking = app.update_checking;
    let installing = app.update_installing;
    let installed_ver = app.update_installed_version.clone();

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
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.bright)
                        .child(format!("Mevcut Sürüm: v{}", current)),
                )
                .child(
                    button_base(
                        "update-check-btn",
                        if checking {
                            "Kontrol ediliyor..."
                        } else {
                            "Güncellemeleri Kontrol Et"
                        },
                        ButtonTone::Secondary,
                        theme,
                    )
                    .on_click(cx.listener(|this, _ev, _window, cx| {
                        this.check_for_updates(cx);
                    })),
                ),
        )
        .when_some(info, |el, upd| {
            let release_url = upd.html_url.clone();
            el.child(
                div()
                    .p(px(12.0))
                    .rounded(px(10.0))
                    .bg(theme.sunk)
                    .border_1()
                    .border_color(theme.line)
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
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(if upd.has_update {
                                        theme.green
                                    } else {
                                        theme.bright
                                    })
                                    .child(if upd.has_update {
                                        format!("Yeni sürüm mevcut: v{}", upd.latest_version)
                                    } else {
                                        "En güncel sürümü kullanıyorsunuz.".to_string()
                                    }),
                            )
                            .child(
                                button_base(
                                    "open-release-page",
                                    "Sürüm Sayfası ↗",
                                    ButtonTone::Quiet,
                                    theme,
                                )
                                .on_click(cx.listener(
                                    move |_this, _ev, _window, cx| {
                                        cx.open_url(&release_url);
                                    },
                                )),
                            ),
                    )
                    .when(
                        upd.has_update && upd.can_self_update && installed_ver.is_none(),
                        |b| {
                            b.child(
                                button_base(
                                    "install-update-btn",
                                    if installing {
                                        "İndiriliyor ve doğrulanıyor..."
                                    } else {
                                        "Güncellemeyi İndir ve Kur"
                                    },
                                    ButtonTone::Primary,
                                    theme,
                                )
                                .on_click(cx.listener(
                                    |this, _ev, _window, cx| {
                                        this.install_app_update(cx);
                                    },
                                )),
                            )
                        },
                    )
                    .when_some(installed_ver, |b, v| {
                        b.child(
                            button_base(
                                "restart-after-update-btn",
                                format!("v{} kuruldu — Yeniden Başlat", v),
                                ButtonTone::Primary,
                                theme,
                            )
                            .on_click(cx.listener(
                                |this, _ev, _window, cx| {
                                    this.restart_application(cx);
                                },
                            )),
                        )
                    })
                    .child(render_markdown(&upd.release_notes, theme)),
            )
        })
        .into_any_element()
}
