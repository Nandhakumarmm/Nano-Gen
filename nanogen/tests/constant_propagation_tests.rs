use nanogen::compiler::Compiler;
use nanogen::compiler::ir::{IRConstant, Instruction};
use nanogen::compiler::propagation::ConstantPropagation;
use nanogen::lexer::tokenize;
use nanogen::parser::Parser;

fn compile(source: &str) -> nanogen::compiler::ir::IRProgram {
    let tokens = tokenize(source).unwrap();
    let mut parser = Parser::new(tokens);
    let ast = parser.parse().unwrap();
    Compiler::new().compile(&ast).unwrap()
}

#[test]
fn propagates_variable_value() {
    let mut p = compile("A = 10\nB = A");
    let report = ConstantPropagation::new().optimize(&mut p);

    assert_eq!(report.propagated_variables, 1);

    assert!(p.instructions.iter().any(
        |i| matches!(i, Instruction::LoadConst(IRConstant::Int(10)))
    ));
    assert!(!p.instructions.iter().any(
        |i| matches!(i, Instruction::LoadVar(name) if name == "A")
    ));
}

#[test]
fn propagates_and_calculates_expression() {
    let mut p = compile("A = 10\nB = A + 20");
    ConstantPropagation::new().optimize(&mut p);

    assert!(p.instructions.iter().any(
        |i| matches!(i, Instruction::LoadConst(IRConstant::Int(30)))
    ));
}

#[test]
fn updates_reassigned_variable() {
    let mut p = compile("A = 10\nA = 20\nB = A");
    ConstantPropagation::new().optimize(&mut p);

    assert!(p.instructions.iter().any(
        |i| matches!(i, Instruction::LoadConst(IRConstant::Int(20)))
    ));
    assert!(!p.instructions.iter().any(
        |i| matches!(i, Instruction::LoadVar(name) if name == "A")
    ));
}

#[test]
fn does_not_propagate_unknown_variable() {
    let mut p = compile("B = Unknown");
    ConstantPropagation::new().optimize(&mut p);

    assert!(p.instructions.iter().any(
        |i| matches!(i, Instruction::LoadVar(name) if name == "Unknown")
    ));
}

#[test]
fn propagates_inside_function() {
    let mut p = compile(
        "func Calculate() { A = 10\nB = A }"
    );
    ConstantPropagation::new().optimize(&mut p);

    let f = p.functions.iter().find(|f| f.name == "Calculate").unwrap();

    assert!(!f.instructions.iter().any(
        |i| matches!(i, Instruction::LoadVar(name) if name == "A")
    ));
}
