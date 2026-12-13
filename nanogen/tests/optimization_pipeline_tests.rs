use nanogen::compiler::Compiler;
use nanogen::compiler::ir::{IRConstant, Instruction};
use nanogen::compiler::pipeline::OptimizationPipeline;
use nanogen::lexer::tokenize;
use nanogen::parser::Parser;

fn compile(source: &str) -> nanogen::compiler::ir::IRProgram {
    let tokens = tokenize(source).unwrap();
    let mut parser = Parser::new(tokens);
    let ast = parser.parse().unwrap();
    Compiler::new().compile(&ast).unwrap()
}

#[test]
fn pipeline_propagates_and_folds() {
    let mut p = compile("A = 10\nB = A + 20\nprint(B)");
    let report = OptimizationPipeline::new().optimize(&mut p);

    assert!(report.propagation.propagated_variables >= 1);

    assert!(p.instructions.iter().any(
        |i| matches!(i, Instruction::LoadConst(IRConstant::Int(30)))
    ));
}

#[test]
fn pipeline_removes_dead_assignments() {
    let mut p = compile("A = 10\nB = 20\nC = 30");
    let report = OptimizationPipeline::new().optimize(&mut p);

    assert_eq!(report.dead_code.removed_assignments, 3);
    assert!(p.instructions.is_empty());
}

#[test]
fn pipeline_preserves_print() {
    let mut p = compile("A = 42\nprint(A)");
    OptimizationPipeline::new().optimize(&mut p);

    assert!(p.instructions.iter().any(
        |i| matches!(i, Instruction::Call { name, .. } if name == "print")
    ));
    assert!(p.instructions.iter().any(
        |i| matches!(i, Instruction::LoadConst(IRConstant::Int(42)))
    ));
}

#[test]
fn pipeline_optimizes_function_body() {
    let mut p = compile(
        "func Calculate() { A = 10\nB = A + 20\nreturn B }"
    );

    OptimizationPipeline::new().optimize(&mut p);

    let f = p.functions.iter().find(|f| f.name == "Calculate").unwrap();

    assert!(f.instructions.iter().any(
        |i| matches!(i, Instruction::LoadConst(IRConstant::Int(30)))
    ));
    assert!(f.instructions.iter().any(
        |i| matches!(i, Instruction::Return)
    ));
}

#[test]
fn pipeline_preserves_division_by_zero() {
    let mut p = compile("A = 10 / 0");
    let before = p.instructions.clone();

    OptimizationPipeline::new().optimize(&mut p);

    assert_eq!(p.instructions, before);
}
