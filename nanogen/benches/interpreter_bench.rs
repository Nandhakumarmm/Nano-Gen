use nanogen::lexer::tokenize;
use nanogen::parser::Parser;
use nanogen::interpreter::Interpreter;

use std::fs;
use std::hint::black_box;
use std::path::PathBuf;
use std::time::Instant;

const ITERATIONS: u64 = 10_000;
const WARMUP: u64 = 100;

const SOURCE: &str = r#"
A = 100
B = 200
C = A + B * 2

func Add(X, Y) {
    return X + Y
}

D = Add(C, 300)

if D >= 700 {
    print(D)
} else {
    print(0)
}
"#;

struct BenchResult {
    name: &'static str,
    iterations: u64,
    total_ns: u128,
    ns_per_op: f64,
    ops_per_sec: f64,
}

fn measure<F>(
    name: &'static str,
    iterations: u64,
    mut operation: F,
) -> BenchResult
where
    F: FnMut(),
{
    for _ in 0..WARMUP {
        operation();
    }

    let start = Instant::now();

    for _ in 0..iterations {
        operation();
    }

    let elapsed = start.elapsed();
    let total_ns = elapsed.as_nanos();

    let ns_per_op = total_ns as f64 / iterations as f64;
    let ops_per_sec = iterations as f64 / elapsed.as_secs_f64();

    BenchResult {
        name,
        iterations,
        total_ns,
        ns_per_op,
        ops_per_sec,
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("========================================");
    println!("       NANOGEN BENCHMARK V0.1");
    println!("========================================");

    // Prepare tokens and AST outside timed sections.
    let tokens = tokenize(SOURCE)
        .map_err(|e| format!("Lexer error: {e}"))?;

    let mut parser = Parser::new(tokens.clone());

    let program = parser.parse()
        .map_err(|e| format!("Parser error: {e}"))?;

    // Lexer benchmark
    let lexer_result = measure(
        "Lexer",
        ITERATIONS,
        || {
            let result = tokenize(black_box(SOURCE))
                .expect("Lexer failed");

            black_box(result);
        },
    );

    // Parser benchmark
    let parser_result = measure(
        "Parser",
        ITERATIONS,
        || {
            let mut parser = Parser::new(black_box(tokens.clone()));

            let result = parser.parse()
                .expect("Parser failed");

            black_box(result);
        },
    );

    // Interpreter benchmark
    let mut interpreter = Interpreter::new();

    let interpreter_result = measure(
        "Interpreter",
        ITERATIONS,
        || {
            interpreter.run(black_box(&program))
                .expect("Interpreter failed");

            black_box(interpreter.take_output());
        },
    );

    let results = [
        lexer_result,
        parser_result,
        interpreter_result,
    ];

    println!("\n{:<16} {:>15} {:>18} {:>18}",
        "Stage", "Total (ms)", "ns / operation", "operations/sec");

    println!("{}", "-".repeat(72));

    for result in &results {
        println!(
            "{:<16} {:>15.3} {:>18.2} {:>18.2}",
            result.name,
            result.total_ns as f64 / 1_000_000.0,
            result.ns_per_op,
            result.ops_per_sec
        );
    }

    // CSV report
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));

    let report_dir = root.join("reports/benchmark");
    fs::create_dir_all(&report_dir)?;

    let report_path = report_dir.join("interpreter_v0_1.csv");

    let mut csv = String::from(
        "stage,iterations,total_ns,ns_per_operation,operations_per_second\n"
    );

    for result in &results {
        csv.push_str(&format!(
            "{},{},{},{:.2},{:.2}\n",
            result.name,
            result.iterations,
            result.total_ns,
            result.ns_per_op,
            result.ops_per_sec
        ));
    }

    fs::write(&report_path, csv)?;

    println!("\nReport saved:");
    println!("{}", report_path.display());

    println!("\nBenchmark completed.");

    Ok(())
}
