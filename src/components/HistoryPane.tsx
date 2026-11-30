import { memo, useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import {
  AlertTriangle,
  ArrowUp,
  ArrowUpFromLine,
  ChevronDown,
  ChevronRight,
  Clock,
  GitBranch,
  GitCommitHorizontal,
  GitMerge,
  Pencil,
  Tag,
  UploadCloud,
  Users,
  X,
} from 'lucide-react';
import {
  Avatar,
  Button,
  Empty,
  IconButton,
  Pill,
  SkeletonText,
  toast,
} from '@noirlang/components';
import type { BranchInfo, CommitInfo, SyncStatus } from '../types';
import { api, isTauri } from '../api';
import { buildCommitGraph, type GraphNode } from '../lib/graph';
import { formatRelativeTime, humanizeBackendError, parseCommitMessage } from '../lib/format';
import { CommitGraphSvg } from './CommitGraphSvg';

const ROW_HEIGHT = 52;
const OVERSCAN = 6;
const EMPTY_REFS: BranchInfo[] = [];

const CommitRowItem = memo(function CommitRowItem({
  commit,
  index,
  selected,
  hasHead,
  node,
  refsList,
  onSelect,
  onStartAmend,
  onArrowMove,
  registerRowButton,
}: {
  commit: CommitInfo;
  index: number;
  selected: boolean;
  hasHead: boolean;
  node: GraphNode | undefined;
  refsList: BranchInfo[];
  onSelect: (c: CommitInfo) => void;
  onStartAmend: (c: CommitInfo) => void;
  onArrowMove: (nextIndex: number) => void;
  registerRowButton: (commitId: string, el: HTMLButtonElement | null) => void;
}) {
  const parsed = useMemo(() => parseCommitMessage(commit.message), [commit.message]);
  const isMerge = commit.parent_ids.length > 1;

  return (
    <div className="commit-row" data-selected={selected ? 'true' : 'false'}>
      <button
        ref={(el) => registerRowButton(commit.id, el)}
        type="button"
        role="option"
        aria-selected={selected}
        className="commit-row-trigger"
        onClick={() => onSelect(commit)}
        onKeyDown={(e) => {
          if (e.key === 'ArrowDown') {
            e.preventDefault();
            onArrowMove(index + 1);
          } else if (e.key === 'ArrowUp') {
            e.preventDefault();
            onArrowMove(index - 1);
          }
        }}
      >
        <CommitGraphSvg node={node} isHead={hasHead} />

        <div className="commit-row-content">
          <div className="commit-row-top">
            <span className="commit-subject trunc" title={parsed.subject}>
              {parsed.subject}
            </span>

            {refsList.slice(0, 2).map((ref) => (
              <Pill
                key={`${ref.is_tag ? 't' : ref.is_remote ? 'r' : 'l'}-${ref.name}`}
                tone={ref.is_head ? 'green' : ref.is_tag ? 'yellow' : ref.is_remote ? 'dim' : 'cyan'}
                className="commit-ref-pill"
              >
                {ref.is_tag ? <Tag size={10} /> : <GitBranch size={10} />}
                <span className="trunc" title={ref.name}>
                  {ref.name}
                </span>
              </Pill>
            ))}
            {refsList.length > 2 && <Pill tone="dim">+{refsList.length - 2}</Pill>}

            {commit.is_unpushed && (
              <Pill tone="orange">
                <UploadCloud size={10} />
                Yerel
              </Pill>
            )}
          </div>

          <div className="commit-row-meta">
            <span className="commit-sha">{commit.short_id}</span>
            {isMerge && (
              <span title="Birleştirme (Merge) commit'i" style={{ display: 'inline-grid', color: 'var(--nc-magenta)' }}>
                <GitMerge size={12} />
              </span>
            )}
            <span style={{ display: 'inline-flex', alignItems: 'center', gap: 5, minWidth: 0 }}>
              <Avatar name={commit.author_name} size={16} />
              <span className="trunc">{commit.author_name}</span>
            </span>
            {parsed.coAuthors.length > 0 && (
              <Pill tone="dim">
                <Users size={10} />+{parsed.coAuthors.length}
              </Pill>
            )}
            <span
              style={{
                marginLeft: 'auto',
                flexShrink: 0,
                display: 'inline-flex',
                alignItems: 'center',
                gap: 4,
              }}
            >
              <Clock size={11} />
              {formatRelativeTime(commit.timestamp)}
            </span>
          </div>
        </div>
      </button>

      {hasHead && (
        <IconButton
          className="commit-amend-btn"
          label="Son commit mesajını veya dosyalarını düzenle (Amend)"
          size="sm"
          tone="quiet"
          onClick={() => onStartAmend(commit)}
        >
          <Pencil size={13} />
        </IconButton>
      )}
    </div>
  );
});

export const HistoryPane = memo(function HistoryPane({
  currentBranch,
  branches,
  commits,
  loading,
  selectedCommitId,
  onSelectCommit,
  onStartAmend,
  syncStatus,
  onPush,
  pushBusy,
  conflictCount,
  onOpenConflicts,
  selectedBranchFilter,
  onClearBranchFilter,
  searchQuery,
  onClearSearch,
  onAfterCherryPickOrMerge,
  onOpenMergeDialog,
  onLoadMore,
  onFetch,
}: {
  currentBranch: string;
  branches: BranchInfo[];
  commits: CommitInfo[];
  loading: boolean;
  selectedCommitId: string | null;
  onSelectCommit: (c: CommitInfo) => void;
  onStartAmend: (c: CommitInfo) => void;
  syncStatus: SyncStatus | null;
  onPush: () => void;
  pushBusy: boolean;
  conflictCount: number;
  onOpenConflicts: () => void;
  selectedBranchFilter: string | null;
  onClearBranchFilter: () => void;
  searchQuery: string;
  onClearSearch: () => void;
  onAfterCherryPickOrMerge: () => void;
  onOpenMergeDialog: () => void;
  onLoadMore: () => void;
  onFetch: () => void;
}) {
  const localBranchNames = useMemo(
    () => branches.filter((b) => !b.is_remote && !b.is_tag).map((b) => b.name),
    [branches],
  );

  const [unmergedExpanded, setUnmergedExpanded] = useState(false);
  const [compareTarget, setCompareTarget] = useState('');
  const [unmergedCommits, setUnmergedCommits] = useState<CommitInfo[]>([]);
  const [cherryBusyId, setCherryBusyId] = useState<string | null>(null);

  const scrollContainerRef = useRef<HTMLDivElement | null>(null);
  const rowButtonRefs = useRef<Map<string, HTMLButtonElement>>(new Map());
  const pendingFocusIdRef = useRef<string | null>(null);
  const rafRef = useRef<number>(0);
  const rangeRef = useRef({ start: 0, end: Math.ceil(640 / ROW_HEIGHT) + OVERSCAN * 2 });
  const [windowRange, setWindowRange] = useState(rangeRef.current);
  const [showTopJump, setShowTopJump] = useState(false);
  const showTopJumpRef = useRef(false);
  const commitsLengthRef = useRef(commits.length);
  commitsLengthRef.current = commits.length;

  const registerRowButton = useCallback((commitId: string, el: HTMLButtonElement | null) => {
    if (el) {
      rowButtonRefs.current.set(commitId, el);
      if (pendingFocusIdRef.current === commitId) {
        pendingFocusIdRef.current = null;
        el.focus({ preventScroll: true });
      }
    } else {
      rowButtonRefs.current.delete(commitId);
    }
  }, []);

  const updateWindow = useCallback(() => {
    const el = scrollContainerRef.current;
    if (!el) return;
    const st = el.scrollTop;
    const height = el.clientHeight || 640;
    const start = Math.max(0, Math.floor(st / ROW_HEIGHT) - OVERSCAN);
    const end = Math.min(
      commitsLengthRef.current,
      Math.ceil((st + height) / ROW_HEIGHT) + OVERSCAN,
    );
    const prev = rangeRef.current;
    if (start !== prev.start || end !== prev.end) {
      const next = { start, end };
      rangeRef.current = next;
      setWindowRange(next);
    }
    if (commitsLengthRef.current > 0 && end >= commitsLengthRef.current) onLoadMore();
    const nextShowTopJump = st > ROW_HEIGHT * 6;
    if (nextShowTopJump !== showTopJumpRef.current) {
      showTopJumpRef.current = nextShowTopJump;
      setShowTopJump(nextShowTopJump);
    }
  }, [onLoadMore]);

  const scheduleWindowUpdate = useCallback(() => {
    if (rafRef.current) return;
    rafRef.current = window.requestAnimationFrame(() => {
      rafRef.current = 0;
      updateWindow();
    });
  }, [updateWindow]);

  useEffect(() => {
    const el = scrollContainerRef.current;
    if (!el) return;
    updateWindow();
    const ro = new ResizeObserver(scheduleWindowUpdate);
    ro.observe(el);
    return () => ro.disconnect();
  }, [scheduleWindowUpdate, updateWindow]);

  // Keep the virtual window in sync when the commit list shrinks/grows.
  // Not deferred to the next frame: the list would flash empty first.
  useLayoutEffect(() => {
    updateWindow();
  }, [commits.length, updateWindow]);

  useEffect(() => {
    const candidate =
      localBranchNames.includes(compareTarget) && compareTarget !== currentBranch
        ? compareTarget
        : (['main', 'master'].find((n) => n !== currentBranch && localBranchNames.includes(n)) ??
          localBranchNames.find((n) => n !== currentBranch) ??
          '');
    if (candidate !== compareTarget) {
      setCompareTarget(candidate);
    }
  }, [localBranchNames, currentBranch, compareTarget]);

  // Only the two branch tips matter; filtering or searching must not re-run this.
  const compareTips = useMemo(() => {
    const tip = (name: string) => branches.find((b) => !b.is_remote && !b.is_tag && b.name === name)?.commit_id;
    return `${tip(currentBranch) ?? ''}:${tip(compareTarget) ?? ''}`;
  }, [branches, currentBranch, compareTarget]);
  useEffect(() => {
    if (!isTauri() || !compareTarget || compareTarget === currentBranch) {
      setUnmergedCommits([]);
      return;
    }
    let cancelled = false;
    api
      .getUnmergedCommits(compareTarget, currentBranch)
      .then((list) => {
        if (!cancelled) setUnmergedCommits(list);
      })
      .catch(() => {
        if (!cancelled) setUnmergedCommits([]);
      });
    return () => {
      cancelled = true;
    };
  }, [compareTarget, currentBranch, compareTips]);

  const headId = useMemo(() => branches.find((b) => b.is_head)?.commit_id, [branches]);
  // Search results are not connected: lanes to parents outside the result would pile up.
  const searching = searchQuery.trim() !== '';
  const nodes = useMemo(() => {
    if (!searching) return buildCommitGraph(commits, headId);
    const shown = new Set(commits.map((c) => c.id));
    return buildCommitGraph(
      commits.map((c) => ({ ...c, parent_ids: c.parent_ids.filter((id) => shown.has(id)) })),
    );
  }, [commits, headId, searching]);

  const refsByCommit = useMemo(() => {
    const map = new Map<string, BranchInfo[]>();
    for (const b of branches) {
      if (!b.commit_id) continue;
      const list = map.get(b.commit_id) || [];
      list.push(b);
      map.set(b.commit_id, list);
    }
    return map;
  }, [branches]);

  const handleScroll = scheduleWindowUpdate;

  useEffect(() => {
    return () => {
      if (rafRef.current) window.cancelAnimationFrame(rafRef.current);
    };
  }, []);

  // J/K and parent links select without a click: bring the row into view.
  useEffect(() => {
    const el = scrollContainerRef.current;
    const idx = commits.findIndex((c) => c.id === selectedCommitId);
    if (!el || idx < 0) return;
    const top = idx * ROW_HEIGHT;
    if (top < el.scrollTop) el.scrollTop = top;
    else if (top + ROW_HEIGHT > el.scrollTop + el.clientHeight) {
      el.scrollTop = top + ROW_HEIGHT - el.clientHeight;
    }
    // Only when the selection changes; list refreshes must not move the scroll position.
  }, [selectedCommitId]);

  const handleArrowMove = useCallback(
    (nextIdx: number) => {
      if (nextIdx < 0 || nextIdx >= commits.length) return;
      const targetCommit = commits[nextIdx];
      onSelectCommit(targetCommit);
      const btn = rowButtonRefs.current.get(targetCommit.id);
      if (btn) {
        btn.focus({ preventScroll: true });
      } else {
        pendingFocusIdRef.current = targetCommit.id;
      }
    },
    [commits, onSelectCommit],
  );

  async function handleCherryPick(commitId: string) {
    if (!compareTarget) return;
    setCherryBusyId(commitId);
    try {
      const msg = await api.cherryPickCommit(commitId, compareTarget);
      toast({ title: 'Cherry-pick tamamlandı', body: msg, tone: 'success' });
      onAfterCherryPickOrMerge();
    } catch (err) {
      toast.error('Cherry-pick başarısız', humanizeBackendError(err));
    } finally {
      setCherryBusyId(null);
    }
  }

  const totalHeight = commits.length * ROW_HEIGHT;
  const startIdx = Math.max(
    0,
    Math.min(windowRange.start, Math.max(0, commits.length - 1)),
  );
  const endIdx = Math.max(startIdx, Math.min(commits.length, windowRange.end));
  const visibleCommits = commits.slice(startIdx, endIdx);

  return (
    <section className="panel-main" aria-label="Commit Geçmişi">
      <div className="history-banners">
        {conflictCount > 0 && (
          <div className="banner-strip" data-tone="danger">
            <span style={{ display: 'inline-flex', alignItems: 'center', gap: 8 }}>
              <AlertTriangle size={15} style={{ color: 'var(--nc-red)' }} />
              <strong>{conflictCount} dosyada birleştirme çakışması tespit edildi</strong>
            </span>
            <Button tone="danger" size="sm" onClick={onOpenConflicts}>
              Çakışmaları Çöz
            </Button>
          </div>
        )}

        {syncStatus && syncStatus.has_origin && syncStatus.unpushed_count > 0 && (
          <div className="banner-strip" data-tone="accent">
            <span style={{ display: 'inline-flex', alignItems: 'center', gap: 8 }}>
              <UploadCloud size={15} style={{ color: 'var(--nc-accent)', flexShrink: 0 }} />
              <span>
                <strong style={{ color: 'var(--nc-bright)' }}>
                  {syncStatus.unpushed_count} commit
                </strong>{' '}
                henüz uzak depoya gönderilmedi.
              </span>
            </span>
            <Button tone="primary" size="sm" busy={pushBusy} onClick={onPush}>
              <ArrowUpFromLine size={13} />
              Şimdi Pushla
            </Button>
          </div>
        )}

        {syncStatus && syncStatus.can_push && !syncStatus.tracking_known && (
          <div className="banner-strip">
            <span style={{ display: 'inline-flex', alignItems: 'center', gap: 8 }}>
              <UploadCloud size={15} style={{ flexShrink: 0 }} />
              <span>
                <strong>{syncStatus.remote}</strong> henüz hiç alınmadı; hangi commit&apos;lerin
                gönderildiği bilinmiyor.
              </span>
            </span>
            <Button tone="secondary" size="sm" onClick={onFetch}>
              Fetch
            </Button>
          </div>
        )}

        {unmergedCommits.length > 0 && compareTarget && (
          <div
            className="banner-strip"
            style={{ flexDirection: 'column', alignItems: 'stretch', gap: 8 }}
          >
            <div
              style={{
                display: 'flex',
                alignItems: 'center',
                justifyContent: 'space-between',
                gap: 8,
                flexWrap: 'wrap',
              }}
            >
              <button
                type="button"
                onClick={() => setUnmergedExpanded((v) => !v)}
                style={{
                  border: 0,
                  background: 'transparent',
                  color: 'var(--nc-bright)',
                  fontWeight: 600,
                  fontSize: 13,
                  display: 'inline-flex',
                  alignItems: 'center',
                  gap: 6,
                  padding: 0,
                  cursor: 'pointer',
                }}
              >
                {unmergedExpanded ? <ChevronDown size={14} /> : <ChevronRight size={14} />}
                <GitMerge size={14} style={{ color: 'var(--nc-cyan)' }} />
                <span>
                  {currentBranch} -&gt; {compareTarget} ({unmergedCommits.length} birleştirilmemiş commit)
                </span>
              </button>

              <div style={{ display: 'flex', alignItems: 'center', gap: 6 }}>
                <select
                  aria-label="Hedef dal seç"
                  className="nc-select nc-select-sm"
                  style={{ width: 'auto', minWidth: 110 }}
                  value={compareTarget}
                  onChange={(e) => setCompareTarget(e.target.value)}
                >
                  {localBranchNames
                    .filter((n) => n !== currentBranch)
                    .map((n) => (
                      <option key={n} value={n}>
                        {n}
                      </option>
                    ))}
                </select>
                <Button tone="secondary" size="sm" onClick={onOpenMergeDialog}>
                  <GitMerge size={13} />
                  Birleştir
                </Button>
              </div>
            </div>

            {unmergedExpanded && (
              <div
                style={{
                  display: 'grid',
                  gap: 4,
                  maxHeight: 190,
                  overflowY: 'auto',
                  paddingTop: 4,
                  borderTop: '1px solid var(--nc-line)',
                }}
              >
                {unmergedCommits.map((uc) => {
                  const parsed = parseCommitMessage(uc.message);
                  return (
                    <div
                      key={uc.id}
                      style={{
                        display: 'flex',
                        alignItems: 'center',
                        justifyContent: 'space-between',
                        gap: 8,
                        fontSize: 12.5,
                        padding: '3px 4px',
                      }}
                    >
                      <span className="mono" style={{ color: 'var(--nc-cyan)', flexShrink: 0 }}>
                        {uc.short_id}
                      </span>
                      <span className="trunc" style={{ flex: 1 }}>
                        {parsed.subject}
                      </span>
                      <Button
                        tone="quiet"
                        size="sm"
                        busy={cherryBusyId === uc.id}
                        onClick={() => handleCherryPick(uc.id)}
                      >
                        Cherry-pick
                      </Button>
                    </div>
                  );
                })}
              </div>
            )}
          </div>
        )}

        {(selectedBranchFilter || searchQuery.trim()) && (
          <div style={{ display: 'flex', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
            {selectedBranchFilter && (
              <Pill tone="cyan">
                <GitBranch size={11} />
                Dal: {selectedBranchFilter}
                <button
                  type="button"
                  aria-label="Dal filtresini kaldır"
                  onClick={onClearBranchFilter}
                  style={{
                    border: 0,
                    background: 'transparent',
                    color: 'inherit',
                    cursor: 'pointer',
                    padding: 0,
                    display: 'inline-grid',
                  }}
                >
                  <X size={12} />
                </button>
              </Pill>
            )}
            {searchQuery.trim() && (
              <Pill tone="accent">
                Arama: {searchQuery.trim()}
                <button
                  type="button"
                  aria-label="Aramayı kaldır"
                  onClick={onClearSearch}
                  style={{
                    border: 0,
                    background: 'transparent',
                    color: 'inherit',
                    cursor: 'pointer',
                    padding: 0,
                    display: 'inline-grid',
                  }}
                >
                  <X size={12} />
                </button>
              </Pill>
            )}
          </div>
        )}
      </div>

      <div
        ref={scrollContainerRef}
        onScroll={handleScroll}
        className="panel-scroll"
        style={{ position: 'relative' }}
        role="listbox"
        aria-label="Commit listesi"
      >
        {loading ? (
          <div style={{ padding: 20 }}>
            <SkeletonText lines={10} />
          </div>
        ) : commits.length === 0 ? (
          <div style={{ padding: 20 }}>
            <Empty
              icon={<GitCommitHorizontal size={24} />}
              title="Commit bulunamadı"
              action={
                searchQuery.trim() || selectedBranchFilter ? (
                  <Button
                    tone="secondary"
                    onClick={() => {
                      onClearSearch();
                      onClearBranchFilter();
                    }}
                  >
                    Filtreleri Sıfırla
                  </Button>
                ) : undefined
              }
            >
              Bu filtreleme veya dal görünümü için gösterilecek commit yok.
            </Empty>
          </div>
        ) : (
          <div style={{ height: totalHeight, position: 'relative' }}>
            <div style={{ transform: `translateY(${startIdx * ROW_HEIGHT}px)` }}>
              {visibleCommits.map((commit, offset) => {
                const refsList = refsByCommit.get(commit.id) ?? EMPTY_REFS;
                const hasHead = refsList.some((r) => r.is_head);
                return (
                  <CommitRowItem
                    key={commit.id}
                    commit={commit}
                    index={startIdx + offset}
                    selected={selectedCommitId === commit.id}
                    hasHead={hasHead}
                    node={nodes.get(commit.id)}
                    refsList={refsList}
                    onSelect={onSelectCommit}
                    onStartAmend={onStartAmend}
                    onArrowMove={handleArrowMove}
                    registerRowButton={registerRowButton}
                  />
                );
              })}
            </div>
          </div>
        )}

        {showTopJump && commits.length > 0 && (
          <button
            type="button"
            className="history-top-jump nc-glass-strong"
            onClick={() => {
              scrollContainerRef.current?.scrollTo({ top: 0, behavior: 'smooth' });
            }}
          >
            <ArrowUp size={13} />
            Yukarı (HEAD)
          </button>
        )}
      </div>
    </section>
  );
});
