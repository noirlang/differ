//! Opening repositories and reading commits, branches, diffs and files.

use crate::*;

#[tauri::command]
pub async fn is_git_repository(path: String) -> Result<bool, String> {
    if !Path::new(&path).is_dir() {
        return Err(format!("Folder not found: {}", path));
    }
    Ok(Repository::discover(&path).is_ok())
}

#[tauri::command]
pub async fn init_repository(
    path: String,
    state: State<'_, Mutex<AppState>>,
) -> Result<RepoInfo, String> {
    let repo = Repository::init(&path)
        .map_err(|e| format!("Failed to initialize Git repository: {}", e))?;
    let info = get_repo_info_from_repository(&repo, &path)?;

    remember_repo(&state, &repo)?;

    Ok(info)
}

#[tauri::command]
pub async fn open_repo(
    path: String,
    state: State<'_, Mutex<AppState>>,
) -> Result<RepoInfo, String> {
    let repo = Repository::discover(&path)
        .map_err(|e| format!("Repository could not be opened: {}", e))?;

    let info = get_repo_info_from_repository(&repo, &path)?;

    remember_repo(&state, &repo)?;

    Ok(info)
}

fn remember_repo(state: &Mutex<AppState>, repo: &Repository) -> Result<(), String> {
    let path = repo.workdir().unwrap_or_else(|| repo.path());
    state.lock().map_err(|e| e.to_string())?.repo_path = Some(path.to_string_lossy().to_string());
    Ok(())
}

/// Moves parents below their children while otherwise keeping the given
/// (newest first) order. Only needed when commit dates are skewed, but the
/// graph relies on it. Sorting the page here instead of asking git for a
/// topological order avoids walking the whole history of large repositories.
pub fn children_first(commits: Vec<CommitInfo>) -> Vec<CommitInfo> {
    let index: HashMap<String, usize> = commits
        .iter()
        .enumerate()
        .map(|(i, c)| (c.id.clone(), i))
        .collect();
    let mut pending_children = vec![0usize; commits.len()];
    for commit in &commits {
        for parent in &commit.parent_ids {
            if let Some(&p) = index.get(parent) {
                pending_children[p] += 1;
            }
        }
    }
    let mut ready: std::collections::BTreeSet<usize> = (0..commits.len())
        .filter(|&i| pending_children[i] == 0)
        .collect();
    let mut order = Vec::with_capacity(commits.len());
    while let Some(i) = ready.pop_first() {
        order.push(i);
        for parent in &commits[i].parent_ids {
            if let Some(&p) = index.get(parent) {
                pending_children[p] -= 1;
                if pending_children[p] == 0 {
                    ready.insert(p);
                }
            }
        }
    }
    let mut slots: Vec<Option<CommitInfo>> = commits.into_iter().map(Some).collect();
    order.into_iter().filter_map(|i| slots[i].take()).collect()
}

pub fn list_commits(
    repo: &Repository,
    branch: Option<&str>,
    limit: usize,
) -> Result<Vec<CommitInfo>, String> {
    let mut args = vec![format!("--max-count={limit}")];
    args.extend(history_tips(repo, branch)?);
    let unpushed = local_only_oids(repo, branch);
    let commits = rev_list(repo, &args)?
        .into_iter()
        .map(|oid| commit_info(repo, oid, &unpushed))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(children_first(commits))
}

#[tauri::command]
pub async fn get_commits(
    limit: Option<usize>,
    branch: Option<String>,
    state: State<'_, Mutex<AppState>>,
) -> Result<Vec<CommitInfo>, String> {
    let repo = &current_repo(&state)?;
    list_commits(repo, branch.as_deref(), limit.unwrap_or(500))
}

/// Commit count and contributors of HEAD's whole history (the history view only
/// loads a page of it). Capped so that huge repositories stay responsive.
pub fn history_stats(repo: &Repository, max: usize) -> Result<HistoryStats, String> {
    if repo.head().is_err() {
        return Ok(HistoryStats {
            commit_count: 0,
            truncated: false,
            contributors: Vec::new(),
        });
    }
    let max_arg = format!("--max-count={}", max + 1);
    let out = run_git(
        repo,
        &["log", "--format=%aN%x1f%aE%x1f%at", &max_arg, "HEAD"],
    )?;

    let mut commit_count = 0;
    let mut by_email: HashMap<String, ContributorStats> = HashMap::new();
    for line in out.lines() {
        if commit_count == max {
            return Ok(finish_stats(max, true, by_email));
        }
        commit_count += 1;
        let mut parts = line.split('\u{1f}');
        let name = parts.next().unwrap_or("").trim();
        let email = parts.next().unwrap_or("").trim();
        let time: i64 = parts.next().and_then(|t| t.parse().ok()).unwrap_or(0);
        let key = if email.is_empty() { name } else { email }.to_lowercase();
        let entry = by_email.entry(key).or_insert_with(|| ContributorStats {
            name: name.to_string(),
            email: email.to_string(),
            count: 0,
            latest_timestamp: time,
        });
        entry.count += 1;
        entry.latest_timestamp = entry.latest_timestamp.max(time);
    }
    Ok(finish_stats(commit_count, false, by_email))
}

fn finish_stats(
    commit_count: usize,
    truncated: bool,
    by_email: HashMap<String, ContributorStats>,
) -> HistoryStats {
    let mut contributors: Vec<ContributorStats> = by_email.into_values().collect();
    contributors.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.name.cmp(&b.name)));
    HistoryStats {
        commit_count,
        truncated,
        contributors,
    }
}

#[tauri::command]
pub async fn get_history_stats(state: State<'_, Mutex<AppState>>) -> Result<HistoryStats, String> {
    let repo = &current_repo(&state)?;
    history_stats(repo, 100_000)
}

pub fn commit_info(
    repo: &Repository,
    oid: Oid,
    unpushed: &HashSet<Oid>,
) -> Result<CommitInfo, String> {
    let commit = repo.find_commit(oid).map_err(|e| e.to_string())?;
    let id = commit.id().to_string();
    let author = commit.author();
    Ok(CommitInfo {
        short_id: id[..7].to_string(),
        id,
        message: commit.message().unwrap_or("").trim().to_string(),
        author_name: author.name().unwrap_or("Unknown").to_string(),
        author_email: author.email().unwrap_or("").to_string(),
        timestamp: commit.time().seconds(),
        parent_ids: commit.parent_ids().map(|id| id.to_string()).collect(),
        is_unpushed: unpushed.contains(&commit.id()),
    })
}

#[tauri::command]
pub async fn get_branches(state: State<'_, Mutex<AppState>>) -> Result<Vec<BranchInfo>, String> {
    let repo = &current_repo(&state)?;

    let mut branches = Vec::new();
    let mut seen_names = HashSet::new();

    if let Ok(branch_iter) = repo.branches(None) {
        for branch_result in branch_iter {
            if let Ok((branch, branch_type)) = branch_result {
                if let Ok(Some(name)) = branch.name() {
                    let name_str = name.to_string();
                    let is_head = branch.is_head();
                    let commit_id = branch
                        .get()
                        .target()
                        .map(|oid| oid.to_string())
                        .unwrap_or_default();

                    seen_names.insert(name_str.clone());
                    branches.push(BranchInfo {
                        name: name_str,
                        is_head,
                        commit_id,
                        is_remote: branch_type == BranchType::Remote,
                        is_tag: false,
                    });
                }
            }
        }
    }

    // libgit2 already lists local and remote branches. Only fall back to the CLI
    // when libgit2 returned nothing (avoids spawning a git process on every refresh).
    if branches.is_empty() {
        if let Ok(cli_branches) = run_git(repo, &["branch", "-a"]) {
            for line in cli_branches.lines() {
                let trimmed = line.trim().trim_start_matches('*').trim();
                if trimmed.is_empty() || trimmed.contains("->") {
                    continue;
                }
                if trimmed.starts_with("remotes/") {
                    let remote_name = trimmed.trim_start_matches("remotes/");
                    if !seen_names.contains(remote_name) {
                        seen_names.insert(remote_name.to_string());
                        let cid = repo
                            .revparse_single(trimmed)
                            .ok()
                            .and_then(|obj| obj.as_commit().map(|c| c.id().to_string()))
                            .unwrap_or_default();
                        branches.push(BranchInfo {
                            name: remote_name.to_string(),
                            is_head: false,
                            commit_id: cid,
                            is_remote: true,
                            is_tag: false,
                        });
                    }
                } else if !seen_names.contains(trimmed) {
                    seen_names.insert(trimmed.to_string());
                    let cid = repo
                        .revparse_single(trimmed)
                        .ok()
                        .and_then(|obj| obj.as_commit().map(|c| c.id().to_string()))
                        .unwrap_or_default();
                    branches.push(BranchInfo {
                        name: trimmed.to_string(),
                        is_head: false,
                        commit_id: cid,
                        is_remote: false,
                        is_tag: false,
                    });
                }
            }
        }
    }

    if let Ok(tag_names) = repo.tag_names(None) {
        for tag_name in tag_names.iter().flatten() {
            if tag_name.starts_with("commit-") {
                continue;
            }
            let commit_id = repo
                .revparse_single(&format!("refs/tags/{}", tag_name))
                .ok()
                .and_then(|obj| obj.peel_to_commit().ok())
                .map(|commit| commit.id().to_string());
            if let Some(commit_id) = commit_id {
                branches.push(BranchInfo {
                    name: tag_name.to_string(),
                    is_head: false,
                    commit_id,
                    is_remote: false,
                    is_tag: true,
                });
            }
        }
    }

    if branches.is_empty() {
        let default_branch_name = repo
            .config()
            .ok()
            .and_then(|cfg| cfg.get_string("init.defaultBranch").ok())
            .unwrap_or_else(|| "main".to_string());

        branches.push(BranchInfo {
            name: default_branch_name,
            is_head: true,
            commit_id: String::new(),
            is_remote: false,
            is_tag: false,
        });
    }

    branches.sort_by(|a, b| {
        b.is_head
            .cmp(&a.is_head)
            .then(a.is_remote.cmp(&b.is_remote))
            .then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    Ok(branches)
}

const TRUNCATED_MARK: &str = "  … (fark çok büyük, devamı gösterilmiyor)";

fn collect_diff_files(diff: &git2::Diff) -> Result<Vec<DiffFile>, String> {
    // Sending hundreds of thousands of lines to the webview freezes it.
    const MAX_DIFF_LINES: usize = 60_000;
    let files: RefCell<Vec<DiffFile>> = RefCell::new(Vec::new());
    let line_count = std::cell::Cell::new(0usize);

    diff.foreach(
        &mut |delta, _| {
            let status = match delta.status() {
                git2::Delta::Added => "added",
                git2::Delta::Deleted => "deleted",
                git2::Delta::Modified => "modified",
                git2::Delta::Renamed => "renamed",
                git2::Delta::Copied => "copied",
                git2::Delta::Untracked => "added",
                _ => "unknown",
            };

            files.borrow_mut().push(DiffFile {
                old_path: delta
                    .old_file()
                    .path()
                    .map(normalize_git_path)
                    .unwrap_or_default(),
                new_path: delta
                    .new_file()
                    .path()
                    .map(normalize_git_path)
                    .unwrap_or_default(),
                status: status.to_string(),
                hunks: Vec::new(),
            });
            true
        },
        None,
        Some(&mut |_delta, hunk| {
            if let Some(file) = files.borrow_mut().last_mut() {
                file.hunks.push(DiffHunk {
                    header: String::from_utf8_lossy(hunk.header()).trim().to_string(),
                    lines: Vec::new(),
                });
            }
            true
        }),
        Some(&mut |_delta, _hunk, line| {
            if let Some(file) = files.borrow_mut().last_mut() {
                if let Some(hunk) = file.hunks.last_mut() {
                    line_count.set(line_count.get() + 1);
                    if line_count.get() > MAX_DIFF_LINES {
                        if !hunk.header.ends_with(TRUNCATED_MARK) {
                            hunk.header.push_str(TRUNCATED_MARK);
                        }
                        return true;
                    }
                    let line_type = match line.origin() {
                        '+' => "add",
                        '-' => "delete",
                        _ => "context",
                    };
                    hunk.lines.push(DiffLine {
                        content: String::from_utf8_lossy(line.content()).to_string(),
                        line_type: line_type.to_string(),
                        old_lineno: line.old_lineno(),
                        new_lineno: line.new_lineno(),
                    });
                }
            }
            true
        }),
    )
    .map_err(|e| e.to_string())?;

    Ok(files.into_inner())
}

pub fn build_worktree_diff(
    repo: &Repository,
    file_path: Option<&str>,
) -> Result<Vec<DiffFile>, String> {
    let head_tree = repo.head().ok().and_then(|h| h.peel_to_tree().ok());

    let mut opts = DiffOptions::new();
    opts.context_lines(3)
        .include_untracked(true)
        .show_untracked_content(true)
        .recurse_untracked_dirs(true);

    if let Some(fp) = file_path.filter(|s| !s.is_empty()) {
        opts.disable_pathspec_match(true).pathspec(fp);
    }

    let diff = repo
        .diff_tree_to_workdir_with_index(head_tree.as_ref(), Some(&mut opts))
        .map_err(|e| e.to_string())?;

    collect_diff_files(&diff)
}

#[tauri::command]
pub async fn get_commit_diff(
    commit_id: String,
    state: State<'_, Mutex<AppState>>,
) -> Result<Vec<DiffFile>, String> {
    let repo = &current_repo(&state)?;

    let oid = Oid::from_str(&commit_id).map_err(|e| e.to_string())?;
    let commit = repo.find_commit(oid).map_err(|e| e.to_string())?;
    let tree = commit.tree().map_err(|e| e.to_string())?;

    let parent_tree = if commit.parent_count() > 0 {
        Some(
            commit
                .parent(0)
                .map_err(|e| e.to_string())?
                .tree()
                .map_err(|e| e.to_string())?,
        )
    } else {
        None
    };

    let mut opts = DiffOptions::new();
    opts.context_lines(3);

    let mut diff = repo
        .diff_tree_to_tree(parent_tree.as_ref(), Some(&tree), Some(&mut opts))
        .map_err(|e| e.to_string())?;

    diff.find_similar(None).map_err(|e| e.to_string())?;
    collect_diff_files(&diff)
}

#[tauri::command]
pub async fn get_worktree_diff(
    file_path: Option<String>,
    state: State<'_, Mutex<AppState>>,
) -> Result<Vec<DiffFile>, String> {
    let repo = &current_repo(&state)?;
    build_worktree_diff(repo, file_path.as_deref())
}

#[tauri::command]
pub async fn get_file_tree(
    commit_id: Option<String>,
    state: State<'_, Mutex<AppState>>,
) -> Result<Vec<FileTreeEntry>, String> {
    let repo = &current_repo(&state)?;

    let tree_result = if let Some(cid) = commit_id {
        let oid = Oid::from_str(&cid).map_err(|e| e.to_string())?;
        let commit = repo.find_commit(oid).map_err(|e| e.to_string())?;
        commit.tree().map_err(|e| e.to_string())
    } else {
        match repo.head().and_then(|h| h.peel_to_commit()) {
            Ok(commit) => commit.tree().map_err(|e| e.to_string()),
            Err(_) => return Ok(Vec::new()),
        }
    };

    let tree = match tree_result {
        Ok(t) => t,
        Err(_) => return Ok(Vec::new()),
    };

    fn build_tree(repo: &Repository, tree: &git2::Tree, prefix: &str) -> Vec<FileTreeEntry> {
        let mut entries = Vec::new();
        for entry in tree.iter() {
            let name = entry.name().unwrap_or("unknown").to_string();
            let path = if prefix.is_empty() {
                name.clone()
            } else {
                format!("{}/{}", prefix, name)
            };
            let is_dir = entry.kind() == Some(git2::ObjectType::Tree);
            let children = if is_dir {
                if let Ok(subtree) = repo.find_tree(entry.id()) {
                    build_tree(repo, &subtree, &path)
                } else {
                    Vec::new()
                }
            } else {
                Vec::new()
            };
            entries.push(FileTreeEntry {
                name: name.clone(),
                path,
                is_dir,
                children,
            });
        }
        entries.sort_by(|a, b| match (a.is_dir, b.is_dir) {
            (true, false) => std::cmp::Ordering::Less,
            (false, true) => std::cmp::Ordering::Greater,
            _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
        });
        entries
    }

    Ok(build_tree(repo, &tree, ""))
}

#[tauri::command]
pub async fn get_file_content(
    commit_id: String,
    file_path: String,
    state: State<'_, Mutex<AppState>>,
) -> Result<String, String> {
    let repo = &current_repo(&state)?;

    let oid = Oid::from_str(&commit_id).map_err(|e| e.to_string())?;
    let commit = repo.find_commit(oid).map_err(|e| e.to_string())?;
    let tree = commit.tree().map_err(|e| e.to_string())?;

    let entry = tree
        .get_path(std::path::Path::new(&file_path))
        .map_err(|e| format!("File not found: {}", e))?;

    let blob = repo
        .find_blob(entry.id())
        .map_err(|e| format!("Blob could not be read: {}", e))?;

    if blob.is_binary() {
        Ok("[Binary file]".to_string())
    } else {
        Ok(String::from_utf8_lossy(blob.content()).to_string())
    }
}

#[tauri::command]
pub async fn get_worktree_status(
    state: State<'_, Mutex<AppState>>,
) -> Result<Vec<WorktreeFile>, String> {
    let repo = &current_repo(&state)?;

    let mut opts = StatusOptions::new();
    opts.include_untracked(true)
        .recurse_untracked_dirs(true)
        .renames_head_to_index(true)
        .renames_index_to_workdir(true);

    let statuses = repo
        .statuses(Some(&mut opts))
        .map_err(|e| format!("Status could not be read: {}", e))?;

    let mut files = Vec::new();

    for entry in statuses.iter() {
        let status = entry.status();
        if status.is_ignored() || status.is_empty() {
            continue;
        }

        let path = entry
            .index_to_workdir()
            .and_then(delta_path)
            .or_else(|| entry.head_to_index().and_then(delta_path));

        let Some(path) = path else {
            continue;
        };

        let old_path = [entry.index_to_workdir(), entry.head_to_index()]
            .into_iter()
            .flatten()
            .filter(|d| d.status() == git2::Delta::Renamed)
            .find_map(|d| d.old_file().path().map(normalize_git_path))
            .filter(|old| *old != path);

        files.push(WorktreeFile {
            path,
            old_path,
            status: status_name(status).to_string(),
            staged: status_has_staged(status),
            unstaged: status_has_unstaged(status),
            conflicted: status.contains(Status::CONFLICTED),
        });
    }

    files.sort_by(|a, b| a.path.to_lowercase().cmp(&b.path.to_lowercase()));
    Ok(files)
}

/// Cheap summary of everything the UI shows; it changes when the UI must refresh.
/// The part before "status:" covers refs and remotes, the rest the worktree.
pub fn repo_fingerprint(repo: &Repository) -> Result<String, String> {
    let mut parts: Vec<String> = Vec::new();

    let head = repo.find_reference("HEAD").ok();
    parts.push(format!(
        "HEAD={}",
        head.and_then(|h| {
            h.symbolic_target()
                .map(str::to_string)
                .or_else(|| h.target().map(|o| o.to_string()))
        })
        .unwrap_or_default()
    ));

    if let Ok(refs) = repo.references() {
        let mut ref_parts: Vec<String> = Vec::new();
        for r in refs.flatten() {
            if let (Some(name), Some(target)) = (r.name(), r.target()) {
                ref_parts.push(format!("{name}={target}"));
            }
        }
        ref_parts.sort();
        parts.push(ref_parts.join(","));
    }

    if let Ok(remotes) = repo.remotes() {
        let urls: Vec<String> = remotes
            .iter()
            .flatten()
            .map(|name| {
                let remote = repo.find_remote(name).ok();
                let url = remote.as_ref().and_then(|r| r.url()).unwrap_or("");
                format!("{name}={url}")
            })
            .collect();
        parts.push(urls.join(","));
    }

    // git itself is several times faster than libgit2 here on large worktrees;
    // without optional locks it never gets in the way of other git commands.
    let status = if repo.is_bare() {
        String::new()
    } else {
        run_git(
            repo,
            &[
                "--no-optional-locks",
                "status",
                "--porcelain",
                "-z",
                "--untracked-files=all",
            ],
        )?
    };
    // Editing an already modified file does not change its status, so size and
    // modification time are included (for a bounded number of files).
    let mut stamps = String::new();
    if let Some(workdir) = repo.workdir() {
        for entry in status.split('\0').take(200) {
            let Some(path) = entry.get(3..) else { continue };
            if let Ok(meta) = std::fs::symlink_metadata(workdir.join(path)) {
                let mtime = meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_millis())
                    .unwrap_or(0);
                stamps.push_str(&format!("{}:{};", mtime, meta.len()));
            }
        }
    }
    parts.push(format!("status:{status}|{stamps}"));

    Ok(parts.join("\n"))
}

#[tauri::command]
pub async fn get_repo_fingerprint(state: State<'_, Mutex<AppState>>) -> Result<String, String> {
    repo_fingerprint(&current_repo(&state)?)
}
