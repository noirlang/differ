import { memo } from 'react';
import {
  Braces,
  Code2,
  Database,
  FileCode2,
  FileImage,
  FileJson,
  FileText,
  Lock,
  Palette,
  Settings2,
  Terminal,
} from 'lucide-react';

export const FileTypeIcon = memo(function FileTypeIcon({
  filePath,
  size = 14,
}: {
  filePath: string;
  size?: number;
}) {
  const lower = (filePath || '').toLowerCase();
  const base = lower.split('/').pop() || lower;
  const ext = base.includes('.') ? base.slice(base.lastIndexOf('.') + 1) : '';

  if (
    base === 'package-lock.json' ||
    base === 'cargo.lock' ||
    base === 'pnpm-lock.yaml' ||
    base === 'yarn.lock' ||
    ext === 'lock'
  ) {
    return <Lock size={size} style={{ color: 'var(--nc-dim)', flexShrink: 0 }} />;
  }
  if (ext === 'json' || ext === 'jsonc') {
    return <FileJson size={size} style={{ color: 'var(--nc-yellow)', flexShrink: 0 }} />;
  }
  if (ext === 'toml' || ext === 'yaml' || ext === 'yml' || ext === 'ini') {
    return <Braces size={size} style={{ color: 'var(--nc-orange)', flexShrink: 0 }} />;
  }
  if (ext === 'css' || ext === 'scss') {
    return <Palette size={size} style={{ color: 'var(--nc-magenta)', flexShrink: 0 }} />;
  }
  if (ext === 'sql') {
    return <Database size={size} style={{ color: 'var(--nc-cyan)', flexShrink: 0 }} />;
  }
  if (ext === 'sh' || ext === 'bash' || ext === 'zsh' || ext === 'ps1' || base === 'dockerfile') {
    return <Terminal size={size} style={{ color: 'var(--nc-green)', flexShrink: 0 }} />;
  }
  if (ext === 'png' || ext === 'svg' || ext === 'jpg' || ext === 'jpeg' || ext === 'webp' || ext === 'ico') {
    return <FileImage size={size} style={{ color: 'var(--nc-magenta)', flexShrink: 0 }} />;
  }
  if (ext === 'md' || ext === 'txt' || base === 'license') {
    return <FileText size={size} style={{ color: 'var(--nc-fg)', flexShrink: 0 }} />;
  }
  if (base.startsWith('.') || ext === 'conf' || ext === 'config') {
    return <Settings2 size={size} style={{ color: 'var(--nc-dim)', flexShrink: 0 }} />;
  }
  if (
    ['ts', 'tsx', 'js', 'jsx', 'mjs', 'cjs', 'rs', 'py', 'go', 'c', 'cpp', 'h', 'java', 'kt', 'html', 'xml'].includes(
      ext,
    )
  ) {
    return <FileCode2 size={size} style={{ color: 'var(--nc-cyan)', flexShrink: 0 }} />;
  }
  return <FileText size={size} style={{ color: 'var(--nc-dim)', flexShrink: 0 }} />;
});

export const EditorBrandIcon = memo(function EditorBrandIcon({
  editorId,
  size = 14,
}: {
  editorId: string;
  size?: number;
}) {
  if (editorId === 'code') {
    return (
      <svg viewBox="0 0 24 24" width={size} height={size} fill="none" aria-hidden="true">
        <path
          d="M17.5 2.1 22 4.3v15.4l-4.5 2.2L8.9 14l-4.7 3.6L2 16.5V7.5l2.2-1.1L8.9 10l8.6-7.9Z"
          fill="#007ACC"
        />
        <path d="M17.5 6.8 11.4 12l6.1 5.2V6.8Z" fill="var(--nc-sunk)" />
      </svg>
    );
  }
  if (editorId === 'zed') {
    return (
      <svg viewBox="0 0 24 24" width={size} height={size} fill="currentColor" aria-hidden="true">
        <path d="M4 3a1 1 0 0 0-1 1v13h2V5h12.6L6.3 16.3A1 1 0 0 0 7 18h10a1 1 0 0 0 1-1V7h2v10a3 3 0 0 1-3 3H6a3 3 0 0 1-2.1-5.1L15.2 5H4Z" />
      </svg>
    );
  }
  if (editorId === 'cursor') {
    return (
      <svg viewBox="0 0 24 24" width={size} height={size} fill="currentColor" aria-hidden="true">
        <path d="M12 1.2 2.8 6.5v11L12 22.8l9.2-5.3v-11L12 1.2Zm7.4 6.1-7.4 12.8V12L4.6 7.3h14.8Z" />
      </svg>
    );
  }
  if (editorId === 'codium' || editorId === 'code-oss') {
    return <FileCode2 size={size} style={{ color: 'var(--nc-cyan)' }} />;
  }
  if (editorId === 'nvim' || editorId === 'vim' || editorId === 'hx') {
    return <Terminal size={size} style={{ color: 'var(--nc-green)' }} />;
  }
  return <Code2 size={size} />;
});
