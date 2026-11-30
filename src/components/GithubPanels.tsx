import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import {
  CheckCircle2,
  CircleDot,
  Clock,
  ExternalLink,
  FileDiff,
  GitBranch,
  GitCommitHorizontal,
  GitMerge,
  GitPullRequest,
  MessageSquare,
  MessageSquareText,
  Plus,
  RefreshCw,
  Tag,
  Terminal,
  XCircle,
  Zap,
} from 'lucide-react';
import {
  Button,
  Card,
  Dialog,
  Empty,
  Pill,
  Segmented,
  SkeletonText,
  Tabs,
  toast,
} from '@noirlang/components';
import type {
  GhAuthStatus,
  GithubAction,
  GithubIssue,
  GithubPr,
  GithubPrCommit,
  MergeMethod,
} from '../types';
import { api, isTauri, openExternalUrl } from '../api';
import { parseUnifiedDiff } from '../lib/diffEngine';
import { formatIsoRelativeTime, humanizeBackendError } from '../lib/format';
import { DiffFileCard } from './DiffBlock';
import { SafeMarkdown } from './SafeMarkdown';

export function GithubPanels({
  mode,
  repoOwner,
  repoName,
  onOpenCreatePr,
  refreshTrigger,
  mergeMethod,
  onChangeMergeMethod,
}: {
  mode: 'issues' | 'prs' | 'actions';
  repoOwner: string;
  repoName: string;
  onOpenCreatePr: () => void;
  refreshTrigger: number;
  mergeMethod: MergeMethod;
  onChangeMergeMethod: (method: MergeMethod) => void;
}) {
  const [auth, setAuth] = useState<GhAuthStatus | null>(null);
  const [loading, setLoading] = useState(true);

  const [issueFilter, setIssueFilter] = useState<'open' | 'closed' | 'all'>('open');
  const [issues, setIssues] = useState<GithubIssue[]>([]);
  const [selectedIssue, setSelectedIssue] = useState<GithubIssue | null>(null);

  const [prFilter, setPrFilter] = useState<'open' | 'closed' | 'merged' | 'all'>('open');
  const [prs, setPrs] = useState<GithubPr[]>([]);
  const [selectedPr, setSelectedPr] = useState<GithubPr | null>(null);
  const [prDiffText, setPrDiffText] = useState('');
  const [prCollapsed, setPrCollapsed] = useState<Record<string, boolean>>({});
  const [prCommits, setPrCommits] = useState<GithubPrCommit[]>([]);
  const [prDetailLoading, setPrDetailLoading] = useState(false);
  const [mergeBusy, setMergeBusy] = useState(false);

  const [actions, setActions] = useState<GithubAction[]>([]);
  const [selectedAction, setSelectedAction] = useState<GithubAction | null>(null);
  const [actionLog, setActionLog] = useState('');
  const [logLoading, setLogLoading] = useState(false);

  // Switching tabs, PRs or runs quickly must not show the answer of an older request.
  const listRequestRef = useRef(0);
  const prRequestRef = useRef(0);
  const logRequestRef = useRef(0);

  const loadData = useCallback(async () => {
    const request = (listRequestRef.current += 1);
    const stale = () => request !== listRequestRef.current;
    setLoading(true);
    try {
      if (!isTauri()) {
        const demo = await import('../lib/demoData');
        setAuth({ authenticated: true, user: 'melih', tokenScopes: ['repo'] });
        if (mode === 'issues') setIssues(demo.DEMO_ISSUES);
        else if (mode === 'prs') setPrs(demo.DEMO_PRS);
        else setActions(demo.DEMO_ACTIONS);
        setLoading(false);
        return;
      }

      const authStatus = await api.checkGhAuth();
      if (stale()) return;
      setAuth(authStatus);
      if (!authStatus.authenticated) {
        setLoading(false);
        return;
      }

      if (mode === 'issues') {
        const res = await api.getGithubIssues(issueFilter, 50);
        if (!stale()) setIssues(res);
      } else if (mode === 'prs') {
        const res = await api.getGithubPrs(prFilter, 50);
        if (!stale()) setPrs(res);
      } else {
        const res = await api.getGithubActions(35, null);
        if (!stale()) setActions(res);
      }
    } catch (err) {
      if (!stale()) toast.error('GitHub verileri alınamadı', humanizeBackendError(err));
    } finally {
      if (!stale()) setLoading(false);
    }
  }, [mode, issueFilter, prFilter]);

  useEffect(() => {
    void loadData();
  }, [loadData, refreshTrigger]);

  async function openPrModal(pr: GithubPr) {
    const request = (prRequestRef.current += 1);
    const stale = () => request !== prRequestRef.current;
    setSelectedPr(pr);
    setPrCollapsed({});
    setPrDetailLoading(true);
    setPrDiffText('');
    setPrCommits([]);
    try {
      if (!isTauri()) {
        const demo = await import('../lib/demoData');
        setPrDiffText(
          `diff --git a/src/App.tsx b/src/App.tsx\n--- a/src/App.tsx\n+++ b/src/App.tsx\n@@ -1,3 +1,4 @@\n import { useState } from 'react';\n+import { NoirProvider } from '@noirlang/components';\n`,
        );
        setPrCommits(demo.DEMO_PR_COMMITS);
        return;
      }
      const [diff, commits] = await Promise.all([
        api.getPrDiff(pr.number),
        api.getPrCommits(pr.number),
      ]);
      if (stale()) return;
      setPrDiffText(diff);
      setPrCommits(commits);
    } catch (err) {
      if (!stale()) toast.error(`PR #${pr.number} yüklenemedi`, humanizeBackendError(err));
    } finally {
      if (!stale()) setPrDetailLoading(false);
    }
  }

  async function handleMergePr() {
    if (!selectedPr) return;
    setMergeBusy(true);
    try {
      const res = await api.mergeGithubPr(selectedPr.number, mergeMethod);
      toast({ title: `PR #${selectedPr.number} birleştirildi`, body: res, tone: 'success' });
      setSelectedPr(null);
      void loadData();
    } catch (err) {
      toast.error('PR birleştirilemedi', humanizeBackendError(err));
    } finally {
      setMergeBusy(false);
    }
  }

  async function openActionLog(run: GithubAction) {
    const request = (logRequestRef.current += 1);
    const stale = () => request !== logRequestRef.current;
    setSelectedAction(run);
    setLogLoading(true);
    setActionLog('');
    try {
      if (!isTauri()) {
        setActionLog(
          `[2026-11-28] > npm run build:web\n✓ tsc --noEmit passed\n✓ vite build finished in 240ms\n[2026-11-28] > cargo test --locked\n✓ test result: ok. 9 passed; 0 failed`,
        );
        return;
      }
      const text = await api.getActionLog(run.id);
      if (!stale()) setActionLog(text || '(Günlük çıktısı boş)');
    } catch (err) {
      if (!stale()) setActionLog(`Günlük alınamadı: ${humanizeBackendError(err)}`);
    } finally {
      if (!stale()) setLogLoading(false);
    }
  }

  // Hooks must run before the early return below.
  const prParsedFiles = useMemo(
    () => (prDiffText ? parseUnifiedDiff(prDiffText) : []),
    [prDiffText],
  );

  if (auth && !auth.authenticated) {
    return (
      <section className="panel-main github-workspace-span" style={{ padding: 28 }}>
        <Empty
          icon={<CircleDot size={24} />}
          title="GitHub CLI (gh) oturumu gerekli"
          action={
            <Button tone="secondary" onClick={() => void loadData()}>
              Tekrar Dene
            </Button>
          }
        >
          Sorunlar, Pull Request ve GitHub İşlemleri için terminalde{' '}
          <code>gh auth login</code> komutunu çalıştırın.
        </Empty>
      </section>
    );
  }

  return (
    <section
      className="panel-main github-workspace-span"
      style={{ minHeight: 0, display: 'flex', flexDirection: 'column' }}
    >
      <div
        style={{
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'space-between',
          gap: 12,
          padding: '12px 16px',
          borderBottom: '1px solid var(--nc-line)',
          flexWrap: 'wrap',
        }}
      >
        <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
          <strong style={{ fontSize: 15, color: 'var(--nc-bright)' }}>
            {repoOwner}/{repoName}
          </strong>
          {mode === 'issues' && (
            <Segmented
              size="sm"
              label="Sorun durumu"
              value={issueFilter}
              onChange={setIssueFilter}
              options={[
                { value: 'open', label: 'Açık' },
                { value: 'closed', label: 'Kapalı' },
                { value: 'all', label: 'Tümü' },
              ]}
            />
          )}
          {mode === 'prs' && (
            <Segmented
              size="sm"
              label="PR durumu"
              value={prFilter}
              onChange={setPrFilter}
              options={[
                { value: 'open', label: 'Açık' },
                { value: 'closed', label: 'Kapalı' },
                { value: 'merged', label: 'Birleşmiş' },
                { value: 'all', label: 'Tümü' },
              ]}
            />
          )}
        </div>

        <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
          {mode === 'prs' && (
            <Button tone="primary" size="sm" onClick={onOpenCreatePr}>
              <Plus size={14} />
              Yeni PR Oluştur
            </Button>
          )}
          <Button tone="secondary" size="sm" busy={loading} onClick={() => void loadData()}>
            <RefreshCw size={14} />
            Yenile
          </Button>
        </div>
      </div>

      <div className="panel-scroll">
        {loading ? (
          <div style={{ padding: 20 }}>
            <SkeletonText lines={10} />
          </div>
        ) : mode === 'issues' ? (
          issues.length === 0 ? (
            <div style={{ padding: 24 }}>
              <Empty icon={<CircleDot size={24} />} title="Sorun bulunamadı" />
            </div>
          ) : (
            <div className="github-list-pad">
              {issues.map((issue) => (
                <Card
                  key={issue.number}
                  interactive
                  onClick={() => setSelectedIssue(issue)}
                  title={`#${issue.number} ${issue.title}`}
                  description={
                    <span style={{ display: 'inline-flex', alignItems: 'center', gap: 10, flexWrap: 'wrap' }}>
                      <span>{issue.author}</span>
                      <span style={{ display: 'inline-flex', alignItems: 'center', gap: 4 }}>
                        <Clock size={11} /> {formatIsoRelativeTime(issue.updatedAt)}
                      </span>
                      <span style={{ display: 'inline-flex', alignItems: 'center', gap: 4 }}>
                        <MessageSquare size={11} /> {issue.comments} yorum
                      </span>
                    </span>
                  }
                  actions={
                    <Pill tone={issue.state.toLowerCase() === 'open' ? 'green' : 'magenta'}>
                      <CircleDot size={11} />
                      {issue.state}
                    </Pill>
                  }
                >
                  {issue.labels.length > 0 && (
                    <div style={{ display: 'flex', flexWrap: 'wrap', gap: 6 }}>
                      {issue.labels.map((lbl) => (
                        <Pill key={lbl} tone="cyan">
                          <Tag size={10} />
                          {lbl}
                        </Pill>
                      ))}
                    </div>
                  )}
                </Card>
              ))}
            </div>
          )
        ) : mode === 'prs' ? (
          prs.length === 0 ? (
            <div style={{ padding: 24 }}>
              <Empty
                icon={<GitPullRequest size={24} />}
                title="Pull Request bulunamadı"
                action={
                  <Button tone="primary" onClick={onOpenCreatePr}>
                    Yeni PR Oluştur
                  </Button>
                }
              />
            </div>
          ) : (
            <div className="github-list-pad">
              {prs.map((pr) => (
                <Card
                  key={pr.number}
                  interactive
                  onClick={() => void openPrModal(pr)}
                  title={`#${pr.number} ${pr.title}`}
                  description={
                    <span style={{ display: 'inline-flex', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
                      <span style={{ display: 'inline-flex', alignItems: 'center', gap: 4 }}>
                        <GitPullRequest size={11} /> {pr.headRef} -&gt; {pr.baseRef}
                      </span>
                      <span>{pr.author}</span>
                      <span style={{ display: 'inline-flex', alignItems: 'center', gap: 4 }}>
                        <Clock size={11} /> {formatIsoRelativeTime(pr.updatedAt)}
                      </span>
                    </span>
                  }
                  actions={
                    <div style={{ display: 'flex', gap: 6 }}>
                      {pr.isDraft && <Pill tone="dim">Taslak</Pill>}
                      <Pill
                        tone={
                          pr.state.toLowerCase() === 'merged'
                            ? 'magenta'
                            : pr.state.toLowerCase() === 'open'
                              ? 'green'
                              : 'red'
                        }
                      >
                        {pr.state}
                      </Pill>
                    </div>
                  }
                />
              ))}
            </div>
          )
        ) : actions.length === 0 ? (
          <div style={{ padding: 24 }}>
            <Empty icon={<Zap size={24} />} title="İşlem geçmişi bulunamadı" />
          </div>
        ) : (
          <div className="github-list-pad">
            {actions.map((run) => {
              const conc = (run.conclusion || run.status || '').toLowerCase();
              const tone =
                conc === 'success'
                  ? 'green'
                  : conc === 'failure' || conc === 'timed_out'
                    ? 'red'
                    : conc === 'cancelled'
                      ? 'dim'
                      : 'yellow';
              return (
                <Card
                  key={run.id}
                  interactive
                  onClick={() => void openActionLog(run)}
                  title={run.headCommitMessage || run.workflowName || run.name}
                  description={
                    <span style={{ display: 'inline-flex', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
                      <span style={{ display: 'inline-flex', alignItems: 'center', gap: 4 }}>
                        <Zap size={11} style={{ color: 'var(--nc-yellow)' }} /> {run.workflowName}
                      </span>
                      <span style={{ display: 'inline-flex', alignItems: 'center', gap: 4 }}>
                        <GitBranch size={11} /> {run.branch}
                      </span>
                      <span>{run.event}</span>
                      <span style={{ display: 'inline-flex', alignItems: 'center', gap: 4 }}>
                        <Clock size={11} /> {formatIsoRelativeTime(run.createdAt)}
                      </span>
                    </span>
                  }
                  actions={
                    <Pill tone={tone}>
                      {conc === 'success' ? (
                        <CheckCircle2 size={12} />
                      ) : conc === 'failure' ? (
                        <XCircle size={12} />
                      ) : (
                        <Terminal size={12} />
                      )}
                      {run.conclusion || run.status}
                    </Pill>
                  }
                />
              );
            })}
          </div>
        )}
      </div>

      {/* Issue Detail Dialog */}
      <Dialog
        open={Boolean(selectedIssue)}
        onClose={() => setSelectedIssue(null)}
        title={selectedIssue ? `#${selectedIssue.number} ${selectedIssue.title}` : ''}
        description={
          selectedIssue
            ? `${selectedIssue.author} · ${formatIsoRelativeTime(selectedIssue.createdAt)}`
            : undefined
        }
        size="lg"
        closeLabel="Kapat"
        footer={
          selectedIssue && (
            <Button
              tone="secondary"
              onClick={() => void openExternalUrl(selectedIssue.url)}
            >
              <ExternalLink size={14} />
              GitHub&apos;da Aç
            </Button>
          )
        }
      >
        {selectedIssue?.body ? (
          <SafeMarkdown text={selectedIssue.body} />
        ) : (
          <span style={{ color: 'var(--nc-dim)' }}>Açıklama girilmemiş.</span>
        )}
      </Dialog>

      {/* PR Detail Dialog */}
      <Dialog
        open={Boolean(selectedPr)}
        onClose={() => setSelectedPr(null)}
        title={selectedPr ? `PR #${selectedPr.number} · ${selectedPr.title}` : ''}
        description={
          selectedPr
            ? `${selectedPr.headRef} -> ${selectedPr.baseRef} · ${selectedPr.author}`
            : undefined
        }
        size="lg"
        closeLabel="Kapat"
        footer={
          selectedPr && (
            <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', width: '100%', gap: 10, flexWrap: 'wrap' }}>
              <Button
                tone="quiet"
                onClick={() => void openExternalUrl(selectedPr.url)}
              >
                <ExternalLink size={14} />
                GitHub&apos;da Aç
              </Button>
              {selectedPr.state.toLowerCase() === 'open' && !selectedPr.isDraft && (
                <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                  <Segmented
                    size="sm"
                    label="PR birleştirme yöntemi"
                    value={mergeMethod}
                    onChange={onChangeMergeMethod}
                    options={[
                      { value: 'squash', label: 'Squash' },
                      { value: 'merge', label: 'Merge' },
                      { value: 'rebase', label: 'Rebase' },
                    ]}
                  />
                  <Button tone="primary" busy={mergeBusy} onClick={handleMergePr}>
                    <GitMerge size={14} />
                    PR Birleştir
                  </Button>
                </div>
              )}
            </div>
          )
        }
      >
        {prDetailLoading ? (
          <SkeletonText lines={8} />
        ) : (
          <Tabs
            label="PR detay sekmeleri"
            items={[
              {
                value: 'overview',
                label: (
                  <span style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}>
                    <MessageSquareText size={14} />
                    Özet
                  </span>
                ),
                content: selectedPr?.body ? (
                  <SafeMarkdown text={selectedPr.body} />
                ) : (
                  <span style={{ color: 'var(--nc-dim)' }}>Açıklama yok.</span>
                ),
              },
              {
                value: 'changes',
                label: (
                  <span style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}>
                    <FileDiff size={14} />
                    Değişiklikler ({prParsedFiles.length})
                  </span>
                ),
                content: (
                  <div style={{ display: 'grid', gap: 10, maxHeight: '55dvh', overflowY: 'auto' }}>
                    {prParsedFiles.length === 0 ? (
                      <Empty title="Diff bulunamadı" />
                    ) : (
                      prParsedFiles.map((file) => {
                        const key = file.new_path || file.old_path;
                        return (
                          <DiffFileCard
                            key={key}
                            file={file}
                            viewMode="unified"
                            collapsed={Boolean(prCollapsed[key])}
                            onToggleCollapse={(fileKey) =>
                              setPrCollapsed((prev) => ({ ...prev, [fileKey]: !prev[fileKey] }))
                            }
                          />
                        );
                      })
                    )}
                  </div>
                ),
              },
              {
                value: 'commits',
                label: (
                  <span style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}>
                    <GitCommitHorizontal size={14} />
                    Commitler ({prCommits.length})
                  </span>
                ),
                content: (
                  <div style={{ display: 'grid', gap: 6 }}>
                    {prCommits.map((c) => (
                      <div
                        key={c.oid}
                        style={{
                          padding: '8px 10px',
                          borderRadius: 'var(--nc-r-sm)',
                          background: 'var(--nc-sunk)',
                          border: '1px solid var(--nc-line)',
                        }}
                      >
                        <div style={{ fontWeight: 600, color: 'var(--nc-bright)' }}>
                          {c.messageHeadline}
                        </div>
                        <div className="mono" style={{ fontSize: 11.5, color: 'var(--nc-dim)' }}>
                          {c.oid.slice(0, 7)} · {c.authorName}
                        </div>
                      </div>
                    ))}
                  </div>
                ),
              },
            ]}
          />
        )}
      </Dialog>

      {/* Action Log Dialog */}
      <Dialog
        open={Boolean(selectedAction)}
        onClose={() => setSelectedAction(null)}
        title={selectedAction ? selectedAction.workflowName || selectedAction.name : ''}
        description={
          selectedAction ? `${selectedAction.branch} · ${selectedAction.headSha.slice(0, 7)}` : undefined
        }
        size="lg"
        closeLabel="Kapat"
        footer={
          selectedAction && (
            <Button
              tone="secondary"
              onClick={() => void openExternalUrl(selectedAction.url)}
            >
              <ExternalLink size={14} />
              GitHub&apos;da Aç
            </Button>
          )
        }
      >
        {logLoading ? (
          <SkeletonText lines={10} />
        ) : (
          <pre
            className="mono"
            style={{
              margin: 0,
              padding: 12,
              borderRadius: 'var(--nc-r-md)',
              background: 'var(--nc-sunk)',
              border: '1px solid var(--nc-line)',
              color: 'var(--nc-bright)',
              fontSize: 11.5,
              maxHeight: '55dvh',
              overflow: 'auto',
              whiteSpace: 'pre-wrap',
            }}
          >
            {actionLog}
          </pre>
        )}
      </Dialog>
    </section>
  );
}
