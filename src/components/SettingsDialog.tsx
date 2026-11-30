import { useEffect, useState } from 'react';
import {
  CheckCircle2,
  Cpu,
  Download,
  ExternalLink,
  KeyRound,
  Mail,
  Monitor,
  Moon,
  RefreshCw,
  RotateCcw,
  Server,
  SlidersHorizontal,
  Sparkles,
  Sun,
} from 'lucide-react';
import {
  Button,
  Card,
  Dialog,
  Field,
  Input,
  Pill,
  Progress,
  Segmented,
  Slider,
  Switch,
  Tabs,
  toast,
  useTheme,
  type ThemeChoice,
} from '@noirlang/components';
import type {
  AppUpdateInfo,
  DifferSettings,
  GitSettings,
  LmStudioInfo,
  SecretStatus,
  SmtpSettings,
  SystemInfo,
  UpdateProgress,
} from '../types';
import { api, isTauri, onUpdateProgress, openExternalUrl } from '../api';
import { formatBytes, humanizeBackendError } from '../lib/format';
import { flushStorage } from '../lib/storage';
import { SafeMarkdown } from './SafeMarkdown';

/** The saved value must stay selectable even while its provider is offline. */
function withSaved(options: string[], saved: string): string[] {
  return saved && !options.includes(saved) ? [saved, ...options] : options;
}

export function SettingsDialog({
  open,
  onClose,
  appVersion,
  settings,
  onUpdateSettings,
  gitSettings,
  onReloadGitSettings,
  onSmtpSaved,
}: {
  open: boolean;
  onClose: () => void;
  appVersion: string;
  settings: DifferSettings;
  onUpdateSettings: (patch: Partial<DifferSettings>) => void;
  gitSettings: GitSettings | null;
  onReloadGitSettings: () => void;
  onSmtpSaved: (enabled: boolean) => void;
}) {
  const { theme, setTheme } = useTheme();
  const [activeTab, setActiveTab] = useState<'general' | 'ai' | 'smtp' | 'update'>('general');

  // Git identity state
  const [gitName, setGitName] = useState('');
  const [gitEmail, setGitEmail] = useState('');
  const [gitSigningKey, setGitSigningKey] = useState('');
  const [gitGpgSign, setGitGpgSign] = useState(false);
  const [gitBusy, setGitBusy] = useState(false);

  // AI state
  const [sysInfo, setSysInfo] = useState<SystemInfo | null>(null);
  const [lmInfo, setLmInfo] = useState<LmStudioInfo | null>(null);
  const [secrets, setSecrets] = useState<SecretStatus | null>(null);
  const [pullModelName, setPullModelName] = useState('');
  const [geminiApiKey, setGeminiApiKey] = useState('');
  const [geminiModels, setGeminiModels] = useState<string[]>([
    'gemini-2.5-flash',
    'gemini-2.5-pro',
    'gemini-2.0-flash',
  ]);
  const [aiActionBusy, setAiActionBusy] = useState(false);

  // SMTP state
  const [smtp, setSmtp] = useState<SmtpSettings>({
    enabled: false,
    host: '',
    port: 587,
    username: '',
    password: '',
    hasPassword: false,
    fromEmail: '',
    toEmail: '',
    useTls: true,
  });
  const [clearSmtpPassword, setClearSmtpPassword] = useState(false);
  const [smtpBusy, setSmtpBusy] = useState(false);

  // Updater state
  const [updateInfo, setUpdateInfo] = useState<AppUpdateInfo | null>(null);
  const [updateBusy, setUpdateBusy] = useState(false);
  const [downloadProgress, setDownloadProgress] = useState<UpdateProgress | null>(null);
  const [updateReadyToRestart, setUpdateReadyToRestart] = useState(false);

  useEffect(() => {
    if (!open) return;
    if (gitSettings) {
      setGitName(gitSettings.current_name || '');
      setGitEmail(gitSettings.current_email || '');
      setGitSigningKey(gitSettings.current_signing_key || '');
      setGitGpgSign(gitSettings.gpg_sign_enabled);
    }
  }, [open, gitSettings]);

  useEffect(() => {
    if (!open || !isTauri()) return;
    if (activeTab !== 'ai') return;
    if (!sysInfo) void api.getSystemInfo().then(setSysInfo).catch(() => null);
    void api.checkLmStudioStatus().then(setLmInfo).catch(() => null);
    void api
      .getSecretStatus()
      .then((status) => {
        setSecrets(status);
        if (!status.gemini_api_key) return;
        return api.listGeminiModels(null).then((models) => {
          if (models.length > 0) setGeminiModels(models);
        });
      })
      .catch(() => null);
    // sysInfo is only a "loaded once" guard here.
  }, [open, activeTab]);

  // Loaded once per opening: switching tabs must not discard unsaved edits.
  useEffect(() => {
    if (!open || !isTauri()) return;
    onReloadGitSettings();
    void api
      .getSmtpSettings()
      .then((s) => {
        setSmtp({ ...s, password: '' });
        setClearSmtpPassword(false);
      })
      .catch(() => null);
  }, [open, onReloadGitSettings]);

  useEffect(() => {
    if (!open) return;
    const subscription = onUpdateProgress((p) => setDownloadProgress(p));
    return () => void subscription.then((unlisten) => unlisten());
  }, [open]);

  async function handleSaveGit() {
    setGitBusy(true);
    try {
      const msg = await api.saveGitSettings({
        name: gitName,
        email: gitEmail,
        signingKey: gitSigningKey,
        gpgSign: gitGpgSign,
      });
      toast({ title: 'Git ayarları kaydedildi', body: msg, tone: 'success' });
      onReloadGitSettings();
    } catch (err) {
      toast.error('Git ayarları kaydedilemedi', humanizeBackendError(err));
    } finally {
      setGitBusy(false);
    }
  }

  async function handleInstallOllama() {
    setAiActionBusy(true);
    try {
      const msg = await api.installOllama();
      toast({ title: 'Ollama kurulumu', body: msg, tone: 'success' });
      setSysInfo(await api.checkOllamaStatus());
    } catch (err) {
      toast.error('Ollama kurulamadı', humanizeBackendError(err));
    } finally {
      setAiActionBusy(false);
    }
  }

  async function handlePullModel() {
    const model = pullModelName.trim() || sysInfo?.recommended_model || '';
    if (!model) return;
    setAiActionBusy(true);
    try {
      const msg = await api.pullOllamaModel(model);
      toast({ title: 'Model indirildi', body: msg, tone: 'success' });
      const info = await api.checkOllamaStatus();
      setSysInfo(info);
      onUpdateSettings({ aiModel: model });
    } catch (err) {
      toast.error('Model indirilemedi', humanizeBackendError(err));
    } finally {
      setAiActionBusy(false);
    }
  }

  async function handleSaveGeminiKey(apiKey: string) {
    setAiActionBusy(true);
    try {
      await api.saveGeminiApiKey(apiKey);
      setGeminiApiKey('');
      const st = await api.getSecretStatus();
      setSecrets(st);
      toast({
        title: apiKey ? 'Gemini API anahtarı güncellendi' : 'Gemini API anahtarı kaldırıldı',
        tone: 'success',
      });
      if (!apiKey) return;
      const models = await api.listGeminiModels(null).catch(() => []);
      if (models.length > 0) setGeminiModels(models);
    } catch (err) {
      toast.error('API anahtarı kaydedilemedi', humanizeBackendError(err));
    } finally {
      setAiActionBusy(false);
    }
  }

  async function handleSaveSmtp() {
    setSmtpBusy(true);
    try {
      const msg = await api.saveSmtpSettings(smtp, clearSmtpPassword);
      toast({ title: 'SMTP ayarları kaydedildi', body: msg, tone: 'success' });
      setClearSmtpPassword(false);
      setSmtp((prev) => ({ ...prev, password: '', hasPassword: !clearSmtpPassword && (prev.hasPassword || Boolean(prev.password)) }));
      onSmtpSaved(smtp.enabled);
    } catch (err) {
      toast.error('SMTP ayarları kaydedilemedi', humanizeBackendError(err));
    } finally {
      setSmtpBusy(false);
    }
  }

  async function handleCheckUpdate() {
    setUpdateBusy(true);
    try {
      const info = await api.checkAppUpdate();
      setUpdateInfo(info);
      if (!info.hasUpdate) {
        toast({ title: 'Uygulama güncel', body: `Sürüm v${info.currentVersion}`, tone: 'info' });
      }
    } catch (err) {
      toast.error('Güncelleme kontrol edilemedi', humanizeBackendError(err));
    } finally {
      setUpdateBusy(false);
    }
  }

  async function handleInstallUpdate() {
    setUpdateBusy(true);
    setDownloadProgress({ downloaded: 0, total: null });
    try {
      const msg = await api.installUpdate();
      setUpdateReadyToRestart(true);
      toast({ title: 'Güncelleme indirildi', body: msg, tone: 'success' });
    } catch (err) {
      toast.error('Güncelleme başarısız', humanizeBackendError(err));
    } finally {
      setUpdateBusy(false);
    }
  }

  const pct =
    downloadProgress && downloadProgress.total && downloadProgress.total > 0
      ? Math.min(1, downloadProgress.downloaded / downloadProgress.total)
      : undefined;

  return (
    <Dialog open={open} onClose={onClose} title="Ayarlar" size="lg" closeLabel="Kapat">
      <Tabs
        value={activeTab}
        onChange={setActiveTab}
        label="Ayar sekmeleri"
        items={[
          {
            value: 'general',
            label: (
              <span style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}>
                <SlidersHorizontal size={14} />
                Genel
              </span>
            ),
            content: (
              <div style={{ display: 'grid', gap: 16 }}>
                <Card title="Görünüm" description="Tema seçimi ve arayüz yazı ölçeği">
                  <div style={{ display: 'grid', gap: 14 }}>
                    <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 12, flexWrap: 'wrap' }}>
                      <span style={{ fontSize: 13.5, fontWeight: 550 }}>Renk Teması</span>
                      <Segmented<ThemeChoice>
                        size="sm"
                        label="Renk teması"
                        value={theme}
                        onChange={setTheme}
                        options={[
                          {
                            value: 'system',
                            label: (
                              <>
                                <Monitor size={13} />
                                Sistem
                              </>
                            ),
                          },
                          {
                            value: 'dark',
                            label: (
                              <>
                                <Moon size={13} />
                                Koyu
                              </>
                            ),
                          },
                          {
                            value: 'light',
                            label: (
                              <>
                                <Sun size={13} />
                                Açık
                              </>
                            ),
                          },
                        ]}
                      />
                    </div>

                    <div style={{ display: 'grid', gap: 6 }}>
                      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                        <span style={{ fontSize: 13.5, fontWeight: 550 }}>
                          Arayüz Ölçeği ({Math.round(settings.uiScale * 100)}%)
                        </span>
                        {settings.uiScale !== 1 && (
                          <Button tone="quiet" size="sm" onClick={() => onUpdateSettings({ uiScale: 1 })}>
                            <RotateCcw size={13} /> Sıfırla
                          </Button>
                        )}
                      </div>
                      <Slider
                        min={0.85}
                        max={1.25}
                        step={0.05}
                        value={settings.uiScale}
                        onChange={(v) => onUpdateSettings({ uiScale: v })}
                        label="Arayüz ölçeği"
                      />
                    </div>
                  </div>
                </Card>

                <Card title="Git Kimliği ve GPG" description="Commit yazarlığı ve kriptografik imza">
                  <div style={{ display: 'grid', gap: 12 }}>
                    <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 10 }}>
                      <Field label="Ad Soyad">
                        <Input value={gitName} onChange={(e) => setGitName(e.target.value)} />
                      </Field>
                      <Field label="E-posta">
                        <Input value={gitEmail} onChange={(e) => setGitEmail(e.target.value)} />
                      </Field>
                    </div>
                    <Field label="GPG İmza Anahtarı">
                      <select
                        className="nc-select"
                        value={gitSigningKey}
                        onChange={(e) => setGitSigningKey(e.target.value)}
                      >
                        <option value="">Anahtar seçili değil</option>
                        {gitSigningKey &&
                          !gitSettings?.gpg_keys.some((k) => k.key_id === gitSigningKey) && (
                            <option value={gitSigningKey}>{gitSigningKey}</option>
                          )}
                        {(gitSettings?.gpg_keys || []).map((k) => (
                          <option key={k.key_id} value={k.key_id}>
                            {k.key_id.slice(-8)} · {k.uid}
                          </option>
                        ))}
                      </select>
                    </Field>
                    <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                      <span>Commitleri varsayılan olarak GPG ile imzala</span>
                      <Switch checked={gitGpgSign} onChange={setGitGpgSign} label="Varsayılan GPG imzası" />
                    </div>
                    <div style={{ display: 'flex', justifyContent: 'flex-end' }}>
                      <Button tone="primary" size="sm" busy={gitBusy} onClick={handleSaveGit}>
                        Git Ayarlarını Kaydet
                      </Button>
                    </div>
                  </div>
                </Card>
              </div>
            ),
          },
          {
            value: 'ai',
            label: (
              <span style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}>
                <Sparkles size={14} />
                Yapay Zeka
              </span>
            ),
            content: (
              <div style={{ display: 'grid', gap: 14 }}>
                <Card title="Etkin Sağlayıcı">
                  <div style={{ display: 'grid', gap: 12 }}>
                    <Segmented
                      label="Yapay zeka sağlayıcısı"
                      value={settings.aiProvider}
                      onChange={(aiProvider) => onUpdateSettings({ aiProvider })}
                      options={[
                        {
                          value: 'ollama',
                          label: (
                            <>
                              <Cpu size={13} />
                              Ollama (Yerel)
                            </>
                          ),
                        },
                        {
                          value: 'gemini',
                          label: (
                            <>
                              <Sparkles size={13} />
                              Gemini API
                            </>
                          ),
                        },
                        {
                          value: 'lmstudio',
                          label: (
                            <>
                              <Server size={13} />
                              LM Studio
                            </>
                          ),
                        },
                      ]}
                    />

                    {sysInfo && (
                      <div style={{ display: 'flex', flexWrap: 'wrap', gap: 6, alignItems: 'center' }}>
                        <Pill tone="cyan">
                          <Cpu size={12} /> {sysInfo.os} ({sysInfo.ram_gb.toFixed(0)} GB RAM)
                        </Pill>
                        <Pill tone="dim">
                          {sysInfo.gpu_name || 'GPU tespit edilemedi'}
                          {sysInfo.vram_gb > 0 ? ` (${sysInfo.vram_gb.toFixed(1)} GB)` : ''}
                        </Pill>
                        <Pill tone="green">Önerilen: {sysInfo.recommended_model}</Pill>
                      </div>
                    )}
                  </div>
                </Card>

                {settings.aiProvider === 'ollama' && (
                  <Card title="Ollama Yerel Modelleri" description="Yerel makinede commit mesajı üretimi">
                    <div style={{ display: 'grid', gap: 12 }}>
                      <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 8 }}>
                        <div style={{ display: 'flex', gap: 6 }}>
                          <Pill tone={sysInfo?.ollama_installed ? 'green' : 'red'}>
                            {sysInfo?.ollama_installed ? 'Kurulu' : 'Kurulu değil'}
                          </Pill>
                          <Pill tone={sysInfo?.ollama_running ? 'green' : 'yellow'}>
                            {sysInfo?.ollama_running ? 'Çalışıyor' : 'Çalışmıyor'}
                          </Pill>
                        </div>
                        {!sysInfo?.ollama_installed && (
                          <Button tone="secondary" size="sm" busy={aiActionBusy} onClick={handleInstallOllama}>
                            Ollama Kur
                          </Button>
                        )}
                      </div>

                      <Field label="Etkin Ollama Modeli">
                        <select
                          className="nc-select"
                          value={settings.aiModel}
                          onChange={(e) => onUpdateSettings({ aiModel: e.target.value })}
                        >
                          <option value="">Otomatik ({sysInfo?.recommended_model || 'varsayılan'})</option>
                          {withSaved(sysInfo?.installed_models ?? [], settings.aiModel).map((m) => (
                            <option key={m} value={m}>
                              {m}
                            </option>
                          ))}
                        </select>
                      </Field>

                      <div style={{ display: 'flex', gap: 8 }}>
                        <Input
                          value={pullModelName}
                          onChange={(e) => setPullModelName(e.target.value)}
                          placeholder={sysInfo?.recommended_model || 'gemma3:4b'}
                          aria-label="İndirilecek Ollama modeli"
                          style={{ flex: 1 }}
                        />
                        <Button tone="secondary" busy={aiActionBusy} onClick={handlePullModel}>
                          <Download size={14} />
                          Model İndir
                        </Button>
                      </div>
                    </div>
                  </Card>
                )}

                {settings.aiProvider === 'gemini' && (
                  <Card title="Google Gemini" description="Anahtar işletim sistemi anahtarlığında güvenle saklanır">
                    <div style={{ display: 'grid', gap: 12 }}>
                      <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                        <KeyRound size={15} style={{ color: 'var(--nc-dim)' }} />
                        <Pill tone={secrets?.gemini_api_key ? 'green' : 'yellow'}>
                          {secrets?.gemini_api_key ? 'Anahtar kayıtlı' : 'Anahtar girilmemiş'}
                        </Pill>
                      </div>
                      <div style={{ display: 'flex', gap: 8 }}>
                        <Input
                          type="password"
                          value={geminiApiKey}
                          onChange={(e) => setGeminiApiKey(e.target.value)}
                          placeholder={secrets?.gemini_api_key ? 'Yeni anahtarla değiştir...' : 'AIza...'}
                          aria-label="Gemini API anahtarı"
                          style={{ flex: 1 }}
                        />
                        <Button
                          tone="primary"
                          busy={aiActionBusy}
                          disabled={!geminiApiKey.trim()}
                          onClick={() => void handleSaveGeminiKey(geminiApiKey.trim())}
                        >
                          Anahtarı Kaydet
                        </Button>
                        {secrets?.gemini_api_key && (
                          <Button
                            tone="danger"
                            disabled={aiActionBusy}
                            onClick={() => void handleSaveGeminiKey('')}
                          >
                            Kaldır
                          </Button>
                        )}
                      </div>
                      <Field label="Gemini Modeli">
                        <select
                          className="nc-select"
                          value={settings.geminiModel}
                          onChange={(e) => onUpdateSettings({ geminiModel: e.target.value })}
                        >
                          {withSaved(geminiModels, settings.geminiModel).map((m) => (
                            <option key={m} value={m}>
                              {m}
                            </option>
                          ))}
                        </select>
                      </Field>
                    </div>
                  </Card>
                )}

                {settings.aiProvider === 'lmstudio' && (
                  <Card title="LM Studio (127.0.0.1:1234)">
                    <div style={{ display: 'grid', gap: 12 }}>
                      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                        <Pill tone={lmInfo?.running ? 'green' : 'yellow'}>
                          {lmInfo?.running ? 'Bağlandı' : 'Sunucu kapalı'}
                        </Pill>
                        <Button
                          tone="secondary"
                          size="sm"
                          onClick={() => void api.checkLmStudioStatus().then(setLmInfo).catch(() => null)}
                        >
                          <RefreshCw size={13} /> Yenile
                        </Button>
                      </div>
                      <Field label="Yüklü Model">
                        <select
                          className="nc-select"
                          value={settings.lmStudioModel}
                          onChange={(e) => onUpdateSettings({ lmStudioModel: e.target.value })}
                        >
                          <option value="">Otomatik ilk model</option>
                          {withSaved(lmInfo?.models ?? [], settings.lmStudioModel).map((m) => (
                            <option key={m} value={m}>
                              {m}
                            </option>
                          ))}
                        </select>
                      </Field>
                    </div>
                  </Card>
                )}
              </div>
            ),
          },
          {
            value: 'smtp',
            label: (
              <span style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}>
                <Mail size={14} />
                SMTP E-posta
              </span>
            ),
            content: (
              <Card title="Yama (Patch) E-posta Ayarları" description="Commit sonrası git patch gönderimi">
                <div style={{ display: 'grid', gap: 12 }}>
                  <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                    <span>SMTP e-posta gönderimini etkinleştir</span>
                    <Switch
                      checked={smtp.enabled}
                      onChange={(enabled) => setSmtp((p) => ({ ...p, enabled }))}
                      label="SMTP etkinleştir"
                    />
                  </div>
                  <div style={{ display: 'grid', gridTemplateColumns: '2fr 1fr', gap: 10 }}>
                    <Field label="SMTP Sunucusu">
                      <Input
                        value={smtp.host}
                        onChange={(e) => setSmtp((p) => ({ ...p, host: e.target.value }))}
                        placeholder="smtp.example.com"
                      />
                    </Field>
                    <Field label="Port">
                      <Input
                        type="number"
                        value={String(smtp.port)}
                        onChange={(e) =>
                          setSmtp((p) => ({ ...p, port: Number.parseInt(e.target.value, 10) || 587 }))
                        }
                      />
                    </Field>
                  </div>
                  <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 10 }}>
                    <Field label="Kullanıcı Adı">
                      <Input
                        value={smtp.username}
                        onChange={(e) => setSmtp((p) => ({ ...p, username: e.target.value }))}
                      />
                    </Field>
                    <Field
                      label="Şifre"
                      hint={smtp.hasPassword ? 'Kayıtlı şifre korunur; değiştirmek için yazın' : undefined}
                    >
                      <Input
                        type="password"
                        value={smtp.password}
                        onChange={(e) => setSmtp((p) => ({ ...p, password: e.target.value }))}
                        placeholder={smtp.hasPassword ? '••••••••' : 'SMTP şifresi'}
                      />
                    </Field>
                  </div>
                  <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 10 }}>
                    <Field label="Gönderen (From)">
                      <Input
                        value={smtp.fromEmail}
                        onChange={(e) => setSmtp((p) => ({ ...p, fromEmail: e.target.value }))}
                      />
                    </Field>
                    <Field label="Alıcı (To)">
                      <Input
                        value={smtp.toEmail}
                        onChange={(e) => setSmtp((p) => ({ ...p, toEmail: e.target.value }))}
                      />
                    </Field>
                  </div>
                  <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                    <span>TLS Kullan</span>
                    <Switch
                      checked={smtp.useTls}
                      onChange={(useTls) => setSmtp((p) => ({ ...p, useTls }))}
                      label="TLS Kullan"
                    />
                  </div>
                  {smtp.hasPassword && (
                    <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                      <span style={{ color: 'var(--nc-red)', fontSize: 13 }}>Kayıtlı SMTP şifresini sil</span>
                      <Switch
                        checked={clearSmtpPassword}
                        onChange={setClearSmtpPassword}
                        label="SMTP şifresini sil"
                      />
                    </div>
                  )}
                  <div style={{ display: 'flex', justifyContent: 'flex-end' }}>
                    <Button tone="primary" size="sm" busy={smtpBusy} onClick={handleSaveSmtp}>
                      <Mail size={14} /> SMTP Ayarlarını Kaydet
                    </Button>
                  </div>
                </div>
              </Card>
            ),
          },
          {
            value: 'update',
            label: (
              <span style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}>
                <Download size={14} />
                Güncelleme
              </span>
            ),
            content: (
              <Card title="Uygulama Güncellemeleri" description={`Mevcut sürüm: v${appVersion}`}>
                <div style={{ display: 'grid', gap: 14 }}>
                  <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
                    <Button tone="secondary" busy={updateBusy} onClick={handleCheckUpdate}>
                      <Sparkles size={14} />
                      Güncellemeleri Denetle
                    </Button>
                    {updateReadyToRestart && (
                      <Button tone="primary" onClick={() => void flushStorage().then(() => api.restartApp())}>
                        <CheckCircle2 size={14} /> Şimdi Yeniden Başlat
                      </Button>
                    )}
                  </div>

                  {downloadProgress && updateBusy && (
                    <div style={{ display: 'grid', gap: 6 }}>
                      <span style={{ fontSize: 12.5, color: 'var(--nc-dim)' }}>
                        İndiriliyor: {formatBytes(downloadProgress.downloaded)}
                        {downloadProgress.total ? ` / ${formatBytes(downloadProgress.total)}` : ''}
                      </span>
                      <Progress value={pct} label="Güncelleme indirme ilerlemesi" />
                    </div>
                  )}

                  {updateInfo && (
                    <div style={{ display: 'grid', gap: 10, paddingTop: 6, borderTop: '1px solid var(--nc-line)' }}>
                      <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 8 }}>
                        <strong style={{ color: 'var(--nc-bright)' }}>
                          {updateInfo.releaseName || updateInfo.tagName}
                        </strong>
                        <Pill tone={updateInfo.hasUpdate ? 'green' : 'dim'}>
                          {updateInfo.hasUpdate ? `Yeni: v${updateInfo.latestVersion}` : 'Güncel'}
                        </Pill>
                      </div>

                      {updateInfo.releaseNotes && <SafeMarkdown text={updateInfo.releaseNotes} />}

                      {updateInfo.hasUpdate && (
                        <div style={{ display: 'flex', flexWrap: 'wrap', gap: 8 }}>
                          {updateInfo.canSelfUpdate ? (
                            <Button tone="primary" busy={updateBusy} onClick={handleInstallUpdate}>
                              <Download size={14} /> İndir ve Kur
                            </Button>
                          ) : (
                            <Button
                              tone="secondary"
                              onClick={() => void openExternalUrl(updateInfo.htmlUrl)}
                            >
                              <ExternalLink size={14} /> Sürüm Sayfasını Aç
                            </Button>
                          )}
                        </div>
                      )}
                    </div>
                  )}
                </div>
              </Card>
            ),
          },
        ]}
      />
    </Dialog>
  );
}
