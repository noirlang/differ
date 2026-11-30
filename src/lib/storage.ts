import { api, isTauri } from '../api';

/**
 * Preferences storage. localStorage is the synchronous working copy; in the desktop
 * app it is mirrored to ~/.config/differ/ui-state.json, because the webview flushes
 * localStorage lazily and separates it per origin.
 */
export const THEME_KEY = 'differ-theme';
const PREFIX = 'differ.';

const values = new Map<string, string>();
let saveTimer = 0;
let dirty = false;

function isOurs(key: string): boolean {
  return key === THEME_KEY || key.startsWith(PREFIX);
}

function readLocal(): void {
  try {
    for (let i = 0; i < localStorage.length; i += 1) {
      const key = localStorage.key(i);
      if (key && isOurs(key)) values.set(key, localStorage.getItem(key) ?? '');
    }
  } catch {
    // storage unavailable
  }
}

export async function hydrateStorage(): Promise<void> {
  readLocal();
  if (!isTauri()) return;
  const stored = await Promise.race([
    api.loadUiState().catch(() => null),
    new Promise<null>((resolve) => window.setTimeout(() => resolve(null), 1500)),
  ]);
  if (stored) {
    for (const [key, value] of Object.entries(stored)) {
      if (!isOurs(key)) continue;
      values.set(key, value);
      try {
        localStorage.setItem(key, value);
      } catch {
        // the in-memory copy is enough
      }
    }
  }
  if (!stored || Object.keys(stored).length === 0) {
    dirty = true;
    await flushStorage();
  }
  window.addEventListener('pagehide', () => void flushStorage());
  document.addEventListener('visibilitychange', () => {
    if (document.visibilityState === 'hidden') void flushStorage();
  });
}

export async function flushStorage(): Promise<void> {
  window.clearTimeout(saveTimer);
  if (!dirty || !isTauri()) return;
  dirty = false;
  try {
    await api.saveUiState(Object.fromEntries(values));
  } catch {
    dirty = true;
  }
}

export function storageGet(key: string): string | null {
  return values.get(key) ?? null;
}

export function storageSet(key: string, value: string): void {
  if (values.get(key) === value) return;
  values.set(key, value);
  try {
    localStorage.setItem(key, value);
  } catch {
    // the in-memory copy is enough
  }
  dirty = true;
  window.clearTimeout(saveTimer);
  saveTimer = window.setTimeout(() => void flushStorage(), 150);
}

export function storageGetJson<T>(key: string, fallback: T): T {
  try {
    const raw = storageGet(key);
    return raw ? (JSON.parse(raw) as T) : fallback;
  } catch {
    return fallback;
  }
}
