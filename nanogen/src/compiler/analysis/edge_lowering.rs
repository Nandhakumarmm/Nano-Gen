use crate::compiler::analysis::parallel_copy::{
    find_critical_edges,
    resolve_parallel_moves,
    ResolvedMove,
};
use crate::compiler::analysis::split_allocator::SplitAllocationResult;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoweredEdge {
    pub from_block: usize,
    pub to_block: usize,
    pub requires_critical_edge_split: bool,
    pub moves: Vec<ResolvedMove>,
}

#[derive(Debug, Clone)]
pub struct EdgeLoweringResult {
    pub edges: Vec<LoweredEdge>,
    pub critical_edges: Vec<(usize, usize)>,
    pub total_moves: usize,
}

/// Converts block allocation transitions into ordered move sequences.
/// This is a lowering plan; it does not yet emit machine instructions.
pub fn lower_edge_transitions(
    allocation: &SplitAllocationResult,
) -> Result<EdgeLoweringResult, String> {
    let critical_edges = find_critical_edges(&allocation.cfg);
    let mut edges = Vec::new();
    let mut total_moves = 0;

    for transition in &allocation.transitions {
        let resolved = resolve_parallel_moves(&transition.moves)?;
        total_moves += resolved.len();

        let requires_critical_edge_split = critical_edges
            .contains(&(transition.from_block, transition.to_block));

        edges.push(LoweredEdge {
            from_block: transition.from_block,
            to_block: transition.to_block,
            requires_critical_edge_split,
            moves: resolved,
        });
    }

    edges.sort_by_key(|edge| (edge.from_block, edge.to_block));

    Ok(EdgeLoweringResult {
        edges,
        critical_edges,
        total_moves,
    })
}
