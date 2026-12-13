use std::collections::BTreeSet;

use crate::compiler::analysis::cfg::ControlFlowGraph;
use crate::compiler::analysis::split_allocator::{
    RegisterMove,
    StorageLocation,
};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum MoveLocation {
    Register(String),
    Stack(i32),
    Temporary(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedMove {
    pub from: MoveLocation,
    pub to: MoveLocation,
}

fn convert_location(location: &StorageLocation) -> MoveLocation {
    match location {
        StorageLocation::Register(name) => {
            MoveLocation::Register(name.clone())
        }
        StorageLocation::Stack(offset) => {
            MoveLocation::Stack(*offset)
        }
    }
}

#[derive(Debug, Clone)]
struct PendingMove {
    from: MoveLocation,
    to: MoveLocation,
}

pub fn resolve_parallel_moves(
    moves: &[RegisterMove],
) -> Result<Vec<ResolvedMove>, String> {
    let mut pending = Vec::new();
    let mut destinations = BTreeSet::new();

    // Validate destinations and remove identity moves.
    for movement in moves {
        let from = convert_location(&movement.from);
        let to = convert_location(&movement.to);

        if from == to {
            continue;
        }

        if !destinations.insert(to.clone()) {
            return Err(format!(
                "Multiple parallel moves target the same location: {:?}",
                to
            ));
        }

        pending.push(PendingMove { from, to });
    }

    let mut output = Vec::new();
    let temporary = MoveLocation::Temporary(
        "parallel_copy_tmp".to_string()
    );

    while !pending.is_empty() {
        // A destination can be overwritten safely when no remaining
        // move needs its current value as a source.
        let safe_index = pending.iter().position(|candidate| {
            !pending.iter().any(|other| {
                other.from == candidate.to
            })
        });

        if let Some(index) = safe_index {
            let movement = pending.remove(index);

            output.push(ResolvedMove {
                from: movement.from,
                to: movement.to,
            });

            continue;
        }

        // No safe move exists: the remaining graph contains a cycle.
        // Preserve one source in temporary storage, then rewrite
        // every matching source to use that temporary value.
        let cycle_source = pending[0].from.clone();

        if cycle_source == temporary {
            return Err(
                "Parallel-copy temporary location collision".into()
            );
        }

        output.push(ResolvedMove {
            from: cycle_source.clone(),
            to: temporary.clone(),
        });

        for movement in &mut pending {
            if movement.from == cycle_source {
                movement.from = temporary.clone();
            }
        }
    }

    Ok(output)
}

/// A critical edge exists when the source has multiple successors
/// and the destination has multiple predecessors.
pub fn is_critical_edge(
    cfg: &ControlFlowGraph,
    from_block: usize,
    to_block: usize,
) -> bool {
    let Some(source) = cfg.blocks.get(from_block) else {
        return false;
    };

    let Some(target) = cfg.blocks.get(to_block) else {
        return false;
    };

    source.successors.contains(&to_block)
        && source.successors.len() > 1
        && target.predecessors.len() > 1
}

pub fn find_critical_edges(
    cfg: &ControlFlowGraph,
) -> Vec<(usize, usize)> {
    let mut edges = Vec::new();

    for block in &cfg.blocks {
        for successor in &block.successors {
            if is_critical_edge(cfg, block.id, *successor) {
                edges.push((block.id, *successor));
            }
        }
    }

    edges.sort_unstable();
    edges
}
