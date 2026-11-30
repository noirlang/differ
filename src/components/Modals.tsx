import { useEffect, useState } from 'react';
import { Award, CheckCircle2, Crown, GitBranch, GitMerge, GitPullRequest, Keyboard, Medal, Pencil, ShieldAlert, XCircle } from 'lucide-react';
import {
  Avatar,
  Button,
  Confirm,
  Dialog,
  Empty,
  Field,
  Input,
  Kbd,
  Pill,
  Switch,
  Textarea,
  toast,
} from '@noirlang/components';
import type {
  BranchInfo,
  ContributorStats,
  DiffFile,
  PrCreateContext,
} from '../types';
import { api } from '../api';
import { formatRelativeTime, humanizeBackendError } from '../lib/format';
import { DiffFileCard } from './DiffBlock';

export function BranchCreateDialog({
  open,
  onClose,
  currentBranch,
  branches,
  onCreated,
}: {
  open: boolean;
  onClose: () => void;
  currentBranch: string;
  branches: BranchInfo[];
  onCreated: () => void;
}) {
  const [name, setName] = useState('');
  const [startPoint, setStartPoint] = useState(currentBranch);
  const [checkout, setCheckout] = useState(true);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (open) {
      setName('');
      setStartPoint(currentBranch);
      setCheckout(true);
    }
  }, [open, currentBranch]);

  async function handleSubmit(e: React.FormEvent) {
    e.preventDefault();
    if (!name.trim()) return;
    setBusy(true);
    try {
      const msg = await api.createBranch(name.trim(), startPoint || null, checkout);
      toast({ title: 'Dal oluşturuldu', body: msg, tone: 'success' });
      onCreated();
      onClose();
    } catch (err) {
      toast.error('Dal oluşturulamadı', humanizeBackendError(err));
    } finally {
      setBusy(false);
    }
  }

  return (
    <Dialog
      open={open}
      onClose={onClose}
      title={
        <span style={{ display: 'inline-flex', alignItems: 'center', gap: 8 }}>
          <GitBranch size={17} style={{ color: 'var(--nc-accent)' }} />
          Yeni Dal Oluştur
        </span>
      }
      size="sm"
      closeLabel="Kapat"
    >
      <form onSubmit={handleSubmit} style={{ display: 'grid', gap: 14 }}>
        <Field label="Dal Adı">
          <Input
            value={name}
            onChange={(e) => setName(e.target.value)}
            placeholder="ozellik/yeni-arayuz"
            autoFocus
          />
        </Field>
        <Field label="Başlangıç Noktası">
          <select
            className="nc-select"
            value={startPoint}
            onChange={(e) => setStartPoint(e.target.value)}
          >
            {branches
              .filter((b) => !b.is_tag)
              .map((b) => (
                <option key={`${b.is_remote ? 'r' : 'l'}-${b.name}`} value={b.name}>
                  {b.name}
                </option>
              ))}
          </select>
        </Field>
        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
          <span>Oluşturduktan sonra bu dala geç</span>
          <Switch checked={checkout} onChange={setCheckout} label="Dal geç" />
        </div>
        <div className="nc-dialog-foot">
          <Button tone="quiet" type="button" onClick={onClose}>
            İptal
          </Button>
          <Button tone="primary" type="submit" busy={busy} disabled={!name.trim()}>
            <GitBranch size={14} />
            Oluştur
          </Button>
        </div>
      </form>
    </Dialog>
  );
}

export function BranchRenameDialog({
  branchName,
  onClose,
  onRenamed,
}: {
  branchName: string | null;
  onClose: () => void;
  onRenamed: () => void;
}) {
  const [newName, setNewName] = useState('');
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    setNewName(branchName || '');
  }, [branchName]);

  async function handleSubmit(e: React.FormEvent) {
    e.preventDefault();
    if (!branchName || !newName.trim()) return;
    setBusy(true);
    try {
      const msg = await api.renameBranch(branchName, newName.trim());
      toast({ title: 'Dal yeniden adlandırıldı', body: msg, tone: 'success' });
      onRenamed();
      onClose();
    } catch (err) {
      toast.error('Yeniden adlandırılamadı', humanizeBackendError(err));
    } finally {
      setBusy(false);
    }
  }

  return (
    <Dialog
      open={Boolean(branchName)}
      onClose={onClose}
      title={
        <span style={{ display: 'inline-flex', alignItems: 'center', gap: 8 }}>
          <Pencil size={16} style={{ color: 'var(--nc-cyan)' }} />
          Dalı Yeniden Adlandır
        </span>
      }
      description={branchName ? `Mevcut ad: ${branchName}` : undefined}
      size="sm"
      closeLabel="Kapat"
    >
      <form onSubmit={handleSubmit} style={{ display: 'grid', gap: 14 }}>
        <Field label="Yeni Dal Adı">
          <Input value={newName} onChange={(e) => setNewName(e.target.value)} autoFocus />
        </Field>
        <div className="nc-dialog-foot">
          <Button tone="quiet" type="button" onClick={onClose}>
            İptal
          </Button>
          <Button tone="primary" type="submit" busy={busy} disabled={!newName.trim()}>
            Kaydet
          </Button>
        </div>
      </form>
    </Dialog>
  );
}

export function MergeDialog({
  open,
  onClose,
  currentBranch,
  branches,
  onMerged,
  onConflictsDetected,
}: {
  open: boolean;
  onClose: () => void;
  currentBranch: string;
  branches: BranchInfo[];
  onMerged: () => void;
  onConflictsDetected: () => void;
}) {
  const localNames = branches.filter((b) => !b.is_remote && !b.is_tag).map((b) => b.name);
  const [source, setSource] = useState(currentBranch);
  const [target, setTarget] = useState(localNames.find((n) => n !== currentBranch) || currentBranch);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (open) {
      setSource(currentBranch);
      setTarget(localNames.find((n) => n !== currentBranch) || currentBranch);
    }
  }, [open, currentBranch]);

  async function handleMerge(e: React.FormEvent) {
    e.preventDefault();
    if (!source || !target || source === target) return;
    setBusy(true);
    try {
      const msg = await api.mergeBranches(source, target);
      toast({ title: 'Birleştirme başarılı', body: msg, tone: 'success' });
      onMerged();
      onClose();
    } catch (err) {
      const text = humanizeBackendError(err);
      if (text.toLowerCase().includes('conflict')) {
        toast.error('Çakışma algılandı', 'Birleştirme çakışmalarını çözebilirsiniz.');
        onClose();
        onConflictsDetected();
      } else {
        toast.error('Birleştirme başarısız', text);
      }
    } finally {
      setBusy(false);
    }
  }

  return (
    <Dialog
      open={open}
      onClose={onClose}
      title={
        <span style={{ display: 'inline-flex', alignItems: 'center', gap: 8 }}>
          <GitMerge size={17} style={{ color: 'var(--nc-magenta)' }} />
          Dalları Birleştir
        </span>
      }
      size="sm"
      closeLabel="Kapat"
    >
      <form onSubmit={handleMerge} style={{ display: 'grid', gap: 14 }}>
        <Field label="Kaynak Dal (Değişikliklerin geleceği dal)">
          <select className="nc-select" value={source} onChange={(e) => setSource(e.target.value)}>
            {localNames.map((n) => (
              <option key={n} value={n}>
                {n}
              </option>
            ))}
          </select>
        </Field>
        <Field label="Hedef Dal (İçine birleştirilecek dal)">
          <select className="nc-select" value={target} onChange={(e) => setTarget(e.target.value)}>
            {localNames.map((n) => (
              <option key={n} value={n}>
                {n}
              </option>
            ))}
          </select>
        </Field>
        <div className="nc-dialog-foot">
          <Button tone="quiet" type="button" onClick={onClose}>
            İptal
          </Button>
          <Button
            tone="primary"
            type="submit"
            busy={busy}
            disabled={!source || !target || source === target}
          >
            <GitMerge size={14} />
            Birleştir
          </Button>
        </div>
      </form>
    </Dialog>
  );
}

export function ConflictDialog({
  open,
  onClose,
  onResolved,
}: {
  open: boolean;
  onClose: () => void;
  onResolved: () => void;
}) {
  const [files, setFiles] = useState<string[]>([]);
  const [selectedFile, setSelectedFile] = useState<string | null>(null);
  const [conflictDiff, setConflictDiff] = useState<DiffFile | null>(null);
  const [busy, setBusy] = useState(false);
  const [abortConfirmOpen, setAbortConfirmOpen] = useState(false);

  async function refreshConflicts() {
    try {
      const list = await api.getMergeConflicts();
      setFiles(list);
      if (list.length > 0) {
        const target = list.includes(selectedFile || '') ? selectedFile! : list[0];
        setSelectedFile(target);
        const diff = await api.getConflictDiff(target);
        setConflictDiff(diff);
      } else {
        setSelectedFile(null);
        setConflictDiff(null);
      }
    } catch (err) {
      toast.error('Çakışmalar okunamadı', humanizeBackendError(err));
    }
  }

  useEffect(() => {
    if (open) void refreshConflicts();
  }, [open]);

  async function handleSelectConflictFile(path: string) {
    setSelectedFile(path);
    try {
      const diff = await api.getConflictDiff(path);
      setConflictDiff(diff);
    } catch (err) {
      toast.error('Çakışma farkı yüklenemedi', humanizeBackendError(err));
    }
  }

  async function handleResolveAll(side: 'ours' | 'theirs') {
    setBusy(true);
    try {
      const msg = await api.resolveConflicts(side);
      toast({ title: 'Çakışmalar çözüldü', body: msg, tone: 'success' });
      onResolved();
      onClose();
    } catch (err) {
      toast.error('Çözüm uygulanamadı', humanizeBackendError(err));
    } finally {
      setBusy(false);
    }
  }

  async function handleAbort() {
    setBusy(true);
    try {
      const msg = await api.abortInProgress();
      toast({ title: 'Birleştirme iptal edildi', body: msg, tone: 'info' });
      setAbortConfirmOpen(false);
      onResolved();
      onClose();
    } catch (err) {
      toast.error('İptal edilemedi', humanizeBackendError(err));
    } finally {
      setBusy(false);
    }
  }

  return (
    <>
      <Dialog
        open={open}
        onClose={onClose}
        title={
          <span style={{ display: 'inline-flex', alignItems: 'center', gap: 8 }}>
            <ShieldAlert size={17} style={{ color: 'var(--nc-orange)' }} />
            Çakışma Çözümü
          </span>
        }
        description={`${files.length} dosyada çakışma bulunuyor`}
        size="lg"
        closeLabel="Kapat"
        footer={
          <div style={{ display: 'flex', justifyContent: 'space-between', width: '100%', gap: 8, flexWrap: 'wrap' }}>
            <Button tone="danger" onClick={() => setAbortConfirmOpen(true)} disabled={busy}>
              <XCircle size={14} />
              Birleştirmeyi İptal Et
            </Button>
            <div style={{ display: 'flex', gap: 8 }}>
              <Button tone="secondary" busy={busy} onClick={() => handleResolveAll('ours')}>
                Bizimkini Tut (Ours)
              </Button>
              <Button tone="primary" busy={busy} onClick={() => handleResolveAll('theirs')}>
                <CheckCircle2 size={14} />
                Geleni Kabul Et (Theirs)
              </Button>
            </div>
          </div>
        }
      >
        {files.length === 0 ? (
          <Empty icon={<ShieldAlert size={22} />} title="Çözülecek çakışma kalmadı" />
        ) : (
          <div style={{ display: 'grid', gap: 12 }}>
            <div style={{ display: 'flex', flexWrap: 'wrap', gap: 6 }}>
              {files.map((fp) => (
                <Button
                  key={fp}
                  size="sm"
                  tone={selectedFile === fp ? 'primary' : 'secondary'}
                  onClick={() => void handleSelectConflictFile(fp)}
                >
                  <span className="mono">{fp}</span>
                </Button>
              ))}
            </div>
            {conflictDiff && (
              <div style={{ maxHeight: '46dvh', overflowY: 'auto' }}>
                <DiffFileCard
                  file={conflictDiff}
                  viewMode="split"
                  collapsed={false}
                  onToggleCollapse={() => {}}
                />
              </div>
            )}
          </div>
        )}
      </Dialog>

      <Confirm
        open={abortConfirmOpen}
        onClose={() => setAbortConfirmOpen(false)}
        onConfirm={handleAbort}
        title="Birleştirmeyi iptal etmek istiyor musunuz?"
        confirmLabel="Evet, İptal Et"
        cancelLabel="Vazgeç"
        danger
        busy={busy}
      >
        Devam eden birleştirme veya cherry-pick işlemi geri alınacaktır.
      </Confirm>
    </>
  );
}

export function ContributorsDialog({
  open,
  onClose,
  contributors,
  onSelectAuthor,
}: {
  open: boolean;
  onClose: () => void;
  contributors: ContributorStats[];
  onSelectAuthor: (name: string) => void;
}) {
  const top3 = contributors.slice(0, 3);

  return (
    <Dialog
      open={open}
      onClose={onClose}
      title={
        <span style={{ display: 'inline-flex', alignItems: 'center', gap: 8 }}>
          <Crown size={17} style={{ color: 'var(--nc-yellow)' }} />
          Katkıda Bulunanlar Podyumu
        </span>
      }
      size="lg"
      closeLabel="Kapat"
    >
      <div style={{ display: 'grid', gap: 16 }}>
        {top3.length > 0 && (
          <div className="podium-grid">
            {top3.map((c, idx) => (
              <div
                key={c.email || c.name}
                className="nc-card"
                style={{
                  padding: 14,
                  display: 'grid',
                  gap: 6,
                  justifyItems: 'center',
                  textAlign: 'center',
                }}
              >
                <Pill tone={idx === 0 ? 'yellow' : idx === 1 ? 'cyan' : 'orange'}>
                  {idx === 0 ? <Crown size={12} /> : idx === 1 ? <Medal size={12} /> : <Award size={12} />} #{idx + 1}
                </Pill>
                <Avatar name={c.name} size={40} />
                <strong style={{ color: 'var(--nc-bright)', fontSize: 14 }}>{c.name}</strong>
                <span className="mono" style={{ fontSize: 12.5, color: 'var(--nc-accent)' }}>
                  {c.count} commit
                </span>
              </div>
            ))}
          </div>
        )}

        <div style={{ maxHeight: 280, overflowY: 'auto', display: 'grid', gap: 4 }}>
          {contributors.map((c, i) => (
            <button
              key={c.email || c.name}
              type="button"
              className="nc-menu-item"
              style={{ height: 42, borderRadius: 10 }}
              onClick={() => {
                onSelectAuthor(c.name);
                onClose();
              }}
            >
              <span className="mono" style={{ width: 28, color: 'var(--nc-dim)', fontSize: 12 }}>
                #{i + 1}
              </span>
              <Avatar name={c.name} size={24} />
              <div style={{ flex: 1, minWidth: 0, display: 'grid' }}>
                <span className="trunc" style={{ fontWeight: 600 }}>
                  {c.name}
                </span>
                <span className="mono trunc" style={{ fontSize: 11, color: 'var(--nc-dim)' }}>
                  {c.email}
                </span>
              </div>
              <span style={{ fontSize: 11.5, color: 'var(--nc-dim)' }}>
                {formatRelativeTime(c.latestTimestamp)}
              </span>
              <Pill tone="green">{c.count}</Pill>
            </button>
          ))}
        </div>
      </div>
    </Dialog>
  );
}

export function CreatePrDialog({
  open,
  onClose,
  onCreated,
}: {
  open: boolean;
  onClose: () => void;
  onCreated: () => void;
}) {
  const [ctx, setCtx] = useState<PrCreateContext | null>(null);
  const [base, setBase] = useState('main');
  const [head, setHead] = useState('');
  const [title, setTitle] = useState('');
  const [body, setBody] = useState('');
  const [draft, setDraft] = useState(false);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (!open) return;
    api
      .getPrCreateContext()
      .then((res) => {
        setCtx(res);
        setBase(res.default_branch || 'main');
        setHead(res.current_branch || '');
      })
      .catch((err) => toast.error('PR bağlamı alınamadı', humanizeBackendError(err)));
  }, [open]);

  async function handleSubmit(e: React.FormEvent) {
    e.preventDefault();
    if (!title.trim() || !head || !base) return;
    setBusy(true);
    try {
      const msg = await api.createGithubPr({ base, head, title: title.trim(), body, draft });
      toast({ title: 'Pull Request oluşturuldu', body: msg, tone: 'success' });
      setTitle('');
      setBody('');
      onCreated();
      onClose();
    } catch (err) {
      toast.error('PR oluşturulamadı', humanizeBackendError(err));
    } finally {
      setBusy(false);
    }
  }

  return (
    <Dialog open={open} onClose={onClose} title="Yeni Pull Request" size="md" closeLabel="Kapat">
      <form onSubmit={handleSubmit} style={{ display: 'grid', gap: 12 }}>
        <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 10 }}>
          <Field label="Kaynak Dal (Head)">
            <select className="nc-select" value={head} onChange={(e) => setHead(e.target.value)}>
              {Array.from(new Set([head, ...(ctx?.branches ?? [])])).filter(Boolean).map((b) => (
                <option key={b} value={b}>
                  {b}
                </option>
              ))}
            </select>
          </Field>
          <Field label="Hedef Dal (Base)">
            <select className="nc-select" value={base} onChange={(e) => setBase(e.target.value)}>
              {(ctx?.branches || [base]).map((b) => (
                <option key={b} value={b}>
                  {b}
                </option>
              ))}
            </select>
          </Field>
        </div>

        <Field label="Başlık">
          <Input
            value={title}
            onChange={(e) => setTitle(e.target.value)}
            placeholder="Değişikliğin kısa özeti"
          />
        </Field>

        <Field label="Açıklama">
          <Textarea
            rows={4}
            value={body}
            onChange={(e) => setBody(e.target.value)}
            placeholder="Ne değişti ve nasıl test edildi?"
          />
        </Field>

        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
          <span>Taslak (Draft PR) olarak aç</span>
          <Switch checked={draft} onChange={setDraft} label="Taslak PR" />
        </div>

        <div className="nc-dialog-foot">
          <Button tone="quiet" type="button" onClick={onClose}>
            İptal
          </Button>
          <Button
            tone="primary"
            type="submit"
            busy={busy}
            disabled={!title.trim() || !head || !base || head === base}
          >
            <GitPullRequest size={14} />
            PR Oluştur
          </Button>
        </div>
      </form>
    </Dialog>
  );
}

export function ShortcutsDialog({ open, onClose }: { open: boolean; onClose: () => void }) {
  const rows: { keys: string[]; label: string }[] = [
    { keys: ['Ctrl', 'K'], label: 'Komut paletini aç' },
    { keys: ['Ctrl', 'F'], label: 'Commit geçmişinde ara' },
    { keys: ['Ctrl', 'O'], label: 'Git deposu aç' },
    { keys: ['Ctrl', 'Enter'], label: 'Commit oluştur / güncelle' },
    { keys: ['Ctrl', 'Shift', 'D'], label: 'Tek Akış / Yan Yana diff değiştir' },
    { keys: ['Ctrl', 'B'], label: 'Sol paneli göster / gizle' },
    { keys: ['Ctrl', '\\'], label: 'Detay panelini göster / gizle' },
    { keys: ['J / K'], label: 'Sonraki / önceki commit' },
    { keys: ['Ctrl', ','], label: 'Ayarlar penceresini aç' },
    { keys: ['?'], label: 'Klavye kısayolları' },
    { keys: ['Esc'], label: 'Açık pencereyi veya aramayı kapat' },
  ];

  return (
    <Dialog
      open={open}
      onClose={onClose}
      title={
        <span style={{ display: 'inline-flex', alignItems: 'center', gap: 8 }}>
          <Keyboard size={17} style={{ color: 'var(--nc-cyan)' }} />
          Klavye Kısayolları
        </span>
      }
      size="sm"
      closeLabel="Kapat"
    >
      <div style={{ display: 'grid', gap: 10 }}>
        {rows.map((r) => (
          <div
            key={r.label}
            style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 12 }}
          >
            <span style={{ fontSize: 13.5 }}>{r.label}</span>
            <span style={{ display: 'inline-flex', gap: 4 }}>
              {r.keys.map((k) => (
                <Kbd key={k}>{k}</Kbd>
              ))}
            </span>
          </div>
        ))}
      </div>
    </Dialog>
  );
}
