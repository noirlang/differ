import { memo, useCallback, useEffect, useId, useMemo, useRef, useState } from 'react';
import {
  ArrowLeft,
  Calendar,
  Check,
  ChevronsDownUp,
  ChevronsUpDown,
  Columns2,
  Copy,
  CornerUpLeft,
  FileDiff,
  FolderTree,
  GitCommitHorizontal,
  GitCommitVertical,
  MessageSquareText,
  Minus,
  Plus,
  RefreshCw,
  Rows3,
  Tag,
  User,
  Users,
  X,
} from 'lucide-react';
import {
  Avatar,
  Button,
  Empty,
  IconButton,
  Input,
  List,
  Pill,
  Row,
  Segmented,
  SkeletonText,
  Tabs,
  Tooltip,
  toast,
} from '@noirlang/components';
import type { CommitInfo, DiffFile, DiffViewMode, FileTreeEntry } from '../types';
import { api, isTauri } from '../api';
import { computeDiffStats } from '../lib/diffEngine';
import { formatFullDate, humanizeBackendError, parseCommitMessage } from '../lib/format';
import { DiffFileCard } from './DiffBlock';
import { FileTreeView } from './FileTreeView';
import { FileTypeIcon } from './Icons';
import { SafeMarkdown } from './SafeMarkdown';

type DetailTab = 'diff' | 'files' | 'message';

const DIFF_CACHE = new Map<string, DiffFile[]>();
const TREE_CACHE = new Map<string, FileTreeEntry[]>();
const MAX_COMMIT_CACHE = 40;

function cacheSet<V>(map: Map<string, V>, key: string, val: V): void {
  if (map.has(key)) map.delete(key);
  else if (map.size >= MAX_COMMIT_CACHE) {
    const oldest = map.keys().next().value;
    if (oldest !== undefined) map.delete(oldest);
  }
  map.set(key, val);
}

function isLargeOrGeneratedFile(f: DiffFile): boolean {
  const path = (f.new_path || f.old_path || '').toLowerCase();
  if (
    path.endsWith('package-lock.json') ||
    path.endsWith('cargo.lock') ||
    path.endsWith('pnpm-lock.yaml') ||
    path.endsWith('yarn.lock') ||
    path.endsWith('.min.js') ||
    path.endsWith('.min.css')
  ) {
    return true;
  }
  let lines = 0;
  for (const h of f.hunks) {
    lines += h.lines.length;
    if (lines > 350) return true;
  }
  return false;
}

export const DetailPane = memo(function DetailPane({
  commit,
  commits,
  worktreePreview,
  worktreeRev,
  onExitWorktreePreview,
  onSelectCommitById,
  diffViewMode,
  onChangeDiffViewMode,
  onClose,
}: {
  commit: CommitInfo | null;
  commits: CommitInfo[];
  worktreePreview: { filePath: string | null; nonce: number } | null;
  /** Changes whenever files in the worktree change. */
  worktreeRev: number;
  onExitWorktreePreview: () => void;
  onSelectCommitById: (commitId: string) => void;
  diffViewMode: DiffViewMode;
  onChangeDiffViewMode: (mode: DiffViewMode) => void;
  onClose?: () => void;
}) {
  const [tab, setTab] = useState<DetailTab>('diff');
  const [diffFiles, setDiffFiles] = useState<DiffFile[]>([]);
  const [diffLoading, setDiffLoading] = useState(false);
  const [diffError, setDiffError] = useState<string | null>(null);
  const [fileFilter, setFileFilter] = useState('');
  const [collapsedFiles, setCollapsedFiles] = useState<Record<string, boolean>>({});
  const [copiedSha, setCopiedSha] = useState(false);

  const [treeEntries, setTreeEntries] = useState<FileTreeEntry[]>([]);
  const [treeLoading, setTreeLoading] = useState(false);

  // Remount diff cards when the displayed commit/preview changes so the lazy
  // IntersectionObserver body mounting is evaluated per content, not per path.
  const contentKey = worktreePreview ? `wt:${worktreePreview.nonce}` : (commit?.id ?? 'none');

  const applyInitialCollapse = useCallback((files: DiffFile[]) => {
    const initial: Record<string, boolean> = {};
    for (const f of files) {
      if (isLargeOrGeneratedFile(f)) {
        initial[f.new_path || f.old_path] = true;
      }
    }
    setCollapsedFiles(initial);
  }, []);

  // The pane may be rendered twice (desktop + sheet), so element ids need a prefix.
  const anchorPrefix = useId();
  // Only the latest request may touch the pane.
  const diffRequestRef = useRef(0);

  const loadWorktreeDiff = useCallback(
    async (filePath: string | null, background = false) => {
      const request = (diffRequestRef.current += 1);
      if (!background) setDiffLoading(true);
      setDiffError(null);
      try {
        if (!isTauri()) {
          const demo = await import('../lib/demoData');
          const filtered = filePath
            ? demo.DEMO_WORKTREE_DIFF.filter(
                (f) => f.new_path === filePath || f.old_path === filePath,
              )
            : demo.DEMO_WORKTREE_DIFF;
          setDiffFiles(filtered);
          applyInitialCollapse(filtered);
          return;
        }
        const files = await api.getWorktreeDiff(filePath);
        if (request !== diffRequestRef.current) return;
        setDiffFiles((prev) => (JSON.stringify(prev) === JSON.stringify(files) ? prev : files));
        if (!background) applyInitialCollapse(files);
      } catch (err) {
        if (request === diffRequestRef.current) setDiffError(humanizeBackendError(err));
      } finally {
        if (request === diffRequestRef.current) setDiffLoading(false);
      }
    },
    [applyInitialCollapse],
  );

  useEffect(() => {
    if (worktreePreview) {
      setFileFilter('');
      setTab('diff');
      void loadWorktreeDiff(worktreePreview.filePath);
      return;
    }

    diffRequestRef.current += 1;
    setFileFilter('');
    setTreeEntries([]);
    if (!commit) {
      setDiffFiles([]);
      setCollapsedFiles({});
      setDiffLoading(false);
      return;
    }

    const cacheKey = commit.id;
    const cached = DIFF_CACHE.get(cacheKey);
    if (cached) {
      setDiffError(null);
      setDiffLoading(false);
      setDiffFiles(cached);
      applyInitialCollapse(cached);
      return;
    }

    let cancelled = false;
    setDiffError(null);

    if (!isTauri()) {
      setDiffLoading(true);
      void import('../lib/demoData')
        .then((demo) => {
          if (!cancelled) {
            const demoSet =
              commit.id === demo.DEMO_COMMITS[0]?.id ? demo.DEMO_DIFF : demo.DEMO_MULTI_DIFF;
            cacheSet(DIFF_CACHE, cacheKey, demoSet);
            setDiffFiles(demoSet);
            applyInitialCollapse(demoSet);
          }
        })
        .finally(() => {
          if (!cancelled) setDiffLoading(false);
        });
      return () => {
        cancelled = true;
      };
    }

    setDiffLoading(true);
    const timer = window.setTimeout(() => {
      if (cancelled) return;
      api
        .getCommitDiff(commit.id)
        .then((files) => {
          if (!cancelled) {
            cacheSet(DIFF_CACHE, cacheKey, files);
            setDiffFiles(files);
            applyInitialCollapse(files);
          }
        })
        .catch((err) => {
          if (!cancelled) setDiffError(humanizeBackendError(err));
        })
        .finally(() => {
          if (!cancelled) setDiffLoading(false);
        });
    }, 50);

    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [worktreePreview, worktreePreview ? null : commit?.id, applyInitialCollapse, loadWorktreeDiff]);

  // Follow edits made while the worktree diff is open, without resetting the view.
  const shownRevRef = useRef(worktreeRev);
  useEffect(() => {
    if (shownRevRef.current === worktreeRev) return;
    shownRevRef.current = worktreeRev;
    if (worktreePreview && isTauri()) void loadWorktreeDiff(worktreePreview.filePath, true);
  }, [worktreeRev, worktreePreview, loadWorktreeDiff]);

  useEffect(() => {
    if (worktreePreview || !commit || tab !== 'files' || treeEntries.length > 0) return;
    const cacheKey = commit.id;
    const cachedTree = TREE_CACHE.get(cacheKey);
    if (cachedTree) {
      setTreeEntries(cachedTree);
      setTreeLoading(false);
      return;
    }

    let cancelled = false;
    setTreeLoading(true);

    if (!isTauri()) {
      void import('../lib/demoData')
        .then((demo) => {
          if (!cancelled) {
            cacheSet(TREE_CACHE, cacheKey, demo.DEMO_TREE);
            setTreeEntries(demo.DEMO_TREE);
          }
        })
        .finally(() => {
          if (!cancelled) setTreeLoading(false);
        });
      return () => {
        cancelled = true;
      };
    }

    api
      .getFileTree(commit.id)
      .then((entries) => {
        if (!cancelled) {
          cacheSet(TREE_CACHE, cacheKey, entries);
          setTreeEntries(entries);
        }
      })
      .catch((err) => {
        if (!cancelled) toast.error('Dosya ağacı yüklenemedi', humanizeBackendError(err));
      })
      .finally(() => {
        if (!cancelled) setTreeLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [worktreePreview, commit?.id, tab, treeEntries.length]);

  const parsed = useMemo(() => (commit ? parseCommitMessage(commit.message) : null), [commit]);
  const stats = useMemo(() => computeDiffStats(diffFiles), [diffFiles]);

  const filteredDiffFiles = useMemo(() => {
    const q = fileFilter.trim().toLowerCase();
    if (!q) return diffFiles;
    return diffFiles.filter(
      (f) => f.new_path.toLowerCase().includes(q) || f.old_path.toLowerCase().includes(q),
    );
  }, [diffFiles, fileFilter]);

  const handleToggleCollapse = useCallback((fileKey: string) => {
    setCollapsedFiles((prev) => ({ ...prev, [fileKey]: !prev[fileKey] }));
  }, []);

  const allCollapsed =
    filteredDiffFiles.length > 0 &&
    filteredDiffFiles.every((f) => collapsedFiles[f.new_path || f.old_path]);

  function toggleAllCollapsed(collapse: boolean) {
    const next: Record<string, boolean> = {};
    for (const f of diffFiles) {
      next[f.new_path || f.old_path] = collapse;
    }
    setCollapsedFiles(next);
  }

  function jumpToFile(fileKey: string, idx: number) {
    setCollapsedFiles((prev) => ({ ...prev, [fileKey]: false }));
    window.setTimeout(() => {
      document
        .getElementById(`${anchorPrefix}-${idx}`)
        ?.scrollIntoView({ behavior: 'smooth', block: 'start' });
    }, 0);
  }

  const diffToolbarControls = (
    <div style={{ display: 'grid', gap: 8 }}>
      <div className="diff-toolbar">
        <Segmented
          size="sm"
          label="Diff görünümü"
          value={diffViewMode}
          onChange={onChangeDiffViewMode}
          options={[
            {
              value: 'unified',
              label: (
                <>
                  <Rows3 size={13} />
                  Tek Akış
                </>
              ),
            },
            {
              value: 'split',
              label: (
                <>
                  <Columns2 size={13} />
                  Yan Yana
                </>
              ),
            },
          ]}
        />

        <div style={{ display: 'flex', alignItems: 'center', gap: 6 }}>
          {diffFiles.length > 4 && (
            <Input
              value={fileFilter}
              onChange={(e) => setFileFilter(e.target.value)}
              placeholder="Dosya filtrele..."
              aria-label="Değişen dosyaları filtrele"
              style={{ width: 170, height: 30, fontSize: 12 }}
            />
          )}
          {filteredDiffFiles.length > 1 && (
            <Button
              tone="secondary"
              size="sm"
              onClick={() => toggleAllCollapsed(!allCollapsed)}
            >
              {allCollapsed ? <ChevronsUpDown size={14} /> : <ChevronsDownUp size={14} />}
              {allCollapsed ? 'Tümünü Genişlet' : 'Tümünü Daralt'}
            </Button>
          )}
        </div>
      </div>

      {filteredDiffFiles.length > 2 && (
        <div className="file-jump-strip" aria-label="Hızlı dosya geçişi">
          {filteredDiffFiles.map((f, idx) => {
            const key = f.new_path || f.old_path;
            const shortName = key.split('/').pop() || key;
            return (
              <button
                key={key}
                type="button"
                className="file-jump-chip"
                title={key}
                onClick={() => jumpToFile(key, idx)}
              >
                <FileTypeIcon filePath={key} size={12} />
                <span className="mono">{shortName}</span>
              </button>
            );
          })}
        </div>
      )}
    </div>
  );

  // Live uncommitted Worktree Preview mode
  if (worktreePreview) {
    return (
      <div style={{ display: 'flex', flexDirection: 'column', height: '100%', minHeight: 0 }}>
        <header className="detail-header">
          <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 10 }}>
            <div style={{ display: 'flex', alignItems: 'center', gap: 8, minWidth: 0 }}>
              <Pill tone="yellow">Çalışma Alanı</Pill>
              <h2
                className="trunc"
                style={{ margin: 0, fontSize: 15.5, fontWeight: 660, color: 'var(--nc-bright)' }}
              >
                {worktreePreview.filePath || 'Commitlenmemiş Değişiklikler'}
              </h2>
            </div>

            <div style={{ display: 'flex', alignItems: 'center', gap: 6, flexShrink: 0 }}>
              <IconButton
                label="Çalışma alanı farkını yenile"
                size="sm"
                tone="secondary"
                onClick={() => void loadWorktreeDiff(worktreePreview.filePath)}
              >
                <RefreshCw size={14} />
              </IconButton>
              <Button tone="secondary" size="sm" onClick={onExitWorktreePreview}>
                <ArrowLeft size={13} />
                Commit&apos;e Dön
              </Button>
              {onClose && (
                <IconButton label="Detayı kapat" size="sm" tone="quiet" onClick={onClose}>
                  <X size={16} />
                </IconButton>
              )}
            </div>
          </div>

          <div style={{ display: 'flex', alignItems: 'center', gap: 6, flexWrap: 'wrap' }}>
            <Pill tone="dim">
              <FileDiff size={11} />
              {stats.files} dosya
            </Pill>
            {stats.additions > 0 && (
              <Pill tone="green">
                <Plus size={11} />
                {stats.additions}
              </Pill>
            )}
            {stats.deletions > 0 && (
              <Pill tone="red">
                <Minus size={11} />
                {stats.deletions}
              </Pill>
            )}
          </div>
        </header>

        <div
          className="panel-scroll"
          style={{ padding: '12px 16px 20px', display: 'grid', alignContent: 'start', gap: 12 }}
        >
          {diffToolbarControls}
          {diffLoading ? (
            <SkeletonText lines={8} />
          ) : diffError ? (
            <Empty title="Çalışma alanı farkı okunamadı">{diffError}</Empty>
          ) : filteredDiffFiles.length === 0 ? (
            <Empty title="Fark bulunamadı">Bu dosya için henüz metinsel değişiklik yok.</Empty>
          ) : (
            <div style={{ display: 'grid', gap: 10 }}>
              {filteredDiffFiles.map((file, idx) => {
                const key = file.new_path || file.old_path;
                return (
                  <DiffFileCard
                    key={key}
                    anchorId={`${anchorPrefix}-${idx}`}
                    file={file}
                    viewMode={diffViewMode}
                    collapsed={Boolean(collapsedFiles[key])}
                    onToggleCollapse={handleToggleCollapse}
                  />
                );
              })}
            </div>
          )}
        </div>
      </div>
    );
  }

  if (!commit || !parsed) {
    return (
      <div style={{ padding: 24, height: '100%', display: 'grid', placeItems: 'center' }}>
        <Empty icon={<GitCommitHorizontal size={24} />} title="Bir commit seçin">
          Değişiklikleri, dosya ağacını ve commit açıklamasını görmek için listeden bir öğe seçin.
        </Empty>
      </div>
    );
  }

  async function handleCopySha() {
    if (!commit) return;
    try {
      await navigator.clipboard.writeText(commit.id);
      setCopiedSha(true);
      toast('Commit kodu kopyalandı');
      window.setTimeout(() => setCopiedSha(false), 1600);
    } catch {
      toast.error('Panoya kopyalanamadı');
    }
  }

  return (
    <div style={{ display: 'flex', flexDirection: 'column', height: '100%', minHeight: 0 }}>
      <header className="detail-header">
        <div style={{ display: 'flex', alignItems: 'flex-start', justifyContent: 'space-between', gap: 10 }}>
          <h2
            style={{
              margin: 0,
              fontSize: 16.5,
              fontWeight: 660,
              color: 'var(--nc-bright)',
              lineHeight: 1.3,
              wordBreak: 'break-word',
            }}
          >
            {parsed.subject}
          </h2>
          {onClose && (
            <IconButton label="Detayı kapat" size="sm" tone="quiet" onClick={onClose}>
              <X size={16} />
            </IconButton>
          )}
        </div>

        <div style={{ display: 'flex', flexWrap: 'wrap', alignItems: 'center', gap: 10, fontSize: 12.5 }}>
          <span style={{ display: 'inline-flex', alignItems: 'center', gap: 6, color: 'var(--nc-bright)' }}>
            <Avatar name={commit.author_name} size={22} />
            <User size={13} style={{ color: 'var(--nc-dim)' }} />
            <strong>{commit.author_name}</strong>
            <span style={{ color: 'var(--nc-dim)' }}>&lt;{commit.author_email}&gt;</span>
          </span>

          <span style={{ display: 'inline-flex', alignItems: 'center', gap: 5, color: 'var(--nc-dim)' }}>
            <Calendar size={13} />
            {formatFullDate(commit.timestamp)}
          </span>

          <Tooltip content={`Tam SHA kopyala (${commit.id})`}>
            <Button tone="secondary" size="sm" onClick={handleCopySha} style={{ height: 26, padding: '0 8px' }}>
              <GitCommitVertical size={13} />
              <span className="mono" style={{ fontSize: 11.5 }}>
                {commit.short_id}
              </span>
              {copiedSha ? <Check size={12} /> : <Copy size={12} />}
            </Button>
          </Tooltip>
        </div>

        <div style={{ display: 'flex', flexWrap: 'wrap', alignItems: 'center', gap: 6 }}>
          <Pill tone="dim">
            <FileDiff size={11} />
            {stats.files} dosya
          </Pill>
          {stats.additions > 0 && (
            <Pill tone="green">
              <Plus size={11} />
              {stats.additions}
            </Pill>
          )}
          {stats.deletions > 0 && (
            <Pill tone="red">
              <Minus size={11} />
              {stats.deletions}
            </Pill>
          )}

          {commit.parent_ids.map((pid) => {
            const existsInList = commits.some((c) => c.id === pid);
            return (
              <Button
                key={pid}
                tone="quiet"
                size="sm"
                disabled={!existsInList}
                style={{ height: 24, padding: '0 7px', fontSize: 11.5 }}
                onClick={() => onSelectCommitById(pid)}
                title={`Ebeveyn commit'e git: ${pid}`}
              >
                <CornerUpLeft size={12} />
                Ebeveyn <span className="mono">{pid.slice(0, 7)}</span>
              </Button>
            );
          })}
        </div>
      </header>

      <div className="panel-scroll" style={{ padding: '8px 16px 20px' }}>
        <Tabs
          value={tab}
          onChange={setTab}
          label="Commit inceleme sekmeleri"
          items={[
            {
              value: 'diff',
              label: (
                <span style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}>
                  <FileDiff size={14} />
                  Değişiklikler ({diffFiles.length})
                </span>
              ),
              content: (
                <div style={{ display: 'grid', gap: 12 }}>
                  {diffToolbarControls}

                  {diffLoading ? (
                    <SkeletonText lines={8} />
                  ) : diffError ? (
                    <Empty title="Diff yüklenemedi">{diffError}</Empty>
                  ) : filteredDiffFiles.length === 0 ? (
                    <Empty title="Gösterilecek dosya değişikliği yok" />
                  ) : (
                    <div style={{ display: 'grid', gap: 10 }}>
                      {filteredDiffFiles.map((file, idx) => {
                        const key = file.new_path || file.old_path;
                        return (
                          <DiffFileCard
                            key={`${contentKey}:${key}`}
                            anchorId={`${anchorPrefix}-${idx}`}
                            file={file}
                            viewMode={diffViewMode}
                            collapsed={Boolean(collapsedFiles[key])}
                            onToggleCollapse={handleToggleCollapse}
                          />
                        );
                      })}
                    </div>
                  )}
                </div>
              ),
            },
            {
              value: 'files',
              label: (
                <span style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}>
                  <FolderTree size={14} />
                  Dosyalar
                </span>
              ),
              content: (
                <FileTreeView key={commit.id} commitId={commit.id} entries={treeEntries} loading={treeLoading} />
              ),
            },
            {
              value: 'message',
              label: (
                <span style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}>
                  <MessageSquareText size={14} />
                  Açıklama
                </span>
              ),
              content: (
                <div style={{ display: 'grid', gap: 14 }}>
                  {parsed.body ? (
                    <SafeMarkdown text={parsed.body} />
                  ) : (
                    <div style={{ fontSize: 13, color: 'var(--nc-dim)' }}>
                      Bu commit için ek gövde açıklaması girilmemiş.
                    </div>
                  )}

                  {parsed.coAuthors.length > 0 && (
                    <List
                      header={
                        <span style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}>
                          <Users size={13} />
                          Ortak Yazarlar (Co-Authors)
                        </span>
                      }
                    >
                      {parsed.coAuthors.map((ca) => (
                        <li key={ca.email}>
                          <Row
                            icon={<Avatar name={ca.name} size={24} />}
                            title={ca.name}
                            subtitle={ca.email}
                          />
                        </li>
                      ))}
                    </List>
                  )}

                  {parsed.trailers.length > 0 && (
                    <List
                      header={
                        <span style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}>
                          <Tag size={13} />
                          Etiketler (Trailers)
                        </span>
                      }
                    >
                      {parsed.trailers.map((tr, idx) => (
                        <li key={`${tr.key}-${idx}`}>
                          <Row title={tr.key} subtitle={tr.value} />
                        </li>
                      ))}
                    </List>
                  )}
                </div>
              ),
            },
          ]}
        />
      </div>
    </div>
  );
});
