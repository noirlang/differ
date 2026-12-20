//! Formatting helpers, commit message parsing, relative time and localized error messages.

use std::collections::HashMap;

use chrono::{DateTime, Local, Utc};

use crate::core::models::{CoAuthor, CommitInfo, ContributorStats};

#[derive(Clone, Debug, Default)]
pub struct ParsedCommitMessage {
    pub subject: String,
    pub body: String,
    pub co_authors: Vec<CoAuthor>,
    pub trailers: Vec<(String, String)>,
}

pub fn parse_commit_message(raw: &str) -> ParsedCommitMessage {
    let normalized = raw.replace("\r\n", "\n");
    let mut lines = normalized.lines();
    let subject = lines
        .next()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("(Açıklama yok)")
        .to_string();

    let mut co_authors = Vec::new();
    let mut trailers = Vec::new();
    let mut body_lines = Vec::new();

    for line in lines {
        if let Some(ca) = parse_co_author_line(line) {
            co_authors.push(ca);
            continue;
        }
        if let Some((key, val)) = line.split_once(": ") {
            let k_lower = key.trim().to_ascii_lowercase();
            if matches!(
                k_lower.as_str(),
                "signed-off-by"
                    | "reviewed-by"
                    | "acked-by"
                    | "tested-by"
                    | "reported-by"
                    | "fixes"
                    | "closes"
                    | "refs"
            ) {
                trailers.push((key.trim().to_string(), val.trim().to_string()));
                continue;
            }
        }
        body_lines.push(line);
    }

    ParsedCommitMessage {
        subject,
        body: body_lines.join("\n").trim().to_string(),
        co_authors,
        trailers,
    }
}

pub fn parse_co_author_line(line: &str) -> Option<CoAuthor> {
    let trimmed = line.trim();
    let rest = trimmed
        .strip_prefix("Co-authored-by:")
        .or_else(|| trimmed.strip_prefix("co-authored-by:"))
        .or_else(|| trimmed.strip_prefix("Co-Authored-By:"))?;
    let rest = rest.trim();
    let open = rest.rfind('<')?;
    let close = rest.rfind('>')?;
    if close <= open + 1 {
        return None;
    }
    let name = rest[..open].trim();
    let email = rest[open + 1..close].trim();
    if name.is_empty() || email.is_empty() {
        return None;
    }
    Some(CoAuthor {
        name: name.to_string(),
        email: email.to_string(),
    })
}

pub fn format_relative_time(timestamp_sec: i64) -> String {
    if timestamp_sec <= 0 {
        return String::new();
    }
    let now = Utc::now().timestamp();
    let diff = (now - timestamp_sec).max(0);
    if diff < 45 {
        return "az önce".to_string();
    }
    let mins = diff / 60;
    if mins < 60 {
        return format!("{} dk önce", mins);
    }
    let hours = mins / 60;
    if hours < 24 {
        return format!("{} sa önce", hours);
    }
    let days = hours / 24;
    if days < 30 {
        return format!("{} gün önce", days);
    }
    let months = days / 30;
    if months < 12 {
        return format!("{} ay önce", months);
    }
    let years = months / 12;
    format!("{} yıl önce", years)
}

pub fn format_full_date(timestamp_sec: i64) -> String {
    if timestamp_sec <= 0 {
        return String::new();
    }
    DateTime::<Utc>::from_timestamp(timestamp_sec, 0)
        .map(|dt| {
            dt.with_timezone(&Local)
                .format("%d.%m.%Y %H:%M")
                .to_string()
        })
        .unwrap_or_default()
}

pub fn format_iso_relative_time(iso: &str) -> String {
    if iso.is_empty() {
        return String::new();
    }
    DateTime::parse_from_rfc3339(iso)
        .map(|dt| format_relative_time(dt.timestamp()))
        .unwrap_or_else(|_| iso.to_string())
}

pub fn format_bytes(bytes: u64) -> String {
    if bytes == 0 {
        return "0 B".to_string();
    }
    if bytes < 1024 {
        return format!("{} B", bytes);
    }
    if bytes < 1024 * 1024 {
        return format!("{:.1} KB", bytes as f64 / 1024.0);
    }
    format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
}

pub fn compute_contributors(commits: &[CommitInfo]) -> Vec<ContributorStats> {
    let mut by_email: HashMap<String, ContributorStats> = HashMap::new();
    for commit in commits {
        let key = if !commit.author_email.is_empty() {
            commit.author_email.to_ascii_lowercase()
        } else if !commit.author_name.is_empty() {
            commit.author_name.to_ascii_lowercase()
        } else {
            "bilinmeyen".to_string()
        };
        by_email
            .entry(key)
            .and_modify(|e| {
                e.count += 1;
                if commit.timestamp > e.latest_timestamp {
                    e.latest_timestamp = commit.timestamp;
                }
                if !commit.author_name.is_empty() && e.name == "Bilinmeyen" {
                    e.name = commit.author_name.clone();
                }
            })
            .or_insert_with(|| ContributorStats {
                name: if commit.author_name.is_empty() {
                    "Bilinmeyen".to_string()
                } else {
                    commit.author_name.clone()
                },
                email: commit.author_email.clone(),
                count: 1,
                latest_timestamp: commit.timestamp,
            });
    }
    let mut list: Vec<ContributorStats> = by_email.into_values().collect();
    list.sort_by_key(|a| std::cmp::Reverse(a.count));
    list
}

pub fn humanize_backend_error(msg: &str) -> String {
    if msg.contains("Repository is not open") {
        return "Açık bir Git deposu yok.".to_string();
    }
    if msg.contains("Gemini API key is not set") {
        return "Gemini API anahtarı tanımlı değil.".to_string();
    }
    if msg.contains("Branch name cannot be empty") {
        return "Dal adı boş olamaz.".to_string();
    }
    if msg.contains("Folder not found") {
        return "Klasör bulunamadı; taşınmış veya silinmiş olabilir.".to_string();
    }
    if msg.contains("Detached HEAD cannot be pushed") {
        return "Bir dalda değilsiniz; pushlamak için önce bir dala geçin.".to_string();
    }
    if msg.contains("The signing key comes from the global") {
        return "İmza anahtarı global git ayarından geliyor; oradan kaldırın.".to_string();
    }
    if msg.contains("Remote URL cannot be empty") {
        return "Uzak depo adresi boş olamaz.".to_string();
    }
    msg.to_string()
}
