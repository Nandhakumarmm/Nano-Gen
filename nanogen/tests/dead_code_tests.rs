use nanogen::compiler::Compiler;
use nanogen::compiler::dead_code::DeadCodeElimination;
use nanogen::compiler::ir::Instruction;
use nanogen::lexer::tokenize;
use nanogen::parser::Parser;

fn compile(source: &str) -> nanogen::compiler::ir::IRProgram {
    let tokens = tokenize(source).unwrap();
    let mut parser = Parser::new(tokens);
    let ast = parser.parse().unwrap();
    Compiler::new().compile(&ast).unwrap()
}

#[test]
fn removes_unused_literal_assignments() {
    let mut p = compile("A = 10\nB = 20\nC = 30");
    let report = DeadCodeElimination::new().optimize(&mut p);

    assert_eq!(report.removed_assignments, 3);
    assert!(p.instructions.is_empty());
}

#[test]
fn preserves_used_variable() {
    let mut p = compile("A = 10\nprint(A)");
    DeadCodeElimination::new().optimize(&mut p);

    assert!(p.instructions.iter().any(
        |i| matches!(i, Instruction::StoreVar(name) if name == "A")
    ));
    assert!(p.instructions.iter().any(
        |i| matches!(i, Instruction::LoadVar(name) if name == "A")
    ));
}

#[test]
fn preserves_print_call() {
    let mut p = compile("A = 10\nprint(100)");
    DeadCodeElimination::new().optimize(&mut p);

    assert!(p.instructions.iter().any(
        |i| matches!(i, Instruction::Call { name, .. } if name == "print")
    ));
}

#[test]
fn removes_unused_literal_inside_function() {
    let mut p = compile(
        "func Test() { A = 10\nB = 20\nreturn 5 }"
    );
    DeadCodeElimination::new().optimize(&mut p);

    let f = p.functions.iter().find(|f| f.name == "Test").unwrap();

    assert!(!f.instructions.iter().any(
        |i| matches!(i, Instruction::StoreVar(name) if name == "A" || name == "B")
    ));
    assert!(f.instructions.iter().any(
        |i| matches!(i, Instruction::Return)
    ));
}

#[test]
fn preserves_control_flow_regions() {
    let mut p = compile(
        "A = 10\nif A > 5 { B = 20 } else { B = 30 }"
    );
    let before = p.instructions.clone();

    let report = DeadCodeElimination::new().optimize(&mut p);

    assert_eq!(report.removed_assignments, 0);
    assert_eq!(p.instructions, before);
}
