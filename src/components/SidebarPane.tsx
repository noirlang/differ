import { memo, useEffect, useMemo, useState } from 'react';
import {
  AlertTriangle,
  ArrowRightLeft,
  Check,
  CheckCheck,
  Crown,
  Eye,
  FileDiff,
  FileMinus2,
  FilePen,
  FilePlus2,
  FileSignature,
  FileWarning,
  FolderGit2,
  GitCommitHorizontal,
  KeyRound,
  Mail,
  RefreshCw,
  ShieldCheck,
  Sparkles,
  Square,
  Trophy,
  UserCheck,
  UserPlus,
  Users,
  X,
} from 'lucide-react';
import {
  Avatar,
  Button,
  Checkbox,
  Field,
  IconButton,
  Input,
  Pill,
  Switch,
  Textarea,
  Tooltip,
  toast,
} from '@noirlang/components';
import type {
  AiProvider,
  CoAuthor,
  ContributorStats,
  GitSettings,
  HistoryStats,
  InstalledEditor,
  RepoInfo,
  WorktreeFile,
} from '../types';
import { api, isTauri } from '../api';
import {
  cancelAmend,
  finishCommit,
  selectedFiles,
  updateComposer,
  useComposer,
  withCoAuthors,
} from '../lib/composer';
import { humanizeBackendError } from '../lib/format';
import { EditorBrandIcon, FileTypeIcon } from './Icons';

function worktreeStatusBadge(file: WorktreeFile): {
  code: string;
  color: string;
  label: string;
  icon: typeof FilePen;
} {
  if (file.conflicted) {
    return { code: '!', color: 'var(--nc-orange)', label: 'Çakışmalı', icon: FileWarning };
  }
  const s = (file.status || '').toLowerCase();
  if (s.includes('new') || s.includes('added') || s.includes('untracked')) {
    return { code: 'A', color: 'var(--nc-green)', label: 'Yeni', icon: FilePlus2 };
  }
  if (s.includes('deleted')) {
    return { code: 'D', color: 'var(--nc-red)', label: 'Silindi', icon: FileMinus2 };
  }
  if (s.includes('renamed')) {
    return { code: 'R', color: 'var(--nc-cyan)', label: 'Ad Değişti', icon: ArrowRightLeft };
  }
  return { code: 'M', color: 'var(--nc-yellow)', label: 'Değişti', icon: FilePen };
}

export const SidebarPane = memo(function SidebarPane({
  repo,
  editors,
  worktree,
  activeWorktreeFile,
  onPreviewWorktree,
  onRefreshWorktree,
  onOpenConflicts,
  headCommitId,
  branchCount,
  historyStats,
  signedOffBy,
  onChangeSignedOffBy,
  aiProvider,
  aiModelLabel,
  onCommitSucceeded,
  gitSettings,
  contributors,
  activeAuthorFilter,
  onToggleAuthorFilter,
  onOpenPodium,
  smtpEnabled,
}: {
  repo: RepoInfo;
  editors: InstalledEditor[];
  worktree: WorktreeFile[];
  activeWorktreeFile?: string | null;
  onPreviewWorktree: (filePath: string | null) => void;
  onRefreshWorktree: () => void;
  onOpenConflicts: () => void;
  headCommitId: string;
  branchCount: number;
  historyStats: HistoryStats | null;
  signedOffBy: boolean;
  onChangeSignedOffBy: (value: boolean) => void;
  aiProvider: AiProvider;
  aiModelLabel: string;
  onCommitSucceeded: () => void;
  gitSettings: GitSettings | null;
  contributors: ContributorStats[];
  activeAuthorFilter: string | null;
  onToggleAuthorFilter: (name: string) => void;
  onOpenPodium: () => void;
  smtpEnabled: boolean;
}) {
  // The composer store isolates keystrokes: HistoryPane & DetailPane never re-render while typing
  const [composer, update] = useComposer(repo.path);
  const { message: commitMessage, coAuthors, identity: overrideIdentity, choices, amend } = composer;
  const signCommit = composer.signCommit ?? Boolean(gitSettings?.gpg_sign_enabled);
  const gpgKey = composer.gpgKey ?? gitSettings?.current_signing_key ?? '';
  const selectedPaths = useMemo(() => selectedFiles(worktree, choices), [worktree, choices]);

  const setCommitMessage = (message: string) => update({ message });
  const addCoAuthor = (ca: CoAuthor) => {
    if (!coAuthors.some((x) => x.email.toLowerCase() === ca.email.toLowerCase())) {
      update({ coAuthors: [...coAuthors, ca] });
    }
    setCoAuthorInput('');
  };
  const chooseAll = (value: boolean) =>
    update({ choices: Object.fromEntries(worktree.map((f) => [f.path, value])) });

  const [coAuthorInput, setCoAuthorInput] = useState('');
  const [contribFilter, setContribFilter] = useState('');
  const [aiBusy, setAiBusy] = useState(false);
  const [commitBusy, setCommitBusy] = useState(false);
  const [smtpBusy, setSmtpBusy] = useState(false);

  const [showAllWorktree, setShowAllWorktree] = useState(false);

  // HEAD moved (new commit, other branch): amending would now hit a different commit.
  useEffect(() => {
    if (amend && headCommitId && amend.id !== headCommitId) cancelAmend(repo.path);
  }, [amend, headCommitId, repo.path]);

  const conflicts = useMemo(() => worktree.filter((f) => f.conflicted), [worktree]);

  const coAuthorSuggestions = useMemo(() => {
    const raw = coAuthorInput.trim();
    if (!raw.startsWith('@') && raw.length < 2) return [];
    const q = raw.replace(/^@/, '').toLowerCase();
    const list: CoAuthor[] = [];
    for (const c of contributors) {
      if (!q || c.name.toLowerCase().includes(q) || c.email.toLowerCase().includes(q)) {
        if (!coAuthors.some((existing) => existing.email.toLowerCase() === c.email.toLowerCase())) {
          list.push({ name: c.name, email: c.email });
        }
      }
      if (list.length >= 6) break;
    }
    if (q && !q.includes(' ') && list.length === 0) {
      list.push({ name: q, email: `${q}@users.noreply.github.com` });
    }
    return list;
  }, [coAuthorInput, contributors, coAuthors]);

  const filteredContributors = useMemo(() => {
    const q = contribFilter.trim().toLowerCase();
    return contributors
      .filter((c) => !q || c.name.toLowerCase().includes(q) || c.email.toLowerCase().includes(q))
      .slice(0, 8);
  }, [contributors, contribFilter]);

  async function handleGenerateAi() {
    if (!isTauri()) return;
    setAiBusy(true);
    try {
      const paths = Array.from(selectedPaths);
      let msg = '';
      if (aiProvider === 'gemini') {
        msg = await api.generateAiCommitMessageGemini(paths, aiModelLabel || null, null);
      } else if (aiProvider === 'lmstudio') {
        msg = await api.generateAiCommitMessageLmStudio(paths, aiModelLabel || null);
      } else {
        msg = await api.generateAiCommitMessage(paths, aiModelLabel || null);
      }
      updateComposer(repo.path, { message: msg.trim() });
      toast({ title: 'AI commit mesajı hazır', tone: 'success' });
    } catch (err) {
      toast.error('AI mesajı üretilemedi', humanizeBackendError(err));
    } finally {
      setAiBusy(false);
    }
  }

  async function handleCommitSubmit() {
    const paths = Array.from(selectedPaths);
    if (commitBusy || !commitMessage.trim() || (paths.length === 0 && !amend)) return;
    const repoPath = repo.path;
    setCommitBusy(true);
    try {
      const fullMessage = withCoAuthors(commitMessage, coAuthors);
      // A rename is only complete together with the removal of the old path.
      const renamedFrom = worktree
        .filter((f) => f.old_path && selectedPaths.has(f.path))
        .map((f) => f.old_path as string);

      let authorName: string | undefined;
      let authorEmail: string | undefined;
      if (overrideIdentity) {
        const match = gitSettings?.identities.find(
          (id) => `${id.name} <${id.email}>` === overrideIdentity,
        );
        if (match) {
          authorName = match.name;
          authorEmail = match.email;
        }
      }

      const res = await api.commitChanges({
        paths: [...paths, ...renamedFrom],
        message: fullMessage,
        authorName: authorName ?? null,
        authorEmail: authorEmail ?? null,
        gpgKey: gpgKey || null,
        signCommit,
        signedOffBy,
        amend: Boolean(amend),
      });

      toast({
        title: amend ? 'Commit güncellendi' : 'Commit oluşturuldu',
        body: res,
        tone: 'success',
      });
      finishCommit(repoPath, paths);
      onCommitSucceeded();
    } catch (err) {
      toast.error('Commit başarısız', humanizeBackendError(err));
    } finally {
      setCommitBusy(false);
    }
  }

  async function handleSendPatchEmail() {
    setSmtpBusy(true);
    try {
      const msg = await api.sendPatchEmail();
      toast({ title: 'Yama e-postası gönderildi', body: msg, tone: 'success' });
    } catch (err) {
      toast.error('E-posta gönderilemedi', humanizeBackendError(err));
    } finally {
      setSmtpBusy(false);
    }
  }

  return (
    <aside className="panel-rail panel-scroll" aria-label="Çalışma Alanı ve İşlem Paneli">
      {/* Repo Summary & External Editors */}
      <section className="rail-section">
        <div className="rail-section-head">
          <h2 className="rail-title" style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}>
            <FolderGit2 size={13} style={{ color: 'var(--nc-accent)' }} />
            Depo
          </h2>
          <span className="mono" style={{ fontSize: 11.5, color: 'var(--nc-dim)' }}>
            {branchCount} dal
            {historyStats && ` · ${historyStats.commitCount}${historyStats.truncated ? '+' : ''} commit`}
          </span>
        </div>
        <div className="mono trunc" style={{ fontSize: 11.5, color: 'var(--nc-dim)' }} title={repo.path}>
          {repo.path}
        </div>
        {editors.length > 0 && (
          <div className="editor-chips">
            {editors.map((ed) => (
              <button
                key={ed.id}
                type="button"
                className="editor-chip-btn"
                title={`${ed.name} ile aç`}
                onClick={async () => {
                  try {
                    await api.openInEditor(ed.id);
                  } catch (err) {
                    toast.error(`${ed.name} açılamadı`, humanizeBackendError(err));
                  }
                }}
              >
                <EditorBrandIcon editorId={ed.id} size={14} />
                {ed.name}
              </button>
            ))}
          </div>
        )}
      </section>

      {/* Worktree Changes & Staging */}
      <section className="rail-section">
        <div className="rail-section-head">
          <h2
            className="rail-title"
            style={{ display: 'inline-flex', alignItems: 'center', gap: 6, whiteSpace: 'nowrap' }}
          >
            <FileDiff size={13} style={{ color: 'var(--nc-cyan)' }} />
            Değişenler ({worktree.length})
          </h2>
          <div style={{ display: 'flex', alignItems: 'center', gap: 2 }}>
            {worktree.length > 0 && (
              <>
                <Button
                  tone="quiet"
                  size="sm"
                  onClick={() => chooseAll(true)}
                >
                  <CheckCheck size={12} />
                  Tümü
                </Button>
                <Button tone="quiet" size="sm" onClick={() => chooseAll(false)}>
                  <Square size={12} />
                  Hiçbiri
                </Button>
                <IconButton
                  label="Tüm çalışma alanı farkını gör"
                  size="sm"
                  tone="quiet"
                  onClick={() => onPreviewWorktree(null)}
                >
                  <Eye size={13} />
                </IconButton>
              </>
            )}
            <Tooltip content="Çalışma alanını yenile">
              <IconButton label="Yenile" size="sm" tone="quiet" onClick={onRefreshWorktree}>
                <RefreshCw size={13} />
              </IconButton>
            </Tooltip>
          </div>
        </div>

        {conflicts.length > 0 && (
          <div className="banner-strip" data-tone="warn">
            <span style={{ display: 'inline-flex', alignItems: 'center', gap: 6, fontSize: 12.5 }}>
              <AlertTriangle size={14} style={{ color: 'var(--nc-orange)' }} />
              {conflicts.length} çakışmalı dosya
            </span>
            <Button tone="secondary" size="sm" onClick={onOpenConflicts}>
              Çöz
            </Button>
          </div>
        )}

        {worktree.length === 0 ? (
          <div style={{ fontSize: 12.5, color: 'var(--nc-dim)', padding: '2px 0' }}>
            Çalışma alanı temiz. Değişiklik yapıldığında burada listelenir.
          </div>
        ) : (
          <div className="worktree-list">
            {(showAllWorktree || worktree.length <= 80 ? worktree : worktree.slice(0, 80)).map(
              (file) => {
                const badge = worktreeStatusBadge(file);
                const StatusIcon = badge.icon;
                const checked = selectedPaths.has(file.path);
                const isInspecting = activeWorktreeFile === file.path;
                return (
                  <div
                    key={file.path}
                    className="worktree-row"
                    data-active={isInspecting ? 'true' : undefined}
                  >
                    <Checkbox
                      checked={checked}
                      onChange={(next) => update({ choices: { ...choices, [file.path]: next } })}
                      label={`${file.path} (${badge.label})`}
                    />
                    <button
                      type="button"
                      className="worktree-file-btn"
                      title={`${file.path} farkını görüntüle`}
                      onClick={() => onPreviewWorktree(file.path)}
                    >
                      <FileTypeIcon filePath={file.path} size={13} />
                      <span className="mono trunc" style={{ flex: 1 }}>
                        {file.path}
                      </span>
                      <span
                        style={{
                          display: 'inline-flex',
                          alignItems: 'center',
                          gap: 2,
                          color: badge.color,
                          fontSize: 11,
                          fontWeight: 650,
                          flexShrink: 0,
                        }}
                      >
                        <StatusIcon size={12} />
                        <span className="mono">{badge.code}</span>
                      </span>
                    </button>
                  </div>
                );
              },
            )}
            {worktree.length > 80 && !showAllWorktree && (
              <Button
                tone="quiet"
                size="sm"
                onClick={() => setShowAllWorktree(true)}
                style={{ justifyContent: 'center', marginTop: 4 }}
              >
                Tüm dosyaları göster (+{worktree.length - 80})
              </Button>
            )}
          </div>
        )}
      </section>

      {/* Commit Composer + AI Generator */}
      <section className="rail-section">
        <div className="rail-section-head">
          <h2 className="rail-title" style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}>
            <GitCommitHorizontal size={13} style={{ color: 'var(--nc-magenta)' }} />
            {amend ? 'Commit Düzenle' : 'Commit Oluştur'}
          </h2>
          <Tooltip content={`${aiProvider} (${aiModelLabel || 'varsayılan'}) ile mesaj üret`}>
            <Button
              tone="secondary"
              size="sm"
              busy={aiBusy}
              disabled={worktree.length === 0 && !amend}
              onClick={handleGenerateAi}
            >
              <Sparkles size={13} />
              AI Üret
            </Button>
          </Tooltip>
        </div>

        {amend && (
          <div className="banner-strip" data-tone="accent" style={{ padding: '7px 10px' }}>
            <span className="mono trunc" style={{ fontSize: 12 }}>
              Amend: {amend.short_id}
            </span>
            <Button
              tone="quiet"
              size="sm"
              onClick={() => cancelAmend(repo.path)}
            >
              Vazgeç
            </Button>
          </div>
        )}

        <Textarea
          rows={3}
          value={commitMessage}
          onChange={(e) => setCommitMessage(e.target.value)}
          onKeyDown={(e) => {
            if ((e.ctrlKey || e.metaKey) && e.key === 'Enter') {
              e.preventDefault();
              void handleCommitSubmit();
            }
          }}
          placeholder="Özet mesajı yazın (Ctrl+Enter ile commitleyin)..."
          aria-label="Commit mesajı"
          style={{ fontSize: 13 }}
        />

        {/* Co-authors */}
        <div className="coauthor-box" style={{ display: 'grid', gap: 6 }}>
          <div style={{ display: 'flex', gap: 6 }}>
            <Input
              value={coAuthorInput}
              onChange={(e) => setCoAuthorInput(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === 'Enter' && coAuthorSuggestions.length > 0) {
                  e.preventDefault();
                  addCoAuthor(coAuthorSuggestions[0]);
                }
              }}
              placeholder="Ortak yazar (@kullanıcı)"
              aria-label="Ortak yazar ekle"
              style={{ height: 32, fontSize: 12.5 }}
            />
            <Tooltip content="Ortak yazar ekle">
              <IconButton
                label="Ortak yazar ekle"
                size="sm"
                tone="secondary"
                onClick={() => {
                  const raw = coAuthorInput.trim();
                  const fullMatch = raw.match(/^(.+?)\s*<([^>]+)>$/);
                  const candidate = fullMatch
                    ? { name: fullMatch[1].trim(), email: fullMatch[2].trim() }
                    : coAuthorSuggestions[0];
                  if (candidate) addCoAuthor(candidate);
                }}
              >
                <UserPlus size={14} />
              </IconButton>
            </Tooltip>
          </div>

          {coAuthorSuggestions.length > 0 && (
            <div className="coauthor-suggestions nc-glass-strong">
              {coAuthorSuggestions.map((sug) => (
                <button
                  key={sug.email}
                  type="button"
                  className="coauthor-suggestion-btn"
                  onClick={() => addCoAuthor(sug)}
                >
                  <strong>{sug.name}</strong>
                  <span className="mono" style={{ fontSize: 11, color: 'var(--nc-dim)' }}>
                    {sug.email}
                  </span>
                </button>
              ))}
            </div>
          )}

          {coAuthors.length > 0 && (
            <div className="coauthor-tag-list">
              {coAuthors.map((ca) => (
                <span key={ca.email} className="tag-chip">
                  <span className="trunc" style={{ maxWidth: 180 }}>
                    {ca.name}
                  </span>
                  <button
                    type="button"
                    className="tag-chip-remove"
                    aria-label={`${ca.name} etiketini kaldır`}
                    onClick={() => update({ coAuthors: coAuthors.filter((x) => x.email !== ca.email) })}
                  >
                    <X size={11} />
                  </button>
                </span>
              ))}
            </div>
          )}
        </div>

        {/* Identity, GPG, Signed-off-by */}
        <details style={{ fontSize: 12.5, color: 'var(--nc-dim)' }}>
          <summary style={{ cursor: 'pointer', padding: '2px 0', color: 'var(--nc-fg)', display: 'flex', alignItems: 'center', gap: 6 }}>
            <KeyRound size={12} />
            <span style={{ flex: 1 }}>Kimlik, GPG İmza ve Seçenekler</span>
            {signCommit && <Pill tone="green">GPG</Pill>}
            {signedOffBy && <Pill tone="cyan">SO</Pill>}
          </summary>
          <div style={{ display: 'grid', gap: 10, paddingTop: 8 }}>
            {gitSettings && gitSettings.identities.length > 0 && (
              <Field
                label={
                  <span style={{ display: 'inline-flex', alignItems: 'center', gap: 5 }}>
                    <UserCheck size={12} /> Yazar Kimliği
                  </span>
                }
              >
                <select
                  className="nc-select nc-select-sm"
                  value={overrideIdentity}
                  onChange={(e) => update({ identity: e.target.value })}
                >
                  <option value="">
                    Varsayılan ({gitSettings.current_name || 'Ayarlı değil'})
                  </option>
                  {gitSettings.identities.map((id) => {
                    const val = `${id.name} <${id.email}>`;
                    return (
                      <option key={val} value={val}>
                        {val}
                      </option>
                    );
                  })}
                </select>
              </Field>
            )}

            {gitSettings && gitSettings.gpg_keys.length > 0 && (
              <Field
                label={
                  <span style={{ display: 'inline-flex', alignItems: 'center', gap: 5 }}>
                    <KeyRound size={12} /> GPG Anahtarı
                  </span>
                }
              >
                <select
                  className="nc-select nc-select-sm"
                  value={gpgKey}
                  onChange={(e) => update({ gpgKey: e.target.value })}
                >
                  <option value="">Otomatik / Varsayılan</option>
                  {gpgKey && !gitSettings.gpg_keys.some((k) => k.key_id === gpgKey) && (
                    <option value={gpgKey}>{gpgKey}</option>
                  )}
                  {gitSettings.gpg_keys.map((k) => (
                    <option key={k.key_id} value={k.key_id}>
                      {k.key_id.slice(-8)} · {k.uid}
                    </option>
                  ))}
                </select>
              </Field>
            )}

            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
              <span style={{ display: 'inline-flex', alignItems: 'center', gap: 5 }}>
                <ShieldCheck size={13} /> GPG ile imzala
              </span>
              <Switch checked={signCommit} onChange={(value) => update({ signCommit: value })} label="GPG ile imzala" />
            </div>

            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
              <span style={{ display: 'inline-flex', alignItems: 'center', gap: 5 }}>
                <FileSignature size={13} /> Signed-off-by ekle
              </span>
              <Switch checked={signedOffBy} onChange={onChangeSignedOffBy} label="Signed-off-by ekle" />
            </div>
          </div>
        </details>

        <div style={{ display: 'flex', gap: 6 }}>
          <Button
            tone="primary"
            style={{ flex: 1 }}
            busy={commitBusy}
            disabled={!commitMessage.trim() || (selectedPaths.size === 0 && !amend)}
            onClick={() => void handleCommitSubmit()}
          >
            <Check size={15} />
            {amend
              ? selectedPaths.size > 0
                ? `Commit Güncelle (+${selectedPaths.size} dosya)`
                : 'Commit Mesajını Güncelle'
              : `Commit (${selectedPaths.size})`}
          </Button>
          {smtpEnabled && (
            <Tooltip content="Son commit'i SMTP yama e-postası olarak gönder">
              <IconButton
                label="Yama E-postası Gönder"
                tone="secondary"
                disabled={smtpBusy}
                onClick={handleSendPatchEmail}
              >
                <Mail size={15} />
              </IconButton>
            </Tooltip>
          )}
        </div>
      </section>

      {/* Contributors */}
      <section className="rail-section">
        <div className="rail-section-head">
          <h2
            className="rail-title"
            style={{ display: 'inline-flex', alignItems: 'center', gap: 6, whiteSpace: 'nowrap' }}
          >
            <Users size={13} style={{ color: 'var(--nc-orange)' }} />
            Katkıcılar ({contributors.length})
          </h2>
          <Button tone="quiet" size="sm" onClick={onOpenPodium}>
            <Trophy size={13} />
            Podyum
          </Button>
        </div>

        {contributors.length > 5 && (
          <Input
            value={contribFilter}
            onChange={(e) => setContribFilter(e.target.value)}
            placeholder="Yazar filtrele..."
            aria-label="Katkıda bulunan filtrele"
            style={{ height: 30, fontSize: 12 }}
          />
        )}

        <div style={{ display: 'grid', gap: 3 }}>
          {filteredContributors.map((c, idx) => {
            const active = activeAuthorFilter === c.name;
            return (
              <button
                key={c.email || c.name}
                type="button"
                className="nc-menu-item"
                style={{
                  height: 34,
                  borderRadius: 8,
                  padding: '0 8px',
                  fontSize: 12.5,
                  background: active
                    ? 'color-mix(in oklab, var(--nc-accent) 14%, transparent)'
                    : undefined,
                }}
                onClick={() => onToggleAuthorFilter(c.name)}
              >
                <Avatar name={c.name} size={22} />
                <span className="trunc" style={{ flex: 1 }}>
                  {c.name}
                </span>
                {idx === 0 && <Crown size={12} style={{ color: 'var(--nc-yellow)', flexShrink: 0 }} />}
                <Pill tone={active ? 'green' : 'dim'}>{c.count}</Pill>
              </button>
            );
          })}
        </div>
      </section>
    </aside>
  );
});
