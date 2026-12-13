use nanogen::compiler::Compiler;
use nanogen::compiler::ir::{Instruction, IRConstant};
use nanogen::lexer::tokenize;
use nanogen::parser::Parser;

fn compile_source(source: &str) -> nanogen::compiler::ir::IRProgram {
    let tokens = tokenize(source).expect("Lexer failed");
    let mut parser = Parser::new(tokens);
    let ast = parser.parse().expect("Parser failed");
    Compiler::new().compile(&ast).expect("Compiler failed")
}

#[test]
fn arithmetic_to_ir() {
    let p = compile_source("A = 10 + 20");
    assert!(p.instructions.iter().any(
        |i| matches!(i, Instruction::Binary(_))
    ));
}

#[test]
fn variable_assignment_to_ir() {
    let p = compile_source("A = 42");
    assert!(p.instructions.iter().any(
        |i| matches!(i, Instruction::StoreVar(n) if n == "A")
    ));
}

#[test]
fn function_registration_to_ir() {
    let p = compile_source("func Add(X, Y) { return X + Y }");
    let f = p.functions.iter().find(|f| f.name == "Add").unwrap();

    assert_eq!(f.params, vec!["X", "Y"]);
    assert!(f.instructions.iter().any(
        |i| matches!(i, Instruction::Return)
    ));
}

#[test]
fn if_else_to_ir() {
    let p = compile_source(
        "A = 10\nif A > 5 { A = 20 } else { A = 0 }"
    );

    assert!(p.instructions.iter().any(
        |i| matches!(i, Instruction::JumpIfFalse(_))
    ));
    assert!(p.instructions.iter().any(
        |i| matches!(i, Instruction::Jump(_))
    ));
    assert!(p.instructions.iter().any(
        |i| matches!(i, Instruction::Label(_))
    ));
}

#[test]
fn function_call_to_ir() {
    let p = compile_source("A = Add(10, 20)");

    assert!(p.instructions.iter().any(
        |i| matches!(i, Instruction::Call { name, arg_count: 2 } if name == "Add")
    ));
}

#[test]
fn constant_loading() {
    let p = compile_source("A = 100");

    assert!(p.instructions.iter().any(
        |i| matches!(i, Instruction::LoadConst(IRConstant::Int(100)))
    ));
}
