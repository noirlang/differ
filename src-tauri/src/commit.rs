//! Creating commits.

use crate::*;

#[tauri::command]
pub async fn commit_changes(
    paths: Vec<String>,
    message: String,
    state: State<'_, Mutex<AppState>>,
) -> Result<String, String> {
    commit_changes_with_options(paths, message, None, None, None, None, None, None, state).await
}

#[tauri::command]
pub async fn commit_changes_with_options(
    paths: Vec<String>,
    message: String,
    author_name: Option<String>,
    author_email: Option<String>,
    gpg_key: Option<String>,
    sign_commit: Option<bool>,
    signed_off_by: Option<bool>,
    amend: Option<bool>,
    state: State<'_, Mutex<AppState>>,
) -> Result<String, String> {
    let repo = &current_repo(&state)?;
    create_commit(
        repo,
        &paths,
        &message,
        author_name,
        author_email,
        gpg_key,
        sign_commit,
        signed_off_by,
        amend,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn create_commit(
    repo: &Repository,
    paths: &[String],
    message: &str,
    author_name: Option<String>,
    author_email: Option<String>,
    gpg_key: Option<String>,
    sign_commit: Option<bool>,
    signed_off_by: Option<bool>,
    amend: Option<bool>,
) -> Result<String, String> {
    let mut message = message.trim().to_string();

    let is_amend = amend == Some(true);

    if paths.is_empty() && !is_amend {
        return Err("Select at least one file to commit".to_string());
    }
    if message.is_empty() {
        return Err("Commit message cannot be empty".to_string());
    }

    if signed_off_by == Some(true) && !message.contains("Signed-off-by:") {
        let sign_name;
        let sign_email;
        if let (Some(name), Some(email)) = (&author_name, &author_email) {
            sign_name = name.trim().to_string();
            sign_email = email.trim().to_string();
        } else if let Ok(cfg) = repo.config() {
            sign_name = cfg.get_string("user.name").unwrap_or_default();
            sign_email = cfg.get_string("user.email").unwrap_or_default();
        } else {
            sign_name = String::new();
            sign_email = String::new();
        }
        if !sign_name.is_empty() && !sign_email.is_empty() {
            append_trailer(
                &mut message,
                &format!("Signed-off-by: {} <{}>", sign_name, sign_email),
            );
        }
    }

    let path_list = paths.join("\0");
    if !paths.is_empty() {
        // A deletion that is already staged is in neither place; `git add`
        // would fail on it although there is nothing left to add.
        let index = repo.index().map_err(|e| e.to_string())?;
        let workdir = repo_workdir(repo)?;
        let addable: Vec<&str> = paths
            .iter()
            .map(String::as_str)
            .filter(|p| {
                workdir.join(p).symlink_metadata().is_ok()
                    || (0..=3).any(|stage| index.get_path(Path::new(p), stage).is_some())
            })
            .collect();
        if !addable.is_empty() {
            run_git_with_stdin(
                repo,
                // Literal: "[id].tsx" is a file name, not a pattern.
                &[
                    "--literal-pathspecs",
                    "add",
                    "--pathspec-from-file=-",
                    "--pathspec-file-nul",
                ],
                Some(addable.join("\0").as_bytes()),
            )?;
        }
    }

    // git refuses partial commits while a merge or cherry-pick is in progress.
    let in_progress = ["MERGE_HEAD", "CHERRY_PICK_HEAD", "REVERT_HEAD"]
        .iter()
        .any(|f| repo.path().join(f).exists());

    let mut commit_args = vec!["--literal-pathspecs", "commit"];

    if is_amend {
        commit_args.push("--amend");
    }

    // With --amend and no files this only rewords the commit and leaves files
    // staged elsewhere alone.
    if !in_progress {
        commit_args.push("--only");
    }

    commit_args.push("-m");
    commit_args.push(&message);

    let author_str;
    if let (Some(name), Some(email)) = (author_name, author_email) {
        let n = name.trim();
        let e = email.trim();
        if !n.is_empty() && !e.is_empty() {
            author_str = format!("{} <{}>", n, e);
            commit_args.push("--author");
            commit_args.push(&author_str);
        }
    }

    let key = gpg_key.as_deref().map(str::trim).unwrap_or("");
    let key_arg = format!("-S{}", key);
    match sign_commit {
        // Also overrides commit.gpgsign: the switch in the UI decides.
        Some(false) => commit_args.push("--no-gpg-sign"),
        Some(true) if key.is_empty() => commit_args.push("-S"),
        Some(true) => commit_args.push(&key_arg),
        None => {}
    }

    if paths.is_empty() || in_progress {
        return run_git(repo, &commit_args);
    }
    commit_args.extend(["--pathspec-from-file=-", "--pathspec-file-nul"]);
    run_git_with_stdin(repo, &commit_args, Some(path_list.as_bytes()))
}

/// Appends a trailer, joining an existing trailer block: git only recognises
/// trailers in the last paragraph.
pub fn append_trailer(message: &mut String, trailer: &str) {
    let last_line = message.lines().last().unwrap_or("");
    let is_trailer = message.lines().count() > 1
        && last_line.split_once(": ").is_some_and(|(key, _)| {
            key.to_ascii_lowercase().ends_with("-by")
                && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        });
    message.push_str(if is_trailer { "\n" } else { "\n\n" });
    message.push_str(trailer);
}
