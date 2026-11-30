import { useMemo, useRef, useState } from 'react';
import { ChevronDown, ChevronRight, Folder, FolderOpen } from 'lucide-react';
import { Button, Empty, SkeletonText } from '@noirlang/components';
import type { FileTreeEntry } from '../types';
import { api, isTauri } from '../api';
import { humanizeBackendError } from '../lib/format';
import { languageFromPath, tokenizeHighlightedLine } from '../lib/diffEngine';
import { FileTypeIcon } from './Icons';

function TreeNode({
  entry,
  depth,
  selectedPath,
  onSelectFile,
}: {
  entry: FileTreeEntry;
  depth: number;
  selectedPath: string | null;
  onSelectFile: (path: string) => void;
}) {
  const [expanded, setExpanded] = useState(depth < 1);

  if (entry.is_dir) {
    return (
      <div>
        <button
          type="button"
          className="tree-row"
          style={{ paddingLeft: 8 + depth * 14 }}
          aria-expanded={expanded}
          onClick={() => setExpanded((v) => !v)}
        >
          {expanded ? <ChevronDown size={13} /> : <ChevronRight size={13} />}
          {expanded ? (
            <FolderOpen size={14} style={{ color: 'var(--nc-cyan)', flexShrink: 0 }} />
          ) : (
            <Folder size={14} style={{ color: 'var(--nc-cyan)', flexShrink: 0 }} />
          )}
          <span className="trunc">{entry.name}</span>
        </button>
        {expanded &&
          entry.children.map((child) => (
            <TreeNode
              key={child.path}
              entry={child}
              depth={depth + 1}
              selectedPath={selectedPath}
              onSelectFile={onSelectFile}
            />
          ))}
      </div>
    );
  }

  return (
    <button
      type="button"
      className="tree-row"
      data-active={selectedPath === entry.path}
      style={{ paddingLeft: 24 + depth * 14 }}
      onClick={() => onSelectFile(entry.path)}
    >
      <FileTypeIcon filePath={entry.path} size={13} />
      <span className="mono trunc">{entry.name}</span>
    </button>
  );
}

export function FileTreeView({
  commitId,
  entries,
  loading,
}: {
  commitId: string;
  entries: FileTreeEntry[];
  loading: boolean;
}) {
  const [selectedPath, setSelectedPath] = useState<string | null>(null);
  const [fileContent, setFileContent] = useState<string>('');
  const [fileLoading, setFileLoading] = useState(false);
  const [fileError, setFileError] = useState<string | null>(null);

  const requestRef = useRef(0);

  async function handleSelectFile(path: string) {
    const request = (requestRef.current += 1);
    setSelectedPath(path);
    setFileLoading(true);
    setFileError(null);
    if (!isTauri()) {
      setFileContent(`// ${path}\nexport const version = '0.0.10';\n`);
      setFileLoading(false);
      return;
    }
    try {
      const content = await api.getFileContent(commitId, path);
      if (request !== requestRef.current) return;
      setFileContent(content);
    } catch (err) {
      if (request !== requestRef.current) return;
      setFileError(humanizeBackendError(err));
      setFileContent('');
    } finally {
      if (request === requestRef.current) setFileLoading(false);
    }
  }

  const language = useMemo(
    () => (selectedPath ? languageFromPath(selectedPath) : null),
    [selectedPath],
  );
  const lines = useMemo(() => fileContent.replace(/\r\n/g, '\n').split('\n'), [fileContent]);

  if (loading) {
    return (
      <div style={{ padding: 16 }}>
        <SkeletonText lines={8} />
      </div>
    );
  }

  if (entries.length === 0) {
    return (
      <div style={{ padding: 16 }}>
        <Empty title="Dosya ağacı boş" icon={<Folder size={22} />} />
      </div>
    );
  }

  return (
    <div style={{ display: 'grid', gap: 12, padding: '12px 14px 20px' }}>
      {selectedPath && (
        <div className="diff-file-card">
          <div
            style={{
              display: 'flex',
              alignItems: 'center',
              justifyContent: 'space-between',
              gap: 8,
              padding: '8px 12px',
              background: 'var(--nc-surface)',
              borderBottom: '1px solid var(--nc-line)',
            }}
          >
            <span className="mono trunc" style={{ fontSize: 12.5, color: 'var(--nc-bright)' }}>
              {selectedPath}
            </span>
            <Button tone="quiet" size="sm" onClick={() => setSelectedPath(null)}>
              Önizlemeyi Kapat
            </Button>
          </div>
          {fileLoading ? (
            <div style={{ padding: 12 }}>
              <SkeletonText lines={5} />
            </div>
          ) : fileError ? (
            <div style={{ padding: 12, fontSize: 12.5, color: 'var(--nc-red)' }}>{fileError}</div>
          ) : (
            <div style={{ maxHeight: 340, overflow: 'auto' }}>
              <table className="diff-table" role="presentation">
                <tbody>
                  {lines.slice(0, 1200).map((line, i) => {
                    const spans = tokenizeHighlightedLine(line, language);
                    return (
                      <tr key={i}>
                        <td className="diff-gutter">{i + 1}</td>
                        <td className="diff-code">
                          {spans.map((sp, j) =>
                            sp.className ? (
                              <span key={j} className={sp.className}>
                                {sp.text}
                              </span>
                            ) : (
                              <span key={j}>{sp.text}</span>
                            ),
                          )}
                        </td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
              {lines.length > 1200 && (
                <div style={{ padding: 10, fontSize: 12, color: 'var(--nc-dim)' }}>
                  Performans için ilk 1200 satır gösteriliyor.
                </div>
              )}
            </div>
          )}
        </div>
      )}

      <div
        style={{
          border: '1px solid var(--nc-line)',
          borderRadius: 'var(--nc-r-md)',
          background: 'var(--nc-sunk)',
          padding: 6,
        }}
      >
        {entries.map((entry) => (
          <TreeNode
            key={entry.path}
            entry={entry}
            depth={0}
            selectedPath={selectedPath}
            onSelectFile={(path) => {
              void handleSelectFile(path);
            }}
          />
        ))}
      </div>
    </div>
  );
}
