//! Noir design system theme tokens for GPUI (Dark & Light palettes — 1:1 with @noirlang/components).

use gpui::{hsla, rgb, rgba, Hsla};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeMode {
    Dark,
    Light,
}

#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub mode: ThemeMode,
    pub bg: Hsla,
    pub sunk: Hsla,
    pub surface: Hsla,
    pub raised: Hsla,
    pub line: Hsla,
    pub line_subtle: Hsla,
    pub muted: Hsla,
    pub fg: Hsla,
    pub bright: Hsla,
    pub dim: Hsla,
    pub accent: Hsla,
    pub on_accent: Hsla,
    pub focus: Hsla,
    pub scrim: Hsla,
    pub glass_bg: Hsla,
    pub glass_border: Hsla,
    pub glass_hi: Hsla,
    pub green: Hsla,
    pub green_soft: Hsla,
    pub cyan: Hsla,
    pub cyan_soft: Hsla,
    pub red: Hsla,
    pub red_soft: Hsla,
    pub magenta: Hsla,
    pub orange: Hsla,
    pub orange_soft: Hsla,
    pub yellow: Hsla,
    pub yellow_soft: Hsla,
    pub diff_add_bg: Hsla,
    pub diff_add_word_bg: Hsla,
    pub diff_del_bg: Hsla,
    pub diff_del_word_bg: Hsla,
    pub diff_hunk_bg: Hsla,
    pub selection_bg: Hsla,
    pub hover_bg: Hsla,
}

impl Theme {
    pub fn dark() -> Self {
        Self {
            mode: ThemeMode::Dark,
            bg: rgb(0x1e1e1e).into(),
            sunk: rgb(0x171717).into(),
            surface: rgb(0x232323).into(),
            raised: rgb(0x2c2c2c).into(),
            line: rgb(0x303030).into(),
            line_subtle: rgba(0x3030308c).into(),
            muted: rgb(0x474747).into(),
            fg: rgb(0xd4d4d4).into(),
            bright: rgb(0xffffff).into(),
            dim: rgb(0x8f8f8f).into(),
            accent: rgb(0xf5f5f5).into(),
            on_accent: rgb(0x1e1e1e).into(),
            focus: rgba(0xffffffbf).into(),
            scrim: rgba(0x00000080).into(),
            glass_bg: rgba(0x232323eb).into(),
            glass_border: rgba(0xffffff1f).into(),
            glass_hi: rgba(0xffffff24).into(),
            green: rgb(0x30d158).into(),
            green_soft: hsla(135.0 / 360.0, 0.64, 0.50, 0.16),
            cyan: rgb(0x64d2ff).into(),
            cyan_soft: hsla(198.0 / 360.0, 1.0, 0.70, 0.14),
            red: rgb(0xff453a).into(),
            red_soft: hsla(3.0 / 360.0, 1.0, 0.61, 0.15),
            magenta: rgb(0xbf5af2).into(),
            orange: rgb(0xff9f0a).into(),
            orange_soft: hsla(36.0 / 360.0, 1.0, 0.52, 0.15),
            yellow: rgb(0xffd60a).into(),
            yellow_soft: hsla(50.0 / 360.0, 1.0, 0.52, 0.15),
            diff_add_bg: hsla(135.0 / 360.0, 0.64, 0.50, 0.11),
            diff_add_word_bg: hsla(135.0 / 360.0, 0.64, 0.50, 0.26),
            diff_del_bg: hsla(3.0 / 360.0, 1.0, 0.61, 0.11),
            diff_del_word_bg: hsla(3.0 / 360.0, 1.0, 0.61, 0.26),
            diff_hunk_bg: hsla(198.0 / 360.0, 1.0, 0.70, 0.09),
            selection_bg: hsla(0.0, 0.0, 0.96, 0.11),
            hover_bg: hsla(0.0, 0.0, 1.0, 0.045),
        }
    }

    pub fn light() -> Self {
        Self {
            mode: ThemeMode::Light,
            bg: rgb(0xf4efe6).into(),
            sunk: rgb(0xebe5d9).into(),
            surface: rgb(0xf8f4ec).into(),
            raised: rgb(0xe2dccf).into(),
            line: rgb(0xddd6c8).into(),
            line_subtle: rgba(0xddd6c899).into(),
            muted: rgb(0xcbc4b6).into(),
            fg: rgb(0x2a2723).into(),
            bright: rgb(0x0f0e0c).into(),
            dim: rgb(0x69645b).into(),
            accent: rgb(0x141311).into(),
            on_accent: rgb(0xf4efe6).into(),
            focus: rgba(0x0f0e0cb3).into(),
            scrim: rgba(0x0f0e0c38).into(),
            glass_bg: rgba(0xf8f4ecef).into(),
            glass_border: rgba(0x0f0e0c18).into(),
            glass_hi: rgba(0xffffffe6).into(),
            green: rgb(0x248a3d).into(),
            green_soft: hsla(135.0 / 360.0, 0.58, 0.34, 0.14),
            cyan: rgb(0x0071a4).into(),
            cyan_soft: hsla(199.0 / 360.0, 1.0, 0.32, 0.12),
            red: rgb(0xd70015).into(),
            red_soft: hsla(354.0 / 360.0, 1.0, 0.42, 0.12),
            magenta: rgb(0x8944ab).into(),
            orange: rgb(0xc93400).into(),
            orange_soft: hsla(15.0 / 360.0, 1.0, 0.39, 0.12),
            yellow: rgb(0xa05a00).into(),
            yellow_soft: hsla(34.0 / 360.0, 1.0, 0.31, 0.12),
            diff_add_bg: hsla(135.0 / 360.0, 0.58, 0.34, 0.11),
            diff_add_word_bg: hsla(135.0 / 360.0, 0.58, 0.34, 0.24),
            diff_del_bg: hsla(354.0 / 360.0, 1.0, 0.42, 0.10),
            diff_del_word_bg: hsla(354.0 / 360.0, 1.0, 0.42, 0.22),
            diff_hunk_bg: hsla(199.0 / 360.0, 1.0, 0.32, 0.08),
            selection_bg: hsla(30.0 / 360.0, 0.10, 0.08, 0.09),
            hover_bg: hsla(30.0 / 360.0, 0.10, 0.08, 0.045),
        }
    }

    pub fn from_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Dark => Self::dark(),
            ThemeMode::Light => Self::light(),
        }
    }

    /// Matches original `LANE_COLORS` order from `src/lib/graph.ts`.
    pub fn graph_lane_color(&self, lane: usize) -> Hsla {
        let palette = [
            self.accent,
            self.cyan,
            self.magenta,
            self.orange,
            self.yellow,
            self.green,
            self.red,
        ];
        palette[lane % palette.len()]
    }
}
