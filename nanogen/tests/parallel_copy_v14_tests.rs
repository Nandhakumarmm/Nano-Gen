use nanogen::compiler::analysis::cfg::build_cfg;
use nanogen::compiler::analysis::parallel_copy::{
    find_critical_edges,
    resolve_parallel_moves,
    MoveLocation,
};
use nanogen::compiler::analysis::split_allocator::{
    RegisterMove,
    StorageLocation,
};
use nanogen::compiler::ir::{IRConstant, Instruction};

fn register_move(
    variable: &str,
    from: StorageLocation,
    to: StorageLocation,
) -> RegisterMove {
    RegisterMove {
        variable: variable.to_string(),
        from,
        to,
    }
}

#[test]
fn resolves_simple_register_move() {
    let moves = vec![
        register_move(
            "x",
            StorageLocation::Register("r8".into()),
            StorageLocation::Register("r9".into()),
        ),
    ];

    let result = resolve_parallel_moves(&moves).unwrap();

    assert_eq!(result.len(), 1);
    assert_eq!(result[0].from, MoveLocation::Register("r8".into()));
    assert_eq!(result[0].to, MoveLocation::Register("r9".into()));
}

#[test]
fn resolves_register_swap_using_temporary() {
    let moves = vec![
        register_move(
            "a",
            StorageLocation::Register("r8".into()),
            StorageLocation::Register("r9".into()),
        ),
        register_move(
            "b",
            StorageLocation::Register("r9".into()),
            StorageLocation::Register("r8".into()),
        ),
    ];

    let result = resolve_parallel_moves(&moves).unwrap();

    assert_eq!(result.len(), 3);

    assert_eq!(result[0].from, MoveLocation::Register("r8".into()));
    assert_eq!(
        result[0].to,
        MoveLocation::Temporary("parallel_copy_tmp".into())
    );

    assert_eq!(result[1].from, MoveLocation::Register("r9".into()));
    assert_eq!(result[1].to, MoveLocation::Register("r8".into()));

    assert_eq!(
        result[2].from,
        MoveLocation::Temporary("parallel_copy_tmp".into())
    );
    assert_eq!(result[2].to, MoveLocation::Register("r9".into()));
}

#[test]
fn removes_identity_moves() {
    let moves = vec![
        register_move(
            "x",
            StorageLocation::Register("r8".into()),
            StorageLocation::Register("r8".into()),
        ),
    ];

    let result = resolve_parallel_moves(&moves).unwrap();
    assert!(result.is_empty());
}

#[test]
fn resolves_register_to_stack_move() {
    let moves = vec![
        register_move(
            "x",
            StorageLocation::Register("r8".into()),
            StorageLocation::Stack(8),
        ),
    ];

    let result = resolve_parallel_moves(&moves).unwrap();

    assert_eq!(result.len(), 1);
    assert_eq!(result[0].from, MoveLocation::Register("r8".into()));
    assert_eq!(result[0].to, MoveLocation::Stack(8));
}

#[test]
fn rejects_duplicate_destinations() {
    let moves = vec![
        register_move(
            "a",
            StorageLocation::Register("r8".into()),
            StorageLocation::Register("r9".into()),
        ),
        register_move(
            "b",
            StorageLocation::Register("r10".into()),
            StorageLocation::Register("r9".into()),
        ),
    ];

    assert!(resolve_parallel_moves(&moves).is_err());
}

#[test]
fn detects_critical_edge() {
    let instructions = vec![
        Instruction::Label(0),
        Instruction::LoadConst(IRConstant::Bool(true)),
        Instruction::JumpIfFalse(2),
        Instruction::LoadConst(IRConstant::Int(1)),
        Instruction::Jump(2),
        Instruction::Label(2),
        Instruction::Return,
    ];

    let cfg = build_cfg(&instructions).unwrap();
    let edges = find_critical_edges(&cfg);

    assert_eq!(edges, vec![(0, 2)]);
}
