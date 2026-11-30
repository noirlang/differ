import hljs from 'highlight.js/lib/core';
import langBash from 'highlight.js/lib/languages/bash';
import langC from 'highlight.js/lib/languages/c';
import langCpp from 'highlight.js/lib/languages/cpp';
import langCsharp from 'highlight.js/lib/languages/csharp';
import langCss from 'highlight.js/lib/languages/css';
import langDockerfile from 'highlight.js/lib/languages/dockerfile';
import langGo from 'highlight.js/lib/languages/go';
import langIni from 'highlight.js/lib/languages/ini';
import langJava from 'highlight.js/lib/languages/java';
import langJavascript from 'highlight.js/lib/languages/javascript';
import langJson from 'highlight.js/lib/languages/json';
import langKotlin from 'highlight.js/lib/languages/kotlin';
import langMakefile from 'highlight.js/lib/languages/makefile';
import langMarkdown from 'highlight.js/lib/languages/markdown';
import langPhp from 'highlight.js/lib/languages/php';
import langPowershell from 'highlight.js/lib/languages/powershell';
import langPython from 'highlight.js/lib/languages/python';
import langRuby from 'highlight.js/lib/languages/ruby';
import langRust from 'highlight.js/lib/languages/rust';
import langScss from 'highlight.js/lib/languages/scss';
import langSql from 'highlight.js/lib/languages/sql';
import langSwift from 'highlight.js/lib/languages/swift';
import langTypescript from 'highlight.js/lib/languages/typescript';
import langXml from 'highlight.js/lib/languages/xml';
import langYaml from 'highlight.js/lib/languages/yaml';
import type { DiffFile, DiffHunk, DiffLine } from '../types';

hljs.registerLanguage('bash', langBash);
hljs.registerLanguage('c', langC);
hljs.registerLanguage('cpp', langCpp);
hljs.registerLanguage('csharp', langCsharp);
hljs.registerLanguage('css', langCss);
hljs.registerLanguage('dockerfile', langDockerfile);
hljs.registerLanguage('go', langGo);
hljs.registerLanguage('ini', langIni);
hljs.registerLanguage('java', langJava);
hljs.registerLanguage('javascript', langJavascript);
hljs.registerLanguage('json', langJson);
hljs.registerLanguage('kotlin', langKotlin);
hljs.registerLanguage('makefile', langMakefile);
hljs.registerLanguage('markdown', langMarkdown);
hljs.registerLanguage('php', langPhp);
hljs.registerLanguage('powershell', langPowershell);
hljs.registerLanguage('python', langPython);
hljs.registerLanguage('ruby', langRuby);
hljs.registerLanguage('rust', langRust);
hljs.registerLanguage('scss', langScss);
hljs.registerLanguage('sql', langSql);
hljs.registerLanguage('swift', langSwift);
hljs.registerLanguage('typescript', langTypescript);
hljs.registerLanguage('xml', langXml);
hljs.registerLanguage('yaml', langYaml);

export interface WordSegment {
  text: string;
  changed: boolean;
}

export interface SplitRow {
  left: DiffLine | null;
  right: DiffLine | null;
  leftWords?: WordSegment[];
  rightWords?: WordSegment[];
}

export interface DiffStats {
  files: number;
  additions: number;
  deletions: number;
}

const EXT_LANG_MAP: Record<string, string> = {
  rs: 'rust',
  ts: 'typescript',
  tsx: 'typescript',
  mts: 'typescript',
  cts: 'typescript',
  js: 'javascript',
  jsx: 'javascript',
  mjs: 'javascript',
  cjs: 'javascript',
  py: 'python',
  go: 'go',
  c: 'c',
  h: 'c',
  cpp: 'cpp',
  cc: 'cpp',
  hpp: 'cpp',
  java: 'java',
  kt: 'kotlin',
  swift: 'swift',
  rb: 'ruby',
  php: 'php',
  cs: 'csharp',
  sh: 'bash',
  bash: 'bash',
  zsh: 'bash',
  ps1: 'powershell',
  html: 'xml',
  htm: 'xml',
  xml: 'xml',
  svg: 'xml',
  css: 'css',
  scss: 'scss',
  json: 'json',
  jsonc: 'json',
  yaml: 'yaml',
  yml: 'yaml',
  toml: 'ini',
  ini: 'ini',
  sql: 'sql',
  md: 'markdown',
  markdown: 'markdown',
  dockerfile: 'dockerfile',
  mk: 'makefile',
};

export function languageFromPath(filePath: string): string | null {
  if (!filePath) return null;
  const lower = filePath.toLowerCase();
  const base = lower.split('/').pop() || lower;
  if (base === 'dockerfile') return 'dockerfile';
  if (base === 'makefile') return 'makefile';
  if (base === 'cargo.lock') return 'ini';
  const dotIdx = base.lastIndexOf('.');
  if (dotIdx === -1) return null;
  const ext = base.slice(dotIdx + 1);
  return EXT_LANG_MAP[ext] || null;
}

export interface HighlightSpan {
  text: string;
  className?: string;
}

const HIGHLIGHT_CACHE = new Map<string, HighlightSpan[]>();
const MAX_HIGHLIGHT_CACHE = 4000;

function decodeHtmlEntities(text: string): string {
  if (!text.includes('&')) return text;
  return text
    .replace(/&lt;/g, '<')
    .replace(/&gt;/g, '>')
    .replace(/&amp;/g, '&')
    .replace(/&quot;/g, '"')
    .replace(/&#x27;/g, "'")
    .replace(/&#39;/g, "'");
}

/**
 * Parses highlight.js `<span class="...">` HTML output via a lightweight stack scanner
 * (no DOMParser instantiation per line) and caches results in a bounded LRU map.
 */
function parseHljsMarkup(html: string): HighlightSpan[] {
  const out: HighlightSpan[] = [];
  const classStack: string[] = [];
  const tagRe = /<\/?span(?:\s+class="([^"]*)")?>/g;
  let lastIdx = 0;
  let match: RegExpExecArray | null;

  while ((match = tagRe.exec(html)) !== null) {
    if (match.index > lastIdx) {
      const text = decodeHtmlEntities(html.slice(lastIdx, match.index));
      if (text) {
        const cls = classStack[classStack.length - 1];
        if (out.length > 0 && out[out.length - 1].className === cls) {
          out[out.length - 1].text += text;
        } else {
          out.push({ text, className: cls });
        }
      }
    }
    if (match[0].startsWith('</')) {
      classStack.pop();
    } else {
      classStack.push(match[1] || '');
    }
    lastIdx = tagRe.lastIndex;
  }

  if (lastIdx < html.length) {
    const tail = decodeHtmlEntities(html.slice(lastIdx));
    if (tail) {
      const cls = classStack[classStack.length - 1];
      if (out.length > 0 && out[out.length - 1].className === cls) {
        out[out.length - 1].text += tail;
      } else {
        out.push({ text: tail, className: cls });
      }
    }
  }

  return out;
}

/**
 * Safely produces structured syntax-highlight tokens without ever writing raw HTML into the DOM.
 */
export function tokenizeHighlightedLine(line: string, language: string | null): HighlightSpan[] {
  if (!line || !language || line.length > 1200) {
    return [{ text: line }];
  }
  const cacheKey = `${language}\0${line}`;
  const cached = HIGHLIGHT_CACHE.get(cacheKey);
  if (cached) return cached;

  try {
    if (!hljs.getLanguage(language)) return [{ text: line }];
    const html = hljs.highlight(line, { language, ignoreIllegals: true }).value;
    const spans = parseHljsMarkup(html);
    const res = spans.length > 0 ? spans : [{ text: line }];
    if (HIGHLIGHT_CACHE.size >= MAX_HIGHLIGHT_CACHE) {
      const oldestKey = HIGHLIGHT_CACHE.keys().next().value;
      if (oldestKey !== undefined) HIGHLIGHT_CACHE.delete(oldestKey);
    }
    HIGHLIGHT_CACHE.set(cacheKey, res);
    return res;
  } catch {
    return [{ text: line }];
  }
}

function tokenizeWords(line: string): string[] {
  return line.match(/[A-Za-z0-9_ğüşıöçĞÜŞİÖÇ]+|\s+|[^\w\s]+/g) || [];
}

/**
 * Word-level LCS diff between an old line and a new line.
 */
export function computeWordDiff(
  oldLine: string,
  newLine: string,
): { oldSegments: WordSegment[]; newSegments: WordSegment[] } {
  const a = tokenizeWords(oldLine);
  const b = tokenizeWords(newLine);

  if (a.length === 0 || b.length === 0 || a.length * b.length > 8000) {
    return {
      oldSegments: [{ text: oldLine, changed: true }],
      newSegments: [{ text: newLine, changed: true }],
    };
  }

  const m = a.length;
  const n = b.length;
  const dp: Uint16Array[] = Array.from({ length: m + 1 }, () => new Uint16Array(n + 1));

  for (let i = m - 1; i >= 0; i -= 1) {
    for (let j = n - 1; j >= 0; j -= 1) {
      if (a[i] === b[j]) {
        dp[i][j] = dp[i + 1][j + 1] + 1;
      } else {
        dp[i][j] = dp[i + 1][j] >= dp[i][j + 1] ? dp[i + 1][j] : dp[i][j + 1];
      }
    }
  }

  const aSame = new Array<boolean>(m).fill(false);
  const bSame = new Array<boolean>(n).fill(false);
  let i = 0;
  let j = 0;
  while (i < m && j < n) {
    if (a[i] === b[j]) {
      aSame[i] = true;
      bSame[j] = true;
      i += 1;
      j += 1;
    } else if (dp[i + 1][j] >= dp[i][j + 1]) {
      i += 1;
    } else {
      j += 1;
    }
  }

  const coalesce = (tokens: string[], sameFlags: boolean[]): WordSegment[] => {
    const segments: WordSegment[] = [];
    for (let k = 0; k < tokens.length; k += 1) {
      const changed = !sameFlags[k];
      const prev = segments[segments.length - 1];
      if (prev && prev.changed === changed) {
        prev.text += tokens[k];
      } else {
        segments.push({ text: tokens[k], changed });
      }
    }
    return segments;
  };

  return {
    oldSegments: coalesce(a, aSame),
    newSegments: coalesce(b, bSame),
  };
}

/**
 * Pairs adjacent deletion and addition blocks in a hunk to compute word-level diffs
 * and prepare unified/split rendering rows.
 *
 * Only the requested view mode is built, and word-level diffs are limited to the
 * rows that are actually rendered (`maxLines`). This keeps large diffs responsive:
 * a 5000-line hunk no longer runs the LCS pass for thousands of invisible pairs.
 */
export function buildPairedHunkRows(
  hunk: DiffHunk,
  options: { mode?: 'unified' | 'split'; maxLines?: number } = {},
): {
  unifiedWords: Map<DiffLine, WordSegment[]>;
  splitRows: SplitRow[];
} {
  const mode = options.mode ?? 'split';
  const maxLines = options.maxLines ?? Number.POSITIVE_INFINITY;
  const unifiedWords = new Map<DiffLine, WordSegment[]>();
  const splitRows: SplitRow[] = [];
  const lines = hunk.lines;
  let rowIdx = 0;

  let idx = 0;
  while (idx < lines.length) {
    const line = lines[idx];
    if (line.line_type === 'delete') {
      const blockStart = idx;
      const deletes: DiffLine[] = [];
      while (idx < lines.length && lines[idx].line_type === 'delete') {
        deletes.push(lines[idx]);
        idx += 1;
      }
      const adds: DiffLine[] = [];
      while (idx < lines.length && lines[idx].line_type === 'add') {
        adds.push(lines[idx]);
        idx += 1;
      }

      const maxPair = Math.max(deletes.length, adds.length);
      for (let k = 0; k < maxPair; k += 1) {
        const del = deletes[k] || null;
        const add = adds[k] || null;
        const delIdx = blockStart + k;
        const addIdx = blockStart + deletes.length + k;
        const needsWords =
          Boolean(del && add) &&
          (mode === 'unified' ? delIdx < maxLines && addIdx < maxLines : rowIdx < maxLines);

        if (del && add && needsWords) {
          const { oldSegments, newSegments } = computeWordDiff(del.content, add.content);
          if (mode === 'unified') {
            unifiedWords.set(del, oldSegments);
            unifiedWords.set(add, newSegments);
          } else {
            splitRows.push({
              left: del,
              right: add,
              leftWords: oldSegments,
              rightWords: newSegments,
            });
          }
        } else if (mode === 'split') {
          splitRows.push({ left: del, right: add });
        }
        rowIdx += 1;
      }
    } else if (line.line_type === 'add') {
      if (mode === 'split') splitRows.push({ left: null, right: line });
      rowIdx += 1;
      idx += 1;
    } else {
      if (mode === 'split') splitRows.push({ left: line, right: line });
      rowIdx += 1;
      idx += 1;
    }
  }

  return { unifiedWords, splitRows };
}

export function computeDiffStats(files: DiffFile[]): DiffStats {
  let additions = 0;
  let deletions = 0;
  for (const file of files) {
    for (const hunk of file.hunks) {
      for (const line of hunk.lines) {
        if (line.line_type === 'add') additions += 1;
        else if (line.line_type === 'delete') deletions += 1;
      }
    }
  }
  return { files: files.length, additions, deletions };
}

export function parseUnifiedDiff(rawPatch: string): DiffFile[] {
  if (!rawPatch || !rawPatch.trim()) return [];
  const lines = rawPatch.replace(/\r\n/g, '\n').split('\n');
  const files: DiffFile[] = [];
  let currentFile: DiffFile | null = null;
  let currentHunk: DiffHunk | null = null;
  let oldLn = 0;
  let newLn = 0;

  for (const line of lines) {
    if (line.startsWith('diff --git ')) {
      const m = line.match(/^diff --git a\/(.+?) b\/(.+)$/);
      currentFile = {
        old_path: m ? m[1] : '',
        new_path: m ? m[2] : '',
        status: 'modified',
        hunks: [],
      };
      files.push(currentFile);
      currentHunk = null;
      continue;
    }
    if (!currentFile) continue;

    if (line.startsWith('new file mode')) {
      currentFile.status = 'added';
      continue;
    }
    if (line.startsWith('deleted file mode')) {
      currentFile.status = 'deleted';
      continue;
    }
    if (line.startsWith('rename from ')) {
      currentFile.status = 'renamed';
      currentFile.old_path = line.slice('rename from '.length);
      continue;
    }
    if (line.startsWith('rename to ')) {
      currentFile.new_path = line.slice('rename to '.length);
      continue;
    }
    if (line.startsWith('--- ') || line.startsWith('+++ ') || line.startsWith('index ')) {
      continue;
    }

    if (line.startsWith('@@ ')) {
      const hMatch = line.match(/^@@ -(\d+)(?:,\d+)? \+(\d+)(?:,\d+)? @@/);
      oldLn = hMatch ? Number.parseInt(hMatch[1], 10) : 1;
      newLn = hMatch ? Number.parseInt(hMatch[2], 10) : 1;
      currentHunk = { header: line, lines: [] };
      currentFile.hunks.push(currentHunk);
      continue;
    }

    if (!currentHunk) continue;
    if (line.startsWith('+')) {
      currentHunk.lines.push({
        content: line.slice(1),
        line_type: 'add',
        old_lineno: null,
        new_lineno: newLn,
      });
      newLn += 1;
    } else if (line.startsWith('-')) {
      currentHunk.lines.push({
        content: line.slice(1),
        line_type: 'delete',
        old_lineno: oldLn,
        new_lineno: null,
      });
      oldLn += 1;
    } else if (line.startsWith(' ') || line === '') {
      currentHunk.lines.push({
        content: line.startsWith(' ') ? line.slice(1) : '',
        line_type: 'context',
        old_lineno: oldLn,
        new_lineno: newLn,
      });
      oldLn += 1;
      newLn += 1;
    }
  }

  return files;
}
