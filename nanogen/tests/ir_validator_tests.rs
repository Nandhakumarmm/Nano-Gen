use nanogen::compiler::ir::{
    IRConstant, IRFunction, IRProgram, Instruction
};
use nanogen::compiler::validator::IRValidator;

fn empty_program() -> IRProgram {
    IRProgram {
        instructions: Vec::new(),
        functions: Vec::new(),
    }
}

#[test]
fn accepts_valid_program() {
    let mut p = empty_program();

    p.instructions = vec![
        Instruction::LoadConst(IRConstant::Int(10)),
        Instruction::StoreVar("A".into()),
    ];

    p.functions.push(IRFunction {
        name: "Add".into(),
        params: vec!["A".into(), "B".into()],
        instructions: vec![
            Instruction::LoadVar("A".into()),
            Instruction::Return,
        ],
    });

    let report = IRValidator::new().validate(&p);
    assert!(report.valid);
    assert!(report.errors.is_empty());
}

#[test]
fn detects_duplicate_labels() {
    let mut p = empty_program();
    p.instructions = vec![
        Instruction::Label(1),
        Instruction::Label(1),
    ];

    let report = IRValidator::new().validate(&p);
    assert!(!report.valid);
    assert!(report.errors.iter().any(
        |e| e.message.contains("Duplicate label")
    ));
}

#[test]
fn detects_missing_jump_target() {
    let mut p = empty_program();
    p.instructions = vec![Instruction::Jump(99)];

    let report = IRValidator::new().validate(&p);
    assert!(!report.valid);
    assert!(report.errors.iter().any(
        |e| e.message.contains("does not exist")
    ));
}

#[test]
fn rejects_top_level_return() {
    let mut p = empty_program();
    p.instructions = vec![Instruction::Return];

    let report = IRValidator::new().validate(&p);
    assert!(!report.valid);
    assert!(report.errors.iter().any(
        |e| e.message.contains("not allowed at top level")
    ));
}

#[test]
fn detects_duplicate_function_names() {
    let mut p = empty_program();

    for _ in 0..2 {
        p.functions.push(IRFunction {
            name: "Calculate".into(),
            params: vec![],
            instructions: vec![],
        });
    }

    let report = IRValidator::new().validate(&p);
    assert!(!report.valid);
    assert!(report.errors.iter().any(
        |e| e.message.contains("Duplicate function name")
    ));
}

#[test]
fn detects_duplicate_parameters() {
    let mut p = empty_program();

    p.functions.push(IRFunction {
        name: "Add".into(),
        params: vec!["X".into(), "X".into()],
        instructions: vec![Instruction::Return],
    });

    let report = IRValidator::new().validate(&p);
    assert!(!report.valid);
    assert!(report.errors.iter().any(
        |e| e.message.contains("Duplicate parameter")
    ));
}
