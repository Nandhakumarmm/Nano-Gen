use nanogen::lexer::tokenize;
use nanogen::parser::Parser;
use nanogen::interpreter::Interpreter;

fn execute(source: &str) -> Result<(), String> {
    let tokens = tokenize(source)?;

    let mut parser = Parser::new(tokens);
    let program = parser.parse()?;

    let mut interpreter = Interpreter::new();
    interpreter.run(&program)
}

#[test]
fn test_arithmetic_execution() {
    let source = r#"
A = 10
B = 20
C = A + B * 2
print(C)
"#;

    assert!(execute(source).is_ok());
}

#[test]
fn test_variable_assignment() {
    let source = r#"
Number = 100
Result = Number + 50
print(Result)
"#;

    assert!(execute(source).is_ok());
}

#[test]
fn test_if_else() {
    let source = r#"
A = 50

if A >= 50 {
    print("PASS")
} else {
    print("FAIL")
}
"#;

    assert!(execute(source).is_ok());
}

#[test]
fn test_function_call() {
    let source = r#"
func Add(A, B) {
    return A + B
}

Result = Add(100, 200)
print(Result)
"#;

    assert!(execute(source).is_ok());
}

#[test]
fn test_function_return() {
    let source = r#"
func Calculate(X) {
    return X * 2
}

Result = Calculate(25)
print(Result)
"#;

    assert!(execute(source).is_ok());
}

#[test]
fn test_undefined_variable_error() {
    let source = r#"
Result = UnknownVariable + 10
"#;

    let result = execute(source);

    assert!(result.is_err());
    assert!(
        result.unwrap_err().contains("Undefined variable")
    );
}

#[test]
fn test_division_by_zero() {
    let source = r#"
Result = 100 / 0
"#;

    assert!(execute(source).is_err());
}


fn execute_capture(source: &str) -> Result<Vec<String>, String> {
    let tokens = tokenize(source)?;

    let mut parser = Parser::new(tokens);
    let program = parser.parse()?;

    let mut interpreter = Interpreter::new();
    interpreter.run(&program)?;

    Ok(interpreter.take_output())
}

#[test]
fn test_print_output_exact_match() {
    let source = r#"
A = 100
B = 200
print(A + B)
"#;

    let output = execute_capture(source).unwrap();

    assert_eq!(output, vec!["300"]);
}

#[test]
fn test_multiple_print_outputs() {
    let source = r#"
print("NanoGen")
print(100)
print(200)
"#;

    let output = execute_capture(source).unwrap();

    assert_eq!(
        output,
        vec!["NanoGen", "100", "200"]
    );
}

#[test]
fn test_string_output() {
    let source = r#"
Name = "NanoGen"
print("Hello", Name)
"#;

    let output = execute_capture(source).unwrap();

    assert_eq!(output, vec!["Hello NanoGen"]);
}

#[test]
fn test_float_output() {
    let source = r#"
Result = 10.5 + 2.5
print(Result)
"#;

    let output = execute_capture(source).unwrap();

    assert_eq!(output, vec!["13"]);
}
