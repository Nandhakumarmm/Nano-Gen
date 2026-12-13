use crate::compiler::analysis::edge_lowering::EdgeLoweringResult;
use crate::compiler::backend::ir_branch_patching::PatchedProgram;
use crate::compiler::backend::x86_64_moves::emit_resolved_moves;

#[derive(Debug, Clone, PartialEq)]
pub struct NativeEdgeAssembly {
    pub assembly: String,
    pub trampoline_count: usize,
    pub emitted_move_count: usize,
}

/// Convert an IR numeric label into a deterministic assembly label.
pub fn native_label(label: usize) -> String {
    format!(".Lnanogen_ir_{}", label)
}

/// Emit native x86_64 trampoline assembly for all patched edges.
///
/// The caller must append this fragment to the function assembly.
/// `temporary_offset` must be a reserved, aligned stack-frame offset
/// that does not overlap any spill slot.
pub fn emit_native_edge_integration(
    patched: &PatchedProgram,
    lowering: &EdgeLoweringResult,
    temporary_offset: i32,
) -> Result<NativeEdgeAssembly, String> {
    if temporary_offset <= 0 || temporary_offset % 8 != 0 {
        return Err(
            "Temporary stack offset must be positive and 8-byte aligned".into()
        );
    }

    let mut output = String::new();
    let mut move_count = 0usize;
    let mut trampoline_count = 0usize;

    for edge in &lowering.edges {
        if edge.moves.is_empty() {
            continue;
        }

        let key = (edge.from_block, edge.to_block);

        let trampoline_id = *patched.trampoline_labels
            .get(&key)
            .ok_or_else(|| format!(
                "Missing patched trampoline for edge {} -> {}",
                edge.from_block,
                edge.to_block
            ))?;

        let destination_id = *patched.block_labels
            .get(&edge.to_block)
            .ok_or_else(|| format!(
                "Missing destination label for block {}",
                edge.to_block
            ))?;

        let moves_assembly = emit_resolved_moves(
            &edge.moves,
            temporary_offset,
        )?;

        output.push_str(&format!(
            "{}:\n",
            native_label(trampoline_id)
        ));

        output.push_str(&moves_assembly);

        if !moves_assembly.is_empty() && !moves_assembly.ends_with('\n') {
            output.push('\n');
        }

        output.push_str(&format!(
            "    jmp {}\n",
            native_label(destination_id)
        ));

        move_count += edge.moves.len();
        trampoline_count += 1;
    }

    Ok(NativeEdgeAssembly {
        assembly: output,
        trampoline_count,
        emitted_move_count: move_count,
    })
}
