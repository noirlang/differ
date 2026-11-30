import { useCallback, useSyncExternalStore } from 'react';
import type { CoAuthor, CommitInfo, WorktreeFile } from '../types';
import { storageGetJson, storageSet } from './storage';

/**
 * Commit form state per repository. It lives outside React so that hiding the side
 * panel, opening it as a sheet or returning to the welcome screen never loses text.
 */
export interface Composer {
  message: string;
  coAuthors: CoAuthor[];
  identity: string;
  /** null: follow the git configuration. */
  signCommit: boolean | null;
  gpgKey: string | null;
  /** Explicit file choices; files not listed use the default. */
  choices: Record<string, boolean>;
  amend: CommitInfo | null;
  beforeAmend: { message: string; coAuthors: CoAuthor[] } | null;
}

type Draft = { message: string; coAuthors: CoAuthor[]; identity: string };

const DRAFTS_KEY = 'differ.drafts';
const MAX_DRAFTS = 20;
const composers = new Map<string, Composer>();
const listeners = new Set<() => void>();

export function getComposer(repoPath: string): Composer {
  let composer = composers.get(repoPath);
  if (!composer) {
    const draft = storageGetJson<Record<string, Draft>>(DRAFTS_KEY, {})[repoPath];
    composer = {
      message: draft?.message ?? '',
      coAuthors: Array.isArray(draft?.coAuthors) ? draft.coAuthors : [],
      identity: draft?.identity ?? '',
      signCommit: null,
      gpgKey: null,
      choices: {},
      amend: null,
      beforeAmend: null,
    };
    composers.set(repoPath, composer);
  }
  return composer;
}

function saveDraft(repoPath: string, c: Composer): void {
  const { [repoPath]: _old, ...others } = storageGetJson<Record<string, Draft>>(DRAFTS_KEY, {});
  // An amend in progress is not a draft; the text typed before it is.
  const source = c.beforeAmend ?? c;
  const entries = Object.entries(others);
  if (source.message || source.coAuthors.length > 0 || c.identity) {
    entries.push([
      repoPath,
      { message: source.message, coAuthors: source.coAuthors, identity: c.identity },
    ]);
  }
  storageSet(DRAFTS_KEY, JSON.stringify(Object.fromEntries(entries.slice(-MAX_DRAFTS))));
}

export function updateComposer(repoPath: string, patch: Partial<Composer>): void {
  const next = { ...getComposer(repoPath), ...patch };
  composers.set(repoPath, next);
  saveDraft(repoPath, next);
  for (const notify of listeners) notify();
}

export function startAmend(repoPath: string, commit: CommitInfo): void {
  const current = getComposer(repoPath);
  const coAuthors: CoAuthor[] = [];
  // Co-authors get their own chips; every other line, trailers included, is kept.
  const lines = commit.message.split('\n').filter((line) => {
    const match = line.match(/^Co-authored-by:\s*(.+?)\s*<([^>]+)>\s*$/i);
    if (match) coAuthors.push({ name: match[1], email: match[2] });
    return !match;
  });
  updateComposer(repoPath, {
    amend: commit,
    beforeAmend: current.beforeAmend ?? {
      message: current.message,
      coAuthors: current.coAuthors,
    },
    message: lines.join('\n').trim(),
    coAuthors,
  });
}

export function cancelAmend(repoPath: string): void {
  const { beforeAmend } = getComposer(repoPath);
  updateComposer(repoPath, {
    amend: null,
    beforeAmend: null,
    message: beforeAmend?.message ?? '',
    coAuthors: beforeAmend?.coAuthors ?? [],
  });
}

/** After a commit: restores text typed before an amend, forgets used choices. */
export function finishCommit(repoPath: string, committed: string[]): void {
  const current = getComposer(repoPath);
  const choices = { ...current.choices };
  for (const path of committed) delete choices[path];
  updateComposer(repoPath, {
    choices,
    amend: null,
    beforeAmend: null,
    message: current.beforeAmend?.message ?? '',
    coAuthors: current.beforeAmend?.coAuthors ?? [],
  });
}

/**
 * Staged files if there are any, otherwise everything; explicit choices win.
 * Conflicted files are never preselected: committing them would mark them resolved.
 */
export function selectedFiles(worktree: WorktreeFile[], choices: Record<string, boolean>): Set<string> {
  const anyStaged = worktree.some((f) => f.staged);
  return new Set(
    worktree.filter((f) => choices[f.path] ?? (!f.conflicted && (anyStaged ? f.staged : true))).map((f) => f.path),
  );
}

/** Appends trailers as one paragraph; git only recognises them in the last one. */
export function withCoAuthors(message: string, coAuthors: CoAuthor[]): string {
  const base = message.trim();
  const trailers = coAuthors
    .map((ca) => `Co-authored-by: ${ca.name} <${ca.email}>`)
    .filter((line) => !base.includes(line));
  if (trailers.length === 0) return base;
  const lines = base.split('\n');
  const joinsBlock = lines.length > 1 && /^[A-Za-z-]+-by: .+/i.test(lines[lines.length - 1]);
  return `${base}${joinsBlock ? '\n' : '\n\n'}${trailers.join('\n')}`;
}

export function useComposer(repoPath: string): [Composer, (patch: Partial<Composer>) => void] {
  const subscribe = useCallback((notify: () => void) => {
    listeners.add(notify);
    return () => listeners.delete(notify);
  }, []);
  const composer = useSyncExternalStore(subscribe, () => getComposer(repoPath));
  const update = useCallback(
    (patch: Partial<Composer>) => updateComposer(repoPath, patch),
    [repoPath],
  );
  return [composer, update];
}
