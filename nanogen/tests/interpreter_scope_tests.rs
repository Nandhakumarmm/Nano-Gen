use nanogen::interpreter::Interpreter;
use nanogen::lexer::tokenize;
use nanogen::parser::Parser;

fn execute_capture(source: &str) -> Result<Vec<String>, String> {
    let tokens = tokenize(source)?;
    let mut parser = Parser::new(tokens);
    let program = parser.parse()?;

    let mut interpreter = Interpreter::new();
    interpreter.run(&program)?;

    Ok(interpreter.take_output())
}

#[test]
fn global_changes_module_variable() {
    let source = r#"
VALUE = 10

func update() {
    global VALUE
    VALUE = 50
}

update()
print(VALUE)
"#;

    let output = execute_capture(source).unwrap();
    assert_eq!(output, vec!["50"]);
}

#[test]
fn nonlocal_changes_parent_variable() {
    let source = r#"
func outer() {
    VALUE = 10

    func inner() {
        nonlocal VALUE
        VALUE = 50
    }

    inner()
    print(VALUE)
}

outer()
"#;

    let output = execute_capture(source).unwrap();
    assert_eq!(output, vec!["50"]);
}

#[test]
fn three_level_nested_closure() {
    let source = r#"
func level_one() {
    VALUE = 10

    func level_two() {
        func level_three() {
            nonlocal VALUE
            VALUE = 99
        }

        level_three()
    }

    level_two()
    print(VALUE)
}

level_one()
"#;

    let output = execute_capture(source).unwrap();
    assert_eq!(output, vec!["99"]);
}

#[test]
fn invalid_nonlocal_returns_error() {
    let source = r#"
func outer() {
    func inner() {
        nonlocal UNKNOWN
        UNKNOWN = 10
    }

    inner()
}

outer()
"#;

    assert!(execute_capture(source).is_err());
}

#[test]
fn global_declaration_inside_if_uses_function_scope() {
    let source = r#"
VALUE = 10

func update() {
    if True {
        global VALUE
    }

    VALUE = 75
}

update()
print(VALUE)
"#;

    let output = execute_capture(source).unwrap();
    assert_eq!(output, vec!["75"]);
}
