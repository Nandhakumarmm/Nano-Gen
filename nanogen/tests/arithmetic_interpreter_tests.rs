use nanogen::lexer::tokenize;
use nanogen::parser::Parser;
use nanogen::interpreter::Interpreter;

fn execute(source: &str) -> Vec<String> {
    let tokens = tokenize(source).expect("Tokenization failed");
    let mut parser = Parser::new(tokens);
    let statements = parser.parse().expect("Parsing failed");

    let mut interpreter = Interpreter::new();
    interpreter.run(&statements).expect("Execution failed");
    interpreter.take_output()
}

#[test]
fn exponentiation_execution() {
    let output = execute("print(2 ** 3 ** 2)");
    assert_eq!(output, vec!["512"]);
}

#[test]
fn multiplication_precedence_execution() {
    let output = execute("print(2 + 3 * 4)");
    assert_eq!(output, vec!["14"]);
}

#[test]
fn parentheses_execution() {
    let output = execute("print((2 + 3) * 4)");
    assert_eq!(output, vec!["20"]);
}

#[test]
fn floor_division_execution() {
    let output = execute("print(20 // 3)");
    assert_eq!(output, vec!["6"]);
}

#[test]
fn negative_floor_division_execution() {
    let output = execute("print(-7 // 2)");
    assert_eq!(output, vec!["-4"]);
}

#[test]
fn modulo_execution() {
    let output = execute("print(10 % 3)");
    assert_eq!(output, vec!["1"]);
}
