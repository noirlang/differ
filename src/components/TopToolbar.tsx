import { memo, useMemo, useRef, useState } from 'react';
import {
  ArrowUpFromLine,
  ChevronDown,
  CircleDot,
  Command as CommandIcon,
  FolderOpen,
  GitBranch,
  GitMerge,
  GitPullRequest,
  Globe,
  History,
  Keyboard,
  Monitor,
  Moon,
  PanelLeft,
  PanelRight,
  Pencil,
  Plus,
  RefreshCw,
  Search,
  Server,
  Settings,
  Sun,
  Tag,
  Trash2,
  X,
  Zap,
} from 'lucide-react';
import {
  Button,
  Glass,
  IconButton,
  Input,
  Kbd,
  Pill,
  Popover,
  Segmented,
  Tooltip,
  useTheme,
} from '@noirlang/components';
import type {
  AppView,
  BranchInfo,
  GitRemoteInfo,
  RepoInfo,
  SyncStatus,
} from '../types';

export const TopToolbar = memo(function TopToolbar({
  repo,
  activeView,
  onChangeView,
  branches,
  selectedBranchFilter,
  onSelectBranchFilter,
  onCheckoutBranch,
  onOpenNewBranch,
  onOpenRenameBranch,
  onDeleteBranch,
  onOpenMergeDialog,
  remotes,
  selectedRemote,
  activeRemote,
  onSelectRemote,
  onFetchRemote,
  onAddRemote,
  syncStatus,
  pushBusy,
  fetchBusy,
  onPush,
  searchInputRef,
  searchQuery,
  onSearchChange,
  onPickRepo,
  onOpenWelcome,
  onOpenCommandPalette,
  onOpenShortcuts,
  onOpenSettings,
  detailOpen,
  onToggleDetail,
  onOpenMobileSidebar,
}: {
  repo: RepoInfo | null;
  activeView: AppView;
  onChangeView: (v: AppView) => void;
  branches: BranchInfo[];
  selectedBranchFilter: string | null;
  onSelectBranchFilter: (branch: string | null) => void;
  onCheckoutBranch: (name: string, isRemote: boolean) => void;
  onOpenNewBranch: () => void;
  onOpenRenameBranch: (name: string) => void;
  onDeleteBranch: (name: string) => void;
  onOpenMergeDialog: () => void;
  remotes: GitRemoteInfo[];
  /** Explicit choice; null means automatic. */
  selectedRemote: string | null;
  activeRemote: string | null;
  onSelectRemote: (name: string | null) => void;
  onFetchRemote: (name: string) => void;
  onAddRemote: (name: string, url: string) => Promise<boolean>;
  syncStatus: SyncStatus | null;
  pushBusy: boolean;
  fetchBusy: boolean;
  onPush: () => void;
  searchInputRef: React.RefObject<HTMLInputElement | null>;
  searchQuery: string;
  onSearchChange: (q: string) => void;
  onPickRepo: () => void;
  onOpenWelcome: () => void;
  onOpenCommandPalette: () => void;
  onOpenShortcuts: () => void;
  onOpenSettings: () => void;
  detailOpen: boolean;
  onToggleDetail: () => void;
  onOpenMobileSidebar: () => void;
}) {
  const { theme, setTheme } = useTheme();
  const [branchMenuOpen, setBranchMenuOpen] = useState(false);
  const [branchFilterText, setBranchFilterText] = useState('');
  const [remoteMenuOpen, setRemoteMenuOpen] = useState(false);
  const [newRemoteName, setNewRemoteName] = useState('origin');
  const [newRemoteUrl, setNewRemoteUrl] = useState('');

  const branchAnchorRef = useRef<HTMLButtonElement | null>(null);
  const remoteAnchorRef = useRef<HTMLButtonElement | null>(null);

  const cycleTheme = () => {
    if (theme === 'dark') setTheme('light');
    else if (theme === 'light') setTheme('system');
    else setTheme('dark');
  };

  const themeLabel =
    theme === 'dark'
      ? 'Tema: Koyu (Geçmek için tıkla)'
      : theme === 'light'
        ? 'Tema: Açık (Sistem için tıkla)'
        : 'Tema: Sistem (Koyu için tıkla)';

  const themeIcon =
    theme === 'dark' ? <Moon size={16} /> : theme === 'light' ? <Sun size={16} /> : <Monitor size={16} />;

  const { localBranches, remoteBranches, tags } = useMemo(() => {
    const local: BranchInfo[] = [];
    const remote: BranchInfo[] = [];
    const tagList: BranchInfo[] = [];
    for (const b of branches) {
      if (b.is_tag) tagList.push(b);
      else if (b.is_remote) remote.push(b);
      else local.push(b);
    }
    return { localBranches: local, remoteBranches: remote, tags: tagList };
  }, [branches]);

  const filterNeedle = branchFilterText.trim().toLowerCase();
  const matchBranch = (b: BranchInfo) => !filterNeedle || b.name.toLowerCase().includes(filterNeedle);

  const isGithubRepo = Boolean(repo?.github_owner && repo?.github_repo);
  const unpushedCount = syncStatus?.unpushed_count ?? 0;

  return (
    <div className="app-chrome-bar">
      <Glass as="header" refract={false} className="nc-toolbar app-toolbar">
        <div className="nc-toolbar-side" style={{ minWidth: 0 }}>
          {repo && (
            <IconButton
              className="mobile-rail-trigger"
              label="Çalışma alanını aç"
              size="sm"
              tone="secondary"
              onClick={onOpenMobileSidebar}
            >
              <PanelLeft size={16} />
            </IconButton>
          )}

          <button
            type="button"
            className="toolbar-brand-btn"
            onClick={repo ? onOpenWelcome : onPickRepo}
            title={repo ? 'Son depolar ekranına dön' : 'Git deposu aç'}
          >
            <img src="/differ-white.svg" alt="" className="differ-logo-img" />
            <div className="toolbar-repo-meta">
              <span className="toolbar-repo-name trunc">{repo ? repo.name : 'Differ'}</span>
              <span className="toolbar-repo-sub trunc">
                {repo
                  ? isGithubRepo
                    ? `${repo.github_owner}/${repo.github_repo}`
                    : repo.current_branch
                  : 'Git ve Diff Stüdyosu'}
              </span>
            </div>
          </button>

          {repo && (
            <Tooltip content="Farklı Git deposu aç">
              <IconButton label="Depo Aç" size="sm" tone="quiet" onClick={onPickRepo}>
                <FolderOpen size={15} />
              </IconButton>
            </Tooltip>
          )}

          {repo && isGithubRepo && (
            <Segmented
              size="sm"
              label="Görünüm"
              value={activeView}
              onChange={onChangeView}
              options={[
                {
                  value: 'history',
                  label: (
                    <>
                      <History size={13} />
                      Geçmiş
                    </>
                  ),
                },
                {
                  value: 'issues',
                  label: (
                    <>
                      <CircleDot size={13} />
                      Sorunlar
                    </>
                  ),
                },
                {
                  value: 'prs',
                  label: (
                    <>
                      <GitPullRequest size={13} />
                      PR
                    </>
                  ),
                },
                {
                  value: 'actions',
                  label: (
                    <>
                      <Zap size={13} />
                      İşlemler
                    </>
                  ),
                },
              ]}
            />
          )}
        </div>

        <div className="nc-toolbar-side nc-toolbar-trailing toolbar-trailing-inner">
          {repo && activeView === 'history' && (
            <div className="toolbar-search-wrap">
              <span className="toolbar-search-icon">
                <Search size={14} />
              </span>
              <Input
                ref={searchInputRef}
                className="toolbar-search-input"
                value={searchQuery}
                onChange={(e) => onSearchChange(e.target.value)}
                placeholder="Ara (author:, path:)"
                aria-label="Commit geçmişinde ara"
              />
              {searchQuery ? (
                <button
                  type="button"
                  aria-label="Aramayı temizle"
                  onClick={() => onSearchChange('')}
                  style={{
                    position: 'absolute',
                    right: 8,
                    border: 0,
                    background: 'transparent',
                    color: 'var(--nc-dim)',
                    cursor: 'pointer',
                    display: 'inline-grid',
                    placeItems: 'center',
                    padding: 2,
                  }}
                >
                  <X size={14} />
                </button>
              ) : (
                <span className="toolbar-search-kbd">
                  <Kbd>Ctrl</Kbd>
                  <Kbd>F</Kbd>
                </span>
              )}
            </div>
          )}

          {repo && (
            <>
              <Button
                ref={branchAnchorRef}
                tone="secondary"
                size="sm"
                onClick={() => setBranchMenuOpen((v) => !v)}
                title="Dallar ve etiketler"
              >
                <GitBranch size={14} />
                <span className="trunc" style={{ maxWidth: 118 }}>
                  {selectedBranchFilter ?? repo.current_branch}
                </span>
                <ChevronDown size={13} />
              </Button>

              <Popover
                open={branchMenuOpen}
                onClose={() => setBranchMenuOpen(false)}
                anchor={branchAnchorRef}
                align="end"
              >
                <div className="popover-panel" style={{ width: 330 }}>
                  <div style={{ display: 'flex', gap: 6 }}>
                    <Input
                      value={branchFilterText}
                      onChange={(e) => setBranchFilterText(e.target.value)}
                      placeholder="Dal veya etiket filtrele..."
                      aria-label="Dal filtrele"
                      style={{ height: 32, fontSize: 12.5 }}
                    />
                    <Tooltip content="Yeni Dal">
                      <IconButton
                        label="Yeni Dal"
                        size="sm"
                        tone="secondary"
                        onClick={() => {
                          setBranchMenuOpen(false);
                          onOpenNewBranch();
                        }}
                      >
                        <Plus size={14} />
                      </IconButton>
                    </Tooltip>
                    <Tooltip content="Dalları Birleştir">
                      <IconButton
                        label="Dalları Birleştir"
                        size="sm"
                        tone="secondary"
                        onClick={() => {
                          setBranchMenuOpen(false);
                          onOpenMergeDialog();
                        }}
                      >
                        <GitMerge size={14} />
                      </IconButton>
                    </Tooltip>
                  </div>

                  <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 6 }}>
                    <span style={{ fontSize: 11.5, color: 'var(--nc-dim)' }}>
                      Aktif HEAD: <strong style={{ color: 'var(--nc-bright)' }}>{repo.current_branch}</strong>
                    </span>
                    {selectedBranchFilter && (
                      <Button
                        tone="quiet"
                        size="sm"
                        onClick={() => {
                          onSelectBranchFilter(null);
                          setBranchMenuOpen(false);
                        }}
                      >
                        Tüm Dallar
                      </Button>
                    )}
                  </div>

                  <div style={{ maxHeight: 290, overflowY: 'auto', display: 'grid', gap: 8 }}>
                    <div>
                      <div className="nc-palette-group">Yerel Dallar ({localBranches.length})</div>
                      {localBranches.filter(matchBranch).map((b) => (
                        <div
                          key={`local-${b.name}`}
                          style={{ display: 'flex', alignItems: 'center', gap: 4, padding: '2px 0' }}
                        >
                          <button
                            type="button"
                            className="nc-menu-item"
                            style={{ flex: 1, height: 32, borderRadius: 8, fontSize: 13 }}
                            onClick={() => {
                              if (b.is_head) onSelectBranchFilter(null);
                              else onCheckoutBranch(b.name, false);
                              setBranchMenuOpen(false);
                            }}
                          >
                            <GitBranch size={13} style={{ color: b.is_head ? 'var(--nc-accent)' : 'var(--nc-dim)', flexShrink: 0 }} />
                            <span className="trunc">{b.name}</span>
                            {b.is_head && <Pill tone="green">HEAD</Pill>}
                          </button>
                          <IconButton
                            label={`${b.name} geçmişini filtrele`}
                            size="sm"
                            tone="quiet"
                            onClick={() => {
                              onSelectBranchFilter(b.name);
                              setBranchMenuOpen(false);
                            }}
                          >
                            <Search size={12} />
                          </IconButton>
                          {!b.is_head && (
                            <>
                              <IconButton
                                label={`${b.name} yeniden adlandır`}
                                size="sm"
                                tone="quiet"
                                onClick={() => {
                                  setBranchMenuOpen(false);
                                  onOpenRenameBranch(b.name);
                                }}
                              >
                                <Pencil size={12} />
                              </IconButton>
                              <IconButton
                                label={`${b.name} dalını sil`}
                                size="sm"
                                tone="quiet"
                                onClick={() => {
                                  setBranchMenuOpen(false);
                                  onDeleteBranch(b.name);
                                }}
                              >
                                <Trash2 size={12} />
                              </IconButton>
                            </>
                          )}
                        </div>
                      ))}
                    </div>

                    {remoteBranches.length > 0 && (
                      <div>
                        <div className="nc-palette-group">Uzak Dallar ({remoteBranches.length})</div>
                        {remoteBranches.filter(matchBranch).slice(0, 40).map((b) => (
                          <button
                            key={`remote-${b.name}`}
                            type="button"
                            className="nc-menu-item"
                            style={{ height: 30, borderRadius: 8, fontSize: 12.5 }}
                            onClick={() => {
                              onCheckoutBranch(b.name, true);
                              setBranchMenuOpen(false);
                            }}
                          >
                            <Globe size={12} style={{ color: 'var(--nc-dim)', flexShrink: 0 }} />
                            <span className="trunc" style={{ color: 'var(--nc-dim)' }}>
                              {b.name}
                            </span>
                          </button>
                        ))}
                      </div>
                    )}

                    {tags.length > 0 && (
                      <div>
                        <div className="nc-palette-group">Etiketler ({tags.length})</div>
                        {tags.filter(matchBranch).slice(0, 30).map((t) => (
                          <button
                            key={`tag-${t.name}`}
                            type="button"
                            className="nc-menu-item"
                            style={{ height: 30, borderRadius: 8, fontSize: 12.5 }}
                            onClick={() => {
                              onSelectBranchFilter(t.name);
                              setBranchMenuOpen(false);
                            }}
                          >
                            <Tag size={12} style={{ color: 'var(--nc-yellow)', flexShrink: 0 }} />
                            <span className="trunc mono">{t.name}</span>
                          </button>
                        ))}
                      </div>
                    )}
                  </div>
                </div>
              </Popover>

              <Button
                ref={remoteAnchorRef}
                tone="secondary"
                size="sm"
                onClick={() => setRemoteMenuOpen((v) => !v)}
                title="Uzak depolar ve eşitleme"
              >
                <Globe size={14} />
                <span className="trunc" style={{ maxWidth: 80 }}>
                  {activeRemote || 'Uzak'}
                </span>
                <ChevronDown size={13} />
              </Button>

              <Popover
                open={remoteMenuOpen}
                onClose={() => setRemoteMenuOpen(false)}
                anchor={remoteAnchorRef}
                align="end"
              >
                <div className="popover-panel" style={{ width: 320 }}>
                  <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                    <span style={{ display: 'inline-flex', alignItems: 'center', gap: 6, fontSize: 13, fontWeight: 650, color: 'var(--nc-bright)' }}>
                      <Server size={14} />
                      Uzak Depolar (Remotes)
                    </span>
                    {remotes.length > 0 && (
                      <Button
                        tone="secondary"
                        size="sm"
                        busy={fetchBusy}
                        onClick={() => onFetchRemote(activeRemote || remotes[0].name)}
                      >
                        <RefreshCw size={13} />
                        Fetch
                      </Button>
                    )}
                  </div>

                  {remotes.length === 0 ? (
                    <div style={{ fontSize: 12.5, color: 'var(--nc-dim)' }}>
                      Tanımlı uzak depo bulunmuyor.
                    </div>
                  ) : (
                    <div style={{ display: 'grid', gap: 4 }}>
                      {selectedRemote && (
                        <Button
                          tone="quiet"
                          size="sm"
                          onClick={() => {
                            onSelectRemote(null);
                            setRemoteMenuOpen(false);
                          }}
                        >
                          Otomatik seç (dalın kendi uzak deposu)
                        </Button>
                      )}
                      {remotes.map((r) => {
                        const active = (activeRemote || remotes[0].name) === r.name;
                        return (
                          <button
                            key={r.name}
                            type="button"
                            className="nc-menu-item"
                            style={{
                              height: 'auto',
                              padding: '6px 10px',
                              borderRadius: 10,
                              background: active
                                ? 'color-mix(in oklab, var(--nc-accent) 14%, transparent)'
                                : undefined,
                              flexDirection: 'column',
                              alignItems: 'flex-start',
                              gap: 2,
                            }}
                            onClick={() => {
                              onSelectRemote(r.name);
                              setRemoteMenuOpen(false);
                            }}
                          >
                            <span style={{ display: 'flex', alignItems: 'center', gap: 6, width: '100%' }}>
                              <Globe size={13} />
                              <strong style={{ fontSize: 13 }}>{r.name}</strong>
                              {active && <Pill tone="green">{selectedRemote ? 'Aktif' : 'Otomatik'}</Pill>}
                            </span>
                            <span className="mono trunc" style={{ fontSize: 11, color: 'var(--nc-dim)', width: '100%' }}>
                              {r.url}
                            </span>
                          </button>
                        );
                      })}
                    </div>
                  )}

                  <form
                    onSubmit={async (e) => {
                      e.preventDefault();
                      const ok = await onAddRemote(newRemoteName, newRemoteUrl);
                      if (ok) {
                        setNewRemoteUrl('');
                        setRemoteMenuOpen(false);
                      }
                    }}
                    style={{
                      display: 'grid',
                      gap: 6,
                      paddingTop: 8,
                      borderTop: '1px solid var(--nc-glass-border)',
                    }}
                  >
                    <span style={{ fontSize: 12, fontWeight: 600, color: 'var(--nc-fg)' }}>
                      Uzak Depo Ekle
                    </span>
                    <div style={{ display: 'flex', gap: 6 }}>
                      <Input
                        value={newRemoteName}
                        onChange={(e) => setNewRemoteName(e.target.value)}
                        placeholder="origin"
                        aria-label="Uzak depo adı"
                        style={{ width: 92, height: 32, fontSize: 12.5 }}
                      />
                      <Input
                        value={newRemoteUrl}
                        onChange={(e) => setNewRemoteUrl(e.target.value)}
                        placeholder="https://github.com/..."
                        aria-label="Uzak depo URL"
                        style={{ flex: 1, height: 32, fontSize: 12.5 }}
                      />
                    </div>
                    <Button tone="secondary" size="sm" type="submit">
                      <Plus size={13} />
                      Uzak Depoyu Kaydet
                    </Button>
                  </form>
                </div>
              </Popover>

              {remotes.length > 0 && (
                <Tooltip content={`Uzak depodan getir (${activeRemote || remotes[0].name})`}>
                  <IconButton
                    label="Fetch"
                    size="sm"
                    tone="secondary"
                    disabled={fetchBusy}
                    onClick={() => onFetchRemote(activeRemote || remotes[0].name)}
                  >
                    <RefreshCw size={14} className={fetchBusy ? 'spin-icon' : undefined} />
                  </IconButton>
                </Tooltip>
              )}

              <Button
                tone={unpushedCount > 0 ? 'primary' : 'secondary'}
                size="sm"
                busy={pushBusy}
                disabled={remotes.length > 0 && syncStatus?.can_push === false}
                onClick={remotes.length === 0 ? () => setRemoteMenuOpen(true) : onPush}
                title={
                  remotes.length === 0
                    ? 'Uzak depo ekle'
                    : unpushedCount > 0
                      ? `${unpushedCount} gönderilmemiş commit var, pushla`
                      : 'Uzak depoya pushla'
                }
              >
                <ArrowUpFromLine size={14} />
                <span>{remotes.length === 0 ? 'Uzak Ekle' : 'Push'}</span>
                {unpushedCount > 0 && (
                  <span
                    className="mono"
                    style={{
                      fontSize: 11,
                      padding: '1px 5px',
                      borderRadius: 999,
                      background: 'color-mix(in oklab, currentColor 18%, transparent)',
                    }}
                  >
                    {unpushedCount}
                  </span>
                )}
              </Button>
            </>
          )}

          <Tooltip content="Komut Paleti (Ctrl+K)">
            <IconButton label="Komut Paleti" size="sm" tone="quiet" onClick={onOpenCommandPalette}>
              <CommandIcon size={15} />
            </IconButton>
          </Tooltip>

          <Tooltip content="Klavye Kısayolları (?)">
            <IconButton label="Klavye Kısayolları" size="sm" tone="quiet" onClick={onOpenShortcuts}>
              <Keyboard size={15} />
            </IconButton>
          </Tooltip>

          <Tooltip content={themeLabel}>
            <IconButton label={themeLabel} size="sm" tone="quiet" onClick={cycleTheme}>
              {themeIcon}
            </IconButton>
          </Tooltip>

          <Tooltip content="Ayarlar">
            <IconButton label="Ayarlar" size="sm" tone="quiet" onClick={onOpenSettings}>
              <Settings size={15} />
            </IconButton>
          </Tooltip>

          {repo && activeView === 'history' && (
            <Tooltip content={detailOpen ? 'Detay panelini gizle' : 'Detay panelini göster'}>
              <IconButton
                label="Detay paneli"
                size="sm"
                tone={detailOpen ? 'secondary' : 'quiet'}
                onClick={onToggleDetail}
              >
                <PanelRight size={15} />
              </IconButton>
            </Tooltip>
          )}
        </div>
      </Glass>
    </div>
  );
});
