//! Embedded SVG icons, Differ logos, and Geist / Cal Sans / Geist Mono fonts for GPUI.

use std::borrow::Cow;

use gpui::{prelude::*, px, svg, AnyElement, App, AssetSource, Hsla, Result, SharedString};
use rust_embed::RustEmbed;

use crate::ui::theme::{Theme, ThemeMode};

pub const FONT_SANS: &str = "Geist";
pub const FONT_DISPLAY: &str = "Cal Sans";
pub const FONT_MONO: &str = "Geist Mono";

#[derive(RustEmbed)]
#[folder = "assets/"]
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path.is_empty() {
            return Ok(None);
        }
        Ok(Self::get(path).map(|f| f.data))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        Ok(Self::iter()
            .filter(|p| p.starts_with(path))
            .map(SharedString::from)
            .collect())
    }
}

/// Registers embedded Geist, Geist Mono, and Cal Sans fonts with GPUI's text system.
pub fn load_embedded_fonts(cx: &App) {
    let mut font_bytes: Vec<Cow<'static, [u8]>> = Vec::new();
    for path in [
        "fonts/Geist-Regular.ttf",
        "fonts/GeistMono-Regular.ttf",
        "fonts/CalSans-Regular.ttf",
    ] {
        if let Some(file) = Assets::get(path) {
            font_bytes.push(file.data);
        }
    }
    if !font_bytes.is_empty() {
        let _ = cx.text_system().add_fonts(font_bytes);
    }
}

/// Renders an embedded Lucide or custom SVG icon cleanly at the given pixel size and color.
pub fn icon(name: &str, size_px: f32, color: Hsla) -> AnyElement {
    let path: SharedString = format!("icons/{}.svg", name).into();
    svg()
        .path(path)
        .size(px(size_px))
        .text_color(color)
        .flex_shrink_0()
        .into_any_element()
}

/// Renders the monochrome Differ logo, automatically matching dark/light theme.
pub fn differ_logo(height_px: f32, mode: ThemeMode, color: Hsla) -> AnyElement {
    let path = match mode {
        ThemeMode::Dark => "icons/differ-white.svg",
        ThemeMode::Light => "icons/differ-black.svg",
    };
    svg()
        .path(path)
        .size(px(height_px))
        .text_color(color)
        .flex_shrink_0()
        .into_any_element()
}

/// Exact port of `FileTypeIcon` from original `src/components/Icons.tsx`.
pub fn file_type_icon(file_path: &str, size_px: f32, theme: Theme) -> AnyElement {
    let lower = file_path.to_ascii_lowercase();
    let base = lower.rsplit('/').next().unwrap_or(&lower);
    let ext = base.rsplit_once('.').map(|(_, e)| e).unwrap_or("");

    let (name, color) = if matches!(
        base,
        "package-lock.json" | "cargo.lock" | "pnpm-lock.yaml" | "yarn.lock"
    ) || ext == "lock"
    {
        ("lock", theme.dim)
    } else if matches!(ext, "json" | "jsonc") {
        ("file-json", theme.yellow)
    } else if matches!(ext, "toml" | "yaml" | "yml" | "ini") {
        ("braces", theme.orange)
    } else if matches!(ext, "css" | "scss") {
        ("palette", theme.magenta)
    } else if ext == "sql" {
        ("database", theme.cyan)
    } else if matches!(ext, "sh" | "bash" | "zsh" | "ps1") || base == "dockerfile" {
        ("terminal", theme.green)
    } else if matches!(ext, "png" | "svg" | "jpg" | "jpeg" | "webp" | "ico") {
        ("file-image", theme.magenta)
    } else if matches!(ext, "md" | "txt") || base == "license" {
        ("file-text", theme.fg)
    } else if base.starts_with('.') || matches!(ext, "conf" | "config") {
        ("settings-2", theme.dim)
    } else if matches!(
        ext,
        "ts" | "tsx"
            | "js"
            | "jsx"
            | "mjs"
            | "cjs"
            | "rs"
            | "py"
            | "go"
            | "c"
            | "cpp"
            | "h"
            | "java"
            | "kt"
            | "html"
            | "xml"
    ) {
        ("file-code-2", theme.cyan)
    } else {
        ("file-text", theme.dim)
    };

    icon(name, size_px, color)
}

/// Exact port of `EditorBrandIcon` from original `src/components/Icons.tsx`.
pub fn editor_brand_icon(editor_id: &str, size_px: f32, theme: Theme) -> AnyElement {
    match editor_id {
        "code" => icon("editor-code", size_px, gpui::rgb(0x007acc).into()),
        "zed" => icon("editor-zed", size_px, theme.bright),
        "cursor" => icon("editor-cursor", size_px, theme.bright),
        "codium" | "code-oss" => icon("file-code-2", size_px, theme.cyan),
        "nvim" | "vim" | "hx" => icon("terminal", size_px, theme.green),
        _ => icon("code-2", size_px, theme.fg),
    }
}
