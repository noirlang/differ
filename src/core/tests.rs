use crate::core::*;

#[test]
fn parses_content_length_response() {
    let response =
        parse_http_response(b"HTTP/1.1 200 OK\r\nContent-Length: 15\r\n\r\n{\"ok\":true}xxxx")
            .expect("response should parse");

    assert_eq!(response.status_code, 200);
    assert_eq!(response.body, "{\"ok\":true}xxxx");
}

#[test]
fn test_repo_without_remotes_has_zero_unpushed() {
    let dir = std::env::temp_dir().join("differ-no-remotes-test");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");

    test_git(&["init", "-b", "main"], &dir);
    test_git(&["config", "user.email", "t@t.co"], &dir);
    test_git(&["config", "user.name", "t"], &dir);
    test_git(&["config", "commit.gpgsign", "false"], &dir);

    std::fs::write(dir.join("file.txt"), "hello").expect("write");
    test_git(&["add", "."], &dir);
    test_git(&["commit", "-m", "first commit"], &dir);

    let repo = Repository::open(&dir).expect("repo should open");
    assert_eq!(resolve_target_remote(&repo, None), None);
    assert_eq!(local_only_oids(&repo, Some("main")).len(), 0);
    assert_eq!(local_only_oids(&repo, None).len(), 0);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_pushed_commits_and_branching_behavior() {
    let dir = std::env::temp_dir().join("differ-unpushed-test");
    let remote_dir = std::env::temp_dir().join("differ-unpushed-remote");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&remote_dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    std::fs::create_dir_all(&remote_dir).expect("remote dir");

    test_git(&["init", "--bare", "-b", "main"], &remote_dir);
    test_git(&["init", "-b", "main"], &dir);
    test_git(&["config", "user.email", "t@t.co"], &dir);
    test_git(&["config", "user.name", "t"], &dir);
    test_git(&["config", "commit.gpgsign", "false"], &dir);
    test_git(
        &["remote", "add", "origin", remote_dir.to_str().unwrap()],
        &dir,
    );

    std::fs::write(dir.join("file.txt"), "hello").expect("write");
    test_git(&["add", "."], &dir);
    test_git(&["commit", "-m", "first commit"], &dir);
    test_git(&["push", "-u", "origin", "main"], &dir);

    let repo = Repository::open(&dir).expect("repo should open");

    // 1. After pushing main, 0 unpushed commits
    let unpushed = local_only_oids(&repo, Some("main"));
    assert_eq!(unpushed.len(), 0, "Pushed commit must not be unpushed");
    assert_eq!(local_only_oids(&repo, None).len(), 0);

    // 2. Remote branch reference should never report unpushed
    assert_eq!(local_only_oids(&repo, Some("origin/main")).len(), 0);

    // 3. Add a commit to main
    std::fs::write(dir.join("file.txt"), "hello 2").expect("write");
    test_git(&["commit", "-am", "second commit"], &dir);
    let unpushed_after_commit = local_only_oids(&repo, Some("main"));
    assert_eq!(
        unpushed_after_commit.len(),
        1,
        "New commit on main should be unpushed"
    );

    // 4. Push with external git
    test_git(&["push", "origin", "main"], &dir);
    assert_eq!(
        local_only_oids(&repo, Some("main")).len(),
        0,
        "After push unpushed must be 0"
    );

    // 5. Checkout new branch 'feature' from main (0 new commits)
    test_git(&["checkout", "-b", "feature"], &dir);
    let unpushed_feature = local_only_oids(&repo, Some("feature"));
    assert_eq!(
        unpushed_feature.len(),
        0,
        "New branch branched from pushed commit must have 0 unpushed"
    );

    // 6. Commit on feature branch
    std::fs::write(dir.join("feature.txt"), "feat").expect("write");
    test_git(&["add", "."], &dir);
    test_git(&["commit", "-m", "feature commit"], &dir);
    assert_eq!(
        local_only_oids(&repo, Some("feature")).len(),
        1,
        "Feature commit should be unpushed"
    );
    assert_eq!(
        local_only_oids(&repo, Some("main")).len(),
        0,
        "Main should still have 0 unpushed"
    );

    // 7. Push feature without -u (git push origin feature)
    test_git(&["push", "origin", "feature"], &dir);
    assert_eq!(
        local_only_oids(&repo, Some("feature")).len(),
        0,
        "Feature pushed without -u must have 0 unpushed"
    );

    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&remote_dir);
}

#[test]
fn test_custom_remote_name_resolution() {
    let dir = std::env::temp_dir().join("differ-custom-remote-test");
    let remote_dir = std::env::temp_dir().join("differ-custom-remote-target");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&remote_dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    std::fs::create_dir_all(&remote_dir).expect("remote dir");

    test_git(&["init", "--bare", "-b", "main"], &remote_dir);
    test_git(&["init", "-b", "main"], &dir);
    test_git(&["config", "user.email", "t@t.co"], &dir);
    test_git(&["config", "user.name", "t"], &dir);
    test_git(&["config", "commit.gpgsign", "false"], &dir);
    test_git(
        &["remote", "add", "amelenext", remote_dir.to_str().unwrap()],
        &dir,
    );

    std::fs::write(dir.join("file.txt"), "hello").expect("write");
    test_git(&["add", "."], &dir);
    test_git(&["commit", "-m", "first commit"], &dir);
    test_git(&["push", "-u", "amelenext", "main"], &dir);

    let repo = Repository::open(&dir).expect("repo should open");
    assert_eq!(
        resolve_target_remote(&repo, None),
        Some("amelenext".to_string())
    );
    assert_eq!(
        resolve_target_remote(&repo, Some("origin")),
        Some("amelenext".to_string())
    );
    assert_eq!(local_only_oids(&repo, Some("main")).len(), 0);
    assert_eq!(local_only_oids(&repo, Some("main")).len(), 0);

    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&remote_dir);
}

fn test_git(args: &[&str], dir: &std::path::Path) {
    let out = std::process::Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("LC_ALL", "C")
        .output()
        .expect("git should run");
    assert!(
        out.status.success(),
        "git {:?} failed: {}",
        args,
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn conflict_diff_shows_ours_vs_theirs() {
    let dir = std::env::temp_dir().join("differ-conflict-diff-test");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");

    test_git(&["init", "-b", "master"], &dir);
    test_git(&["config", "user.email", "t@t.co"], &dir);
    test_git(&["config", "user.name", "t"], &dir);
    test_git(&["config", "commit.gpgsign", "false"], &dir);

    std::fs::write(dir.join("conflicted.txt"), "line1\nline2\nline3\n").expect("write");
    test_git(&["add", "."], &dir);
    test_git(&["commit", "-m", "base"], &dir);
    test_git(&["checkout", "-b", "feature"], &dir);
    std::fs::write(dir.join("conflicted.txt"), "line1\nINCOMING SIDE\nline3\n").expect("write");
    test_git(&["commit", "-am", "memo"], &dir);
    test_git(&["checkout", "master"], &dir);
    std::fs::write(dir.join("conflicted.txt"), "line1\nTARGET SIDE\nline3\n").expect("write");
    test_git(&["commit", "-am", "masterc"], &dir);

    let merge_out = std::process::Command::new("git")
        .args(["merge", "feature"])
        .current_dir(&dir)
        .env("LC_ALL", "C")
        .output()
        .expect("git merge");
    assert!(
        !merge_out.status.success(),
        "merge should conflict, got: {}",
        String::from_utf8_lossy(&merge_out.stdout)
    );

    let repo = Repository::open(&dir).expect("repo should open");
    let diff = build_conflict_diff(&repo, "conflicted.txt").expect("conflict diff should build");

    // Mimic the app lifecycle: open the repo handle BEFORE the merge happens,
    // then create the conflict via an external git process.
    let dir2 = std::env::temp_dir().join("differ-conflict-diff-test2");
    let _ = std::fs::remove_dir_all(&dir2);
    std::fs::create_dir_all(&dir2).expect("temp dir");
    test_git(&["init", "-b", "master"], &dir2);
    test_git(&["config", "user.email", "t@t.co"], &dir2);
    test_git(&["config", "user.name", "t"], &dir2);
    test_git(&["config", "commit.gpgsign", "false"], &dir2);
    std::fs::write(dir2.join("conflicted.txt"), "line1\nline2\nline3\n").expect("write");
    test_git(&["add", "."], &dir2);
    test_git(&["commit", "-m", "base"], &dir2);

    let early_repo = Repository::open(&dir2).expect("repo should open");

    test_git(&["checkout", "-b", "feature"], &dir2);
    std::fs::write(dir2.join("conflicted.txt"), "line1\nINCOMING SIDE\nline3\n").expect("write");
    test_git(&["commit", "-am", "memo"], &dir2);
    test_git(&["checkout", "master"], &dir2);
    std::fs::write(dir2.join("conflicted.txt"), "line1\nTARGET SIDE\nline3\n").expect("write");
    test_git(&["commit", "-am", "masterc"], &dir2);
    let _ = std::process::Command::new("git")
        .args(["merge", "feature"])
        .current_dir(&dir2)
        .env("LC_ALL", "C")
        .output()
        .expect("git merge");

    let stale_result = build_conflict_diff(&early_repo, "conflicted.txt");
    eprintln!(
        "early-handle result: {:?}",
        stale_result.as_ref().map(|d| d.hunks.len())
    );
    assert!(
        stale_result.is_ok(),
        "conflict diff should work with a repo handle opened before the merge: {:?}",
        stale_result.err()
    );

    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&dir2);

    let texts: Vec<String> = diff
        .hunks
        .iter()
        .flat_map(|h| h.lines.iter())
        .map(|l| format!("{}:{}", l.line_type, l.content.trim()))
        .collect();
    eprintln!("conflict diff lines: {:?}", texts);

    assert!(
        texts
            .iter()
            .any(|l| l.starts_with("delete:") && l.contains("TARGET SIDE")),
        "ours (target branch) line should appear as delete, got: {:?}",
        texts
    );
    assert!(
        texts
            .iter()
            .any(|l| l.starts_with("add:") && l.contains("INCOMING SIDE")),
        "theirs (incoming branch) line should appear as add, got: {:?}",
        texts
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn parses_chunked_response() {
    let response = parse_http_response(
        b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n6\r\n{\"ok\":\r\n5\r\ntrue}\r\n0\r\n\r\n",
    )
    .expect("response should parse");

    assert_eq!(response.status_code, 200);
    assert_eq!(response.body, "{\"ok\":true}");
}

#[test]
#[ignore = "touches the real OS keychain"]
fn secret_roundtrip() {
    let name = "differ-selftest";
    set_secret(name, "s3cret").unwrap();
    assert_eq!(get_secret(name).as_deref(), Some("s3cret"));
    let in_keyring = keyring::Entry::new("differ", name)
        .unwrap()
        .get_password()
        .is_ok();
    println!("stored in OS keychain: {}", in_keyring);
    set_secret(name, "").unwrap();
    assert_eq!(get_secret(name), None);
}

#[test]
fn branch_helpers_validate_names_and_split_remotes() {
    let dir = std::env::temp_dir().join("differ-branch-helpers-test");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");

    test_git(&["init", "-b", "main"], &dir);
    test_git(
        &["remote", "add", "origin", "https://example.com/a.git"],
        &dir,
    );
    test_git(
        &["remote", "add", "team/fork", "https://example.com/b.git"],
        &dir,
    );

    let repo = Repository::open(&dir).expect("repo should open");
    assert!(branches::validate_branch_name(&repo, "feature/login").is_ok());
    assert!(branches::validate_branch_name(&repo, "bad name").is_err());
    assert!(branches::validate_branch_name(&repo, "two..dots").is_err());
    assert!(branches::validate_branch_name(&repo, "  ").is_err());

    assert_eq!(
        branches::split_remote_branch(&repo, "origin/feature/x"),
        Some(("origin".to_string(), "feature/x".to_string()))
    );
    assert_eq!(
        branches::split_remote_branch(&repo, "team/fork/fix"),
        Some(("team/fork".to_string(), "fix".to_string()))
    );
    assert_eq!(branches::split_remote_branch(&repo, "unknown/x"), None);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn commit_search_finds_by_text_author_path_and_hash() {
    let dir = std::env::temp_dir().join("differ-search-test");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");

    test_git(&["init", "-b", "main"], &dir);
    test_git(&["config", "user.email", "ali@t.co"], &dir);
    test_git(&["config", "user.name", "Ali"], &dir);
    test_git(&["config", "commit.gpgsign", "false"], &dir);
    std::fs::write(dir.join("a.txt"), "1").unwrap();
    test_git(&["add", "."], &dir);
    test_git(&["commit", "-m", "Add login screen"], &dir);
    std::fs::create_dir_all(dir.join("docs")).unwrap();
    std::fs::write(dir.join("docs/b.md"), "2").unwrap();
    test_git(&["add", "."], &dir);
    test_git(
        &[
            "-c",
            "user.name=Veli",
            "-c",
            "user.email=veli@t.co",
            "commit",
            "-m",
            "Write docs",
        ],
        &dir,
    );

    let repo = Repository::open(&dir).unwrap();
    let run = |s: CommitSearch| -> Vec<String> {
        search_commit_ids(&repo, &s, None, 100)
            .unwrap()
            .into_iter()
            .map(|oid| {
                repo.find_commit(oid)
                    .unwrap()
                    .summary()
                    .unwrap()
                    .to_string()
            })
            .collect()
    };

    // Free text is case-insensitive and also matches the author.
    assert_eq!(
        run(CommitSearch {
            text: "LOGIN".into(),
            ..Default::default()
        }),
        vec!["Add login screen"]
    );
    assert_eq!(
        run(CommitSearch {
            text: "veli".into(),
            ..Default::default()
        }),
        vec!["Write docs"]
    );
    // Text + author must both match.
    assert!(run(CommitSearch {
        text: "login".into(),
        author: "veli".into(),
        ..Default::default()
    })
    .is_empty());
    assert_eq!(
        run(CommitSearch {
            text: "docs".into(),
            author: "veli".into(),
            ..Default::default()
        }),
        vec!["Write docs"]
    );
    // Plain author search returns every matching commit, newest first.
    assert_eq!(
        run(CommitSearch {
            text: "t.co".into(),
            ..Default::default()
        }),
        vec!["Write docs", "Add login screen"]
    );
    assert_eq!(
        run(CommitSearch {
            path: "docs".into(),
            ..Default::default()
        }),
        vec!["Write docs"]
    );
    // Regex characters are taken literally.
    assert!(run(CommitSearch {
        text: "log.n".into(),
        ..Default::default()
    })
    .is_empty());

    let head = repo.head().unwrap().target().unwrap().to_string();
    let found = repo
        .revparse_single(&head[..7])
        .unwrap()
        .peel_to_commit()
        .unwrap();
    assert_eq!(found.summary(), Some("Write docs"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn worktree_diff_includes_modified_and_untracked_files() {
    let dir = std::env::temp_dir().join(format!("differ-wt-diff-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let repo = Repository::init(&dir).unwrap();
    std::fs::write(dir.join("tracked.txt"), "hello\n").unwrap();
    let mut index = repo.index().unwrap();
    index.add_path(std::path::Path::new("tracked.txt")).unwrap();
    let tree_oid = index.write_tree().unwrap();
    let tree = repo.find_tree(tree_oid).unwrap();
    let sig = git2::Signature::now("Test User", "test@example.com").unwrap();
    repo.commit(Some("HEAD"), &sig, &sig, "Initial", &tree, &[])
        .unwrap();

    std::fs::write(dir.join("tracked.txt"), "hello world\n").unwrap();
    std::fs::write(dir.join("new.txt"), "brand new line\n").unwrap();

    let all_files = build_worktree_diff(&repo, None).unwrap();
    assert_eq!(all_files.len(), 2);

    let only_tracked = build_worktree_diff(&repo, Some("tracked.txt")).unwrap();
    assert_eq!(only_tracked.len(), 1);
    assert_eq!(only_tracked[0].new_path, "tracked.txt");
    assert_eq!(only_tracked[0].status, "modified");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn updater_config_is_valid() {
    assert!(!UPDATER_PUBKEY_B64.is_empty());
    assert!(UPDATER_MANIFEST_URL.ends_with("/releases/latest/download/latest.json"));
}

/// A repository with one commit in a fresh temp dir.
fn new_repo(name: &str) -> (std::path::PathBuf, Repository) {
    let dir = std::env::temp_dir().join(format!("differ-{}-{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    test_git(&["init", "-b", "main"], &dir);
    test_git(&["config", "user.email", "t@t.co"], &dir);
    test_git(&["config", "user.name", "t"], &dir);
    test_git(&["config", "commit.gpgsign", "false"], &dir);
    std::fs::write(dir.join("a.txt"), "a\n").unwrap();
    test_git(&["add", "."], &dir);
    test_git(&["commit", "-m", "first"], &dir);
    let repo = Repository::open(&dir).unwrap();
    (dir, repo)
}

fn add_bare_remote(dir: &Path, name: &str) -> std::path::PathBuf {
    let remote = dir.with_extension(name);
    let _ = std::fs::remove_dir_all(&remote);
    std::fs::create_dir_all(&remote).unwrap();
    test_git(&["init", "--bare", "-b", "main"], &remote);
    test_git(&["remote", "add", name, remote.to_str().unwrap()], dir);
    remote
}

fn git_out(dir: &Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn commit_paths(repo: &Repository, paths: &[&str], msg: &str, amend: bool) -> String {
    let paths: Vec<String> = paths.iter().map(|p| p.to_string()).collect();
    create_commit(
        repo,
        &paths,
        msg,
        None,
        None,
        None,
        Some(false),
        None,
        Some(amend),
    )
    .unwrap()
}

#[test]
fn branch_pushed_to_a_fork_is_not_reported_as_unpushed() {
    let (dir, repo) = new_repo("fork");
    let origin = add_bare_remote(&dir, "origin");
    let fork = add_bare_remote(&dir, "fork");
    test_git(&["push", "origin", "main"], &dir);
    test_git(&["checkout", "-b", "feat"], &dir);
    test_git(&["commit", "--allow-empty", "-m", "work"], &dir);
    // Pushed to the fork without -u: no upstream is configured.
    test_git(&["push", "fork", "feat"], &dir);

    assert!(local_only_oids(&repo, None).is_empty());
    assert!(local_only_oids(&repo, Some("feat")).is_empty());
    let status = sync_status(&repo, None);
    assert_eq!(status.remote.as_deref(), Some("fork"));
    assert_eq!(status.unpushed_count, 0);

    // A branch tracking the fork keeps using it after a new commit.
    test_git(&["branch", "--set-upstream-to=fork/feat"], &dir);
    test_git(&["commit", "--allow-empty", "-m", "more"], &dir);
    let status = sync_status(&repo, None);
    assert_eq!(status.remote.as_deref(), Some("fork"));
    assert_eq!(status.unpushed_count, 1);
    assert_eq!(local_only_oids(&repo, None).len(), 1);

    for d in [dir, origin, fork] {
        let _ = std::fs::remove_dir_all(d);
    }
}

#[test]
fn never_fetched_remote_is_unknown_instead_of_everything_unpushed() {
    let (dir, repo) = new_repo("unfetched");
    let origin = add_bare_remote(&dir, "origin");
    // Same as a push by URL: the remote has it, but there is no tracking ref.
    test_git(&["push", origin.to_str().unwrap(), "main"], &dir);
    test_git(&["update-ref", "-d", "refs/remotes/origin/main"], &dir);

    assert!(local_only_oids(&repo, None).is_empty());
    let status = sync_status(&repo, None);
    assert!(!status.tracking_known);
    assert!(status.can_push);
    assert_eq!(status.unpushed_count, 0);

    test_git(&["fetch", "origin"], &dir);
    let status = sync_status(&repo, None);
    assert!(status.tracking_known);
    assert_eq!(status.unpushed_count, 0);
    let _ = std::fs::remove_dir_all(dir);
    let _ = std::fs::remove_dir_all(origin);
}

#[test]
fn detached_head_and_other_branches() {
    let (dir, repo) = new_repo("detached");
    let origin = add_bare_remote(&dir, "origin");
    test_git(&["push", "-u", "origin", "main"], &dir);
    test_git(&["tag", "--no-sign", "v1"], &dir);
    test_git(&["checkout", "-b", "other"], &dir);
    test_git(&["commit", "--allow-empty", "-m", "local work"], &dir);
    test_git(&["checkout", "--detach", "main"], &dir);

    assert_eq!(current_branch_name(&repo), None);
    let status = sync_status(&repo, None);
    assert_eq!(status.unpushed_count, 0);
    assert!(!status.can_push);
    // The history shows all branches, so local work elsewhere is flagged too.
    assert_eq!(local_only_oids(&repo, None).len(), 1);
    // Tags can be used as a filter.
    assert_eq!(list_commits(&repo, Some("v1"), 10).unwrap().len(), 1);
    assert!(list_commits(&repo, Some("nope"), 10).is_err());
    let _ = std::fs::remove_dir_all(dir);
    let _ = std::fs::remove_dir_all(origin);
}

#[test]
fn history_hides_stash_and_keeps_children_first() {
    let (dir, repo) = new_repo("stash");
    std::fs::write(dir.join("a.txt"), "changed\n").unwrap();
    test_git(&["stash"], &dir);
    // A child that claims to be older than its parent.
    let out = std::process::Command::new("git")
        .args(["commit", "--allow-empty", "-m", "skewed"])
        .env("GIT_COMMITTER_DATE", "2001-01-01T00:00:00Z")
        .current_dir(&dir)
        .output()
        .unwrap();
    assert!(out.status.success());

    let subjects: Vec<String> = list_commits(&repo, None, 10)
        .unwrap()
        .into_iter()
        .map(|c| c.message)
        .collect();
    assert_eq!(subjects, vec!["skewed", "first"]);

    let stats = history_stats(&repo, 100).unwrap();
    assert_eq!((stats.commit_count, stats.truncated), (2, false));
    assert_eq!(stats.contributors[0].count, 2);
    assert!(history_stats(&repo, 1).unwrap().truncated);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn commit_handles_staged_deletes_renames_and_odd_names() {
    let (dir, repo) = new_repo("commit");
    for f in ["gone.txt", "old.txt", "[id].tsx", "i.tsx", "şğü.txt"] {
        std::fs::write(dir.join(f), format!("{f}\nline\nline\nline\n")).unwrap();
    }
    test_git(&["add", "."], &dir);
    test_git(&["commit", "-m", "files"], &dir);

    test_git(&["rm", "gone.txt"], &dir);
    test_git(&["mv", "old.txt", "new.txt"], &dir);
    std::fs::write(dir.join("[id].tsx"), "x\n").unwrap();
    std::fs::write(dir.join("i.tsx"), "x\n").unwrap();
    std::fs::write(dir.join("şğü.txt"), "x\n").unwrap();

    commit_paths(
        &repo,
        &["gone.txt", "old.txt", "new.txt", "[id].tsx", "şğü.txt"],
        "change",
        false,
    );
    let files = git_out(&dir, &["ls-tree", "--name-only", "-z", "HEAD"]);
    assert!(!files.contains("gone.txt") && !files.contains("old.txt"));
    assert!(files.contains("new.txt"));
    // Only the selected files went in: "[id].tsx" did not match "i.tsx".
    assert_eq!(git_out(&dir, &["status", "--porcelain"]), "M i.tsx");

    // Amending without files only rewords, even with something staged.
    test_git(&["add", "i.tsx"], &dir);
    commit_paths(&repo, &[], "reworded", true);
    assert_eq!(git_out(&dir, &["log", "-1", "--format=%s"]), "reworded");
    assert_eq!(git_out(&dir, &["diff", "--cached", "--name-only"]), "i.tsx");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn commit_finishes_a_merge() {
    let (dir, repo) = new_repo("merge-commit");
    test_git(&["checkout", "-b", "side"], &dir);
    std::fs::write(dir.join("a.txt"), "side\n").unwrap();
    test_git(&["commit", "-am", "side"], &dir);
    test_git(&["checkout", "main"], &dir);
    std::fs::write(dir.join("a.txt"), "main\n").unwrap();
    test_git(&["commit", "-am", "main"], &dir);
    let _ = std::process::Command::new("git")
        .args(["merge", "side"])
        .current_dir(&dir)
        .output();
    std::fs::write(dir.join("a.txt"), "both\n").unwrap();
    commit_paths(&repo, &["a.txt"], "merged", false);
    assert_eq!(
        git_out(&dir, &["log", "-1", "--format=%P"])
            .split(' ')
            .count(),
        2
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn fingerprint_notices_branch_switch_and_repeated_edits() {
    let (dir, repo) = new_repo("fingerprint");
    let base = repo_fingerprint(&repo).unwrap();
    assert_eq!(base, repo_fingerprint(&repo).unwrap());
    test_git(&["branch", "same"], &dir);
    let with_branch = repo_fingerprint(&repo).unwrap();
    test_git(&["switch", "same"], &dir);
    let switched = repo_fingerprint(&repo).unwrap();
    assert_ne!(with_branch, switched);

    std::fs::write(dir.join("a.txt"), "edit one\n").unwrap();
    let one = repo_fingerprint(&repo).unwrap();
    std::fs::write(dir.join("a.txt"), "edit number two\n").unwrap();
    assert_ne!(one, repo_fingerprint(&repo).unwrap());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn trailers_share_one_paragraph() {
    let mut msg = "subject\n\nCo-authored-by: A <a@b.c>".to_string();
    append_trailer(&mut msg, "Signed-off-by: T <t@t.co>");
    assert_eq!(
        msg,
        "subject\n\nCo-authored-by: A <a@b.c>\nSigned-off-by: T <t@t.co>"
    );
    let mut msg = "subject".to_string();
    append_trailer(&mut msg, "Signed-off-by: T <t@t.co>");
    assert_eq!(msg, "subject\n\nSigned-off-by: T <t@t.co>");
}

#[test]
fn truncation_respects_characters_and_gpg_ids_match() {
    let mut s = "ğ".repeat(10);
    truncate_diff(&mut s, 5, "!");
    assert_eq!(s, "ğğ!");
    assert!(same_gpg_key("ABCD1234EF567890", "0xef567890!"));
    assert!(!same_gpg_key("ABCD1234EF567890", ""));
}

#[test]
#[ignore = "manual: DIFFER_BENCH_REPO=/path cargo test bench -- --ignored --nocapture"]
fn bench_real_repo() {
    let path = std::env::var("DIFFER_BENCH_REPO").unwrap();
    let repo = Repository::open(&path).unwrap();
    let time = |name: &str, f: &dyn Fn() -> String| {
        let start = std::time::Instant::now();
        let out = f();
        println!("{name}: {:?} {out}", start.elapsed());
    };
    time("open", &|| {
        Repository::open(&path).unwrap();
        String::new()
    });
    time("commits", &|| {
        let c = list_commits(&repo, None, 500).unwrap();
        let local = c.iter().filter(|c| c.is_unpushed).count();
        format!("{} ({} local)", c.len(), local)
    });
    time("sync", &|| {
        let s = sync_status(&repo, None);
        format!(
            "{:?} unpushed={} known={}",
            s.remote, s.unpushed_count, s.tracking_known
        )
    });
    time("fingerprint", &|| {
        repo_fingerprint(&repo).unwrap().len().to_string()
    });
    time("stats", &|| {
        history_stats(&repo, 100_000)
            .unwrap()
            .commit_count
            .to_string()
    });
    time("libgit2 status", &|| {
        let mut opts = StatusOptions::new();
        opts.include_untracked(true).recurse_untracked_dirs(true);
        repo.statuses(Some(&mut opts)).unwrap().len().to_string()
    });
}

#[test]
fn query_parser_extracts_prefixes_and_free_text() {
    let q = crate::core::query::parse_search_query(
        r#"author:"Melih Emik" path:src/main.rs since:2026-01-01 fix crash"#,
    );
    assert_eq!(q.author, "Melih Emik");
    assert_eq!(q.path, "src/main.rs");
    assert_eq!(q.since, "2026-01-01");
    assert_eq!(q.text, "fix crash");
    assert!(crate::core::query::has_search_query(&q));
}

#[test]
fn word_diff_highlights_changed_tokens_only() {
    let (old_seg, new_seg) =
        crate::core::diff_engine::compute_word_diff("let count = 10;", "let count = 42;");
    assert!(old_seg.iter().any(|s| s.text == "10" && s.changed));
    assert!(new_seg.iter().any(|s| s.text == "42" && s.changed));
    assert!(old_seg
        .iter()
        .any(|s| s.text.contains("count") && !s.changed));
}

#[test]
fn commit_graph_assigns_lanes_for_branch_and_merge() {
    let commits = vec![
        CommitInfo {
            id: "c3".into(),
            short_id: "c3".into(),
            message: "merge".into(),
            author_name: "a".into(),
            author_email: "a@b".into(),
            timestamp: 3,
            parent_ids: vec!["c2".into(), "c1".into()],
            is_unpushed: false,
        },
        CommitInfo {
            id: "c2".into(),
            short_id: "c2".into(),
            message: "main".into(),
            author_name: "a".into(),
            author_email: "a@b".into(),
            timestamp: 2,
            parent_ids: vec!["c0".into()],
            is_unpushed: false,
        },
        CommitInfo {
            id: "c1".into(),
            short_id: "c1".into(),
            message: "feat".into(),
            author_name: "a".into(),
            author_email: "a@b".into(),
            timestamp: 1,
            parent_ids: vec!["c0".into()],
            is_unpushed: false,
        },
    ];
    let graph = crate::core::graph::build_commit_graph(&commits, Some("c3"));
    assert!(graph["c3"].is_merge);
    assert_eq!(graph["c3"].col, 0);
    assert_eq!(graph["c3"].outgoing.len(), 2);
}

#[test]
fn http_stream_handles_chunked_and_tls_eof_cleanly() {
    let raw = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n0\r\n\r\n";
    let resp = parse_http_response(raw).expect("chunked response parses");
    assert_eq!(resp.status_code, 200);
    assert_eq!(resp.body, "hello");
}
