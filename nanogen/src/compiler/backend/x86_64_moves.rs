use crate::compiler::analysis::parallel_copy::{
    MoveLocation,
    ResolvedMove,
};

const SCRATCH_REGISTER: &str = "%r11";

fn validate_register(name: &str) -> Result<(), String> {
    const ALLOWED: &[&str] = &[
        "rax", "rbx", "rcx", "rdx",
        "rsi", "rdi", "r8", "r9",
        "r10", "r12", "r13", "r14", "r15",
    ];

    if !ALLOWED.contains(&name) {
        return Err(format!("Unsupported or reserved register: {}", name));
    }

    Ok(())
}

fn stack_operand(offset: i32) -> Result<String, String> {
    if offset <= 0 || offset % 8 != 0 {
        return Err(format!("Invalid stack offset: {}", offset));
    }

    Ok(format!("-{}(%rbp)", offset))
}

fn location_operand(
    location: &MoveLocation,
    temporary_offset: i32,
) -> Result<String, String> {
    match location {
        MoveLocation::Register(name) => {
            validate_register(name)?;
            Ok(format!("%{}", name))
        }

        MoveLocation::Stack(offset) => {
            stack_operand(*offset)
        }

        MoveLocation::Temporary(_) => {
            stack_operand(temporary_offset)
        }
    }
}

/// Emit one 64-bit move.
/// Memory-to-memory moves use the reserved scratch register r11.
fn emit_one_move(
    movement: &ResolvedMove,
    temporary_offset: i32,
) -> Result<String, String> {
    let source = location_operand(&movement.from, temporary_offset)?;
    let destination = location_operand(&movement.to, temporary_offset)?;

    if source == destination {
        return Ok(String::new());
    }

    let source_is_memory = source.contains('(');
    let destination_is_memory = destination.contains('(');

    if source_is_memory && destination_is_memory {
        return Ok(format!(
            "    movq {}, {}\n    movq {}, {}\n",
            source,
            SCRATCH_REGISTER,
            SCRATCH_REGISTER,
            destination
        ));
    }

    Ok(format!(
        "    movq {}, {}\n",
        source,
        destination
    ))
}

/// Emit an ordered parallel-copy sequence.
///
/// `temporary_offset` must be a reserved stack slot outside the
/// allocator's spill slots. The caller must reserve this stack space
/// in the function frame before executing the emitted instructions.
pub fn emit_resolved_moves(
    moves: &[ResolvedMove],
    temporary_offset: i32,
) -> Result<String, String> {
    // Validate the temporary slot even when this sequence has no cycle.
    stack_operand(temporary_offset)?;

    let mut assembly = String::new();

    for movement in moves {
        assembly.push_str(
            &emit_one_move(movement, temporary_offset)?
        );
    }

    Ok(assembly)
}
