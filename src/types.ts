export interface CommitInfo {
  id: string;
  short_id: string;
  message: string;
  author_name: string;
  author_email: string;
  timestamp: number;
  parent_ids: string[];
  is_unpushed: boolean;
}

export interface BranchInfo {
  name: string;
  is_head: boolean;
  commit_id: string;
  is_remote: boolean;
  is_tag: boolean;
}

export interface DiffLine {
  content: string;
  line_type: 'add' | 'delete' | 'context' | string;
  old_lineno: number | null;
  new_lineno: number | null;
}

export interface DiffHunk {
  header: string;
  lines: DiffLine[];
}

export interface DiffFile {
  old_path: string;
  new_path: string;
  status: string;
  hunks: DiffHunk[];
}

export interface FileTreeEntry {
  name: string;
  path: string;
  is_dir: boolean;
  children: FileTreeEntry[];
}

export interface RepoInfo {
  path: string;
  name: string;
  current_branch: string;
  github_owner: string | null;
  github_repo: string | null;
}

export interface WorktreeFile {
  path: string;
  old_path: string | null;
  status: string;
  staged: boolean;
  unstaged: boolean;
  conflicted: boolean;
}

export interface SyncStatus {
  remote: string | null;
  tracking_known: boolean;
  has_origin: boolean;
  origin_url: string | null;
  current_branch: string;
  upstream: string | null;
  unpushed_count: number;
  can_push: boolean;
}

export interface GitRemoteInfo {
  name: string;
  url: string;
  isGithub: boolean;
  githubOwner: string | null;
  githubRepo: string | null;
}

export interface SystemInfo {
  os: string;
  distro: string;
  ram_gb: number;
  gpu_name: string;
  vram_gb: number;
  recommended_model: string;
  ollama_installed: boolean;
  ollama_running: boolean;
  installed_models: string[];
}

export interface LmStudioInfo {
  running: boolean;
  models: string[];
}

export interface GitIdentity {
  name: string;
  email: string;
  is_current: boolean;
}

export interface GpgKey {
  key_id: string;
  uid: string;
  is_default: boolean;
}

export interface GitSettings {
  identities: GitIdentity[];
  gpg_keys: GpgKey[];
  current_name: string;
  current_email: string;
  current_signing_key: string;
  gpg_sign_enabled: boolean;
}

export interface SmtpSettings {
  enabled: boolean;
  host: string;
  port: number;
  username: string;
  password: string;
  hasPassword: boolean;
  fromEmail: string;
  toEmail: string;
  useTls: boolean;
}

export interface SecretStatus {
  gemini_api_key: boolean;
  smtp_password: boolean;
}

export interface GithubIssue {
  number: number;
  title: string;
  state: string;
  author: string;
  createdAt: string;
  updatedAt: string;
  url: string;
  labels: string[];
  comments: number;
  body: string;
}

export interface GithubPr {
  number: number;
  title: string;
  state: string;
  author: string;
  createdAt: string;
  updatedAt: string;
  url: string;
  headRef: string;
  baseRef: string;
  labels: string[];
  reviews: number;
  isDraft: boolean;
  mergeable: string;
  body: string;
}

export interface GithubPrCommit {
  oid: string;
  messageHeadline: string;
  authorName: string;
  authorEmail: string;
  authors: string[];
}

export interface GithubAction {
  id: number;
  name: string;
  status: string;
  conclusion: string;
  workflowName: string;
  branch: string;
  event: string;
  createdAt: string;
  updatedAt: string;
  url: string;
  headCommitMessage: string;
  headSha: string;
}

export interface GhAuthStatus {
  authenticated: boolean;
  user: string;
  tokenScopes: string[];
}

export interface PrCreateContext {
  current_branch: string;
  default_branch: string;
  branches: string[];
}

export interface ReleaseAsset {
  name: string;
  downloadUrl: string;
  size: number;
}

export interface AppUpdateInfo {
  currentVersion: string;
  latestVersion: string;
  tagName: string;
  releaseName: string;
  releaseNotes: string;
  htmlUrl: string;
  hasUpdate: boolean;
  publishedAt: string;
  assets: ReleaseAsset[];
  canSelfUpdate: boolean;
}

export interface InstalledEditor {
  id: string;
  name: string;
  cmd: string;
}

export interface CommitSearch {
  text: string;
  author: string;
  hash: string;
  path: string;
  since: string;
  until: string;
}

export interface UpdateProgress {
  downloaded: number;
  total: number | null;
}

export interface CoAuthor {
  name: string;
  email: string;
}

export interface ContributorStats {
  name: string;
  email: string;
  count: number;
  latestTimestamp: number;
}

export interface HistoryStats {
  commitCount: number;
  truncated: boolean;
  contributors: ContributorStats[];
}

export interface RecentRepo {
  path: string;
  name: string;
  lastOpened: number;
}

export type AiProvider = 'ollama' | 'gemini' | 'lmstudio';
export type MergeMethod = 'merge' | 'squash' | 'rebase';
export type DiffViewMode = 'unified' | 'split';
export type AppView = 'history' | 'issues' | 'prs' | 'actions';

export interface DifferSettings {
  aiProvider: AiProvider;
  aiModel: string;
  lmStudioModel: string;
  geminiModel: string;
  uiScale: number;
  diffViewMode: DiffViewMode;
  sidebarWidth: number;
  detailWidth: number;
  sidebarOpen: boolean;
  detailOpen: boolean;
  signedOffBy: boolean;
  mergeMethod: MergeMethod;
}
