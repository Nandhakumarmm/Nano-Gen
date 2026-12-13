use nanogen::lexer::tokenize;
use nanogen::parser::Parser;
use nanogen::interpreter::Interpreter;

fn main() {
    let source = r#"
A = 10
B = 20
C = A + B * 2

if C >= 50 {
    print("Condition passed")
} else {
    print("Condition failed")
}

func Add(X, Y) {
    return X + Y
}

D = Add(100, 200)
print(D)
"#;

    let tokens = match tokenize(source) {
        Ok(tokens) => tokens,
        Err(error) => {
            eprintln!("Lexer Error: {error}");
            return;
        }
    };

    let mut parser = Parser::new(tokens);

    let program = match parser.parse() {
        Ok(program) => program,
        Err(error) => {
            eprintln!("Parser Error: {error}");
            return;
        }
    };

    let mut interpreter = Interpreter::new();

    if let Err(error) = interpreter.run(&program) {
        eprintln!("Interpreter Error: {error}");
        return;
    }

    for line in interpreter.take_output() {
        println!("{line}");
    }
}
