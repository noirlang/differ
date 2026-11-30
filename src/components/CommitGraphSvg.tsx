import { memo } from 'react';
import { LANE_COLORS, type GraphLink, type GraphNode } from '../lib/graph';

const LANE_WIDTH = 11;
const PAD_LEFT = 12;
const PAD_RIGHT = 10;
/** Lanes further right share the last column, so the text always keeps its space. */
const MAX_LANES = 12;
const ROW_H = 52;
const CY = ROW_H / 2;

function laneX(col: number): number {
  return PAD_LEFT + Math.min(col, MAX_LANES - 1) * LANE_WIDTH;
}

function colorFor(idx: number): string {
  return LANE_COLORS[idx % LANE_COLORS.length];
}

function linkPath(link: GraphLink, y1: number, y2: number): string {
  const x1 = laneX(link.fromCol);
  const x2 = laneX(link.toCol);
  if (x1 === x2) return `M ${x1} ${y1} V ${y2}`;
  const mid = (y1 + y2) / 2;
  return `M ${x1} ${y1} C ${x1} ${mid}, ${x2} ${mid}, ${x2} ${y2}`;
}

export const CommitGraphSvg = memo(function CommitGraphSvg({
  node,
  isHead,
}: {
  node: GraphNode | undefined;
  isHead: boolean;
}) {
  const cols = Math.min(node?.totalCols ?? 1, MAX_LANES);
  const width = PAD_LEFT + (cols - 1) * LANE_WIDTH + PAD_RIGHT;
  const cx = laneX(node?.col ?? 0);
  const nodeColor = colorFor(node?.colorIndex ?? 0);
  const links = node
    ? [
        ...node.passing.map((link) => ({ link, y1: 0, y2: ROW_H })),
        ...node.incoming.map((link) => ({ link, y1: 0, y2: CY })),
        ...node.outgoing.map((link) => ({ link, y1: CY, y2: ROW_H })),
      ]
    : [];

  return (
    <svg
      width={width}
      height={ROW_H}
      viewBox={`0 0 ${width} ${ROW_H}`}
      style={{ flexShrink: 0, display: 'block', overflow: 'hidden' }}
      aria-hidden="true"
    >
      {links.map(({ link, y1, y2 }, idx) => (
        <path
          key={idx}
          d={linkPath(link, y1, y2)}
          fill="none"
          stroke={colorFor(link.colorIndex)}
          strokeWidth={2}
          strokeLinecap="round"
        />
      ))}

      {/* Node dot */}
      {isHead && (
        <circle
          cx={cx}
          cy={CY}
          r={7}
          fill="none"
          stroke="var(--nc-accent)"
          strokeWidth={1.6}
          strokeOpacity={0.65}
        />
      )}
      {node?.isMerge ? (
        <>
          <circle
            cx={cx}
            cy={CY}
            r={4.6}
            fill="var(--nc-bg)"
            stroke={nodeColor}
            strokeWidth={2.2}
          />
          <circle cx={cx} cy={CY} r={1.8} fill={nodeColor} />
        </>
      ) : (
        <circle
          cx={cx}
          cy={CY}
          r={4}
          fill={nodeColor}
          stroke="var(--nc-bg)"
          strokeWidth={1.5}
        />
      )}
    </svg>
  );
});
