use nanogen::compiler::analysis::parallel_copy::{
    MoveLocation,
    ResolvedMove,
};
use nanogen::compiler::backend::x86_64_moves::{
    emit_resolved_moves,
};

fn movement(from: MoveLocation, to: MoveLocation) -> ResolvedMove {
    ResolvedMove { from, to }
}

#[test]
fn emits_register_to_register_move() {
    let moves = vec![
        movement(
            MoveLocation::Register("r8".into()),
            MoveLocation::Register("r9".into()),
        ),
    ];

    let assembly = emit_resolved_moves(&moves, 16).unwrap();

    assert_eq!(assembly, "    movq %r8, %r9\n");
}

#[test]
fn emits_register_to_stack_move() {
    let moves = vec![
        movement(
            MoveLocation::Register("rax".into()),
            MoveLocation::Stack(8),
        ),
    ];

    let assembly = emit_resolved_moves(&moves, 16).unwrap();

    assert_eq!(assembly, "    movq %rax, -8(%rbp)\n");
}

#[test]
fn emits_stack_to_register_move() {
    let moves = vec![
        movement(
            MoveLocation::Stack(16),
            MoveLocation::Register("r10".into()),
        ),
    ];

    let assembly = emit_resolved_moves(&moves, 24).unwrap();

    assert_eq!(assembly, "    movq -16(%rbp), %r10\n");
}

#[test]
fn emits_memory_to_memory_using_scratch_register() {
    let moves = vec![
        movement(
            MoveLocation::Stack(8),
            MoveLocation::Stack(16),
        ),
    ];

    let assembly = emit_resolved_moves(&moves, 24).unwrap();

    assert_eq!(
        assembly,
        "    movq -8(%rbp), %r11\n    movq %r11, -16(%rbp)\n"
    );
}

#[test]
fn emits_temporary_stack_location() {
    let moves = vec![
        movement(
            MoveLocation::Register("r8".into()),
            MoveLocation::Temporary("parallel_copy_tmp".into()),
        ),
        movement(
            MoveLocation::Temporary("parallel_copy_tmp".into()),
            MoveLocation::Register("r9".into()),
        ),
    ];

    let assembly = emit_resolved_moves(&moves, 32).unwrap();

    assert_eq!(
        assembly,
        "    movq %r8, -32(%rbp)\n    movq -32(%rbp), %r9\n"
    );
}

#[test]
fn rejects_invalid_register_name() {
    let moves = vec![
        movement(
            MoveLocation::Register("not_a_register".into()),
            MoveLocation::Register("r9".into()),
        ),
    ];

    assert!(emit_resolved_moves(&moves, 16).is_err());
}

#[test]
fn rejects_unaligned_stack_offset() {
    let moves = vec![
        movement(
            MoveLocation::Stack(7),
            MoveLocation::Register("rax".into()),
        ),
    ];

    assert!(emit_resolved_moves(&moves, 16).is_err());
}

#[test]
fn rejects_scratch_register_as_allocated_location() {
    let moves = vec![
        movement(
            MoveLocation::Register("r11".into()),
            MoveLocation::Register("r9".into()),
        ),
    ];

    assert!(emit_resolved_moves(&moves, 16).is_err());
}
