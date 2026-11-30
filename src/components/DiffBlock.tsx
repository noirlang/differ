import { memo, useEffect, useMemo, useRef, useState } from 'react';
import {
  ArrowRightLeft,
  Check,
  ChevronDown,
  ChevronRight,
  Copy,
  FileMinus2,
  FilePen,
  FilePlus2,
  FileWarning,
  Minus,
  Plus,
} from 'lucide-react';
import { Button, IconButton, Pill, toast, type Tone } from '@noirlang/components';
import type { DiffFile, DiffHunk, DiffLine, DiffViewMode } from '../types';
import {
  buildPairedHunkRows,
  languageFromPath,
  tokenizeHighlightedLine,
  type WordSegment,
} from '../lib/diffEngine';
import { FileTypeIcon } from './Icons';

const HUNK_LINE_PAGE = 220;

function renderCodeContent(
  content: string,
  language: string | null,
  words?: WordSegment[],
  kind?: 'add' | 'del',
) {
  if (words && words.length > 0 && words.some((w) => w.changed)) {
    const wordClass = kind === 'add' ? 'diff-word-add' : 'diff-word-del';
    return words.map((seg, idx) =>
      seg.changed ? (
        <span key={idx} className={wordClass}>
          {seg.text}
        </span>
      ) : (
        <span key={idx}>{seg.text}</span>
      ),
    );
  }
  const spans = tokenizeHighlightedLine(content, language);
  return spans.map((span, idx) =>
    span.className ? (
      <span key={idx} className={span.className}>
        {span.text}
      </span>
    ) : (
      <span key={idx}>{span.text}</span>
    ),
  );
}

function statusPillMeta(status: string): {
  label: string;
  tone: Tone;
  icon: typeof FilePen;
} {
  const s = (status || '').toLowerCase();
  if (s === 'added' || s === 'new' || s === 'a') {
    return { label: 'Yeni', tone: 'green', icon: FilePlus2 };
  }
  if (s === 'deleted' || s === 'd') {
    return { label: 'Silindi', tone: 'red', icon: FileMinus2 };
  }
  if (s === 'renamed' || s === 'r') {
    return { label: 'Ad Değişti', tone: 'cyan', icon: ArrowRightLeft };
  }
  if (s === 'conflicted' || s === 'c') {
    return { label: 'Çakışma', tone: 'orange', icon: FileWarning };
  }
  return { label: 'Değişti', tone: 'dim', icon: FilePen };
}

const UnifiedHunkView = memo(function UnifiedHunkView({
  hunk,
  language,
}: {
  hunk: DiffHunk;
  language: string | null;
}) {
  const [limit, setLimit] = useState(HUNK_LINE_PAGE);
  const { unifiedWords } = useMemo(
    () => buildPairedHunkRows(hunk, { mode: 'unified', maxLines: limit }),
    [hunk, limit],
  );
  const visibleLines = hunk.lines.length > limit ? hunk.lines.slice(0, limit) : hunk.lines;
  const remaining = hunk.lines.length - visibleLines.length;

  return (
    <>
      <div className="diff-hunk-banner">{hunk.header}</div>
      <div className="diff-scroll-wrap">
        <table className="diff-table" role="presentation">
          <tbody>
            {visibleLines.map((line: DiffLine, idx: number) => {
              const isAdd = line.line_type === 'add';
              const isDel = line.line_type === 'delete';
              const rowClass = isAdd ? 'diff-row-add' : isDel ? 'diff-row-del' : '';
              const sign = isAdd ? '+' : isDel ? '-' : ' ';
              const words = unifiedWords.get(line);
              const wordKind = isAdd ? 'add' : isDel ? 'del' : undefined;

              return (
                <tr key={idx} className={rowClass}>
                  <td className="diff-gutter">{line.old_lineno ?? ''}</td>
                  <td className="diff-gutter">{line.new_lineno ?? ''}</td>
                  <td className="diff-sign">{sign}</td>
                  <td className="diff-code">
                    {renderCodeContent(line.content, language, words, wordKind)}
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
      {remaining > 0 && (
        <div className="diff-expand-more">
          <Button tone="quiet" size="sm" onClick={() => setLimit((n) => n + HUNK_LINE_PAGE)}>
            Sonraki {Math.min(remaining, HUNK_LINE_PAGE)} satırı göster ({remaining} satır kaldı)
          </Button>
          <Button tone="quiet" size="sm" onClick={() => setLimit(hunk.lines.length)}>
            Tümünü Göster
          </Button>
        </div>
      )}
    </>
  );
});

const SplitHunkView = memo(function SplitHunkView({
  hunk,
  language,
}: {
  hunk: DiffHunk;
  language: string | null;
}) {
  const [limit, setLimit] = useState(HUNK_LINE_PAGE);
  const { splitRows } = useMemo(
    () => buildPairedHunkRows(hunk, { mode: 'split', maxLines: limit }),
    [hunk, limit],
  );
  const visibleRows = splitRows.length > limit ? splitRows.slice(0, limit) : splitRows;
  const remaining = splitRows.length - visibleRows.length;

  return (
    <>
      <div className="diff-hunk-banner">{hunk.header}</div>
      <div className="diff-scroll-wrap">
        <table className="diff-table diff-split-table" role="presentation">
          <tbody>
            {visibleRows.map((row, idx) => {
              const l = row.left;
              const r = row.right;
              const lClass = !l
                ? 'diff-row-empty'
                : l.line_type === 'delete'
                  ? 'diff-row-del'
                  : '';
              const rClass = !r
                ? 'diff-row-empty'
                : r.line_type === 'add'
                  ? 'diff-row-add'
                  : '';

              return (
                <tr key={idx}>
                  <td className={`diff-gutter ${lClass}`}>{l?.old_lineno ?? '\u00a0'}</td>
                  <td className={`diff-code diff-split-cell ${lClass}`}>
                    {l
                      ? renderCodeContent(
                          l.content || '\u00a0',
                          language,
                          row.leftWords,
                          l.line_type === 'delete' ? 'del' : undefined,
                        )
                      : '\u00a0'}
                  </td>
                  <td className={`diff-gutter diff-split-divider ${rClass}`}>
                    {r?.new_lineno ?? '\u00a0'}
                  </td>
                  <td className={`diff-code diff-split-cell ${rClass}`}>
                    {r
                      ? renderCodeContent(
                          r.content || '\u00a0',
                          language,
                          row.rightWords,
                          r.line_type === 'add' ? 'add' : undefined,
                        )
                      : '\u00a0'}
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
      {remaining > 0 && (
        <div className="diff-expand-more">
          <Button tone="quiet" size="sm" onClick={() => setLimit((n) => n + HUNK_LINE_PAGE)}>
            Sonraki {Math.min(remaining, HUNK_LINE_PAGE)} satırı göster ({remaining} satır kaldı)
          </Button>
          <Button tone="quiet" size="sm" onClick={() => setLimit(splitRows.length)}>
            Tümünü Göster
          </Button>
        </div>
      )}
    </>
  );
});

export const DiffFileCard = memo(function DiffFileCard({
  file,
  anchorId,
  viewMode,
  collapsed,
  onToggleCollapse,
}: {
  file: DiffFile;
  anchorId?: string;
  viewMode: DiffViewMode;
  collapsed: boolean;
  onToggleCollapse: (fileKey: string) => void;
}) {
  const [copiedPath, setCopiedPath] = useState(false);
  const sectionRef = useRef<HTMLElement | null>(null);
  const [bodyVisible, setBodyVisible] = useState(false);
  const displayPath = file.new_path || file.old_path || '(adsız dosya)';
  const language = useMemo(() => languageFromPath(displayPath), [displayPath]);
  const meta = statusPillMeta(file.status);
  const StatusIcon = meta.icon;

  const { adds, dels, totalLines } = useMemo(() => {
    let a = 0;
    let d = 0;
    let total = 0;
    for (const h of file.hunks) {
      for (const l of h.lines) {
        total += 1;
        if (l.line_type === 'add') a += 1;
        else if (l.line_type === 'delete') d += 1;
      }
    }
    return { adds: a, dels: d, totalLines: total };
  }, [file.hunks]);

  // Defer syntax highlighting + word-diff work for files that are far outside the
  // viewport. Mounted cards stay mounted, so scrolling back is instant.
  useEffect(() => {
    if (collapsed || bodyVisible) return;
    const el = sectionRef.current;
    if (!el) return;
    if (typeof IntersectionObserver === 'undefined') {
      setBodyVisible(true);
      return;
    }
    const io = new IntersectionObserver(
      (entries) => {
        if (entries.some((entry) => entry.isIntersecting)) {
          setBodyVisible(true);
          io.disconnect();
        }
      },
      { rootMargin: '800px 0px' },
    );
    io.observe(el);
    return () => io.disconnect();
  }, [collapsed, bodyVisible]);

  // Rough line height estimate keeps the scrollbar stable while the card is unmounted.
  const estimatedBodyHeight = Math.min(6000, totalLines * 19 + file.hunks.length * 28 + 24);

  return (
    <section ref={sectionRef} id={anchorId} className="diff-file-card">
      <div className="diff-file-head-bar" data-collapsed={collapsed ? 'true' : 'false'}>
        <button
          type="button"
          className="diff-file-head"
          aria-expanded={!collapsed}
          onClick={() => onToggleCollapse(displayPath)}
        >
          <span style={{ display: 'inline-flex', alignItems: 'center', gap: 7, minWidth: 0, flex: 1 }}>
            {collapsed ? <ChevronRight size={15} /> : <ChevronDown size={15} />}
            <FileTypeIcon filePath={displayPath} size={14} />
            <span className="mono trunc" title={displayPath}>
              {file.old_path && file.new_path && file.old_path !== file.new_path
                ? `${file.old_path} -> ${file.new_path}`
                : displayPath}
            </span>
          </span>
          <span style={{ display: 'inline-flex', alignItems: 'center', gap: 5, flexShrink: 0 }}>
            <Pill tone={meta.tone}>
              <StatusIcon size={11} />
              {meta.label}
            </Pill>
            {adds > 0 && (
              <Pill tone="green">
                <Plus size={10} />
                {adds}
              </Pill>
            )}
            {dels > 0 && (
              <Pill tone="red">
                <Minus size={10} />
                {dels}
              </Pill>
            )}
          </span>
        </button>

        <IconButton
          label="Dosya yolunu kopyala"
          size="sm"
          tone="quiet"
          onClick={() => {
            void navigator.clipboard.writeText(displayPath).then(() => {
              setCopiedPath(true);
              toast('Dosya yolu kopyalandı');
              window.setTimeout(() => setCopiedPath(false), 1400);
            });
          }}
        >
          {copiedPath ? <Check size={13} /> : <Copy size={13} />}
        </IconButton>
      </div>

      {!collapsed &&
        (bodyVisible ? (
          <div>
            {file.hunks.length === 0 ? (
              <div style={{ padding: '12px 14px', fontSize: 12.5, color: 'var(--nc-dim)' }}>
                Metinsel satır değişikliği yok (ikili dosya veya yalnızca mod değişikliği).
              </div>
            ) : viewMode === 'split' ? (
              file.hunks.map((hunk, i) => <SplitHunkView key={i} hunk={hunk} language={language} />)
            ) : (
              file.hunks.map((hunk, i) => <UnifiedHunkView key={i} hunk={hunk} language={language} />)
            )}
          </div>
        ) : (
          <div aria-hidden="true" style={{ height: estimatedBodyHeight }} />
        ))}
    </section>
  );
});
