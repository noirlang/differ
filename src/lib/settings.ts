import { getCurrentWebview } from '@tauri-apps/api/webview';
import { isTauri } from '../api';
import type { DifferSettings, RecentRepo } from '../types';
import { storageGet, storageGetJson, storageSet } from './storage';

const RECENT_REPOS_KEY = 'differ.recentRepos';
const SETTINGS_KEY = 'differ.settings';
const REPO_REMOTES_KEY = 'differ.repoRemotes';
const MAX_RECENT = 12;

export const DEFAULT_SETTINGS: DifferSettings = {
  aiProvider: 'ollama',
  aiModel: '',
  lmStudioModel: '',
  geminiModel: 'gemini-2.5-flash',
  uiScale: 1,
  diffViewMode: 'unified',
  sidebarWidth: 296,
  detailWidth: 540,
  sidebarOpen: true,
  detailOpen: true,
  signedOffBy: false,
  mergeMethod: 'squash',
};

function repoKey(path: string): string {
  return path.length > 1 ? path.replace(/[\\/]+$/, '') : path;
}

export function loadRecentRepos(): RecentRepo[] {
  const parsed = storageGetJson<unknown>(RECENT_REPOS_KEY, []);
  if (!Array.isArray(parsed)) return [];
  const byPath = new Map<string, RecentRepo>();
  for (const item of parsed as unknown[]) {
    // Up to v0.0.9 this was a plain list of paths.
    const path = typeof item === 'string' ? item : (item as RecentRepo | null)?.path;
    if (typeof path !== 'string' || !path.trim()) continue;
    const key = repoKey(path);
    if (byPath.has(key)) continue;
    const known = typeof item === 'string' ? null : (item as RecentRepo);
    byPath.set(key, {
      path: key,
      name: known?.name || key.split(/[\\/]/).pop() || key,
      lastOpened: known?.lastOpened || 0,
    });
  }
  return Array.from(byPath.values()).slice(0, MAX_RECENT);
}

function saveRecentRepos(list: RecentRepo[]): RecentRepo[] {
  storageSet(RECENT_REPOS_KEY, JSON.stringify(list));
  return list;
}

export function addRecentRepo(path: string, name: string): RecentRepo[] {
  const key = repoKey(path);
  const rest = loadRecentRepos().filter((item) => item.path !== key);
  return saveRecentRepos([{ path: key, name, lastOpened: Date.now() }, ...rest].slice(0, MAX_RECENT));
}

export function removeRecentRepo(path: string): RecentRepo[] {
  return saveRecentRepos(loadRecentRepos().filter((item) => item.path !== repoKey(path)));
}

/** The remote the user explicitly picked for a repository; null means automatic. */
export function loadRepoRemote(path: string): string | null {
  return storageGetJson<Record<string, string>>(REPO_REMOTES_KEY, {})[repoKey(path)] ?? null;
}

export function saveRepoRemote(path: string, remote: string | null): void {
  const all = storageGetJson<Record<string, string>>(REPO_REMOTES_KEY, {});
  if (remote) all[repoKey(path)] = remote;
  else delete all[repoKey(path)];
  storageSet(REPO_REMOTES_KEY, JSON.stringify(all));
}

type StoredSettings = Partial<DifferSettings> & {
  // v0.0.9 and older
  selectedModel?: string;
  geminiApiKey?: string;
};

function readStored(): StoredSettings {
  const parsed = storageGetJson<unknown>(SETTINGS_KEY, {});
  return parsed && typeof parsed === 'object' ? (parsed as StoredSettings) : {};
}

function clamp(value: unknown, min: number, max: number, fallback: number): number {
  const n = typeof value === 'string' ? Number.parseFloat(value) : value;
  return typeof n === 'number' && Number.isFinite(n) ? Math.min(max, Math.max(min, n)) : fallback;
}

function text(value: unknown, fallback: string): string {
  return typeof value === 'string' ? value : fallback;
}

export function loadSettings(): DifferSettings {
  const s = readStored();
  const d = DEFAULT_SETTINGS;
  const lmStudioModel = text(s.lmStudioModel, '');
  return {
    aiProvider:
      s.aiProvider === 'gemini' || s.aiProvider === 'lmstudio' ? s.aiProvider : 'ollama',
    aiModel: text(s.aiModel ?? s.selectedModel, ''),
    // "local-model" was the old placeholder for "whatever is loaded".
    lmStudioModel: lmStudioModel === 'local-model' ? '' : lmStudioModel,
    geminiModel: text(s.geminiModel, '') || d.geminiModel,
    uiScale: clamp(s.uiScale, 0.85, 1.25, 1),
    diffViewMode:
      (s.diffViewMode ?? storageGet('differ.diffView')) === 'split' ? 'split' : 'unified',
    sidebarWidth: Math.round(clamp(s.sidebarWidth, 240, 440, d.sidebarWidth)),
    detailWidth: Math.round(clamp(s.detailWidth, 360, 820, d.detailWidth)),
    sidebarOpen: s.sidebarOpen !== false,
    detailOpen: s.detailOpen !== false,
    signedOffBy: s.signedOffBy === true,
    mergeMethod: s.mergeMethod === 'merge' || s.mergeMethod === 'rebase' ? s.mergeMethod : 'squash',
  };
}

export function saveSettings(next: DifferSettings): void {
  // Unknown keys are kept: an API key left by an old version must survive until
  // it has been moved to the keychain.
  storageSet(SETTINGS_KEY, JSON.stringify({ ...readStored(), ...next }));
}

/** Moves a Gemini key stored in plain text by old versions into the keychain. */
export async function migrateLegacyGeminiKey(
  save: (apiKey: string) => Promise<void>,
): Promise<void> {
  const stored = readStored();
  if (!stored.geminiApiKey) return;
  await save(stored.geminiApiKey);
  const { geminiApiKey: _moved, ...rest } = stored;
  storageSet(SETTINGS_KEY, JSON.stringify(rest));
}

export function applyUiScale(scale: number): void {
  const clamped = clamp(scale, 0.85, 1.25, 1);
  if (isTauri()) {
    void getCurrentWebview().setZoom(clamped).catch(() => null);
  } else {
    document.documentElement.style.setProperty('zoom', String(clamped));
  }
}
