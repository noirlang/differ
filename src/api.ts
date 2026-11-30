import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { open as openDialog } from '@tauri-apps/plugin-dialog';
import { openUrl } from '@tauri-apps/plugin-opener';
import type {
  AppUpdateInfo,
  BranchInfo,
  CommitInfo,
  CommitSearch,
  DiffFile,
  FileTreeEntry,
  GhAuthStatus,
  GitRemoteInfo,
  GitSettings,
  GithubAction,
  GithubIssue,
  GithubPr,
  GithubPrCommit,
  HistoryStats,
  InstalledEditor,
  LmStudioInfo,
  MergeMethod,
  PrCreateContext,
  RepoInfo,
  SecretStatus,
  SmtpSettings,
  SyncStatus,
  SystemInfo,
  UpdateProgress,
  WorktreeFile,
} from './types';

export function isTauri(): boolean {
  return (
    typeof window !== 'undefined' &&
    Boolean((window as unknown as { __TAURI_INTERNALS__?: { transformCallback?: unknown } }).__TAURI_INTERNALS__?.transformCallback)
  );
}

function safeInvoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (!isTauri()) {
    return Promise.reject(new Error('Differ masaüstü ortamı etkin değil.'));
  }
  return invoke<T>(cmd, args);
}

export async function pickDirectoryDialog(): Promise<string | null> {
  if (!isTauri()) return null;
  const selected = await openDialog({
    directory: true,
    multiple: false,
    title: 'Git Deposu Aç',
  });
  return typeof selected === 'string' ? selected : null;
}

export async function openExternalUrl(url: string): Promise<void> {
  if (!url) return;
  if (isTauri()) {
    await openUrl(url);
  } else {
    window.open(url, '_blank', 'noopener,noreferrer');
  }
}

export function onUpdateProgress(handler: (p: UpdateProgress) => void): Promise<UnlistenFn> {
  if (!isTauri()) return Promise.resolve(() => {});
  return listen<UpdateProgress>('update-progress', (event) => handler(event.payload));
}

export const api = {
  isGitRepository: (path: string) => safeInvoke<boolean>('is_git_repository', { path }),
  initRepository: (path: string) => safeInvoke<RepoInfo>('init_repository', { path }),
  openRepo: (path: string) => safeInvoke<RepoInfo>('open_repo', { path }),
  getRepoFingerprint: () => safeInvoke<string>('get_repo_fingerprint'),
  getCommits: (args: { limit?: number; branch?: string | null }) =>
    safeInvoke<CommitInfo[]>('get_commits', {
      limit: args.limit ?? 500,
      branch: args.branch ?? null,
    }),
  searchCommits: (args: {
    search: CommitSearch;
    branch?: string | null;
    limit?: number;
  }) =>
    safeInvoke<CommitInfo[]>('search_commits', {
      search: args.search,
      branch: args.branch ?? null,
      limit: args.limit ?? 500,
    }),
  getHistoryStats: () => safeInvoke<HistoryStats>('get_history_stats'),
  loadUiState: () => safeInvoke<Record<string, string>>('load_ui_state'),
  saveUiState: (entries: Record<string, string>) =>
    safeInvoke<void>('save_ui_state', { entries }),
  getBranches: () => safeInvoke<BranchInfo[]>('get_branches'),
  getCommitDiff: (commitId: string) => safeInvoke<DiffFile[]>('get_commit_diff', { commitId }),
  getWorktreeDiff: (filePath?: string | null) =>
    safeInvoke<DiffFile[]>('get_worktree_diff', { filePath: filePath ?? null }),
  getFileTree: (commitId?: string | null) =>
    safeInvoke<FileTreeEntry[]>('get_file_tree', { commitId: commitId ?? null }),
  getFileContent: (commitId: string, filePath: string) =>
    safeInvoke<string>('get_file_content', { commitId, filePath }),
  getWorktreeStatus: () => safeInvoke<WorktreeFile[]>('get_worktree_status'),

  commitChanges: (args: {
    paths: string[];
    message: string;
    authorName?: string | null;
    authorEmail?: string | null;
    gpgKey?: string | null;
    signCommit?: boolean;
    signedOffBy?: boolean;
    amend?: boolean;
  }) =>
    safeInvoke<string>('commit_changes_with_options', {
      paths: args.paths,
      message: args.message,
      authorName: args.authorName ?? null,
      authorEmail: args.authorEmail ?? null,
      gpgKey: args.gpgKey ?? null,
      signCommit: args.signCommit ?? false,
      signedOffBy: args.signedOffBy ?? false,
      amend: args.amend ?? false,
    }),

  getSyncStatus: (targetRemote?: string | null) =>
    safeInvoke<SyncStatus>('get_sync_status', { targetRemote: targetRemote ?? null }),
  pushOrigin: (targetRemote?: string | null) =>
    safeInvoke<string>('push_origin', { targetRemote: targetRemote ?? null }),
  addOrigin: (url: string) => safeInvoke<string>('add_origin', { url }),
  getGitRemotes: () => safeInvoke<GitRemoteInfo[]>('get_git_remotes'),
  fetchRemote: (remoteName: string) => safeInvoke<string>('fetch_remote', { remoteName }),
  addGitRemote: (name: string, url: string) => safeInvoke<string>('add_git_remote', { name, url }),

  createBranch: (name: string, startPoint: string | null, checkout: boolean) =>
    safeInvoke<string>('create_branch', { name, startPoint, checkout }),
  checkoutBranch: (name: string, isRemote: boolean) =>
    safeInvoke<string>('checkout_branch', { name, isRemote }),
  renameBranch: (oldName: string, newName: string) =>
    safeInvoke<string>('rename_branch', { oldName, newName }),
  deleteBranch: (name: string, force: boolean) => safeInvoke<string>('delete_branch', { name, force }),

  mergeBranches: (source: string, target: string) =>
    safeInvoke<string>('merge_branches', { source, target }),
  getMergeConflicts: () => safeInvoke<string[]>('get_merge_conflicts'),
  resolveConflicts: (side: 'ours' | 'theirs') => safeInvoke<string>('resolve_conflicts', { side }),
  getConflictDiff: (filePath: string) => safeInvoke<DiffFile>('get_conflict_diff', { filePath }),
  abortInProgress: () => safeInvoke<string>('abort_in_progress'),
  getUnmergedCommits: (targetBranch: string, sourceBranch?: string | null) =>
    safeInvoke<CommitInfo[]>('get_unmerged_commits', {
      targetBranch,
      sourceBranch: sourceBranch ?? null,
    }),
  cherryPickCommit: (commitId: string, targetBranch?: string | null) =>
    safeInvoke<string>('cherry_pick_commit', {
      commitId,
      targetBranch: targetBranch ?? null,
    }),

  getSystemInfo: () => safeInvoke<SystemInfo>('get_system_info'),
  checkOllamaStatus: () => safeInvoke<SystemInfo>('check_ollama_status'),
  installOllama: () => safeInvoke<string>('install_ollama'),
  pullOllamaModel: (modelName: string) => safeInvoke<string>('pull_ollama_model', { modelName }),
  checkLmStudioStatus: () => safeInvoke<LmStudioInfo>('check_lm_studio_status'),
  generateAiCommitMessage: (paths: string[], model: string | null) =>
    safeInvoke<string>('generate_ai_commit_message', { diff: null, paths, model }),
  generateAiCommitMessageLmStudio: (paths: string[], model: string | null) =>
    safeInvoke<string>('generate_ai_commit_message_lm_studio', { diff: null, paths, model }),
  generateAiCommitMessageGemini: (paths: string[], model: string | null, apiKey?: string | null) =>
    safeInvoke<string>('generate_ai_commit_message_gemini', {
      diff: null,
      paths,
      model,
      apiKey: apiKey ?? null,
    }),
  listGeminiModels: (apiKey?: string | null) =>
    safeInvoke<string[]>('list_gemini_models', { apiKey: apiKey ?? null }),

  getGitSettings: () => safeInvoke<GitSettings>('get_git_settings'),
  saveGitSettings: (args: {
    name: string;
    email: string;
    signingKey: string;
    gpgSign: boolean;
  }) => safeInvoke<string>('save_git_settings', args),

  getSmtpSettings: () => safeInvoke<SmtpSettings>('get_smtp_settings'),
  saveSmtpSettings: (settings: SmtpSettings, clearPassword?: boolean) =>
    safeInvoke<string>('save_smtp_settings', { settings, clearPassword: clearPassword ?? false }),
  sendPatchEmail: () => safeInvoke<string>('send_patch_email'),

  getSecretStatus: () => safeInvoke<SecretStatus>('get_secret_status'),
  saveGeminiApiKey: (apiKey: string) => safeInvoke<void>('save_gemini_api_key', { apiKey }),

  checkGhAuth: () => safeInvoke<GhAuthStatus>('check_gh_auth'),
  getGithubIssues: (filter?: string, limit?: number) =>
    safeInvoke<GithubIssue[]>('get_github_issues', { filter: filter ?? 'open', limit: limit ?? 50 }),
  getGithubPrs: (filter?: string, limit?: number) =>
    safeInvoke<GithubPr[]>('get_github_prs', { filter: filter ?? 'open', limit: limit ?? 50 }),
  getGithubActions: (limit?: number, branch?: string | null) =>
    safeInvoke<GithubAction[]>('get_github_actions', {
      limit: limit ?? 35,
      branch: branch ?? null,
    }),
  getActionLog: (runId: number) => safeInvoke<string>('get_action_log', { runId }),
  getPrDiff: (prNumber: number) => safeInvoke<string>('get_pr_diff', { prNumber }),
  getPrCommits: (prNumber: number) => safeInvoke<GithubPrCommit[]>('get_pr_commits', { prNumber }),
  mergeGithubPr: (prNumber: number, mergeMethod: MergeMethod) =>
    safeInvoke<string>('merge_github_pr', { prNumber, mergeMethod }),
  getPrCreateContext: () => safeInvoke<PrCreateContext>('get_pr_create_context'),
  createGithubPr: (args: {
    base: string;
    head: string;
    title: string;
    body: string;
    draft: boolean;
  }) => safeInvoke<string>('create_github_pr', args),

  detectInstalledEditors: () => safeInvoke<InstalledEditor[]>('detect_installed_editors'),
  openInEditor: (editorId: string) => safeInvoke<string>('open_in_editor', { editorId }),

  getAppVersion: () => safeInvoke<string>('get_app_version'),
  checkAppUpdate: () => safeInvoke<AppUpdateInfo>('check_app_update'),
  installUpdate: () => safeInvoke<string>('install_update'),
  restartApp: () => safeInvoke<void>('restart_app'),
};
