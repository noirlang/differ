import type { CommitSearch } from '../types';

export function emptySearch(): CommitSearch {
  return {
    text: '',
    author: '',
    hash: '',
    path: '',
    since: '',
    until: '',
  };
}

export function hasSearchQuery(s: CommitSearch): boolean {
  return Boolean(
    s.text.trim() || s.author.trim() || s.hash.trim() || s.path.trim() || s.since.trim() || s.until.trim(),
  );
}

/**
 * Supports free text plus prefixes:
 * author:name, yazar:name, hash:sha, commit:sha, path:file, file:file, dosya:file,
 * since:2026-01-01, after:..., until:..., before:...
 */
export function parseSearchQuery(raw: string): CommitSearch {
  const result = emptySearch();
  if (!raw || !raw.trim()) return result;

  const tokens: string[] = [];
  const regex = /(\w+:"[^"]+"|"[^"]+"|\S+)/g;
  let match: RegExpExecArray | null;
  while ((match = regex.exec(raw)) !== null) {
    tokens.push(match[0]);
  }

  const freeText: string[] = [];
  for (const token of tokens) {
    const idx = token.indexOf(':');
    if (idx > 0) {
      const key = token.slice(0, idx).toLowerCase();
      let val = token.slice(idx + 1).trim();
      if (val.startsWith('"') && val.endsWith('"') && val.length >= 2) {
        val = val.slice(1, -1);
      }
      if (!val) continue;

      if (key === 'author' || key === 'yazar') {
        result.author = val;
        continue;
      }
      if (key === 'hash' || key === 'commit' || key === 'sha') {
        result.hash = val;
        continue;
      }
      if (key === 'path' || key === 'file' || key === 'dosya') {
        result.path = val;
        continue;
      }
      if (key === 'since' || key === 'after' || key === 'baslangic') {
        result.since = val;
        continue;
      }
      if (key === 'until' || key === 'before' || key === 'bitis') {
        result.until = val;
        continue;
      }
    }
    freeText.push(token.replace(/^"|"$/g, ''));
  }

  result.text = freeText.join(' ').trim();
  return result;
}
