import type {
  BranchInfo,
  CommitInfo,
  DiffFile,
  FileTreeEntry,
  GitRemoteInfo,
  GitSettings,
  GithubAction,
  GithubIssue,
  GithubPr,
  GithubPrCommit,
  InstalledEditor,
  RepoInfo,
  SyncStatus,
  WorktreeFile,
} from '../types';

export const DEMO_REPO: RepoInfo = {
  path: '/home/dev/projeler/differ',
  name: 'differ',
  current_branch: 'main',
  github_owner: 'noirlang',
  github_repo: 'differ',
};

const nowSec = Math.floor(Date.now() / 1000);

export const DEMO_COMMITS: CommitInfo[] = [
  {
    id: 'a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2',
    short_id: 'a1b2c3d',
    message:
      'feat(ui): migrate frontend to noir-components design system\n\nReplaced legacy HTML panels with floating glass toolbars, opaque cards, and dual dark/light token palettes.\n\nCo-authored-by: Ayse Demir <ayse@noirlang.tr>',
    author_name: 'Melih Yilmaz',
    author_email: 'melih@noirlang.tr',
    timestamp: nowSec - 900,
    parent_ids: [
      'b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3',
      'c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4',
    ],
    is_unpushed: true,
  },
  {
    id: 'b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3',
    short_id: 'b2c3d4e',
    message: 'feat(diff): add word-level LCS highlights for split view',
    author_name: 'Ayse Demir',
    author_email: 'ayse@noirlang.tr',
    timestamp: nowSec - 7200,
    parent_ids: ['d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5'],
    is_unpushed: false,
  },
  {
    id: 'c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4',
    short_id: 'c3d4e5f',
    message: 'style(theme): support system theme detection without flash',
    author_name: 'Kerem Kaya',
    author_email: 'kerem@noirlang.tr',
    timestamp: nowSec - 14400,
    parent_ids: ['d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5'],
    is_unpushed: false,
  },
  {
    id: 'd4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5',
    short_id: 'd4e5f6a',
    message: 'chore(release): prepare v0.0.10 build pipeline',
    author_name: 'Melih Yilmaz',
    author_email: 'melih@noirlang.tr',
    timestamp: nowSec - 86400,
    parent_ids: [],
    is_unpushed: false,
  },
];

export const DEMO_BRANCHES: BranchInfo[] = [
  { name: 'main', is_head: true, commit_id: DEMO_COMMITS[0].id, is_remote: false, is_tag: false },
  { name: 'noir-ui', is_head: false, commit_id: DEMO_COMMITS[1].id, is_remote: false, is_tag: false },
  {
    name: 'origin/main',
    is_head: false,
    commit_id: DEMO_COMMITS[1].id,
    is_remote: true,
    is_tag: false,
  },
  { name: 'v0.0.9', is_head: false, commit_id: DEMO_COMMITS[3].id, is_remote: false, is_tag: true },
];

export const DEMO_WORKTREE: WorktreeFile[] = [
  { path: 'src/App.tsx', old_path: null, status: 'modified', staged: true, unstaged: false, conflicted: false },
  { path: 'src/styles.css', old_path: null, status: 'modified', staged: false, unstaged: true, conflicted: false },
  { path: 'public/theme-init.js', old_path: null, status: 'new', staged: true, unstaged: false, conflicted: false },
];

export const DEMO_SYNC: SyncStatus = {
  remote: 'origin',
  tracking_known: true,
  has_origin: true,
  origin_url: 'https://github.com/noirlang/differ.git',
  current_branch: 'main',
  upstream: 'origin/main',
  unpushed_count: 1,
  can_push: true,
};

export const DEMO_REMOTES: GitRemoteInfo[] = [
  {
    name: 'origin',
    url: 'https://github.com/noirlang/differ.git',
    isGithub: true,
    githubOwner: 'noirlang',
    githubRepo: 'differ',
  },
];

export const DEMO_EDITORS: InstalledEditor[] = [
  { id: 'code', name: 'VS Code', cmd: 'code' },
  { id: 'zed', name: 'Zed', cmd: 'zed' },
];

export const DEMO_GIT_SETTINGS: GitSettings = {
  identities: [{ name: 'Melih Yilmaz', email: 'melih@noirlang.tr', is_current: true }],
  gpg_keys: [],
  current_name: 'Melih Yilmaz',
  current_email: 'melih@noirlang.tr',
  current_signing_key: '',
  gpg_sign_enabled: false,
};

export const DEMO_DIFF: DiffFile[] = [
  {
    old_path: 'src/main.tsx',
    new_path: 'src/main.tsx',
    status: 'modified',
    hunks: [
      {
        header: '@@ -1,6 +1,11 @@',
        lines: [
          {
            content: "import '@noirlang/components/styles.css';",
            line_type: 'add',
            old_lineno: null,
            new_lineno: 1,
          },
          { content: "import './styles.css';", line_type: 'context', old_lineno: 1, new_lineno: 2 },
          {
            content: "import { renderLegacyApp } from './js/init.js';",
            line_type: 'delete',
            old_lineno: 2,
            new_lineno: null,
          },
          {
            content: "import { NoirProvider, Toaster } from '@noirlang/components';",
            line_type: 'add',
            old_lineno: null,
            new_lineno: 3,
          },
          {
            content: "import { App } from './App';",
            line_type: 'add',
            old_lineno: null,
            new_lineno: 4,
          },
        ],
      },
    ],
  },
];

export const DEMO_MULTI_DIFF: DiffFile[] = [
  ...DEMO_DIFF,
  {
    old_path: 'src/lib/diffEngine.ts',
    new_path: 'src/lib/diffEngine.ts',
    status: 'modified',
    hunks: [
      {
        header: '@@ -132,4 +132,6 @@',
        lines: [
          { content: 'const CACHE = new Map();', line_type: 'add', old_lineno: null, new_lineno: 132 },
          { content: 'export function tokenizeHighlightedLine(line: string) {', line_type: 'context', old_lineno: 133, new_lineno: 133 },
        ],
      },
    ],
  },
  {
    old_path: 'src/styles.css',
    new_path: 'src/styles.css',
    status: 'modified',
    hunks: [
      {
        header: '@@ -10,3 +10,5 @@',
        lines: [
          { content: 'background: var(--nc-bg);', line_type: 'context', old_lineno: 10, new_lineno: 10 },
          { content: 'color: var(--nc-bright);', line_type: 'add', old_lineno: null, new_lineno: 11 },
        ],
      },
    ],
  },
];

export const DEMO_WORKTREE_DIFF: DiffFile[] = [
  {
    old_path: 'src/App.tsx',
    new_path: 'src/App.tsx',
    status: 'modified',
    hunks: [
      {
        header: '@@ -42,4 +42,7 @@',
        lines: [
          { content: '  const [repo, setRepo] = useState<RepoInfo | null>(null);', line_type: 'context', old_lineno: 42, new_lineno: 42 },
          { content: '  const [worktreePreview, setWorktreePreview] = useState(null);', line_type: 'add', old_lineno: null, new_lineno: 43 },
        ],
      },
    ],
  },
  {
    old_path: 'src/styles.css',
    new_path: 'src/styles.css',
    status: 'modified',
    hunks: [
      {
        header: '@@ -220,3 +220,5 @@',
        lines: [
          { content: '.pane-resizer { width: 6px; cursor: col-resize; }', line_type: 'add', old_lineno: null, new_lineno: 221 },
        ],
      },
    ],
  },
  {
    old_path: 'public/theme-init.js',
    new_path: 'public/theme-init.js',
    status: 'added',
    hunks: [
      {
        header: '@@ -0,0 +1,2 @@',
        lines: [
          { content: "document.documentElement.dataset.theme = 'dark';", line_type: 'add', old_lineno: null, new_lineno: 1 },
        ],
      },
    ],
  },
];

export const DEMO_TREE: FileTreeEntry[] = [
  {
    name: 'src',
    path: 'src',
    is_dir: true,
    children: [
      { name: 'App.tsx', path: 'src/App.tsx', is_dir: false, children: [] },
      { name: 'main.tsx', path: 'src/main.tsx', is_dir: false, children: [] },
      { name: 'styles.css', path: 'src/styles.css', is_dir: false, children: [] },
    ],
  },
  { name: 'package.json', path: 'package.json', is_dir: false, children: [] },
];

const isoNow = new Date(Date.now() - 3600 * 1000).toISOString();

export const DEMO_ISSUES: GithubIssue[] = [
  {
    number: 42,
    title: 'Büyük diff dosyalarında hızlı dosya geçiş çubuğu ekle',
    state: 'OPEN',
    author: 'melih',
    createdAt: isoNow,
    updatedAt: isoNow,
    url: 'https://github.com/noirlang/differ/issues/42',
    labels: ['enhancement', 'ui'],
    comments: 3,
    body: '### Özet\nÇoklu dosya içeren commitlerde üstten tek tıkla hedef dosyaya zıplama eklensin.',
  },
];

export const DEMO_PRS: GithubPr[] = [
  {
    number: 18,
    title: 'feat: Noir Components v0.1.1 geçişi ve v0.0.10',
    state: 'OPEN',
    author: 'melih',
    createdAt: isoNow,
    updatedAt: isoNow,
    url: 'https://github.com/noirlang/differ/pull/18',
    headRef: 'noir-ui',
    baseRef: 'main',
    labels: ['ui', 'release'],
    reviews: 1,
    isDraft: false,
    mergeable: 'MERGEABLE',
    body: '- Tüm paneller `@noirlang/components` ile yenilendi\n- Sanal liste ve diff önbelleği eklendi',
  },
];

export const DEMO_PR_COMMITS: GithubPrCommit[] = [
  {
    oid: 'a1b2c3d4e5f6',
    messageHeadline: 'feat(ui): migrate frontend to noir-components',
    authorName: 'Melih Yilmaz',
    authorEmail: 'melih@noirlang.tr',
    authors: ['Melih Yilmaz'],
  },
];

export const DEMO_ACTIONS: GithubAction[] = [
  {
    id: 1001,
    name: 'CI',
    status: 'completed',
    conclusion: 'success',
    workflowName: 'Desktop CI Build',
    branch: 'main',
    event: 'push',
    createdAt: isoNow,
    updatedAt: isoNow,
    url: 'https://github.com/noirlang/differ/actions/runs/1001',
    headCommitMessage: 'feat(ui): migrate frontend to noir-components design system',
    headSha: 'a1b2c3d4e5f6',
  },
];

export function buildStressCommits(count = 500): CommitInfo[] {
  const res: CommitInfo[] = [...DEMO_COMMITS];
  for (let i = res.length; i < count; i += 1) {
    const hex = i.toString(16).padStart(7, '0');
    const prevHex = (i - 1).toString(16).padStart(7, '0');
    res.push({
      id: `${hex}000000000000000000000000000000000`,
      short_id: hex,
      message: `chore(perf): optimize virtual row ${i + 1}`,
      author_name: i % 3 === 0 ? 'Melih Yilmaz' : i % 3 === 1 ? 'Ayse Demir' : 'Kerem Kaya',
      author_email: 'dev@noirlang.tr',
      timestamp: nowSec - (i + 10) * 600,
      parent_ids: [`${prevHex}000000000000000000000000000000000`],
      is_unpushed: false,
    });
  }
  return res;
}
