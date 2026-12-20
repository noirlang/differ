//! Reusable single-line and multi-line GPUI text input entity with clipboard, cursor and focus support.

use gpui::{
    div, prelude::*, px, ClipboardItem, Context, EventEmitter, FocusHandle, Focusable, IntoElement,
    KeyDownEvent, MouseButton, Render, SharedString, Window,
};

use crate::ui::theme::Theme;

#[derive(Clone, Debug)]
pub enum TextInputEvent {
    Changed(String),
    Submitted(String),
}

pub struct TextInput {
    pub value: String,
    pub placeholder: SharedString,
    pub multiline: bool,
    pub masked: bool,
    pub cursor: usize,
    pub focus_handle: FocusHandle,
}

impl EventEmitter<TextInputEvent> for TextInput {}

impl Focusable for TextInput {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl TextInput {
    pub fn new(
        placeholder: impl Into<SharedString>,
        multiline: bool,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            value: String::new(),
            placeholder: placeholder.into(),
            multiline,
            masked: false,
            cursor: 0,
            focus_handle: cx.focus_handle(),
        }
    }

    pub fn masked(mut self) -> Self {
        self.masked = true;
        self
    }

    pub fn set_value(&mut self, value: impl Into<String>, cx: &mut Context<Self>) {
        self.value = value.into();
        self.cursor = self.value.len();
        cx.notify();
    }

    pub fn text(&self) -> &str {
        &self.value
    }

    fn clamp_cursor(&mut self) {
        if self.cursor > self.value.len() {
            self.cursor = self.value.len();
        }
        while self.cursor > 0 && !self.value.is_char_boundary(self.cursor) {
            self.cursor -= 1;
        }
    }

    fn move_left(&mut self) {
        self.clamp_cursor();
        if self.cursor == 0 {
            return;
        }
        let mut idx = self.cursor - 1;
        while idx > 0 && !self.value.is_char_boundary(idx) {
            idx -= 1;
        }
        self.cursor = idx;
    }

    fn move_right(&mut self) {
        self.clamp_cursor();
        if self.cursor >= self.value.len() {
            return;
        }
        let mut idx = self.cursor + 1;
        while idx < self.value.len() && !self.value.is_char_boundary(idx) {
            idx += 1;
        }
        self.cursor = idx;
    }

    fn insert_str(&mut self, s: &str, cx: &mut Context<Self>) {
        self.clamp_cursor();
        let filtered: String = if self.multiline {
            s.replace("\r\n", "\n")
        } else {
            s.replace(['\r', '\n'], " ")
        };
        if filtered.is_empty() {
            return;
        }
        self.value.insert_str(self.cursor, &filtered);
        self.cursor += filtered.len();
        cx.emit(TextInputEvent::Changed(self.value.clone()));
        cx.notify();
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        let mod_key = event.keystroke.modifiers.control || event.keystroke.modifiers.platform;

        if mod_key {
            match key {
                "v" | "V" => {
                    if let Some(item) = cx.read_from_clipboard() {
                        if let Some(text) = item.text() {
                            self.insert_str(&text, cx);
                        }
                    }
                    cx.stop_propagation();
                    return;
                }
                "c" | "C" => {
                    if !self.masked && !self.value.is_empty() {
                        cx.write_to_clipboard(ClipboardItem::new_string(self.value.clone()));
                    }
                    cx.stop_propagation();
                    return;
                }
                "x" | "X" => {
                    if !self.masked && !self.value.is_empty() {
                        cx.write_to_clipboard(ClipboardItem::new_string(self.value.clone()));
                        self.value.clear();
                        self.cursor = 0;
                        cx.emit(TextInputEvent::Changed(self.value.clone()));
                        cx.notify();
                    }
                    cx.stop_propagation();
                    return;
                }
                "u" | "U" | "a" | "A" => {
                    if key.eq_ignore_ascii_case("u") {
                        self.value.clear();
                        self.cursor = 0;
                        cx.emit(TextInputEvent::Changed(self.value.clone()));
                        cx.notify();
                    } else {
                        self.cursor = self.value.len();
                        cx.notify();
                    }
                    cx.stop_propagation();
                    return;
                }
                "backspace" => {
                    self.clamp_cursor();
                    if self.cursor > 0 {
                        let end = self.cursor;
                        let prefix = &self.value[..end];
                        let trimmed = prefix.trim_end();
                        let start = trimmed
                            .rfind(char::is_whitespace)
                            .map(|i| i + 1)
                            .unwrap_or(0);
                        self.value.drain(start..end);
                        self.cursor = start;
                        cx.emit(TextInputEvent::Changed(self.value.clone()));
                        cx.notify();
                    }
                    cx.stop_propagation();
                    return;
                }
                _ => return,
            }
        }

        match key {
            "backspace" => {
                self.clamp_cursor();
                if self.cursor > 0 {
                    let prev = self.cursor;
                    self.move_left();
                    self.value.drain(self.cursor..prev);
                    cx.emit(TextInputEvent::Changed(self.value.clone()));
                    cx.notify();
                }
                cx.stop_propagation();
            }
            "delete" => {
                self.clamp_cursor();
                if self.cursor < self.value.len() {
                    let start = self.cursor;
                    let mut end = start + 1;
                    while end < self.value.len() && !self.value.is_char_boundary(end) {
                        end += 1;
                    }
                    self.value.drain(start..end);
                    cx.emit(TextInputEvent::Changed(self.value.clone()));
                    cx.notify();
                }
                cx.stop_propagation();
            }
            "left" => {
                self.move_left();
                cx.notify();
                cx.stop_propagation();
            }
            "right" => {
                self.move_right();
                cx.notify();
                cx.stop_propagation();
            }
            "home" => {
                self.cursor = 0;
                cx.notify();
                cx.stop_propagation();
            }
            "end" => {
                self.cursor = self.value.len();
                cx.notify();
                cx.stop_propagation();
            }
            "enter" => {
                if self.multiline && !event.keystroke.modifiers.shift {
                    self.insert_str("\n", cx);
                } else {
                    cx.emit(TextInputEvent::Submitted(self.value.clone()));
                }
                cx.stop_propagation();
            }
            "space" => {
                self.insert_str(" ", cx);
                cx.stop_propagation();
            }
            _ => {
                if let Some(ch) = &event.keystroke.key_char {
                    if !ch.chars().any(|c| c.is_control()) {
                        self.insert_str(ch, cx);
                        cx.stop_propagation();
                    }
                }
            }
        }
    }

    pub fn render_borderless(
        &mut self,
        theme: Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let focused = self.focus_handle.is_focused(window);
        self.clamp_cursor();
        let display_text = if self.value.is_empty() {
            None
        } else if self.masked {
            Some("•".repeat(self.value.chars().count()))
        } else {
            Some(self.value.clone())
        };
        let cursor_display = if focused {
            if let Some(ref txt) = display_text {
                if self.masked {
                    format!("{}|", txt)
                } else {
                    let (before, after) = txt.split_at(self.cursor.min(txt.len()));
                    format!("{}|{}", before, after)
                }
            } else {
                "|".to_string()
            }
        } else {
            display_text.clone().unwrap_or_default()
        };

        div()
            .track_focus(&self.focus_handle)
            .key_context("TextInput")
            .on_key_down(cx.listener(Self::on_key_down))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _ev, window, cx| {
                    this.focus_handle.focus(window, cx);
                    this.cursor = this.value.len();
                    cx.notify();
                }),
            )
            .w_full()
            .text_size(px(13.0))
            .cursor_text()
            .truncate()
            .child(if display_text.is_none() && !focused {
                div().text_color(theme.dim).child(self.placeholder.clone())
            } else {
                div().text_color(theme.bright).child(cursor_display)
            })
    }

    pub fn render_themed(
        &mut self,
        theme: Theme,
        min_height: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let focused = self.focus_handle.is_focused(window);
        self.clamp_cursor();
        let display_text = if self.value.is_empty() {
            None
        } else if self.masked {
            Some("•".repeat(self.value.chars().count()))
        } else {
            Some(self.value.clone())
        };

        let border = if focused { theme.focus } else { theme.line };
        let cursor_display = if focused {
            if let Some(ref txt) = display_text {
                if self.masked {
                    format!("{}|", txt)
                } else {
                    let (before, after) = txt.split_at(self.cursor.min(txt.len()));
                    format!("{}|{}", before, after)
                }
            } else {
                "|".to_string()
            }
        } else {
            display_text.clone().unwrap_or_default()
        };

        div()
            .track_focus(&self.focus_handle)
            .key_context("TextInput")
            .on_key_down(cx.listener(Self::on_key_down))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _ev, window, cx| {
                    this.focus_handle.focus(window, cx);
                    this.cursor = this.value.len();
                    cx.notify();
                }),
            )
            .w_full()
            .min_h(px(min_height))
            .px(px(12.0))
            .py(px(7.0))
            .rounded(px(11.0))
            .bg(theme.sunk)
            .border_1()
            .border_color(border)
            .text_size(px(13.5))
            .cursor_text()
            .child(if display_text.is_none() && !focused {
                div().text_color(theme.dim).child(self.placeholder.clone())
            } else {
                div().text_color(theme.bright).child(cursor_display)
            })
    }
}

impl Render for TextInput {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let min_h = if self.multiline { 76.0 } else { 34.0 };
        self.render_themed(Theme::dark(), min_h, window, cx)
    }
}
