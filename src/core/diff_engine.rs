//! Syntax highlighting (syntect), word-level LCS diff, unified/split pairing, raw patch parsing,
//! and precomputed flat diff rows for zero-jank `uniform_list` rendering.

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::path::Path;
use std::sync::OnceLock;

use syntect::easy::HighlightLines;
use syntect::highlighting::{Color as SyntectColor, ThemeSet};
use syntect::parsing::SyntaxSet;

use crate::core::models::{DiffFile, DiffHunk, DiffLine, DiffViewMode};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WordSegment {
    pub text: String,
    pub changed: bool,
}

#[derive(Clone, Debug)]
pub struct HighlightToken {
    pub text: String,
    pub rgba: u32,
}

#[derive(Clone, Debug)]
pub struct SplitRow {
    pub left: Option<DiffLine>,
    pub right: Option<DiffLine>,
    pub left_words: Option<Vec<WordSegment>>,
    pub right_words: Option<Vec<WordSegment>>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DiffStats {
    pub files: usize,
    pub additions: usize,
    pub deletions: usize,
}

/// A single styled byte range inside a pre-highlighted diff line.
#[derive(Clone, Debug)]
pub struct StyledSpan {
    pub range: Range<usize>,
    pub fg_rgba: Option<u32>,
    pub bg_word_highlight: bool,
}

/// Precomputed single code side (used for unified line or left/right of split line).
#[derive(Clone, Debug)]
pub struct PreparedCodeCell {
    pub line_type: String,
    pub old_lineno: Option<u32>,
    pub new_lineno: Option<u32>,
    pub text: String,
    pub spans: Vec<StyledSpan>,
}

/// Flattened, precomputed diff row for O(1) `uniform_list` rendering.
#[derive(Clone, Debug)]
pub enum FlatDiffRow {
    FileHeader {
        file_idx: usize,
        path: String,
        status: String,
        additions: usize,
        deletions: usize,
        collapsed: bool,
    },
    HunkHeader {
        header: String,
    },
    UnifiedLine(PreparedCodeCell),
    SplitLine {
        left: Option<PreparedCodeCell>,
        right: Option<PreparedCodeCell>,
    },
}

static SYNTAX_SET: OnceLock<SyntaxSet> = OnceLock::new();
static THEME_SET: OnceLock<ThemeSet> = OnceLock::new();

fn syntax_set() -> &'static SyntaxSet {
    SYNTAX_SET.get_or_init(SyntaxSet::load_defaults_newlines)
}

fn theme_set() -> &'static ThemeSet {
    THEME_SET.get_or_init(ThemeSet::load_defaults)
}

fn color_to_u32(c: SyntectColor) -> u32 {
    ((c.r as u32) << 24) | ((c.g as u32) << 16) | ((c.b as u32) << 8) | (c.a as u32)
}

fn find_syntax_for_path<'a>(
    ss: &'a SyntaxSet,
    file_path: &str,
) -> &'a syntect::parsing::SyntaxReference {
    let ext = Path::new(file_path)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    let mapped_ext = match ext.to_ascii_lowercase().as_str() {
        "ts" | "tsx" | "mts" | "cts" | "jsx" | "mjs" | "cjs" => "js",
        "scss" | "sass" | "less" => "css",
        "toml" => "ini",
        _ => ext,
    };
    ss.find_syntax_for_file(file_path)
        .ok()
        .flatten()
        .or_else(|| ss.find_syntax_by_extension(mapped_ext))
        .unwrap_or_else(|| ss.find_syntax_plain_text())
}

/// Builds a flat, pre-highlighted, pre-word-diffed list of rows for `uniform_list`.
/// Intended to run on a background thread (`cx.background_executor().spawn(...)`).
pub fn build_flat_diff_rows(
    files: &[DiffFile],
    mode: DiffViewMode,
    dark: bool,
    collapsed: &HashSet<String>,
    filter_lower: &str,
) -> Vec<FlatDiffRow> {
    let ss = syntax_set();
    let ts = theme_set();
    let theme_name = if dark {
        "base16-ocean.dark"
    } else {
        "InspiredGitHub"
    };
    let theme = ts.themes.get(theme_name);

    let mut rows = Vec::with_capacity(files.len() * 24);

    for (file_idx, file) in files.iter().enumerate() {
        let display_path = if !file.new_path.is_empty() {
            file.new_path.as_str()
        } else {
            file.old_path.as_str()
        };
        if !filter_lower.is_empty()
            && !file.new_path.to_ascii_lowercase().contains(filter_lower)
            && !file.old_path.to_ascii_lowercase().contains(filter_lower)
        {
            continue;
        }

        let mut additions = 0usize;
        let mut deletions = 0usize;
        for h in &file.hunks {
            for l in &h.lines {
                match l.line_type.as_str() {
                    "add" => additions += 1,
                    "delete" => deletions += 1,
                    _ => {}
                }
            }
        }

        let is_collapsed = collapsed.contains(&file.new_path);
        rows.push(FlatDiffRow::FileHeader {
            file_idx,
            path: display_path.to_string(),
            status: file.status.clone(),
            additions,
            deletions,
            collapsed: is_collapsed,
        });

        if is_collapsed {
            continue;
        }

        let syntax = find_syntax_for_path(ss, display_path);

        for hunk in &file.hunks {
            rows.push(FlatDiffRow::HunkHeader {
                header: hunk.header.clone(),
            });

            let (unified_words, split_rows) =
                build_paired_hunk_rows(hunk, mode == DiffViewMode::Split, 150);

            if mode == DiffViewMode::Unified {
                let mut hl = theme.map(|t| HighlightLines::new(syntax, t));
                for (li, line) in hunk.lines.iter().enumerate() {
                    let spans = build_line_spans(
                        &line.content,
                        unified_words.get(&li).map(Vec::as_slice),
                        hl.as_mut(),
                        ss,
                    );
                    rows.push(FlatDiffRow::UnifiedLine(PreparedCodeCell {
                        line_type: line.line_type.clone(),
                        old_lineno: line.old_lineno,
                        new_lineno: line.new_lineno,
                        text: line.content.clone(),
                        spans,
                    }));
                }
            } else {
                let mut hl_left = theme.map(|t| HighlightLines::new(syntax, t));
                let mut hl_right = theme.map(|t| HighlightLines::new(syntax, t));
                for sr in split_rows {
                    let left = sr.left.map(|l| {
                        let spans = build_line_spans(
                            &l.content,
                            sr.left_words.as_deref(),
                            hl_left.as_mut(),
                            ss,
                        );
                        PreparedCodeCell {
                            line_type: l.line_type,
                            old_lineno: l.old_lineno,
                            new_lineno: l.new_lineno,
                            text: l.content,
                            spans,
                        }
                    });
                    let right = sr.right.map(|r| {
                        let spans = build_line_spans(
                            &r.content,
                            sr.right_words.as_deref(),
                            hl_right.as_mut(),
                            ss,
                        );
                        PreparedCodeCell {
                            line_type: r.line_type,
                            old_lineno: r.old_lineno,
                            new_lineno: r.new_lineno,
                            text: r.content,
                            spans,
                        }
                    });
                    rows.push(FlatDiffRow::SplitLine { left, right });
                }
            }
        }
    }

    rows
}

fn build_line_spans(
    line: &str,
    words: Option<&[WordSegment]>,
    hl: Option<&mut HighlightLines<'_>>,
    ss: &SyntaxSet,
) -> Vec<StyledSpan> {
    if line.is_empty() || line.len() > 2000 {
        return Vec::new();
    }

    // Word-level diff takes priority for changed spans
    if let Some(segs) = words {
        let mut spans = Vec::with_capacity(segs.len());
        let mut offset = 0usize;
        for seg in segs {
            let len = seg.text.len();
            if len > 0 && seg.changed {
                spans.push(StyledSpan {
                    range: offset..offset + len,
                    fg_rgba: None,
                    bg_word_highlight: true,
                });
            }
            offset += len;
        }
        return spans;
    }

    // Syntax highlighting via reused HighlightLines (very fast!)
    if let Some(highlighter) = hl {
        if let Ok(ranges) = highlighter.highlight_line(line, ss) {
            let mut spans = Vec::with_capacity(ranges.len());
            let mut offset = 0usize;
            for (style, text) in ranges {
                let len = text.len();
                if len > 0 {
                    spans.push(StyledSpan {
                        range: offset..offset + len,
                        fg_rgba: Some(color_to_u32(style.foreground)),
                        bg_word_highlight: false,
                    });
                }
                offset += len;
            }
            return spans;
        }
    }

    Vec::new()
}

/// Highlights a single line of code for `file_path` using syntect.
pub fn highlight_line(file_path: &str, line: &str, dark: bool) -> Vec<HighlightToken> {
    if line.is_empty() || line.len() > 2000 {
        return vec![HighlightToken {
            text: line.to_string(),
            rgba: if dark { 0xd4d4d4ff } else { 0x2a2723ff },
        }];
    }
    let ss = syntax_set();
    let ts = theme_set();
    let theme_name = if dark {
        "base16-ocean.dark"
    } else {
        "InspiredGitHub"
    };
    let Some(theme) = ts.themes.get(theme_name) else {
        return vec![HighlightToken {
            text: line.to_string(),
            rgba: if dark { 0xd4d4d4ff } else { 0x2a2723ff },
        }];
    };

    let syntax = find_syntax_for_path(ss, file_path);
    let mut highlighter = HighlightLines::new(syntax, theme);
    match highlighter.highlight_line(line, ss) {
        Ok(ranges) => ranges
            .into_iter()
            .map(|(style, text)| HighlightToken {
                text: text.to_string(),
                rgba: color_to_u32(style.foreground),
            })
            .collect(),
        Err(_) => vec![HighlightToken {
            text: line.to_string(),
            rgba: if dark { 0xd4d4d4ff } else { 0x2a2723ff },
        }],
    }
}

fn tokenize_words(line: &str) -> Vec<&str> {
    let mut tokens = Vec::new();
    let mut chars = line.char_indices().peekable();
    while let Some((start, ch)) = chars.next() {
        let kind = if ch.is_alphanumeric() || ch == '_' {
            0
        } else if ch.is_whitespace() {
            1
        } else {
            2
        };
        let mut end = start + ch.len_utf8();
        while let Some(&(idx, next_ch)) = chars.peek() {
            let next_kind = if next_ch.is_alphanumeric() || next_ch == '_' {
                0
            } else if next_ch.is_whitespace() {
                1
            } else {
                2
            };
            if next_kind != kind {
                break;
            }
            end = idx + next_ch.len_utf8();
            chars.next();
        }
        tokens.push(&line[start..end]);
    }
    tokens
}

/// Word-level LCS diff between an old line and a new line.
pub fn compute_word_diff(old_line: &str, new_line: &str) -> (Vec<WordSegment>, Vec<WordSegment>) {
    let a = tokenize_words(old_line);
    let b = tokenize_words(new_line);

    if a.is_empty() || b.is_empty() || a.len() * b.len() > 8000 {
        return (
            vec![WordSegment {
                text: old_line.to_string(),
                changed: true,
            }],
            vec![WordSegment {
                text: new_line.to_string(),
                changed: true,
            }],
        );
    }

    let m = a.len();
    let n = b.len();
    let mut dp = vec![vec![0u16; n + 1]; m + 1];

    for i in (0..m).rev() {
        for j in (0..n).rev() {
            if a[i] == b[j] {
                dp[i][j] = dp[i + 1][j + 1] + 1;
            } else {
                dp[i][j] = dp[i + 1][j].max(dp[i][j + 1]);
            }
        }
    }

    let mut a_same = vec![false; m];
    let mut b_same = vec![false; n];
    let (mut i, mut j) = (0, 0);
    while i < m && j < n {
        if a[i] == b[j] {
            a_same[i] = true;
            b_same[j] = true;
            i += 1;
            j += 1;
        } else if dp[i + 1][j] >= dp[i][j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }

    let coalesce = |tokens: &[&str], same: &[bool]| -> Vec<WordSegment> {
        let mut out: Vec<WordSegment> = Vec::new();
        for (k, &tok) in tokens.iter().enumerate() {
            let changed = !same[k];
            if let Some(prev) = out.last_mut() {
                if prev.changed == changed {
                    prev.text.push_str(tok);
                    continue;
                }
            }
            out.push(WordSegment {
                text: tok.to_string(),
                changed,
            });
        }
        out
    };

    (coalesce(&a, &a_same), coalesce(&b, &b_same))
}

/// Pairs adjacent delete/add blocks in a hunk to compute word diffs and split rows.
pub fn build_paired_hunk_rows(
    hunk: &DiffHunk,
    split_mode: bool,
    max_word_diff_rows: usize,
) -> (HashMap<usize, Vec<WordSegment>>, Vec<SplitRow>) {
    let mut unified_words = HashMap::new();
    let mut split_rows = Vec::new();
    let lines = &hunk.lines;
    let mut idx = 0;
    let mut row_idx = 0;

    while idx < lines.len() {
        if lines[idx].line_type == "delete" {
            let del_start = idx;
            while idx < lines.len() && lines[idx].line_type == "delete" {
                idx += 1;
            }
            let del_end = idx;
            let add_start = idx;
            while idx < lines.len() && lines[idx].line_type == "add" {
                idx += 1;
            }
            let add_end = idx;

            let del_count = del_end - del_start;
            let add_count = add_end - add_start;
            let max_pair = del_count.max(add_count);

            for k in 0..max_pair {
                let del = (k < del_count).then(|| &lines[del_start + k]);
                let add = (k < add_count).then(|| &lines[add_start + k]);
                let needs_words = del.is_some() && add.is_some() && row_idx < max_word_diff_rows;

                if let (Some(d), Some(a)) = (del, add) {
                    if needs_words {
                        let (old_seg, new_seg) = compute_word_diff(&d.content, &a.content);
                        if !split_mode {
                            unified_words.insert(del_start + k, old_seg);
                            unified_words.insert(add_start + k, new_seg);
                        } else {
                            split_rows.push(SplitRow {
                                left: Some(d.clone()),
                                right: Some(a.clone()),
                                left_words: Some(old_seg),
                                right_words: Some(new_seg),
                            });
                        }
                    } else if split_mode {
                        split_rows.push(SplitRow {
                            left: Some(d.clone()),
                            right: Some(a.clone()),
                            left_words: None,
                            right_words: None,
                        });
                    }
                } else if split_mode {
                    split_rows.push(SplitRow {
                        left: del.cloned(),
                        right: add.cloned(),
                        left_words: None,
                        right_words: None,
                    });
                }
                row_idx += 1;
            }
        } else if lines[idx].line_type == "add" {
            if split_mode {
                split_rows.push(SplitRow {
                    left: None,
                    right: Some(lines[idx].clone()),
                    left_words: None,
                    right_words: None,
                });
            }
            row_idx += 1;
            idx += 1;
        } else {
            if split_mode {
                split_rows.push(SplitRow {
                    left: Some(lines[idx].clone()),
                    right: Some(lines[idx].clone()),
                    left_words: None,
                    right_words: None,
                });
            }
            row_idx += 1;
            idx += 1;
        }
    }

    (unified_words, split_rows)
}

pub fn compute_diff_stats(files: &[DiffFile]) -> DiffStats {
    let mut additions = 0;
    let mut deletions = 0;
    for file in files {
        for hunk in &file.hunks {
            for line in &hunk.lines {
                match line.line_type.as_str() {
                    "add" => additions += 1,
                    "delete" => deletions += 1,
                    _ => {}
                }
            }
        }
    }
    DiffStats {
        files: files.len(),
        additions,
        deletions,
    }
}

/// Parses a raw unified diff string (e.g. from `gh pr diff`) into structured `DiffFile`s.
pub fn parse_unified_diff(raw_patch: &str) -> Vec<DiffFile> {
    if raw_patch.trim().is_empty() {
        return Vec::new();
    }
    let normalized = raw_patch.replace("\r\n", "\n");
    let mut files: Vec<DiffFile> = Vec::new();
    let mut old_ln: u32 = 0;
    let mut new_ln: u32 = 0;

    for line in normalized.lines() {
        if let Some(rest) = line.strip_prefix("diff --git ") {
            let (old_path, new_path) = if let Some((a, b)) = rest.split_once(" b/") {
                (a.strip_prefix("a/").unwrap_or(a).to_string(), b.to_string())
            } else {
                (String::new(), String::new())
            };
            files.push(DiffFile {
                old_path,
                new_path,
                status: "modified".to_string(),
                hunks: Vec::new(),
            });
            continue;
        }
        let Some(current_file) = files.last_mut() else {
            continue;
        };

        if line.starts_with("new file mode") {
            current_file.status = "added".to_string();
            continue;
        }
        if line.starts_with("deleted file mode") {
            current_file.status = "deleted".to_string();
            continue;
        }
        if let Some(p) = line.strip_prefix("rename from ") {
            current_file.status = "renamed".to_string();
            current_file.old_path = p.to_string();
            continue;
        }
        if let Some(p) = line.strip_prefix("rename to ") {
            current_file.new_path = p.to_string();
            continue;
        }
        if line.starts_with("--- ") || line.starts_with("+++ ") || line.starts_with("index ") {
            continue;
        }
        if line.starts_with("@@ ") {
            let (o, n) = parse_hunk_header_starts(line);
            old_ln = o;
            new_ln = n;
            current_file.hunks.push(DiffHunk {
                header: line.to_string(),
                lines: Vec::new(),
            });
            continue;
        }

        let Some(current_hunk) = current_file.hunks.last_mut() else {
            continue;
        };
        if let Some(content) = line.strip_prefix('+') {
            current_hunk.lines.push(DiffLine {
                content: content.to_string(),
                line_type: "add".to_string(),
                old_lineno: None,
                new_lineno: Some(new_ln),
            });
            new_ln += 1;
        } else if let Some(content) = line.strip_prefix('-') {
            current_hunk.lines.push(DiffLine {
                content: content.to_string(),
                line_type: "delete".to_string(),
                old_lineno: Some(old_ln),
                new_lineno: None,
            });
            old_ln += 1;
        } else if line.starts_with(' ') || line.is_empty() {
            current_hunk.lines.push(DiffLine {
                content: line.strip_prefix(' ').unwrap_or("").to_string(),
                line_type: "context".to_string(),
                old_lineno: Some(old_ln),
                new_lineno: Some(new_ln),
            });
            old_ln += 1;
            new_ln += 1;
        }
    }

    files
}

fn parse_hunk_header_starts(header: &str) -> (u32, u32) {
    let mut old_start = 1u32;
    let mut new_start = 1u32;
    for part in header.split_whitespace() {
        if let Some(rest) = part.strip_prefix('-') {
            if let Some(num) = rest.split(',').next().and_then(|s| s.parse::<u32>().ok()) {
                old_start = num;
            }
        } else if let Some(rest) = part.strip_prefix('+') {
            if let Some(num) = rest.split(',').next().and_then(|s| s.parse::<u32>().ok()) {
                new_start = num;
            }
        }
    }
    (old_start, new_start)
}
