import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import {
  ArrowUpFromLine,
  FolderOpen,
  GitBranch,
  GitMerge,
  Keyboard,
  Palette,
  RefreshCw,
  Settings,
  SplitSquareHorizontal,
} from 'lucide-react';
import {
  CommandPalette,
  Confirm,
  Sheet,
  toast,
  useTheme,
  type Command,
} from '@noirlang/components';
import type {
  AppView,
  BranchInfo,
  CommitInfo,
  DifferSettings,
  GitRemoteInfo,
  GitSettings,
  HistoryStats,
  InstalledEditor,
  RecentRepo,
  RepoInfo,
  SyncStatus,
  WorktreeFile,
} from './types';
import { api, isTauri, pickDirectoryDialog } from './api';
import { computeContributors, humanizeBackendError } from './lib/format';
import { hasSearchQuery, parseSearchQuery } from './lib/search';
import {
  addRecentRepo,
  applyUiScale,
  loadRecentRepos,
  loadRepoRemote,
  loadSettings,
  removeRecentRepo,
  saveRepoRemote,
  saveSettings,
} from './lib/settings';
import { startAmend } from './lib/composer';
import { THEME_KEY, storageSet } from './lib/storage';
import { WelcomeView } from './components/WelcomeView';
import { TopToolbar } from './components/TopToolbar';
import { SidebarPane } from './components/SidebarPane';
import { HistoryPane } from './components/HistoryPane';
import { DetailPane } from './components/DetailPane';
import { GithubPanels } from './components/GithubPanels';
import {
  BranchCreateDialog,
  BranchRenameDialog,
  ConflictDialog,
  ContributorsDialog,
  CreatePrDialog,
  MergeDialog,
  ShortcutsDialog,
} from './components/Modals';
import { SettingsDialog } from './components/SettingsDialog';

type RefreshScopes = {
  commits?: boolean;
  branches?: boolean;
  worktree?: boolean;
  sync?: boolean;
  remotes?: boolean;
};

type ScopeName = keyof RefreshScopes;

const ALL_SCOPES: Required<RefreshScopes> = {
  commits: true,
  branches: true,
  worktree: true,
  sync: true,
  remotes: true,
};

const PAGE_SIZE = 500;
const MAX_COMMITS = 10_000;
const POLL_MS = 5000;

/** Splits the backend fingerprint into the ref/HEAD part and the worktree status part. */
function splitFingerprint(fp: string): { refs: string; status: string } {
  const idx = fp.indexOf('status:');
  return idx === -1 ? { refs: fp, status: '' } : { refs: fp.slice(0, idx), status: fp.slice(idx) };
}

function commitsEquivalent(a: CommitInfo[], b: CommitInfo[]): boolean {
  if (a === b) return true;
  if (a.length !== b.length) return false;
  for (let i = 0; i < a.length; i += 1) {
    if (a[i].id !== b[i].id || a[i].is_unpushed !== b[i].is_unpushed) return false;
  }
  return true;
}

function worktreeEquivalent(a: WorktreeFile[], b: WorktreeFile[]): boolean {
  if (a === b) return true;
  if (a.length !== b.length) return false;
  for (let i = 0; i < a.length; i += 1) {
    if (
      a[i].path !== b[i].path ||
      a[i].status !== b[i].status ||
      a[i].old_path !== b[i].old_path ||
      a[i].staged !== b[i].staged ||
      a[i].unstaged !== b[i].unstaged ||
      a[i].conflicted !== b[i].conflicted
    ) {
      return false;
    }
  }
  return true;
}

/** Keeps the previous object when nothing changed, so memoized panes do not re-render. */
function keepIfEqual<T>(next: T): (prev: T) => T {
  return (prev) => (JSON.stringify(prev) === JSON.stringify(next) ? prev : next);
}

export function App() {
  const { theme, setTheme } = useTheme();
  const [appVersion, setAppVersion] = useState('');
  const [recentRepos, setRecentRepos] = useState<RecentRepo[]>(() => loadRecentRepos());
  const [settings, setSettings] = useState<DifferSettings>(() => loadSettings());

  const [repo, setRepo] = useState<RepoInfo | null>(null);
  const [activeView, setActiveView] = useState<AppView>('history');
  const [branches, setBranches] = useState<BranchInfo[]>([]);
  const [commits, setCommits] = useState<CommitInfo[]>([]);
  const [commitsLoading, setCommitsLoading] = useState(false);
  const [selectedCommitId, setSelectedCommitId] = useState<string | null>(null);
  const [selectedBranchFilter, setSelectedBranchFilter] = useState<string | null>(null);

  const [worktree, setWorktree] = useState<WorktreeFile[]>([]);
  const [worktreeRev, setWorktreeRev] = useState(0);
  const [historyStats, setHistoryStats] = useState<HistoryStats | null>(null);

  const [remotes, setRemotes] = useState<GitRemoteInfo[]>([]);
  // null: automatic (the backend picks the remote the branch belongs to)
  const [selectedRemote, setSelectedRemote] = useState<string | null>(null);
  const [syncStatus, setSyncStatus] = useState<SyncStatus | null>(null);
  const [pushBusy, setPushBusy] = useState(false);
  const [fetchBusy, setFetchBusy] = useState(false);

  const [searchQuery, setSearchQuery] = useState('');
  const [editors, setEditors] = useState<InstalledEditor[]>([]);
  const [gitSettings, setGitSettings] = useState<GitSettings | null>(null);
  const [smtpEnabled, setSmtpEnabled] = useState(false);

  // Dialogs & Sheets
  const [openRepoBusy, setOpenRepoBusy] = useState(false);
  const [pendingInitPath, setPendingInitPath] = useState<string | null>(null);
  const [deleteBranchTarget, setDeleteBranchTarget] = useState<{
    name: string;
    force: boolean;
  } | null>(null);
  const [branchCreateOpen, setBranchCreateOpen] = useState(false);
  const [renameBranchTarget, setRenameBranchTarget] = useState<string | null>(null);
  const [mergeOpen, setMergeOpen] = useState(false);
  const [conflictOpen, setConflictOpen] = useState(false);
  const [contributorsOpen, setContributorsOpen] = useState(false);
  const [createPrOpen, setCreatePrOpen] = useState(false);
  const [githubRefreshTick, setGithubRefreshTick] = useState(0);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [shortcutsOpen, setShortcutsOpen] = useState(false);
  const [paletteOpen, setPaletteOpen] = useState(false);

  // Layout panels
  const { sidebarOpen, detailOpen } = settings;
  const [mobileDetailOpen, setMobileDetailOpen] = useState(false);
  const [mobileSidebarOpen, setMobileSidebarOpen] = useState(false);
  const [worktreePreview, setWorktreePreview] = useState<{
    filePath: string | null;
    nonce: number;
  } | null>(null);
  const [draggingResizer, setDraggingResizer] = useState<'sidebar' | 'detail' | null>(null);

  const searchInputRef = useRef<HTMLInputElement | null>(null);
  const workspaceRef = useRef<HTMLElement | null>(null);
  const fingerprintRef = useRef<string>('');
  const lastCommitQueryRef = useRef('');
  const commitLimitRef = useRef(PAGE_SIZE);
  // Bumped when another repository is opened: results of older requests are dropped.
  const repoEpochRef = useRef(0);
  const openTokenRef = useRef(0);
  const scopeSeqRef = useRef<Record<ScopeName, number>>({
    commits: 0,
    branches: 0,
    worktree: 0,
    sync: 0,
    remotes: 0,
  });
  const pendingRefreshesRef = useRef(0);
  const viewRef = useRef({ branch: selectedBranchFilter, remote: selectedRemote, query: searchQuery });
  viewRef.current = { branch: selectedBranchFilter, remote: selectedRemote, query: searchQuery };
  const repoRef = useRef<RepoInfo | null>(null);
  repoRef.current = repo;
  const commitsRef = useRef<CommitInfo[]>([]);
  commitsRef.current = commits;
  const modalOpenRef = useRef(false);
  const selectedCommitIdRef = useRef<string | null>(null);
  selectedCommitIdRef.current = selectedCommitId;

  const updateSettings = useCallback((patch: Partial<DifferSettings>) => {
    setSettings((prev) => {
      const next = { ...prev, ...patch };
      saveSettings(next);
      if (patch.uiScale !== undefined) {
        applyUiScale(next.uiScale);
      }
      return next;
    });
  }, []);

  useEffect(() => {
    if (isTauri()) {
      api.getAppVersion().then(setAppVersion).catch(() => null);
      api.detectInstalledEditors().then(setEditors).catch(() => null);
      api.getGitSettings().then(setGitSettings).catch(() => null);
      api
        .getSmtpSettings()
        .then((s) => setSmtpEnabled(s.enabled))
        .catch(() => null);
      return;
    }

    const params = typeof window !== 'undefined' ? new URLSearchParams(window.location.search) : null;
    if (params?.has('demo')) {
      const stressCount = params.get('stress') ? Number.parseInt(params.get('stress')!, 10) : 0;
      void import('./lib/demoData').then((demo) => {
        const list = stressCount > 0 ? demo.buildStressCommits(stressCount) : demo.DEMO_COMMITS;
        setRepo(demo.DEMO_REPO);
        setCommits(list);
        setSelectedCommitId(list[0].id);
        setBranches(demo.DEMO_BRANCHES);
        setWorktree(demo.DEMO_WORKTREE);
        setSyncStatus(demo.DEMO_SYNC);
        setRemotes(demo.DEMO_REMOTES);
        setEditors(demo.DEMO_EDITORS);
        setGitSettings(demo.DEMO_GIT_SETTINGS);
      });
    }
  }, []);

  const toggleSetting = useCallback((key: 'sidebarOpen' | 'detailOpen', value?: boolean) => {
    setSettings((prev) => {
      const next = { ...prev, [key]: value ?? !prev[key] };
      saveSettings(next);
      return next;
    });
  }, []);

  // Keeps the theme in the durable settings file; NoirProvider only uses localStorage.
  useEffect(() => storageSet(THEME_KEY, theme), [theme]);

  const refreshRepoData = useCallback(
    async (opts?: {
      branchFilter?: string | null;
      remoteName?: string | null;
      silent?: boolean;
      scopes?: RefreshScopes;
    }) => {
      if (!isTauri() || !repoRef.current) return;
      const scope = { ...ALL_SCOPES, ...opts?.scopes };
      const view = viewRef.current;
      const branch = opts?.branchFilter !== undefined ? opts.branchFilter : view.branch;
      const remote = opts?.remoteName !== undefined ? opts.remoteName : view.remote;
      const search = parseSearchQuery(view.query);
      const epoch = repoEpochRef.current;
      const seqs = scopeSeqRef.current;

      // Scopes are independent: a newer commit search supersedes an older one
      // without throwing away worktree or sync results that arrive meanwhile.
      async function run<T>(name: ScopeName, load: () => Promise<T>, apply: (value: T) => void) {
        if (!scope[name]) return;
        const seq = (seqs[name] += 1);
        const isCurrent = () => epoch === repoEpochRef.current && seq === seqs[name];
        try {
          const value = await load();
          if (isCurrent()) apply(value);
        } catch (err) {
          if (isCurrent()) throw err;
        }
      }

      if (!opts?.silent && scope.commits) setCommitsLoading(true);
      pendingRefreshesRef.current += 1;
      try {
        await Promise.all([
          run(
            'commits',
            () =>
              hasSearchQuery(search)
                ? api.searchCommits({ search, branch, limit: commitLimitRef.current })
                : api.getCommits({ branch, limit: commitLimitRef.current }),
            (list) => {
              setCommits((prev) => (commitsEquivalent(prev, list) ? prev : list));
              setSelectedCommitId((curr) =>
                curr && list.some((c) => c.id === curr) ? curr : (list[0]?.id ?? null),
              );
              setCommitsLoading(false);
            },
          ),
          run('branches', api.getBranches, (list) => {
            setBranches(keepIfEqual(list));
            // A filtered branch or tag may have been deleted meanwhile.
            const filter = viewRef.current.branch;
            if (filter && !list.some((b) => b.name === filter)) setSelectedBranchFilter(null);
          }),
          run('worktree', api.getWorktreeStatus, (list) => {
            setWorktree((prev) => (worktreeEquivalent(prev, list) ? prev : list));
            setWorktreeRev((n) => n + 1);
          }),
          run(
            'sync',
            () => api.getSyncStatus(remote),
            (sync) => {
              setSyncStatus(keepIfEqual<SyncStatus | null>(sync));
              const name = sync.current_branch === 'detached' ? 'HEAD (detached)' : sync.current_branch;
              setRepo((prev) => (prev && prev.current_branch !== name ? { ...prev, current_branch: name } : prev));
            },
          ),
          run('remotes', api.getGitRemotes, (list) => {
            setRemotes(keepIfEqual(list));
            const chosen = viewRef.current.remote;
            if (chosen && !list.some((r) => r.name === chosen)) setSelectedRemote(null);
          }),
        ]);
      } catch (err) {
        fingerprintRef.current = ''; // retry on the next poll
        if (epoch === repoEpochRef.current) {
          setCommitsLoading(false);
          if (!opts?.silent) toast.error('Depo verileri yenilenemedi', humanizeBackendError(err));
        }
      } finally {
        pendingRefreshesRef.current -= 1;
      }
    },
    [],
  );

  const openRepoAtPath = useCallback(
    async (path: string, initialize = false) => {
      setOpenRepoBusy(true);
      const token = (openTokenRef.current += 1);
      try {
        if (!initialize && !(await api.isGitRepository(path))) {
          setPendingInitPath(path);
          return;
        }
        const info = initialize ? await api.initRepository(path) : await api.openRepo(path);
        if (token !== openTokenRef.current) return;
        repoEpochRef.current += 1;

        const remote = loadRepoRemote(info.path);
        repoRef.current = info;
        fingerprintRef.current = '';
        commitLimitRef.current = PAGE_SIZE;
        lastCommitQueryRef.current = `${info.path}\0\0`;
        viewRef.current = { branch: null, remote, query: '' };

        // Nothing of the previous repository may stay on screen.
        setRepo(info);
        setCommits([]);
        setBranches([]);
        setWorktree([]);
        setRemotes([]);
        setSyncStatus(null);
        setHistoryStats(null);
        setSelectedCommitId(null);
        setWorktreePreview(null);
        setActiveView('history');
        setSelectedBranchFilter(null);
        setSearchQuery('');
        setSelectedRemote(remote);
        setRecentRepos(addRecentRepo(info.path, info.name));

        void api.getGitSettings().then(setGitSettings).catch(() => null);
        await refreshRepoData({ branchFilter: null, remoteName: remote });
      } catch (err) {
        toast.error('Depo açılamadı', humanizeBackendError(err));
      } finally {
        setOpenRepoBusy(false);
      }
    },
    [refreshRepoData],
  );

  const handlePickRepo = useCallback(async () => {
    if (!isTauri()) {
      toast({
        title: 'Masaüstü ortamı gerekli',
        body: 'Klasör seçimi yalnızca Differ masaüstü uygulamasında çalışır.',
        tone: 'info',
      });
      return;
    }
    const selected = await pickDirectoryDialog();
    if (selected) {
      await openRepoAtPath(selected, false);
    }
  }, [openRepoAtPath]);

  // Search and branch filter only affect the commit list.
  useEffect(() => {
    if (!repo || !isTauri()) return;
    const key = `${repo.path}\0${selectedBranchFilter ?? ''}\0${searchQuery}`;
    if (key === lastCommitQueryRef.current) return;
    const typing = !lastCommitQueryRef.current.endsWith(`\0${searchQuery}`);
    const handle = window.setTimeout(
      () => {
        lastCommitQueryRef.current = key;
        commitLimitRef.current = PAGE_SIZE;
        void refreshRepoData({
          silent: true,
          scopes: { branches: false, worktree: false, sync: false, remotes: false },
        });
      },
      typing ? 240 : 0,
    );
    return () => window.clearTimeout(handle);
  }, [searchQuery, selectedBranchFilter, repo?.path, refreshRepoData]);

  const handleLoadMore = useCallback(() => {
    const limit = commitLimitRef.current;
    if (commitsRef.current.length < limit || limit >= MAX_COMMITS) return;
    commitLimitRef.current = limit + PAGE_SIZE;
    void refreshRepoData({
      silent: true,
      scopes: { branches: false, worktree: false, sync: false, remotes: false },
    });
  }, [refreshRepoData]);

  // Background watcher: runs while the window is visible and focused, right away when
  // it regains focus, and less often on repositories where checking is slow.
  useEffect(() => {
    if (!repo || !isTauri()) return;
    let stopped = false;
    let checking = false;
    let timer = 0;

    async function check() {
      window.clearTimeout(timer);
      if (stopped || checking) return;
      checking = true;
      let cost = 0;
      try {
        if (
          document.visibilityState === 'visible' &&
          document.hasFocus() &&
          pendingRefreshesRef.current === 0
        ) {
          const started = performance.now();
          const fp = await api.getRepoFingerprint();
          cost = performance.now() - started;
          if (!stopped && fp !== fingerprintRef.current) {
            const prev = splitFingerprint(fingerprintRef.current);
            const next = splitFingerprint(fp);
            const refsChanged = prev.refs !== next.refs;
            fingerprintRef.current = fp;
            await refreshRepoData({
              silent: true,
              scopes: {
                commits: refsChanged,
                branches: refsChanged,
                sync: refsChanged,
                remotes: refsChanged,
                worktree: prev.status !== next.status,
              },
            });
          }
        }
      } catch {
        // transient; tried again on the next round
      } finally {
        checking = false;
        if (!stopped) timer = window.setTimeout(check, Math.max(POLL_MS, cost * 10));
      }
    }

    const onFocus = () => void check();
    window.addEventListener('focus', onFocus);
    timer = window.setTimeout(check, POLL_MS);
    return () => {
      stopped = true;
      window.clearTimeout(timer);
      window.removeEventListener('focus', onFocus);
    };
  }, [repo?.path, refreshRepoData]);

  // Totals and contributors of the whole history; only HEAD moving changes them.
  const headCommitId = useMemo(() => branches.find((b) => b.is_head)?.commit_id ?? '', [branches]);
  useEffect(() => {
    if (!repo || !isTauri() || branches.length === 0) return;
    let cancelled = false;
    api
      .getHistoryStats()
      .then((stats) => {
        if (!cancelled) setHistoryStats(stats);
      })
      .catch(() => null);
    return () => {
      cancelled = true;
    };
  }, [repo?.path, headCommitId, branches.length === 0]);

  // Global keyboard shortcuts
  useEffect(() => {
    function isEditable(el: EventTarget | null): boolean {
      const tag = (el as HTMLElement | null)?.tagName || '';
      return tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT';
    }

    function onKeyDown(e: KeyboardEvent) {
      const mod = e.ctrlKey || e.metaKey;
      if (mod && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        setPaletteOpen((v) => !v);
        return;
      }
      if (mod && e.key.toLowerCase() === 'o') {
        e.preventDefault();
        void handlePickRepo();
        return;
      }
      if (mod && e.key === ',') {
        e.preventDefault();
        setSettingsOpen(true);
        return;
      }
      if (mod && e.key.toLowerCase() === 'b' && repoRef.current) {
        e.preventDefault();
        toggleSetting('sidebarOpen');
        return;
      }
      if (mod && e.key === '\\' && repoRef.current) {
        e.preventDefault();
        toggleSetting('detailOpen');
        return;
      }
      if (mod && e.shiftKey && e.key.toLowerCase() === 'd' && repoRef.current) {
        e.preventDefault();
        updateSettings({
          diffViewMode: settings.diffViewMode === 'split' ? 'unified' : 'split',
        });
        return;
      }
      if (mod && e.key.toLowerCase() === 'f' && repoRef.current) {
        e.preventDefault();
        setActiveView('history');
        window.setTimeout(() => {
          searchInputRef.current?.focus();
          searchInputRef.current?.select();
        }, 0);
        return;
      }
      if (!mod && !e.altKey && !isEditable(e.target) && repoRef.current && !modalOpenRef.current) {
        if (e.key === '?') {
          e.preventDefault();
          setShortcutsOpen(true);
          return;
        }
        const keyLower = e.key.toLowerCase();
        if (keyLower === 'j' || keyLower === 'k') {
          const list = commitsRef.current;
          if (list.length === 0) return;
          const idx = list.findIndex((c) => c.id === selectedCommitIdRef.current);
          const nextIdx =
            keyLower === 'j'
              ? Math.min(list.length - 1, idx === -1 ? 0 : idx + 1)
              : Math.max(0, idx === -1 ? 0 : idx - 1);
          setWorktreePreview(null);
          setSelectedCommitId(list[nextIdx].id);
        }
      }
    }
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [handlePickRepo, settings.diffViewMode, toggleSetting, updateSettings]);

  modalOpenRef.current =
    paletteOpen ||
    settingsOpen ||
    shortcutsOpen ||
    branchCreateOpen ||
    mergeOpen ||
    conflictOpen ||
    contributorsOpen ||
    createPrOpen ||
    Boolean(renameBranchTarget || deleteBranchTarget || pendingInitPath);

  const selectedCommit = useMemo(
    () => commits.find((c) => c.id === selectedCommitId) ?? null,
    [commits, selectedCommitId],
  );

  const contributors = useMemo(
    () => historyStats?.contributors ?? computeContributors(commits),
    [historyStats, commits],
  );

  const activeAuthorFilter = useMemo(() => {
    const parsed = parseSearchQuery(searchQuery);
    return parsed.author || null;
  }, [searchQuery]);

  const effectiveRemote = selectedRemote ?? syncStatus?.remote ?? null;

  const handleSelectRemote = useCallback(
    (name: string | null) => {
      setSelectedRemote(name);
      if (repoRef.current) saveRepoRemote(repoRef.current.path, name);
      void refreshRepoData({
        remoteName: name,
        silent: true,
        scopes: { commits: false, branches: false, worktree: false, remotes: false },
      });
    },
    [refreshRepoData],
  );

  const handlePush = useCallback(async () => {
    setPushBusy(true);
    try {
      const msg = await api.pushOrigin(effectiveRemote);
      toast({ title: 'Push tamamlandı', body: msg, tone: 'success' });
      await refreshRepoData({ silent: true });
    } catch (err) {
      toast.error('Push başarısız', humanizeBackendError(err));
    } finally {
      setPushBusy(false);
    }
  }, [effectiveRemote, refreshRepoData]);

  const handleFetchRemote = useCallback(
    async (remoteName: string) => {
      setFetchBusy(true);
      try {
        const msg = await api.fetchRemote(remoteName);
        toast({ title: 'Fetch tamamlandı', body: msg, tone: 'success' });
        await refreshRepoData({ silent: true });
      } catch (err) {
        toast.error('Fetch başarısız', humanizeBackendError(err));
      } finally {
        setFetchBusy(false);
      }
    },
    [refreshRepoData],
  );

  const handleFetchActive = useCallback(() => {
    if (effectiveRemote) void handleFetchRemote(effectiveRemote);
  }, [effectiveRemote, handleFetchRemote]);

  const handleAddRemote = useCallback(
    async (name: string, url: string): Promise<boolean> => {
      if (!name.trim() || !url.trim()) return false;
      try {
        const msg = await api.addGitRemote(name.trim(), url.trim());
        toast({ title: 'Uzak depo eklendi', body: msg, tone: 'success' });
        await refreshRepoData({ silent: true });
        handleSelectRemote(name.trim());
        return true;
      } catch (err) {
        toast.error('Uzak depo eklenemedi', humanizeBackendError(err));
        return false;
      }
    },
    [refreshRepoData, handleSelectRemote],
  );

  const handleCheckoutBranch = useCallback(
    async (name: string, isRemote: boolean) => {
      try {
        const msg = await api.checkoutBranch(name, isRemote);
        toast({ title: 'Dal değiştirildi', body: msg, tone: 'success' });
        setSelectedBranchFilter(null);
        await refreshRepoData({ branchFilter: null });
      } catch (err) {
        toast.error('Dal değiştirilemedi', humanizeBackendError(err));
      }
    },
    [refreshRepoData],
  );

  async function handleConfirmDeleteBranch() {
    if (!deleteBranchTarget) return;
    try {
      const msg = await api.deleteBranch(deleteBranchTarget.name, deleteBranchTarget.force);
      toast({ title: 'Dal silindi', body: msg, tone: 'success' });
      setDeleteBranchTarget(null);
      await refreshRepoData();
    } catch (err) {
      const msg = humanizeBackendError(err);
      if (!deleteBranchTarget.force && msg.toLowerCase().includes('not fully merged')) {
        setDeleteBranchTarget({ name: deleteBranchTarget.name, force: true });
      } else {
        toast.error('Dal silinemedi', msg);
        setDeleteBranchTarget(null);
      }
    }
  }

  const handleStartAmend = useCallback((commit: CommitInfo) => {
    if (repoRef.current) startAmend(repoRef.current.path, commit);
    if (window.innerWidth <= 820) {
      setMobileSidebarOpen(true);
    } else {
      toggleSetting('sidebarOpen', true);
    }
  }, [toggleSetting]);

  const handleSelectCommit = useCallback((commit: CommitInfo) => {
    setWorktreePreview(null);
    setSelectedCommitId(commit.id);
    if (window.innerWidth <= 1120) {
      setMobileDetailOpen(true);
    }
  }, []);

  const handlePreviewWorktree = useCallback((filePath: string | null) => {
    setActiveView('history');
    setWorktreePreview({ filePath, nonce: Date.now() });
    if (window.innerWidth <= 1120) {
      setMobileSidebarOpen(false);
      setMobileDetailOpen(true);
    } else {
      toggleSetting('detailOpen', true);
    }
  }, [toggleSetting]);

  const handleExitWorktreePreview = useCallback(() => {
    setWorktreePreview(null);
  }, []);

  const handleSelectCommitIdFromDetail = useCallback((commitId: string) => {
    setWorktreePreview(null);
    setSelectedCommitId(commitId);
  }, []);

  const startResize = useCallback(
    (which: 'sidebar' | 'detail', e: React.PointerEvent<HTMLDivElement>) => {
      e.preventDefault();
      const ws = workspaceRef.current;
      if (!ws) return;
      const startX = e.clientX;
      const initialWidth = which === 'sidebar' ? settings.sidebarWidth : settings.detailWidth;
      let latestWidth = initialWidth;
      setDraggingResizer(which);

      const onMove = (ev: PointerEvent) => {
        const delta = ev.clientX - startX;
        if (which === 'sidebar') {
          latestWidth = Math.min(440, Math.max(240, Math.round(initialWidth + delta)));
          ws.style.setProperty('--sidebar-w', `${latestWidth}px`);
        } else {
          latestWidth = Math.min(820, Math.max(360, Math.round(initialWidth - delta)));
          ws.style.setProperty('--detail-w', `${latestWidth}px`);
        }
      };

      const onUp = () => {
        window.removeEventListener('pointermove', onMove);
        window.removeEventListener('pointerup', onUp);
        setDraggingResizer(null);
        updateSettings(
          which === 'sidebar' ? { sidebarWidth: latestWidth } : { detailWidth: latestWidth },
        );
      };

      window.addEventListener('pointermove', onMove);
      window.addEventListener('pointerup', onUp);
    },
    [settings.sidebarWidth, settings.detailWidth, updateSettings],
  );

  const handleToggleAuthorFilter = useCallback((name: string) => {
    setActiveView('history');
    setSearchQuery((prev) => {
      const nextToken = name.includes(' ') ? `author:"${name}"` : `author:${name}`;
      return prev === nextToken ? '' : nextToken;
    });
  }, []);

  const handleSelectBranchFilter = useCallback((b: string | null) => {
    setActiveView('history');
    setSelectedBranchFilter(b);
  }, []);

  const handleToggleDetail = useCallback(() => {
    if (window.innerWidth <= 1120) setMobileDetailOpen((v) => !v);
    else toggleSetting('detailOpen');
  }, [toggleSetting]);

  const handleChangeDiffViewMode = useCallback(
    (diffViewMode: DifferSettings['diffViewMode']) => updateSettings({ diffViewMode }),
    [updateSettings],
  );

  const handleChangeSignedOffBy = useCallback(
    (signedOffBy: boolean) => updateSettings({ signedOffBy }),
    [updateSettings],
  );
  const handleChangeMergeMethod = useCallback(
    (mergeMethod: DifferSettings['mergeMethod']) => updateSettings({ mergeMethod }),
    [updateSettings],
  );

  // Stable callbacks keep the memoized panes from re-rendering on every App state change.
  const handleOpenNewBranch = useCallback(() => setBranchCreateOpen(true), []);
  const handleOpenMergeDialog = useCallback(() => setMergeOpen(true), []);
  const handleOpenConflicts = useCallback(() => setConflictOpen(true), []);
  const handleOpenContributors = useCallback(() => setContributorsOpen(true), []);
  const handleClearBranchFilter = useCallback(() => setSelectedBranchFilter(null), []);
  const handleClearSearch = useCallback(() => setSearchQuery(''), []);
  const handleOpenWelcome = useCallback(() => setRepo(null), []);
  const handleOpenCommandPalette = useCallback(() => setPaletteOpen(true), []);
  const handleOpenShortcuts = useCallback(() => setShortcutsOpen(true), []);
  const handleOpenSettings = useCallback(() => setSettingsOpen(true), []);
  const handleOpenMobileSidebar = useCallback(() => setMobileSidebarOpen(true), []);
  const handleDeleteBranch = useCallback(
    (name: string) => setDeleteBranchTarget({ name, force: false }),
    [],
  );
  const handleRefreshWorktree = useCallback(() => {
    void refreshRepoData({
      silent: true,
      scopes: {
        commits: false,
        branches: false,
        worktree: true,
        sync: false,
        remotes: false,
      },
    });
  }, [refreshRepoData]);
  const handleCommitSucceeded = useCallback(() => {
    setWorktreePreview(null);
    void refreshRepoData();
  }, [refreshRepoData]);
  const handleAfterCherryPickOrMerge = useCallback(() => {
    void refreshRepoData();
  }, [refreshRepoData]);
  const handleReloadGitSettings = useCallback(() => {
    void api.getGitSettings().then(setGitSettings).catch(() => null);
  }, []);

  const aiModelLabel =
    settings.aiProvider === 'gemini'
      ? settings.geminiModel
      : settings.aiProvider === 'lmstudio'
        ? settings.lmStudioModel
        : settings.aiModel;

  const paletteCommands: Command[] = [
    {
      id: 'open-repo',
      label: 'Git Deposu Aç',
      group: 'Depo',
      hint: 'Ctrl+O',
      icon: <FolderOpen size={15} />,
      onSelect: () => void handlePickRepo(),
    },
    ...(repo
      ? [
          {
            id: 'new-branch',
            label: 'Yeni Dal Oluştur',
            group: 'Dallar',
            icon: <GitBranch size={15} />,
            onSelect: () => setBranchCreateOpen(true),
          },
          {
            id: 'merge-branch',
            label: 'Dalları Birleştir',
            group: 'Dallar',
            icon: <GitMerge size={15} />,
            onSelect: () => setMergeOpen(true),
          },
          {
            id: 'fetch-remote',
            label: 'Uzak Depodan Çek (Fetch)',
            group: 'Eşitleme',
            icon: <RefreshCw size={15} />,
            onSelect: () => void handleFetchRemote(effectiveRemote || 'origin'),
          },
          {
            id: 'push-remote',
            label: 'Uzak Depoya Pushla',
            group: 'Eşitleme',
            icon: <ArrowUpFromLine size={15} />,
            onSelect: () => void handlePush(),
          },
          {
            id: 'worktree-diff',
            label: 'Çalışma Alanı Değişikliklerini Gör',
            group: 'Depo',
            onSelect: () => handlePreviewWorktree(null),
          },
          {
            id: 'toggle-sidebar',
            label: sidebarOpen ? 'Sol Paneli Gizle' : 'Sol Paneli Göster',
            group: 'Görünüm',
            hint: 'Ctrl+B',
            onSelect: () => toggleSetting('sidebarOpen'),
          },
          {
            id: 'toggle-diff-view',
            label: `Diff Görünümü: ${settings.diffViewMode === 'split' ? 'Tek Akış' : 'Yan Yana'}`,
            group: 'Görünüm',
            hint: 'Ctrl+Shift+D',
            icon: <SplitSquareHorizontal size={15} />,
            onSelect: () =>
              updateSettings({
                diffViewMode: settings.diffViewMode === 'split' ? 'unified' : 'split',
              }),
          },
          ...(repo.github_owner && repo.github_repo
            ? [
                {
                  id: 'view-history',
                  label: 'Görünüm: Commit Geçmişi',
                  group: 'Görünüm',
                  onSelect: () => setActiveView('history'),
                },
                {
                  id: 'view-issues',
                  label: 'Görünüm: GitHub Sorunları (Issues)',
                  group: 'Görünüm',
                  onSelect: () => setActiveView('issues'),
                },
                {
                  id: 'view-prs',
                  label: 'Görünüm: Pull Request Listesi',
                  group: 'Görünüm',
                  onSelect: () => setActiveView('prs'),
                },
                {
                  id: 'view-actions',
                  label: 'Görünüm: GitHub Actions İşlemleri',
                  group: 'Görünüm',
                  onSelect: () => setActiveView('actions'),
                },
              ]
            : []),
        ]
      : []),
    {
      id: 'cycle-theme',
      label: `Temayı Değiştir (${theme === 'dark' ? 'Açık' : theme === 'light' ? 'Sistem' : 'Koyu'})`,
      group: 'Görünüm',
      icon: <Palette size={15} />,
      onSelect: () => setTheme(theme === 'dark' ? 'light' : theme === 'light' ? 'system' : 'dark'),
    },
    {
      id: 'open-settings',
      label: 'Ayarları Aç',
      group: 'Uygulama',
      hint: 'Ctrl+,',
      icon: <Settings size={15} />,
      onSelect: () => setSettingsOpen(true),
    },
    {
      id: 'open-shortcuts',
      label: 'Klavye Kısayolları',
      group: 'Uygulama',
      hint: '?',
      icon: <Keyboard size={15} />,
      onSelect: () => setShortcutsOpen(true),
    },
  ];

  const conflictCount = useMemo(
    () => worktree.reduce((acc, w) => (w.conflicted ? acc + 1 : acc), 0),
    [worktree],
  );

  const sidebarContent = repo ? (
    <SidebarPane
      repo={repo}
      editors={editors}
      worktree={worktree}
      activeWorktreeFile={worktreePreview?.filePath}
      onPreviewWorktree={handlePreviewWorktree}
      onRefreshWorktree={handleRefreshWorktree}
      onOpenConflicts={handleOpenConflicts}
      headCommitId={headCommitId}
      branchCount={branches.filter((b) => !b.is_tag).length}
      historyStats={historyStats}
      signedOffBy={settings.signedOffBy}
      onChangeSignedOffBy={handleChangeSignedOffBy}
      aiProvider={settings.aiProvider}
      aiModelLabel={aiModelLabel}
      onCommitSucceeded={handleCommitSucceeded}
      gitSettings={gitSettings}
      contributors={contributors}
      activeAuthorFilter={activeAuthorFilter}
      onToggleAuthorFilter={handleToggleAuthorFilter}
      onOpenPodium={handleOpenContributors}
      smtpEnabled={smtpEnabled}
    />
  ) : null;

  return (
    <div className="app-shell">
      <TopToolbar
        repo={repo}
        activeView={activeView}
        onChangeView={setActiveView}
        branches={branches}
        selectedBranchFilter={selectedBranchFilter}
        onSelectBranchFilter={handleSelectBranchFilter}
        onCheckoutBranch={handleCheckoutBranch}
        onOpenNewBranch={handleOpenNewBranch}
        onOpenRenameBranch={setRenameBranchTarget}
        onDeleteBranch={handleDeleteBranch}
        onOpenMergeDialog={handleOpenMergeDialog}
        remotes={remotes}
        selectedRemote={selectedRemote}
        activeRemote={effectiveRemote}
        onSelectRemote={handleSelectRemote}
        onFetchRemote={handleFetchRemote}
        onAddRemote={handleAddRemote}
        syncStatus={syncStatus}
        pushBusy={pushBusy}
        fetchBusy={fetchBusy}
        onPush={handlePush}
        searchInputRef={searchInputRef}
        searchQuery={searchQuery}
        onSearchChange={setSearchQuery}
        onPickRepo={handlePickRepo}
        onOpenWelcome={handleOpenWelcome}
        onOpenCommandPalette={handleOpenCommandPalette}
        onOpenShortcuts={handleOpenShortcuts}
        onOpenSettings={handleOpenSettings}
        detailOpen={detailOpen}
        onToggleDetail={handleToggleDetail}
        onOpenMobileSidebar={handleOpenMobileSidebar}
      />

      {!repo ? (
        <div className="workspace-body no-repo">
          <WelcomeView
            recentRepos={recentRepos}
            appVersion={appVersion}
            busy={openRepoBusy}
            onPickRepo={handlePickRepo}
            onOpenRecent={(path) => void openRepoAtPath(path, false)}
            onRemoveRecent={(path) => setRecentRepos(removeRecentRepo(path))}
          />
        </div>
      ) : (
        <main
          ref={workspaceRef}
          className={`workspace-body ${!detailOpen ? 'detail-collapsed' : ''} ${!sidebarOpen ? 'sidebar-collapsed' : ''}`}
          style={
            {
              '--sidebar-w': `${settings.sidebarWidth}px`,
              '--detail-w': `${settings.detailWidth}px`,
            } as React.CSSProperties
          }
        >
          {sidebarOpen && <div className="panel-rail-desktop">{sidebarContent}</div>}

          {sidebarOpen && (
            <div
              role="separator"
              aria-orientation="vertical"
              aria-label="Sol panel genişliğini ayarla"
              className="pane-resizer"
              data-dragging={draggingResizer === 'sidebar' ? 'true' : undefined}
              title="Genişliği sürükleyin (sıfırlamak için çift tıklayın)"
              onPointerDown={(e) => startResize('sidebar', e)}
              onDoubleClick={() => updateSettings({ sidebarWidth: 296 })}
            />
          )}

          {activeView === 'history' ? (
            <>
              <HistoryPane
                currentBranch={repo.current_branch}
                branches={branches}
                commits={commits}
                loading={commitsLoading}
                selectedCommitId={selectedCommitId}
                onSelectCommit={handleSelectCommit}
                onStartAmend={handleStartAmend}
                syncStatus={syncStatus}
                onPush={handlePush}
                pushBusy={pushBusy}
                conflictCount={conflictCount}
                onOpenConflicts={handleOpenConflicts}
                selectedBranchFilter={selectedBranchFilter}
                onClearBranchFilter={handleClearBranchFilter}
                searchQuery={searchQuery}
                onClearSearch={handleClearSearch}
                onAfterCherryPickOrMerge={handleAfterCherryPickOrMerge}
                onOpenMergeDialog={handleOpenMergeDialog}
                onLoadMore={handleLoadMore}
                onFetch={handleFetchActive}
              />

              {detailOpen && (
                <>
                  <div
                    role="separator"
                    aria-orientation="vertical"
                    aria-label="Detay paneli genişliğini ayarla"
                    className="pane-resizer pane-resizer-detail"
                    data-dragging={draggingResizer === 'detail' ? 'true' : undefined}
                    title="Genişliği sürükleyin (sıfırlamak için çift tıklayın)"
                    onPointerDown={(e) => startResize('detail', e)}
                    onDoubleClick={() => updateSettings({ detailWidth: 540 })}
                  />
                  <section className="panel-detail panel-detail-desktop" aria-label="Commit İnceleme Paneli">
                    <DetailPane
                      commit={selectedCommit}
                      commits={commits}
                      worktreePreview={worktreePreview}
                      worktreeRev={worktreeRev}
                      onExitWorktreePreview={handleExitWorktreePreview}
                      onSelectCommitById={handleSelectCommitIdFromDetail}
                      diffViewMode={settings.diffViewMode}
                      onChangeDiffViewMode={handleChangeDiffViewMode}
                    />
                  </section>
                </>
              )}
            </>
          ) : (
            repo.github_owner &&
            repo.github_repo && (
              <GithubPanels
                mode={activeView}
                repoOwner={repo.github_owner}
                repoName={repo.github_repo}
                onOpenCreatePr={() => setCreatePrOpen(true)}
                refreshTrigger={githubRefreshTick}
                mergeMethod={settings.mergeMethod}
                onChangeMergeMethod={handleChangeMergeMethod}
              />
            )
          )}
        </main>
      )}

      {/* Responsive Side Sheets */}
      <Sheet
        open={mobileSidebarOpen && Boolean(repo)}
        onClose={() => setMobileSidebarOpen(false)}
        side="right"
        label="Çalışma Alanı ve Commit"
        title="Çalışma Alanı ve Commit"
        closeLabel="Kapat"
      >
        <div style={{ margin: '0 -22px -22px' }}>{sidebarContent}</div>
      </Sheet>

      <Sheet
        open={mobileDetailOpen && Boolean(repo) && activeView === 'history'}
        onClose={() => setMobileDetailOpen(false)}
        side="right"
        label="Commit Detayı"
        title="Commit Detayı"
        closeLabel="Kapat"
      >
        <div style={{ margin: '0 -22px -22px', height: '100%' }}>
          <DetailPane
            commit={selectedCommit}
            commits={commits}
            worktreePreview={worktreePreview}
            worktreeRev={worktreeRev}
            onExitWorktreePreview={handleExitWorktreePreview}
            onSelectCommitById={handleSelectCommitIdFromDetail}
            diffViewMode={settings.diffViewMode}
            onChangeDiffViewMode={handleChangeDiffViewMode}
          />
        </div>
      </Sheet>

      <CommandPalette
        open={paletteOpen}
        onClose={() => setPaletteOpen(false)}
        commands={paletteCommands}
        placeholder="Komut ara..."
        empty="Eşleşen komut bulunamadı"
      />

      <Confirm
        open={Boolean(pendingInitPath)}
        onClose={() => setPendingInitPath(null)}
        onConfirm={() => {
          const p = pendingInitPath;
          setPendingInitPath(null);
          if (p) void openRepoAtPath(p, true);
        }}
        title="Bu klasörde Git deposu yok"
        confirmLabel="Git Deposu Başlat (git init)"
        cancelLabel="İptal"
      >
        <span className="mono">{pendingInitPath}</span> klasöründe yeni bir Git deposu başlatılsın mı?
      </Confirm>

      <Confirm
        open={Boolean(deleteBranchTarget)}
        onClose={() => setDeleteBranchTarget(null)}
        onConfirm={() => void handleConfirmDeleteBranch()}
        title={
          deleteBranchTarget?.force
            ? `"${deleteBranchTarget.name}" tam birleştirilmemiş, zorla silinsin mi?`
            : `"${deleteBranchTarget?.name}" dalı silinsin mi?`
        }
        confirmLabel={deleteBranchTarget?.force ? 'Zorla Sil' : 'Dalı Sil'}
        cancelLabel="Vazgeç"
        danger
      >
        Bu işlem yerel dal referansını kaldırır.
      </Confirm>

      {repo && (
        <>
          <BranchCreateDialog
            open={branchCreateOpen}
            onClose={() => setBranchCreateOpen(false)}
            currentBranch={repo.current_branch}
            branches={branches}
            onCreated={() => void refreshRepoData()}
          />
          <BranchRenameDialog
            branchName={renameBranchTarget}
            onClose={() => setRenameBranchTarget(null)}
            onRenamed={() => void refreshRepoData()}
          />
          <MergeDialog
            open={mergeOpen}
            onClose={() => setMergeOpen(false)}
            currentBranch={repo.current_branch}
            branches={branches}
            onMerged={() => void refreshRepoData()}
            onConflictsDetected={() => {
              void refreshRepoData();
              setConflictOpen(true);
            }}
          />
          <ConflictDialog
            open={conflictOpen}
            onClose={() => setConflictOpen(false)}
            onResolved={() => void refreshRepoData()}
          />
          <ContributorsDialog
            open={contributorsOpen}
            onClose={() => setContributorsOpen(false)}
            contributors={contributors}
            onSelectAuthor={handleToggleAuthorFilter}
          />
          <CreatePrDialog
            open={createPrOpen}
            onClose={() => setCreatePrOpen(false)}
            onCreated={() => setGithubRefreshTick((n) => n + 1)}
          />
        </>
      )}

      <SettingsDialog
        open={settingsOpen}
        onClose={() => setSettingsOpen(false)}
        appVersion={appVersion}
        settings={settings}
        onUpdateSettings={updateSettings}
        gitSettings={gitSettings}
        onReloadGitSettings={handleReloadGitSettings}
        onSmtpSaved={setSmtpEnabled}
      />

      <ShortcutsDialog open={shortcutsOpen} onClose={() => setShortcutsOpen(false)} />
    </div>
  );
}
