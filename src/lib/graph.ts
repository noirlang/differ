import type { CommitInfo } from '../types';

export interface GraphLink {
  fromCol: number;
  toCol: number;
  colorIndex: number;
}

export interface GraphNode {
  col: number;
  colorIndex: number;
  totalCols: number;
  isMerge: boolean;
  /** Top edge of the row to the commit. */
  incoming: GraphLink[];
  /** Commit to the bottom edge of the row. */
  outgoing: GraphLink[];
  /** Top edge to bottom edge, not touching the commit. */
  passing: GraphLink[];
}

export const LANE_COLORS = [
  'var(--nc-accent)',
  'var(--nc-cyan)',
  'var(--nc-magenta)',
  'var(--nc-orange)',
  'var(--nc-yellow)',
  'var(--nc-green)',
  'var(--nc-red)',
];

interface Lane {
  /** The commit this lane leads down to. */
  id: string;
  colorIndex: number;
  /** Reserved for HEAD but nothing has reached it yet, so it is not drawn. */
  hidden: boolean;
}

/**
 * Lays out the commit graph one row at a time. Lanes are kept packed: when one ends,
 * the lanes to its right move left, so a row is only as wide as the history at that
 * point. HEAD's first-parent chain always stays in the leftmost lane.
 */
export function buildCommitGraph(commits: CommitInfo[], headId?: string): Map<string, GraphNode> {
  const nodes = new Map<string, GraphNode>();
  let nextColor = 0;
  const allocColor = () => {
    const color = nextColor % LANE_COLORS.length;
    nextColor += 1;
    return color;
  };

  let lanes: Lane[] = [];
  if (headId && commits.some((c) => c.id === headId)) {
    lanes = [{ id: headId, colorIndex: allocColor(), hidden: true }];
  }

  for (const commit of commits) {
    const parents = commit.parent_ids;
    const top = lanes;
    const own = top.findIndex((lane) => lane.id === commit.id);
    const col = own === -1 ? top.length : own;
    const colorIndex = own === -1 ? allocColor() : top[own].colorIndex;

    const bottom: Lane[] = [];
    const incoming: GraphLink[] = [];
    const outgoing: GraphLink[] = [];
    const passing: GraphLink[] = [];

    /** Column at the bottom edge leading to `id`, joining an existing lane if there is one. */
    const place = (id: string, color: number, hidden: boolean): number => {
      const existing = bottom.findIndex((lane) => lane.id === id);
      if (existing === -1) return bottom.push({ id, colorIndex: color, hidden }) - 1;
      if (!hidden) bottom[existing].hidden = false;
      return existing;
    };
    const placeFirstParent = () => {
      if (parents.length === 0) return;
      outgoing.push({ fromCol: col, toCol: place(parents[0], colorIndex, false), colorIndex });
    };

    top.forEach((lane, i) => {
      if (lane.id === commit.id) {
        if (!lane.hidden) incoming.push({ fromCol: i, toCol: col, colorIndex: lane.colorIndex });
        if (i === own) placeFirstParent();
        return;
      }
      const toCol = place(lane.id, lane.colorIndex, lane.hidden);
      if (!lane.hidden) passing.push({ fromCol: i, toCol, colorIndex: lane.colorIndex });
    });
    if (own === -1) placeFirstParent();

    for (const parent of parents.slice(1)) {
      const known = bottom.find((lane) => lane.id === parent);
      const color = known ? known.colorIndex : allocColor();
      outgoing.push({ fromCol: col, toCol: place(parent, color, false), colorIndex: color });
    }

    nodes.set(commit.id, {
      col,
      colorIndex,
      totalCols: Math.max(col + 1, top.length, bottom.length),
      isMerge: parents.length > 1,
      incoming,
      outgoing,
      passing,
    });
    lanes = bottom;
  }

  return nodes;
}
