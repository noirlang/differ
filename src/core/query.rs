//! Commit search query parser (`author:`, `hash:`, `path:`, `since:`, `until:` + free text).

use crate::core::search::CommitSearch;

pub fn has_search_query(s: &CommitSearch) -> bool {
    !s.text.trim().is_empty()
        || !s.author.trim().is_empty()
        || !s.hash.trim().is_empty()
        || !s.path.trim().is_empty()
        || !s.since.trim().is_empty()
        || !s.until.trim().is_empty()
}

pub fn parse_search_query(raw: &str) -> CommitSearch {
    let mut result = CommitSearch::default();
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return result;
    }

    let tokens = tokenize_query(trimmed);
    let mut free_text = Vec::new();

    for token in tokens {
        if let Some((key, val_raw)) = token.split_once(':') {
            if !key.is_empty() && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                let mut val = val_raw.trim();
                if val.len() >= 2 && val.starts_with('"') && val.ends_with('"') {
                    val = &val[1..val.len() - 1];
                }
                if val.is_empty() {
                    continue;
                }
                match key.to_ascii_lowercase().as_str() {
                    "author" | "yazar" => {
                        result.author = val.to_string();
                        continue;
                    }
                    "hash" | "commit" | "sha" => {
                        result.hash = val.to_string();
                        continue;
                    }
                    "path" | "file" | "dosya" => {
                        result.path = val.to_string();
                        continue;
                    }
                    "since" | "after" | "baslangic" => {
                        result.since = val.to_string();
                        continue;
                    }
                    "until" | "before" | "bitis" => {
                        result.until = val.to_string();
                        continue;
                    }
                    _ => {}
                }
            }
        }
        let cleaned = token.trim_matches('"');
        if !cleaned.is_empty() {
            free_text.push(cleaned.to_string());
        }
    }

    result.text = free_text.join(" ");
    result
}

fn tokenize_query(input: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;

    for ch in input.chars() {
        match ch {
            '"' => {
                in_quotes = !in_quotes;
                current.push(ch);
            }
            c if c.is_whitespace() && !in_quotes => {
                if !current.is_empty() {
                    tokens.push(std::mem::take(&mut current));
                }
            }
            c => current.push(c),
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    tokens
}
