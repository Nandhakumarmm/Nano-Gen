use nanogen::compiler::analysis::analyze_liveness;
use nanogen::compiler::ir::Instruction;

fn has(
    set: &std::collections::BTreeSet<String>,
    name: &str,
) -> bool {
    set.contains(name)
}

#[test]
fn detects_variable_use() {
    let code = vec![
        Instruction::LoadVar("x".into()),
        Instruction::Pop,
    ];

    let result = analyze_liveness(&code).unwrap();

    assert!(has(&result.use_set[0], "x"));
    assert!(has(&result.live_in[0], "x"));
}

#[test]
fn detects_variable_definition() {
    let code = vec![
        Instruction::LoadConst(
            nanogen::compiler::ir::IRConstant::Int(10)
        ),
        Instruction::StoreVar("x".into()),
    ];

    let result = analyze_liveness(&code).unwrap();

    assert!(has(&result.def_set[1], "x"));
    assert!(!has(&result.live_in[1], "x"));
}

#[test]
fn kills_previous_definition() {
    let code = vec![
        Instruction::LoadVar("x".into()),
        Instruction::StoreVar("x".into()),
    ];

    let result = analyze_liveness(&code).unwrap();

    assert!(has(&result.live_in[0], "x"));
    assert!(!has(&result.live_in[1], "x"));
}

#[test]
fn propagates_liveness_backward() {
    let code = vec![
        Instruction::LoadVar("a".into()),
        Instruction::LoadVar("b".into()),
        Instruction::Pop,
        Instruction::Pop,
    ];

    let result = analyze_liveness(&code).unwrap();

    assert!(has(&result.live_in[0], "a"));
    assert!(has(&result.live_in[0], "b"));
}

#[test]
fn handles_conditional_branches() {
    let code = vec![
        Instruction::LoadVar("condition".into()),
        Instruction::JumpIfFalse(1),
        Instruction::LoadVar("left".into()),
        Instruction::Pop,
        Instruction::Jump(2),
        Instruction::Label(1),
        Instruction::LoadVar("right".into()),
        Instruction::Pop,
        Instruction::Label(2),
    ];

    let result = analyze_liveness(&code).unwrap();

    assert!(has(&result.live_in[0], "condition"));
    assert!(has(&result.live_in[0], "left"));
    assert!(has(&result.live_in[0], "right"));
}

#[test]
fn rejects_missing_jump_target() {
    let code = vec![
        Instruction::Jump(999),
    ];

    assert!(analyze_liveness(&code).is_err());
}

#[test]
fn detects_loop_liveness() {
    let code = vec![
        Instruction::Label(1),
        Instruction::LoadVar("counter".into()),
        Instruction::JumpIfFalse(2),
        Instruction::LoadVar("value".into()),
        Instruction::Pop,
        Instruction::Jump(1),
        Instruction::Label(2),
    ];

    let result = analyze_liveness(&code).unwrap();

    assert!(has(&result.live_in[0], "counter"));
    assert!(has(&result.live_in[0], "value"));
}
