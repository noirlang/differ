//! Low-level git helpers shared by the command modules.

use crate::core::*;

pub fn parse_github_remote(remote_url: &str) -> Option<(String, String)> {
    let url = remote_url.trim().trim_end_matches(".git");
    let path = url
        .strip_prefix("https://github.com/")
        .or_else(|| url.strip_prefix("http://github.com/"))
        .or_else(|| url.strip_prefix("git@github.com:"))
        .or_else(|| url.strip_prefix("ssh://git@github.com/"))?;

    let mut parts = path.split('/');
    let owner = parts.next()?.to_string();
    let repo = parts.next()?.to_string();

    if owner.is_empty() || repo.is_empty() {
        return None;
    }

    Some((owner, repo))
}

/// The checked-out branch; `None` when HEAD is detached. Also answers for a
/// repository without commits.
pub fn current_branch_name(repo: &Repository) -> Option<String> {
    let head = repo.find_reference("HEAD").ok()?;
    head.symbolic_target()?
        .strip_prefix("refs/heads/")
        .map(str::to_string)
}

pub fn origin_url(repo: &Repository) -> Option<String> {
    // 1. Try git2 find_remote("origin")
    if let Ok(remote) = repo.find_remote("origin") {
        if let Some(url) = remote.url() {
            return Some(url.to_string());
        }
    }

    // 2. Check git2 remotes() list
    if let Ok(remotes) = repo.remotes() {
        for name in remotes.iter().flatten() {
            if name == "origin" {
                if let Ok(remote) = repo.find_remote(name) {
                    if let Some(url) = remote.url() {
                        return Some(url.to_string());
                    }
                }
            }
        }
        for name in remotes.iter().flatten() {
            if let Ok(remote) = repo.find_remote(name) {
                if let Some(url) = remote.url() {
                    return Some(url.to_string());
                }
            }
        }
    }

    // 3. Fallback to CLI git remote get-url origin
    if let Ok(url) = run_git(repo, &["remote", "get-url", "origin"]) {
        let trimmed = url.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_string());
        }
    }

    if let Ok(remotes_str) = run_git(repo, &["remote"]) {
        if let Some(first_remote) = remotes_str.lines().next() {
            let first_remote = first_remote.trim();
            if !first_remote.is_empty() {
                if let Ok(url) = run_git(repo, &["remote", "get-url", first_remote]) {
                    let trimmed = url.trim();
                    if !trimmed.is_empty() {
                        return Some(trimmed.to_string());
                    }
                }
            }
        }
    }

    None
}

/// Picks the remote to act on: the requested one, otherwise the one the current
/// branch really belongs to (push config, upstream, a remote that already has
/// the branch), and only then "origin".
pub fn resolve_target_remote(repo: &Repository, target: Option<&str>) -> Option<String> {
    let exists = |name: &str| !name.is_empty() && repo.find_remote(name).is_ok();

    if let Some(t) = target.map(str::trim) {
        if exists(t) {
            return Some(t.to_string());
        }
    }

    let remotes: Vec<String> = repo
        .remotes()
        .map(|r| r.iter().flatten().map(str::to_string).collect())
        .unwrap_or_default();

    if let Some(branch) = current_branch_name(repo) {
        if let Ok(cfg) = repo.config().and_then(|mut c| c.snapshot()) {
            for key in [
                format!("branch.{branch}.pushRemote"),
                "remote.pushDefault".to_string(),
                format!("branch.{branch}.remote"),
            ] {
                if let Ok(name) = cfg.get_string(&key) {
                    if exists(&name) {
                        return Some(name);
                    }
                }
            }
        }
        let has_branch = |r: &&String| {
            repo.find_reference(&format!("refs/remotes/{r}/{branch}"))
                .is_ok()
        };
        let mut holders = remotes.iter().filter(has_branch);
        if let Some(first) = holders.next() {
            let origin_too = first == "origin" || holders.any(|r| r == "origin");
            return Some(if origin_too {
                "origin".to_string()
            } else {
                first.clone()
            });
        }
    }

    if exists("origin") {
        return Some("origin".to_string());
    }
    remotes.into_iter().next()
}

/// Whether any branch of `remote` (or of any remote) was ever fetched or pushed.
pub fn has_tracking_refs(repo: &Repository, remote: Option<&str>) -> bool {
    let glob = match remote {
        Some(r) => format!("refs/remotes/{r}/*"),
        None => "refs/remotes/*".to_string(),
    };
    repo.references_glob(&glob)
        .map(|mut refs| refs.next().is_some())
        .unwrap_or(false)
}

/// Full ref name of a local branch, remote branch or tag.
pub fn full_ref_name(repo: &Repository, name: &str) -> Option<String> {
    ["refs/heads/", "refs/remotes/", "refs/tags/"]
        .iter()
        .map(|prefix| format!("{prefix}{name}"))
        .find(|full| repo.find_reference(full).is_ok())
}

/// rev-list arguments for "what the history view shows". The stash and other
/// internal refs are left out.
pub fn history_tips(repo: &Repository, branch: Option<&str>) -> Result<Vec<String>, String> {
    if let Some(name) = branch.map(str::trim).filter(|b| !b.is_empty()) {
        return full_ref_name(repo, name)
            .map(|full| vec![full])
            .ok_or_else(|| format!("Branch not found: {name}"));
    }
    let mut tips: Vec<String> = ["--branches", "--remotes", "--tags"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    if repo.head().is_ok() {
        tips.insert(0, "HEAD".to_string());
    }
    Ok(tips)
}

fn parse_oids(out: &str) -> impl Iterator<Item = Oid> + '_ {
    out.lines().filter_map(|l| Oid::from_str(l.trim()).ok())
}

pub fn rev_list(repo: &Repository, args: &[String]) -> Result<Vec<Oid>, String> {
    let mut full = vec!["rev-list"];
    full.extend(args.iter().map(String::as_str));
    run_git(repo, &full).map(|out| parse_oids(&out).collect())
}

/// Commits that exist on local branches only, i.e. that no remote has.
///
/// This deliberately looks at every remote: a commit pushed to a fork is not
/// local just because another remote is selected. With nothing fetched at all
/// there is no information, so nothing is flagged.
pub fn local_only_oids(repo: &Repository, branch: Option<&str>) -> HashSet<Oid> {
    const MAX_LOCAL_ONLY: &str = "--max-count=20000";
    if !has_tracking_refs(repo, None) {
        return HashSet::new();
    }
    let mut args = vec![MAX_LOCAL_ONLY.to_string()];
    match branch.map(str::trim).filter(|b| !b.is_empty()) {
        Some(name) => match full_ref_name(repo, name) {
            Some(full) if full.starts_with("refs/heads/") => args.push(full),
            _ => return HashSet::new(),
        },
        None => {
            args.push("--branches".to_string());
            if repo.head().is_ok() {
                args.push("HEAD".to_string());
            }
        }
    }
    args.extend(["--not".to_string(), "--remotes".to_string()]);
    rev_list(repo, &args)
        .map(|oids| oids.into_iter().collect())
        .unwrap_or_default()
}

/// How many commits of the local `branch` a push to `remote` would send.
/// `None` when it cannot be known because nothing was fetched from `remote`.
pub fn unpushed_count(repo: &Repository, branch: &str, remote: &str) -> Option<usize> {
    let local = format!("refs/heads/{branch}");
    if repo.find_reference(&local).is_err() {
        return Some(0);
    }
    let tracking = format!("refs/remotes/{remote}/{branch}");
    let args = if repo.find_reference(&tracking).is_ok() {
        vec!["rev-list", "--count", &local, "--not", &tracking]
            .into_iter()
            .map(str::to_string)
            .collect::<Vec<_>>()
    } else if has_tracking_refs(repo, Some(remote)) {
        vec![
            "rev-list".to_string(),
            "--count".to_string(),
            local,
            "--not".to_string(),
            format!("--remotes={remote}"),
        ]
    } else {
        return None;
    };
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    run_git(repo, &refs).ok()?.trim().parse().ok()
}

pub fn repo_workdir(repo: &Repository) -> Result<&Path, String> {
    repo.workdir().ok_or_else(|| {
        "Working tree operations are not available for bare repositories".to_string()
    })
}

pub fn normalize_git_path(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

pub fn git_not_found_message() -> String {
    #[cfg(target_os = "windows")]
    {
        "git.exe was not found. Install Git for Windows and make sure it is available in PATH."
            .to_string()
    }

    #[cfg(not(target_os = "windows"))]
    {
        "git was not found. Install Git and make sure it is available in PATH.".to_string()
    }
}

pub fn git_command() -> Command {
    #[cfg(target_os = "windows")]
    {
        let mut command = Command::new("git");
        command.creation_flags(CREATE_NO_WINDOW);
        command
    }

    #[cfg(not(target_os = "windows"))]
    {
        Command::new("git")
    }
}

pub fn run_git(repo: &Repository, args: &[&str]) -> Result<String, String> {
    run_git_with_stdin(repo, args, None)
}

/// Runs git with `input` on stdin (used for path lists, which would otherwise
/// hit the command line length limit).
pub fn run_git_with_stdin(
    repo: &Repository,
    args: &[&str],
    input: Option<&[u8]>,
) -> Result<String, String> {
    let mut command = git_command();
    command
        .arg("-C")
        .arg(repo.workdir().unwrap_or_else(|| repo.path()))
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GCM_INTERACTIVE", "never")
        // Force English git output so message matching ("empty", "CONFLICT", ...)
        // works regardless of the user's locale.
        .env("LC_ALL", "C")
        .env("LANG", "C")
        .env("LANGUAGE", "C")
        // Never block waiting for an editor (merge commits, cherry-pick --continue).
        .env("GIT_EDITOR", "true")
        .stdin(if input.is_some() {
            std::process::Stdio::piped()
        } else {
            std::process::Stdio::null()
        })
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());

    let exec_error = |e: io::Error| {
        if e.kind() == io::ErrorKind::NotFound {
            git_not_found_message()
        } else {
            format!("git could not be executed: {}", e)
        }
    };
    let mut child = command.spawn().map_err(exec_error)?;
    if let (Some(data), Some(mut stdin)) = (input, child.stdin.take()) {
        // git may exit early on bad arguments; its own error is reported below.
        let _ = stdin.write_all(data);
    }
    let output = child.wait_with_output().map_err(exec_error)?;

    if output.status.success() {
        // Leading spaces matter (`git status --porcelain`).
        Ok(String::from_utf8_lossy(&output.stdout)
            .trim_start_matches(['\n', '\r'])
            .trim_end()
            .to_string())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        Err(if stderr.is_empty() { stdout } else { stderr })
    }
}

pub fn status_name(status: Status) -> &'static str {
    if status.contains(Status::CONFLICTED) {
        "conflicted"
    } else if status.contains(Status::WT_NEW) || status.contains(Status::INDEX_NEW) {
        "added"
    } else if status.contains(Status::WT_DELETED) || status.contains(Status::INDEX_DELETED) {
        "deleted"
    } else if status.contains(Status::WT_RENAMED) || status.contains(Status::INDEX_RENAMED) {
        "renamed"
    } else if status.contains(Status::WT_TYPECHANGE) || status.contains(Status::INDEX_TYPECHANGE) {
        "typechange"
    } else {
        "modified"
    }
}

pub fn status_has_staged(status: Status) -> bool {
    status.intersects(
        Status::INDEX_NEW
            | Status::INDEX_MODIFIED
            | Status::INDEX_DELETED
            | Status::INDEX_RENAMED
            | Status::INDEX_TYPECHANGE,
    )
}

pub fn status_has_unstaged(status: Status) -> bool {
    status.intersects(
        Status::WT_NEW
            | Status::WT_MODIFIED
            | Status::WT_DELETED
            | Status::WT_RENAMED
            | Status::WT_TYPECHANGE,
    )
}

pub fn delta_path(delta: DiffDelta<'_>) -> Option<String> {
    delta
        .new_file()
        .path()
        .or_else(|| delta.old_file().path())
        .map(normalize_git_path)
}

pub fn get_repo_info_from_repository(repo: &Repository, path: &str) -> Result<RepoInfo, String> {
    let current_branch = current_branch_name(repo).unwrap_or_else(|| {
        repo.head()
            .ok()
            .and_then(|head| head.target())
            .map(|oid| format!("{} (detached)", &oid.to_string()[..7]))
            .unwrap_or_else(|| "HEAD".to_string())
    });

    let workdir = repo
        .workdir()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| std::path::PathBuf::from(path));

    let name = workdir
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| path.to_string());

    let (github_owner, github_repo) = origin_url(repo)
        .and_then(|u| parse_github_remote(&u))
        .map(|(owner, repo)| (Some(owner), Some(repo)))
        .unwrap_or((None, None));

    Ok(RepoInfo {
        path: workdir.to_string_lossy().to_string(),
        name,
        current_branch,
        github_owner,
        github_repo,
    })
}
