use nanogen::compiler::Compiler;
use nanogen::compiler::optimizer::Optimizer;
use nanogen::compiler::ir::{IRConstant, Instruction};
use nanogen::lexer::tokenize;
use nanogen::parser::Parser;

fn compile(source: &str) -> nanogen::compiler::ir::IRProgram {
    let tokens = tokenize(source).unwrap();
    let mut parser = Parser::new(tokens);
    let ast = parser.parse().unwrap();
    Compiler::new().compile(&ast).unwrap()
}

#[test]
fn folds_addition() {
    let mut p = compile("A = 10 + 20");
    let report = Optimizer::new().optimize(&mut p);

    assert_eq!(report.folded_operations, 1);
    assert!(p.instructions.iter().any(
        |i| matches!(i, Instruction::LoadConst(IRConstant::Int(30)))
    ));
}

#[test]
fn folds_multiplication() {
    let mut p = compile("A = 10 * 5");
    Optimizer::new().optimize(&mut p);

    assert!(p.instructions.iter().any(
        |i| matches!(i, Instruction::LoadConst(IRConstant::Int(50)))
    ));
}

#[test]
fn folds_float_addition() {
    let mut p = compile("A = 1.5 + 2.5");
    Optimizer::new().optimize(&mut p);

    assert!(p.instructions.iter().any(
        |i| matches!(i, Instruction::LoadConst(IRConstant::Float(v)) if (*v - 4.0).abs() < 1e-9)
    ));
}

#[test]
fn preserves_division_by_zero() {
    let mut p = compile("A = 10 / 0");
    let before = p.instructions.clone();

    Optimizer::new().optimize(&mut p);

    assert_eq!(p.instructions, before);
}

#[test]
fn folds_function_body() {
    let mut p = compile("func Add() { return 10 + 20 }");
    Optimizer::new().optimize(&mut p);

    let f = p.functions.iter().find(|f| f.name == "Add").unwrap();

    assert!(f.instructions.iter().any(
        |i| matches!(i, Instruction::LoadConst(IRConstant::Int(30)))
    ));
}
