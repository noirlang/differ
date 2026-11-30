import { FolderGit2, FolderOpen, GitBranch, Trash2 } from 'lucide-react';
import { Ambient, Button, Empty, IconButton, List, Row } from '@noirlang/components';
import type { RecentRepo } from '../types';
import { formatRelativeTime } from '../lib/format';

export function WelcomeView({
  recentRepos,
  appVersion,
  busy,
  onPickRepo,
  onOpenRecent,
  onRemoveRecent,
}: {
  recentRepos: RecentRepo[];
  appVersion: string;
  busy: boolean;
  onPickRepo: () => void;
  onOpenRecent: (path: string) => void;
  onRemoveRecent: (path: string) => void;
}) {
  return (
    <main className="welcome-stage">
      <Ambient />
      <div className="welcome-card">
        <section className="welcome-hero">
          <div style={{ display: 'flex', alignItems: 'center', gap: 12 }}>
            <img
              src="/differ-white.svg"
              alt="Differ logosu"
              className="differ-logo-img"
              style={{ height: 32 }}
            />
            <div>
              <h1 className="welcome-title">Differ</h1>
              <span className="mono" style={{ fontSize: 12, color: 'var(--nc-dim)' }}>
                v{appVersion}
              </span>
            </div>
          </div>

          <p className="welcome-sub">
            Git geçmişini, dal çizelgesini, satır içi değişiklikleri ve GitHub akışlarını tek
            pencereden net biçimde yönetin.
          </p>

          <div style={{ display: 'flex', flexWrap: 'wrap', gap: 10, marginTop: 4 }}>
            <Button tone="primary" size="lg" busy={busy} onClick={onPickRepo}>
              <FolderOpen size={17} />
              Git Deposu Aç
            </Button>
          </div>
        </section>

        {recentRepos.length > 0 ? (
          <List
            header="Son Depolar"
            footer="Bir depoya tıklayarak geçmişi, çalışma alanını ve GitHub durumunu yükleyin."
          >
            {recentRepos.map((repo) => (
              <li key={repo.path}>
                <Row
                  icon={<FolderGit2 size={15} />}
                  tone="green"
                  title={repo.name}
                  subtitle={repo.path}
                  onClick={() => onOpenRecent(repo.path)}
                  chevron
                  trailing={
                    <span style={{ display: 'inline-flex', alignItems: 'center', gap: 8 }}>
                      <span style={{ fontSize: 11.5, color: 'var(--nc-dim)' }}>
                        {formatRelativeTime(Math.floor(repo.lastOpened / 1000))}
                      </span>
                      <IconButton
                        label={`${repo.name} kaydını listeden kaldır`}
                        size="sm"
                        tone="quiet"
                        onClick={(e) => {
                          e.stopPropagation();
                          onRemoveRecent(repo.path);
                        }}
                      >
                        <Trash2 size={14} />
                      </IconButton>
                    </span>
                  }
                />
              </li>
            ))}
          </List>
        ) : (
          <Empty
            icon={<GitBranch size={24} />}
            title="Henüz açılmış bir depo yok"
            action={
              <Button tone="secondary" onClick={onPickRepo}>
                İlk Deponuzu Seçin
              </Button>
            }
          >
            Başlamak için bilgisayarınızdaki bir Git klasörünü açın veya yeni bir depo başlatın.
          </Empty>
        )}
      </div>
    </main>
  );
}
