//! Remotes, sync status, push and fetch.

use crate::*;

#[tauri::command]
pub async fn get_sync_status(
    state: State<'_, Mutex<AppState>>,
    target_remote: Option<String>,
) -> Result<SyncStatus, String> {
    let repo = &current_repo(&state)?;

    Ok(sync_status(repo, target_remote.as_deref()))
}

pub fn sync_status(repo: &Repository, target_remote: Option<&str>) -> SyncStatus {
    let branch = current_branch_name(repo);
    let remote = resolve_target_remote(repo, target_remote);
    let origin_url = remote.as_deref().and_then(|name| {
        repo.find_remote(name)
            .ok()
            .and_then(|r| r.url().map(str::to_string))
    });
    let upstream = branch.as_deref().and_then(|b| {
        let local = repo.find_branch(b, BranchType::Local).ok()?;
        let upstream = local.upstream().ok()?;
        upstream.name().ok().flatten().map(str::to_string)
    });
    let unpushed = match (branch.as_deref(), remote.as_deref()) {
        (Some(b), Some(r)) => unpushed_count(repo, b, r),
        _ => Some(0),
    };

    SyncStatus {
        tracking_known: unpushed.is_some(),
        unpushed_count: unpushed.unwrap_or(0),
        has_origin: origin_url.is_some(),
        can_push: branch.is_some() && origin_url.is_some(),
        current_branch: branch.unwrap_or_else(|| "detached".to_string()),
        remote,
        origin_url,
        upstream,
    }
}

#[tauri::command]
pub async fn push_origin(
    state: State<'_, Mutex<AppState>>,
    target_remote: Option<String>,
) -> Result<String, String> {
    let repo = &current_repo(&state)?;

    let r_name = resolve_target_remote(repo, target_remote.as_deref())
        .unwrap_or_else(|| "origin".to_string());

    let branch_name = current_branch_name(repo).ok_or("Detached HEAD cannot be pushed")?;
    let has_upstream = repo
        .find_branch(&branch_name, BranchType::Local)
        .and_then(|b| b.upstream().map(|_| ()))
        .is_ok();

    // Pushing to a fork must not re-point an existing upstream.
    let mut args = vec!["push"];
    if !has_upstream {
        args.push("-u");
    }
    args.extend([r_name.as_str(), branch_name.as_str()]);
    run_git(repo, &args)
}

#[tauri::command]
pub async fn add_origin(state: State<'_, Mutex<AppState>>, url: String) -> Result<String, String> {
    let repo = &current_repo(&state)?;

    let url_trimmed = url.trim();
    if url_trimmed.is_empty() {
        return Err("Remote URL cannot be empty".to_string());
    }

    run_git(repo, &["remote", "add", "origin", url_trimmed])
}

#[tauri::command]
pub async fn get_git_remotes(
    state: State<'_, Mutex<AppState>>,
) -> Result<Vec<GitRemoteInfo>, String> {
    let repo = &current_repo(&state)?;

    let mut result = Vec::new();
    let mut seen_names = HashSet::new();

    if let Ok(remotes) = repo.remotes() {
        for name in remotes.iter().flatten() {
            if seen_names.insert(name.to_string()) {
                let url = repo
                    .find_remote(name)
                    .ok()
                    .and_then(|r| r.url().map(str::to_string))
                    .or_else(|| {
                        run_git(repo, &["remote", "get-url", name])
                            .ok()
                            .map(|s| s.trim().to_string())
                    })
                    .unwrap_or_default();

                let (is_github, github_owner, github_repo) =
                    if let Some((owner, repo_name)) = parse_github_remote(&url) {
                        (true, Some(owner), Some(repo_name))
                    } else {
                        (false, None, None)
                    };

                result.push(GitRemoteInfo {
                    name: name.to_string(),
                    url,
                    is_github,
                    github_owner,
                    github_repo,
                });
            }
        }
    }

    if result.is_empty() {
        if let Ok(out) = run_git(repo, &["remote", "-v"]) {
            for line in out.lines() {
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() >= 2 {
                    let name = parts[0];
                    let url = parts[1];
                    if seen_names.insert(name.to_string()) {
                        let (is_github, github_owner, github_repo) =
                            if let Some((owner, repo_name)) = parse_github_remote(url) {
                                (true, Some(owner), Some(repo_name))
                            } else {
                                (false, None, None)
                            };
                        result.push(GitRemoteInfo {
                            name: name.to_string(),
                            url: url.to_string(),
                            is_github,
                            github_owner,
                            github_repo,
                        });
                    }
                }
            }
        }
    }

    Ok(result)
}

#[tauri::command]
pub async fn fetch_remote(
    state: State<'_, Mutex<AppState>>,
    remote_name: String,
) -> Result<String, String> {
    let repo = &current_repo(&state)?;
    let r_name = if remote_name.is_empty() {
        "origin"
    } else {
        &remote_name
    };
    run_git(repo, &["fetch", r_name])
}

#[tauri::command]
pub async fn add_git_remote(
    state: State<'_, Mutex<AppState>>,
    name: String,
    url: String,
) -> Result<String, String> {
    let repo = &current_repo(&state)?;
    let name_trimmed = name.trim();
    let url_trimmed = url.trim();
    if name_trimmed.is_empty() || url_trimmed.is_empty() {
        return Err("Remote name and URL are required".to_string());
    }
    run_git(repo, &["remote", "add", name_trimmed, url_trimmed])
}
