use nanogen::compiler::analysis::linear_scan::{
    allocate_linear_scan,
    validate_linear_scan_result,
};
use nanogen::compiler::backend::linear_scan_backend::
    build_linear_scan_executable;
use nanogen::compiler::ir::{
    IRConstant,
    IRProgram,
    Instruction,
};

fn constant(value: i64) -> Instruction {
    Instruction::LoadConst(IRConstant::Int(value))
}

fn branch_program(condition: i64) -> IRProgram {
    IRProgram {
        instructions: vec![
            constant(1),
            Instruction::StoreVar("x".into()),

            constant(condition),
            Instruction::JumpIfFalse(1),

            constant(2),
            Instruction::StoreVar("x".into()),
            Instruction::Jump(2),

            Instruction::Label(1),
            Instruction::Label(2),

            Instruction::LoadVar("x".into()),
            Instruction::Return,
        ],
        functions: vec![],
    }
}

#[test]
fn validator_accepts_valid_allocation() {
    let instructions = vec![
        constant(10),
        Instruction::StoreVar("a".into()),
        Instruction::LoadVar("a".into()),
        Instruction::Pop,
    ];

    let allocation =
        allocate_linear_scan(&instructions, &["r8", "r9"]).unwrap();

    assert!(validate_linear_scan_result(&allocation).is_ok());
}

#[test]
fn validator_rejects_overlapping_register_assignments() {
    use std::collections::{BTreeMap, BTreeSet};

    use nanogen::compiler::analysis::live_intervals::LiveInterval;
    use nanogen::compiler::analysis::linear_scan::LinearScanResult;

    let mut assignments = BTreeMap::new();
    assignments.insert("a".to_string(), "r8".to_string());
    assignments.insert("b".to_string(), "r8".to_string());

    let result = LinearScanResult {
        assignments,
        spills: BTreeSet::new(),
        intervals: vec![
            LiveInterval {
                variable: "a".into(),
                start: 0,
                end: 5,
            },
            LiveInterval {
                variable: "b".into(),
                start: 3,
                end: 8,
            },
        ],
    };

    assert!(validate_linear_scan_result(&result).is_err());
}

#[test]
fn validator_rejects_variable_with_no_storage() {
    use std::collections::{BTreeMap, BTreeSet};

    use nanogen::compiler::analysis::live_intervals::LiveInterval;
    use nanogen::compiler::analysis::linear_scan::LinearScanResult;

    let result = LinearScanResult {
        assignments: BTreeMap::new(),
        spills: BTreeSet::new(),
        intervals: vec![
            LiveInterval {
                variable: "missing".into(),
                start: 0,
                end: 2,
            },
        ],
    };

    assert!(validate_linear_scan_result(&result).is_err());
}

#[test]
fn native_branch_true_returns_two() {
    let program = branch_program(1);
    let path = std::env::temp_dir().join("nanogen_v10_branch_true");

    build_linear_scan_executable(&program, &path).unwrap();

    let status = std::process::Command::new(&path)
        .status()
        .unwrap();

    assert_eq!(status.code(), Some(2));

    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(path.with_extension("s"));
}

#[test]
fn native_branch_false_returns_one() {
    let program = branch_program(0);
    let path = std::env::temp_dir().join("nanogen_v10_branch_false");

    build_linear_scan_executable(&program, &path).unwrap();

    let status = std::process::Command::new(&path)
        .status()
        .unwrap();

    assert_eq!(status.code(), Some(1));

    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(path.with_extension("s"));
}
