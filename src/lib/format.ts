import type { CoAuthor, CommitInfo, ContributorStats } from '../types';

export interface ParsedCommitMessage {
  subject: string;
  body: string;
  coAuthors: CoAuthor[];
  trailers: { key: string; value: string }[];
}

export function parseCommitMessage(raw: string): ParsedCommitMessage {
  const normalized = (raw || '').replace(/\r\n/g, '\n');
  const lines = normalized.split('\n');
  const subject = (lines[0] || '').trim() || '(Açıklama yok)';
  const rest = lines.slice(1);

  const coAuthors: CoAuthor[] = [];
  const trailers: { key: string; value: string }[] = [];
  const bodyLines: string[] = [];

  for (const line of rest) {
    const coMatch = line.match(/^Co-authored-by:\s*(.+?)\s*<([^>]+)>\s*$/i);
    if (coMatch) {
      coAuthors.push({ name: coMatch[1].trim(), email: coMatch[2].trim() });
      continue;
    }
    const trailerMatch = line.match(/^([A-Za-z][A-Za-z0-9-]+):\s+(.+)$/);
    if (
      trailerMatch &&
      /^(signed-off-by|reviewed-by|acked-by|tested-by|reported-by|fixes|closes|refs)$/i.test(
        trailerMatch[1],
      )
    ) {
      trailers.push({ key: trailerMatch[1], value: trailerMatch[2].trim() });
      continue;
    }
    bodyLines.push(line);
  }

  const body = bodyLines.join('\n').trim();
  return { subject, body, coAuthors, trailers };
}

export function formatRelativeTime(timestampSec: number): string {
  if (!timestampSec) return '';
  const diffSec = Math.floor(Date.now() / 1000) - timestampSec;
  if (diffSec < 45) return 'az önce';
  const mins = Math.floor(diffSec / 60);
  if (mins < 60) return `${mins} dk önce`;
  const hours = Math.floor(mins / 60);
  if (hours < 24) return `${hours} sa önce`;
  const days = Math.floor(hours / 24);
  if (days < 30) return `${days} gün önce`;
  const months = Math.floor(days / 30);
  if (months < 12) return `${months} ay önce`;
  const years = Math.floor(months / 12);
  return `${years} yıl önce`;
}

let fullDateFormatter: Intl.DateTimeFormat | null = null;

export function formatFullDate(timestampSec: number): string {
  if (!timestampSec) return '';
  fullDateFormatter ??= new Intl.DateTimeFormat('tr-TR', {
    dateStyle: 'medium',
    timeStyle: 'short',
  });
  return fullDateFormatter.format(new Date(timestampSec * 1000));
}

export function formatIsoRelativeTime(iso: string): string {
  if (!iso) return '';
  const ms = Date.parse(iso);
  if (Number.isNaN(ms)) return iso;
  return formatRelativeTime(Math.floor(ms / 1000));
}

export function formatBytes(bytes: number): string {
  if (!bytes || bytes <= 0) return '0 B';
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

export function computeContributors(commits: CommitInfo[]): ContributorStats[] {
  const byEmail = new Map<string, ContributorStats>();
  for (const commit of commits) {
    const key = (commit.author_email || commit.author_name || 'bilinmeyen').toLowerCase();
    const existing = byEmail.get(key);
    if (existing) {
      existing.count += 1;
      if (commit.timestamp > existing.latestTimestamp) {
        existing.latestTimestamp = commit.timestamp;
      }
      if (commit.author_name && existing.name === 'Bilinmeyen') {
        existing.name = commit.author_name;
      }
    } else {
      byEmail.set(key, {
        name: commit.author_name || 'Bilinmeyen',
        email: commit.author_email || '',
        count: 1,
        latestTimestamp: commit.timestamp,
      });
    }
  }
  return Array.from(byEmail.values()).sort((a, b) => b.count - a.count);
}

export function isSafeHttpUrl(raw: string): boolean {
  try {
    const url = new URL(raw);
    return url.protocol === 'https:' || url.protocol === 'http:';
  } catch {
    return false;
  }
}

export function humanizeBackendError(err: unknown): string {
  const msg = err instanceof Error ? err.message : String(err || 'Beklenmeyen bir hata oluştu');
  if (msg.includes('Repository is not open')) return 'Açık bir Git deposu yok.';
  if (msg.includes('Gemini API key is not set')) return 'Gemini API anahtarı tanımlı değil.';
  if (msg.includes('Branch name cannot be empty')) return 'Dal adı boş olamaz.';
  if (msg.includes('Folder not found')) return 'Klasör bulunamadı; taşınmış veya silinmiş olabilir.';
  if (msg.includes('Detached HEAD cannot be pushed')) return 'Bir dalda değilsiniz; pushlamak için önce bir dala geçin.';
  if (msg.includes('The signing key comes from the global')) return 'İmza anahtarı global git ayarından geliyor; oradan kaldırın.';
  if (msg.includes('Remote URL cannot be empty')) return 'Uzak depo adresi boş olamaz.';
  return msg;
}
