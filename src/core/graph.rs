//! Commit DAG lane layout algorithm (ported from src/lib/graph.ts).

use std::collections::HashMap;

use crate::core::models::CommitInfo;

pub const LANE_COLOR_COUNT: usize = 7;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraphLink {
    pub from_col: usize,
    pub to_col: usize,
    pub color_index: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraphNode {
    pub col: usize,
    pub color_index: usize,
    pub total_cols: usize,
    pub is_merge: bool,
    pub incoming: Vec<GraphLink>,
    pub outgoing: Vec<GraphLink>,
    pub passing: Vec<GraphLink>,
}

struct Lane {
    id: String,
    color_index: usize,
    hidden: bool,
}

/// Lays out the commit graph one row at a time. Lanes stay packed so each row is
/// only as wide as the active history at that point.
pub fn build_commit_graph(
    commits: &[CommitInfo],
    head_id: Option<&str>,
) -> HashMap<String, GraphNode> {
    let mut nodes = HashMap::with_capacity(commits.len());
    let mut next_color = 0usize;
    let mut alloc_color = || {
        let c = next_color % LANE_COLOR_COUNT;
        next_color += 1;
        c
    };

    let mut lanes: Vec<Lane> = Vec::new();
    if let Some(hid) = head_id {
        if commits.iter().any(|c| c.id == hid) {
            lanes.push(Lane {
                id: hid.to_string(),
                color_index: alloc_color(),
                hidden: true,
            });
        }
    }

    for commit in commits {
        let parents = &commit.parent_ids;
        let top = std::mem::take(&mut lanes);
        let own = top.iter().position(|lane| lane.id == commit.id);
        let col = own.unwrap_or(top.len());
        let color_index = match own {
            Some(idx) => top[idx].color_index,
            None => alloc_color(),
        };

        let mut bottom: Vec<Lane> = Vec::with_capacity(top.len() + parents.len());
        let mut incoming: Vec<GraphLink> = Vec::new();
        let mut outgoing: Vec<GraphLink> = Vec::new();
        let mut passing: Vec<GraphLink> = Vec::new();

        let place = |bottom: &mut Vec<Lane>, id: &str, color: usize, hidden: bool| -> usize {
            if let Some(existing) = bottom.iter().position(|l| l.id == id) {
                if !hidden {
                    bottom[existing].hidden = false;
                }
                existing
            } else {
                bottom.push(Lane {
                    id: id.to_string(),
                    color_index: color,
                    hidden,
                });
                bottom.len() - 1
            }
        };

        for (i, lane) in top.iter().enumerate() {
            if lane.id == commit.id {
                if !lane.hidden {
                    incoming.push(GraphLink {
                        from_col: i,
                        to_col: col,
                        color_index: lane.color_index,
                    });
                }
                if own == Some(i) {
                    if let Some(first_parent) = parents.first() {
                        let to_col = place(&mut bottom, first_parent, color_index, false);
                        outgoing.push(GraphLink {
                            from_col: col,
                            to_col,
                            color_index,
                        });
                    }
                }
                continue;
            }
            let to_col = place(&mut bottom, &lane.id, lane.color_index, lane.hidden);
            if !lane.hidden {
                passing.push(GraphLink {
                    from_col: i,
                    to_col,
                    color_index: lane.color_index,
                });
            }
        }

        if own.is_none() {
            if let Some(first_parent) = parents.first() {
                let to_col = place(&mut bottom, first_parent, color_index, false);
                outgoing.push(GraphLink {
                    from_col: col,
                    to_col,
                    color_index,
                });
            }
        }

        for parent in parents.iter().skip(1) {
            let color = bottom
                .iter()
                .find(|l| l.id == *parent)
                .map(|l| l.color_index)
                .unwrap_or_else(&mut alloc_color);
            let to_col = place(&mut bottom, parent, color, false);
            outgoing.push(GraphLink {
                from_col: col,
                to_col,
                color_index: color,
            });
        }

        let total_cols = (col + 1).max(top.len()).max(bottom.len());
        nodes.insert(
            commit.id.clone(),
            GraphNode {
                col,
                color_index,
                total_cols,
                is_merge: parents.len() > 1,
                incoming,
                outgoing,
                passing,
            },
        );
        lanes = bottom;
    }

    nodes
}
