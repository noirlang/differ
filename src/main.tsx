import '@fontsource-variable/geist';
import '@fontsource-variable/geist-mono';
import '@fontsource/cal-sans';
import '@noirlang/components/styles.css';
import './styles.css';
import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { NoirProvider, Toaster } from '@noirlang/components';
import { App } from './App';
import { api, isTauri } from './api';
import { applyUiScale, loadSettings, migrateLegacyGeminiKey } from './lib/settings';
import { THEME_KEY, hydrateStorage } from './lib/storage';

async function start() {
  await hydrateStorage();
  applyUiScale(loadSettings().uiScale);
  if (isTauri()) void migrateLegacyGeminiKey(api.saveGeminiApiKey).catch(() => null);

  createRoot(document.getElementById('root')!).render(
    <StrictMode>
      <NoirProvider defaultTheme="system" storageKey={THEME_KEY}>
        <App />
        <Toaster position="bottom-right" closeLabel="Kapat" />
      </NoirProvider>
    </StrictMode>,
  );
}

void start();
