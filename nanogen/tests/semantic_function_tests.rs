use nanogen::compiler::semantic::SemanticAnalyzer;
use nanogen::lexer::tokenize;
use nanogen::parser::Parser;

fn analyze(source: &str) -> Result<(), String> {
    let tokens = tokenize(source)?;
    let mut parser = Parser::new(tokens);
    let statements = parser.parse()?;

    SemanticAnalyzer::new()
        .analyze(&statements)
        .map_err(|diagnostics| diagnostics.render())
}

#[test]
fn function_parameters_are_accessible() {
    let source = r#"
func Add(X, Y) {
    Z = X + Y
    print(Z)
}
"#;

    assert!(analyze(source).is_ok());
}

#[test]
fn valid_function_call() {
    let source = r#"
func Add(X, Y) {
    return X + Y
}

A = Add(10, 20)
"#;

    assert!(analyze(source).is_ok());
}

#[test]
fn detects_wrong_argument_count() {
    let source = r#"
func Add(X, Y) {
    return X + Y
}

A = Add(10)
"#;

    let error = analyze(source).unwrap_err();
    assert!(error.contains("S003"));
}

#[test]
fn detects_undefined_function() {
    let source = "A = UnknownFunction(10)";

    let error = analyze(source).unwrap_err();
    assert!(error.contains("S004"));
}


#[test]
fn detects_duplicate_function_declaration() {
    let source = r#"
func Calculate() {
    A = 10
}

func Calculate() {
    B = 20
}
"#;

    let error = analyze(source).unwrap_err();
    assert!(error.contains("S002"));
}


#[test]
fn supports_recursive_function_call() {
    let source = r#"
func Factorial(N) {
    if N <= 1 {
        return 1
    }

    return N * Factorial(N - 1)
}

A = Factorial(5)
"#;

    assert!(analyze(source).is_ok());
}


#[test]
fn nested_function_variables_are_not_outer_function_variables() {
    let source = r#"
func Outer() {
    A = 100

    func Inner() {
        B = 200
    }

    print(A)
    print(B)
}
"#;

    let error = analyze(source).unwrap_err();
    assert!(error.contains("S001"));
}


#[test]
fn nested_function_can_access_its_own_variables() {
    let source = r#"
func Outer() {
    A = 100

    func Inner() {
        B = 200
        print(B)
    }
}
"#;

    assert!(analyze(source).is_ok());
}


#[test]
fn nested_function_call_is_resolved() {
    let source = r#"
func Outer() {
    A = 100

    func Inner(X) {
        B = X + 10
        print(B)
    }

    Inner(A)
}
"#;

    assert!(analyze(source).is_ok());
}


#[test]
fn supports_three_level_nested_functions() {
    let source = r#"
func Level1() {
    A = 100

    func Level2() {
        B = 200

        func Level3() {
            C = 300
            print(A)
            print(B)
            print(C)
        }

        Level3()
    }

    Level2()
}
"#;

    assert!(analyze(source).is_ok());
}
