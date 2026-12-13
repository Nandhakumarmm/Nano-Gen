use crate::compiler::analysis::edge_lowering::{
    EdgeLoweringResult,
    LoweredEdge,
};
use crate::compiler::backend::x86_64_moves::emit_resolved_moves;

pub fn basic_block_label(block_id: usize) -> String {
    format!(".Lnanogen_bb_{}", block_id)
}

pub fn edge_trampoline_label(
    from_block: usize,
    to_block: usize,
) -> String {
    format!(
        ".Lnanogen_edge_{}_{}",
        from_block,
        to_block
    )
}

/// Returns the label a predecessor branch should target.
/// Edges without moves can branch directly to the destination block.
pub fn edge_target_label(edge: &LoweredEdge) -> String {
    if edge.moves.is_empty() {
        basic_block_label(edge.to_block)
    } else {
        edge_trampoline_label(edge.from_block, edge.to_block)
    }
}

/// Emits one edge-specific trampoline.
///
/// The caller must:
/// - reserve temporary_offset in the stack frame;
/// - emit destination basic-block labels;
/// - redirect the matching predecessor branch to edge_target_label().
pub fn emit_edge_trampoline(
    edge: &LoweredEdge,
    temporary_offset: i32,
) -> Result<String, String> {
    if edge.moves.is_empty() {
        return Ok(String::new());
    }

    let mut output = String::new();

    output.push_str(&format!(
        "{}:\n",
        edge_trampoline_label(edge.from_block, edge.to_block)
    ));

    output.push_str(
        &emit_resolved_moves(&edge.moves, temporary_offset)?
    );

    output.push_str(&format!(
        "    jmp {}\n",
        basic_block_label(edge.to_block)
    ));

    Ok(output)
}

/// Emits all required edge trampolines in deterministic order.
pub fn emit_edge_trampolines(
    lowering: &EdgeLoweringResult,
    temporary_offset: i32,
) -> Result<String, String> {
    let mut output = String::new();

    for edge in &lowering.edges {
        output.push_str(
            &emit_edge_trampoline(edge, temporary_offset)?
        );
    }

    Ok(output)
}
