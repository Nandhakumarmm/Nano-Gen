
use nanogen::compiler::backend::block_aware::BlockAwareX86_64Backend;
use nanogen::compiler::ir::{IRConstant, IRProgram, Instruction};

use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use nanogen::compiler::analysis::parallel_copy::{
    resolve_parallel_moves,
    MoveLocation,
};
use nanogen::compiler::analysis::split_allocator::{
    RegisterMove,
    StorageLocation,
};
use nanogen::compiler::backend::x86_64_moves::emit_resolved_moves;

static NEXT_ID: AtomicUsize = AtomicUsize::new(0);

fn temp_exe(name: &str) -> std::path::PathBuf {
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "nanogen_v23_{}_{}_{}",
        name,
        std::process::id(),
        id
    ))
}

fn program(instructions: Vec<Instruction>) -> IRProgram {
    IRProgram {
        instructions,
        functions: vec![],
    }
}

fn build_run(
    name: &str,
    instructions: Vec<Instruction>,
    registers: &[&str],
) -> (i32, String) {
    let exe = temp_exe(name);
    let asm = exe.with_extension("s");

    let backend = BlockAwareX86_64Backend::new();
    let result = backend.emit_assembly(
        &program(instructions),
        registers,
    ).expect("assembly generation failed");

    std::fs::write(&asm, &result.assembly)
        .expect("assembly write failed");

    let gcc = Command::new("gcc")
        .arg("-no-pie")
        .arg(&asm)
        .arg("-o")
        .arg(&exe)
        .output()
        .expect("GCC unavailable");

    assert!(
        gcc.status.success(),
        "GCC error:\n{}",
        String::from_utf8_lossy(&gcc.stderr)
    );

    let output = Command::new(&exe)
        .output()
        .expect("execution failed");

    let code = output.status.code()
        .expect("process terminated by signal");

    let _ = std::fs::remove_file(&asm);
    let _ = std::fs::remove_file(&exe);

    (code, result.assembly)
}



// Executes generated native code through a C ABI harness
// and captures the complete signed 64-bit return value.
fn build_run_i64(
    name: &str,
    instructions: Vec<Instruction>,
    registers: &[&str],
) -> (i64, String) {
    let exe = temp_exe(name);
    let asm = exe.with_extension("s");
    let c_file = exe.with_extension("c");

    let backend = BlockAwareX86_64Backend::new();
    let result = backend.emit_assembly(
        &program(instructions),
        registers,
    ).expect("assembly generation failed");

    let native_asm = result.assembly
        .replace(".globl main", ".globl nanogen_entry")
        .replace(".type main, @function", ".type nanogen_entry, @function")
        .replace("main:", "nanogen_entry:")
        .replace(".size main, .-main", ".size nanogen_entry, .-nanogen_entry");

    std::fs::write(&asm, native_asm)
        .expect("assembly write failed");

    let harness = r#"
#include <stdio.h>
extern long long nanogen_entry(void);

int main(void) {
    printf("%lld\n", nanogen_entry());
    return 0;
}
"#;

    std::fs::write(&c_file, harness)
        .expect("C harness write failed");

    let gcc = Command::new("gcc")
        .arg("-no-pie")
        .arg(&asm)
        .arg(&c_file)
        .arg("-o")
        .arg(&exe)
        .output()
        .expect("GCC unavailable");

    assert!(
        gcc.status.success(),
        "GCC error:\n{}",
        String::from_utf8_lossy(&gcc.stderr)
    );

    let output = Command::new(&exe)
        .output()
        .expect("execution failed");

    assert!(
        output.status.success(),
        "Native harness failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8_lossy(&output.stdout);
    let value = stdout.trim().parse::<i64>()
        .expect("Could not parse 64-bit return value");

    let _ = std::fs::remove_file(&asm);
    let _ = std::fs::remove_file(&c_file);
    let _ = std::fs::remove_file(&exe);

    (value, result.assembly)
}

// i = 0
// while i < 5:
//     i = i + 1
// return i
fn loop_program() -> Vec<Instruction> {
    vec![
        Instruction::LoadConst(IRConstant::Int(0)),
        Instruction::StoreVar("i".into()),

        Instruction::Label(10),
        Instruction::LoadVar("i".into()),
        Instruction::LoadConst(IRConstant::Int(5)),
        Instruction::Binary("<".into()),
        Instruction::JumpIfFalse(20),

        Instruction::LoadVar("i".into()),
        Instruction::LoadConst(IRConstant::Int(1)),
        Instruction::Binary("+".into()),
        Instruction::StoreVar("i".into()),
        Instruction::Jump(10),

        Instruction::Label(20),
        Instruction::LoadVar("i".into()),
        Instruction::Return,
    ]
}

#[test]
fn v23_loop_back_edge_returns_five() {
    let (code, assembly) = build_run(
        "loop",
        loop_program(),
        &["r8", "r9"],
    );

    assert_eq!(code, 5);

    // The loop CFG must contain multiple basic blocks.
    assert!(assembly.contains(".Lnanogen_v22_bb_"));
}

#[test]
fn v23_loop_runs_with_one_register_and_spills() {
    // a and b remain live throughout the loop.
    // With one register, at least one variable must use stack storage.
    let instructions = vec![
        Instruction::LoadConst(IRConstant::Int(100)),
        Instruction::StoreVar("a".into()),

        Instruction::LoadConst(IRConstant::Int(100)),
        Instruction::StoreVar("b".into()),

        Instruction::LoadConst(IRConstant::Int(0)),
        Instruction::StoreVar("i".into()),

        Instruction::Label(10),
        Instruction::LoadVar("i".into()),
        Instruction::LoadConst(IRConstant::Int(5)),
        Instruction::Binary("<".into()),
        Instruction::JumpIfFalse(20),

        Instruction::LoadVar("i".into()),
        Instruction::LoadConst(IRConstant::Int(1)),
        Instruction::Binary("+".into()),
        Instruction::StoreVar("i".into()),
        Instruction::Jump(10),

        Instruction::Label(20),
        Instruction::LoadVar("a".into()),
        Instruction::LoadVar("b".into()),
        Instruction::Binary("+".into()),
        Instruction::LoadVar("i".into()),
        Instruction::Binary("+".into()),
        Instruction::Return,
    ];

    let (code, assembly) = build_run(
        "loop_spill",
        instructions,
        &["r8"],
    );

    println!("\n===== V2.3 SPILL LOOP ASSEMBLY =====\n{}", assembly);

    assert_eq!(code, 205);
    assert!(
        assembly.contains("QWORD PTR [rbp-"),
        "Expected actual stack spill operands:
{}",
        assembly
    );
}

#[test]
fn v23_loop_with_live_value_preserves_value() {
    let instructions = vec![
        Instruction::LoadConst(IRConstant::Int(100)),
        Instruction::StoreVar("total".into()),

        Instruction::LoadConst(IRConstant::Int(0)),
        Instruction::StoreVar("i".into()),

        Instruction::Label(10),
        Instruction::LoadVar("i".into()),
        Instruction::LoadConst(IRConstant::Int(3)),
        Instruction::Binary("<".into()),
        Instruction::JumpIfFalse(20),

        Instruction::LoadVar("i".into()),
        Instruction::LoadConst(IRConstant::Int(1)),
        Instruction::Binary("+".into()),
        Instruction::StoreVar("i".into()),
        Instruction::Jump(10),

        Instruction::Label(20),
        Instruction::LoadVar("total".into()),
        Instruction::LoadVar("i".into()),
        Instruction::Binary("+".into()),
        Instruction::Return,
    ];

    let (code, _) = build_run(
        "loop_live",
        instructions,
        &["r8", "r9"],
    );

    assert_eq!(code, 103);
}

#[test]
fn v23_critical_edge_metadata_is_consistent() {
    use nanogen::compiler::analysis::cfg::analyze_cfg_liveness;
    use nanogen::compiler::analysis::parallel_copy::find_critical_edges;

    let cfg = analyze_cfg_liveness(&loop_program())
        .expect("CFG construction failed");

    let critical = find_critical_edges(&cfg);

    for (from, to) in &critical {
        assert!(*from < cfg.blocks.len());
        assert!(*to < cfg.blocks.len());

        assert!(cfg.blocks[*from].successors.contains(to));
        assert!(cfg.blocks[*to].predecessors.contains(from));
    }
}


#[test]
fn v24_critical_edge_executes_register_to_stack_move() {
    let instructions = vec![
        Instruction::LoadConst(IRConstant::Int(7)),
        Instruction::StoreVar("x".into()),

        // Critical-edge source: two successors.
        Instruction::Label(10),
        Instruction::LoadConst(IRConstant::Bool(false)),
        Instruction::JumpIfFalse(20),

        // Alternate predecessor of the join block.
        Instruction::Label(30),
        Instruction::LoadConst(IRConstant::Int(99)),
        Instruction::StoreVar("b".into()),
        Instruction::Jump(20),

        // Join block: a is allocated before x alphabetically.
        Instruction::Label(20),
        Instruction::LoadConst(IRConstant::Int(3)),
        Instruction::StoreVar("a".into()),
        Instruction::LoadVar("x".into()),
        Instruction::LoadVar("a".into()),
        Instruction::Binary("+".into()),
        Instruction::Return,
    ];

    let (code, assembly) = build_run(
        "v24_critical_edge",
        instructions,
        &["r8"],
    );

    println!("\n===== V2.4 CRITICAL EDGE ASSEMBLY =====\n{}", assembly);

    assert_eq!(code, 10, "Critical-edge execution returned wrong value");

    assert!(
        assembly.contains(".Lnanogen_v22_edge_"),
        "Expected an edge trampoline for the register-to-stack transition:\n{}",
        assembly
    );
}


#[test]
fn v25_native_returns_full_64_bit_integer() {
    let expected: i64 = 4_294_967_301;

    let instructions = vec![
        Instruction::LoadConst(IRConstant::Int(expected)),
        Instruction::Return,
    ];

    let (actual, assembly) = build_run_i64(
        "v25_i64_return",
        instructions,
        &["r8"],
    );

    println!("V2.5 expected: {}", expected);
    println!("V2.5 actual:   {}", actual);

    assert_eq!(actual, expected, "64-bit native return mismatch");
    assert!(assembly.contains("pop rax"));
}


#[test]
fn v26_i64_loop_with_register_spilling() {
    let a: i64 = 4_294_967_301;
    let b: i64 = 4_294_967_301;

    let instructions = vec![
        Instruction::LoadConst(IRConstant::Int(a)),
        Instruction::StoreVar("a".into()),

        Instruction::LoadConst(IRConstant::Int(b)),
        Instruction::StoreVar("b".into()),

        Instruction::LoadConst(IRConstant::Int(0)),
        Instruction::StoreVar("i".into()),

        Instruction::Label(10),
        Instruction::LoadVar("i".into()),
        Instruction::LoadConst(IRConstant::Int(3)),
        Instruction::Binary("<".into()),
        Instruction::JumpIfFalse(20),

        Instruction::LoadVar("i".into()),
        Instruction::LoadConst(IRConstant::Int(1)),
        Instruction::Binary("+".into()),
        Instruction::StoreVar("i".into()),
        Instruction::Jump(10),

        Instruction::Label(20),
        Instruction::LoadVar("a".into()),
        Instruction::LoadVar("b".into()),
        Instruction::Binary("+".into()),
        Instruction::Return,
    ];

    let expected: i64 = 8_589_934_602;

    let (actual, assembly) = build_run_i64(
        "v26_i64_spill_loop",
        instructions,
        &["r8"],
    );

    println!("V2.6 expected: {}", expected);
    println!("V2.6 actual:   {}", actual);

    assert_eq!(actual, expected);
    assert!(
        assembly.contains("QWORD PTR [rbp-"),
        "Expected stack spill instructions:\n{}",
        assembly
    );
}


#[test]
fn v27_loop_preserves_multiple_live_i64_variables() {
    let a: i64 = 4_294_967_301;
    let b: i64 = 4_294_967_301;

    let instructions = vec![
        // Initial values
        Instruction::LoadConst(IRConstant::Int(a)),
        Instruction::StoreVar("a".into()),

        Instruction::LoadConst(IRConstant::Int(b)),
        Instruction::StoreVar("b".into()),

        Instruction::LoadConst(IRConstant::Int(0)),
        Instruction::StoreVar("i".into()),

        // while i < 3
        Instruction::Label(10),
        Instruction::LoadVar("i".into()),
        Instruction::LoadConst(IRConstant::Int(3)),
        Instruction::Binary("<".into()),
        Instruction::JumpIfFalse(20),

        // a = a + 1
        Instruction::LoadVar("a".into()),
        Instruction::LoadConst(IRConstant::Int(1)),
        Instruction::Binary("+".into()),
        Instruction::StoreVar("a".into()),

        // b = b + 2
        Instruction::LoadVar("b".into()),
        Instruction::LoadConst(IRConstant::Int(2)),
        Instruction::Binary("+".into()),
        Instruction::StoreVar("b".into()),

        // i = i + 1
        Instruction::LoadVar("i".into()),
        Instruction::LoadConst(IRConstant::Int(1)),
        Instruction::Binary("+".into()),
        Instruction::StoreVar("i".into()),

        Instruction::Jump(10),

        // return a + b
        Instruction::Label(20),
        Instruction::LoadVar("a".into()),
        Instruction::LoadVar("b".into()),
        Instruction::Binary("+".into()),
        Instruction::Return,
    ];

    let expected: i64 = 8_589_934_611;

    let (actual, assembly) = build_run_i64(
        "v27_live_i64_loop",
        instructions,
        &["r8"],
    );

    println!("V2.7 expected: {}", expected);
    println!("V2.7 actual:   {}", actual);
    println!("V2.7 assembly:\n{}", assembly);

    assert_eq!(
        actual,
        expected,
        "Live 64-bit variables were corrupted during loop execution"
    );

    assert!(
        assembly.contains("QWORD PTR [rbp-"),
        "Expected stack spill/reload operations"
    );

    
}


#[test]
fn v28_parallel_register_swap_executes_correctly() {
    let moves = vec![
        RegisterMove {
            variable: "a".into(),
            from: StorageLocation::Register("r8".into()),
            to: StorageLocation::Register("r9".into()),
        },
        RegisterMove {
            variable: "b".into(),
            from: StorageLocation::Register("r9".into()),
            to: StorageLocation::Register("r8".into()),
        },
    ];

    // Resolve the parallel-copy cycle.
    let resolved = resolve_parallel_moves(&moves)
        .expect("parallel-copy resolution failed");

    assert_eq!(resolved.len(), 3);
    assert!(
        resolved.iter().any(|m|
            matches!(m.to, MoveLocation::Temporary(_))
        ),
        "Expected temporary storage for register cycle"
    );

    // Emit actual x86-64 move instructions.
    let move_assembly = emit_resolved_moves(&resolved, 8)
        .expect("move emission failed");

    println!("Resolved moves: {:#?}", resolved);
    println!("Move assembly:\n{}", move_assembly);

    // Build a native function and return:
    // r8 * 1000 + r9
    // Correct swap => 200 * 1000 + 100 = 200100.
    let exe = temp_exe("v28_parallel_swap");
    let asm = exe.with_extension("s");
    let c_file = exe.with_extension("c");

    let assembly = format!(
        ".text\n\
         .globl nanogen_entry\n\
         .type nanogen_entry, @function\n\
         nanogen_entry:\n\
             pushq %rbp\n\
             movq %rsp, %rbp\n\
             subq $16, %rsp\n\
             movq $100, %r8\n\
             movq $200, %r9\n\
         {}\
             movq %r8, %rax\n\
             imulq $1000, %rax\n\
             addq %r9, %rax\n\
             leave\n\
             ret\n\
         .size nanogen_entry, .-nanogen_entry\n",
        move_assembly
    );

    std::fs::write(&asm, assembly)
        .expect("assembly write failed");

    let harness = r#"
#include <stdio.h>
extern long long nanogen_entry(void);

int main(void) {
    printf("%lld\n", nanogen_entry());
    return 0;
}
"#;

    std::fs::write(&c_file, harness)
        .expect("C harness write failed");

    let gcc = Command::new("gcc")
        .arg("-no-pie")
        .arg(&asm)
        .arg(&c_file)
        .arg("-o")
        .arg(&exe)
        .output()
        .expect("GCC unavailable");

    assert!(
        gcc.status.success(),
        "GCC error:\n{}",
        String::from_utf8_lossy(&gcc.stderr)
    );

    let output = Command::new(&exe)
        .output()
        .expect("native execution failed");

    assert!(output.status.success());

    let actual = String::from_utf8_lossy(&output.stdout)
        .trim()
        .parse::<i64>()
        .expect("invalid native result");

    let _ = std::fs::remove_file(&asm);
    let _ = std::fs::remove_file(&c_file);
    let _ = std::fs::remove_file(&exe);

    println!("V2.8 actual: {}", actual);

    assert_eq!(actual, 200100);
}


#[test]
fn v29_multiple_independent_parallel_copy_cycles() {
    let moves = vec![
        // Cycle 1: r8 <-> r9
        RegisterMove {
            variable: "a".into(),
            from: StorageLocation::Register("r8".into()),
            to: StorageLocation::Register("r9".into()),
        },
        RegisterMove {
            variable: "b".into(),
            from: StorageLocation::Register("r9".into()),
            to: StorageLocation::Register("r8".into()),
        },

        // Cycle 2: r10 <-> rcx
        RegisterMove {
            variable: "c".into(),
            from: StorageLocation::Register("r10".into()),
            to: StorageLocation::Register("rcx".into()),
        },
        RegisterMove {
            variable: "d".into(),
            from: StorageLocation::Register("rcx".into()),
            to: StorageLocation::Register("r10".into()),
        },
    ];

    let resolved = resolve_parallel_moves(&moves)
        .expect("multiple cycle resolution failed");

    let temporary_count = resolved.iter()
        .filter(|m| matches!(m.to, MoveLocation::Temporary(_)))
        .count();

    assert_eq!(
        temporary_count, 2,
        "Expected one temporary save per independent cycle"
    );

    let move_assembly = emit_resolved_moves(&resolved, 8)
        .expect("move emission failed");

    println!("Resolved moves: {:#?}", resolved);
    println!("Move assembly:\n{}", move_assembly);

    let exe = temp_exe("v29_multiple_cycles");
    let asm = exe.with_extension("s");
    let c_file = exe.with_extension("c");

    let assembly = format!(
        ".text\n\
         .globl nanogen_entry\n\
         .type nanogen_entry, @function\n\
         nanogen_entry:\n\
             pushq %rbp\n\
             movq %rsp, %rbp\n\
             subq $16, %rsp\n\
             movq $100, %r8\n\
             movq $200, %r9\n\
             movq $300, %r10\n\
             movq $400, %rcx\n\
         {}\
             movq %r8, %rax\n\
             imulq $1000000, %rax\n\
             movq %r9, %r11\n\
             imulq $1000, %r11\n\
             addq %r11, %rax\n\
             movq %r10, %r11\n\
             imulq $10, %r11\n\
             addq %r11, %rax\n\
             addq %rcx, %rax\n\
             leave\n\
             ret\n\
         .size nanogen_entry, .-nanogen_entry\n",
        move_assembly
    );

    std::fs::write(&asm, assembly)
        .expect("assembly write failed");

    let harness = r#"
#include <stdio.h>
extern long long nanogen_entry(void);

int main(void) {
    printf("%lld\n", nanogen_entry());
    return 0;
}
"#;

    std::fs::write(&c_file, harness)
        .expect("C harness write failed");

    let gcc = Command::new("gcc")
        .arg("-no-pie")
        .arg(&asm)
        .arg(&c_file)
        .arg("-o")
        .arg(&exe)
        .output()
        .expect("GCC unavailable");

    assert!(
        gcc.status.success(),
        "GCC error:\n{}",
        String::from_utf8_lossy(&gcc.stderr)
    );

    let output = Command::new(&exe)
        .output()
        .expect("native execution failed");

    assert!(output.status.success());

    let actual = String::from_utf8_lossy(&output.stdout)
        .trim()
        .parse::<i64>()
        .expect("invalid native result");

    let _ = std::fs::remove_file(&asm);
    let _ = std::fs::remove_file(&c_file);
    let _ = std::fs::remove_file(&exe);

    let expected: i64 = 200_104_300;

    println!("V2.9 expected: {}", expected);
    println!("V2.9 actual:   {}", actual);

    assert_eq!(actual, expected);
}


#[test]
fn v30_mixed_register_stack_parallel_cycles() {
    let moves = vec![
        // Cycle 1: r8 <-> stack[16]
        RegisterMove {
            variable: "a".into(),
            from: StorageLocation::Register("r8".into()),
            to: StorageLocation::Stack(16),
        },
        RegisterMove {
            variable: "b".into(),
            from: StorageLocation::Stack(16),
            to: StorageLocation::Register("r8".into()),
        },

        // Cycle 2: r9 <-> stack[24]
        RegisterMove {
            variable: "c".into(),
            from: StorageLocation::Register("r9".into()),
            to: StorageLocation::Stack(24),
        },
        RegisterMove {
            variable: "d".into(),
            from: StorageLocation::Stack(24),
            to: StorageLocation::Register("r9".into()),
        },
    ];

    let resolved = resolve_parallel_moves(&moves)
        .expect("mixed cycle resolution failed");

    let temporary_count = resolved.iter()
        .filter(|m| matches!(m.to, MoveLocation::Temporary(_)))
        .count();

    assert_eq!(temporary_count, 2);

    let move_assembly = emit_resolved_moves(&resolved, 8)
        .expect("mixed move emission failed");

    println!("Resolved moves:\n{:#?}", resolved);
    println!("Assembly:\n{}", move_assembly);

    let exe = temp_exe("v30_mixed_cycles");
    let asm = exe.with_extension("s");
    let c_file = exe.with_extension("c");

    let assembly = format!(
        ".text\n\
         .globl nanogen_entry\n\
         .type nanogen_entry, @function\n\
         nanogen_entry:\n\
             pushq %rbp\n\
             movq %rsp, %rbp\n\
             subq $32, %rsp\n\
             movq $100, %r8\n\
             movq $200, -16(%rbp)\n\
             movq $300, %r9\n\
             movq $400, -24(%rbp)\n\
         {}\
             movq %r8, %rax\n\
             imulq $1000000, %rax\n\
             movq %r9, %r11\n\
             imulq $1000, %r11\n\
             addq %r11, %rax\n\
             movq -16(%rbp), %r11\n\
             imulq $10, %r11\n\
             addq %r11, %rax\n\
             addq -24(%rbp), %rax\n\
             leave\n\
             ret\n\
         .size nanogen_entry, .-nanogen_entry\n",
        move_assembly
    );

    std::fs::write(&asm, assembly)
        .expect("assembly write failed");

    let harness = r#"
#include <stdio.h>
extern long long nanogen_entry(void);

int main(void) {
    printf("%lld\n", nanogen_entry());
    return 0;
}
"#;

    std::fs::write(&c_file, harness)
        .expect("C harness write failed");

    let gcc = Command::new("gcc")
        .arg("-no-pie")
        .arg(&asm)
        .arg(&c_file)
        .arg("-o")
        .arg(&exe)
        .output()
        .expect("GCC unavailable");

    assert!(
        gcc.status.success(),
        "GCC error:\n{}",
        String::from_utf8_lossy(&gcc.stderr)
    );

    let output = Command::new(&exe)
        .output()
        .expect("native execution failed");

    assert!(output.status.success());

    let actual = String::from_utf8_lossy(&output.stdout)
        .trim()
        .parse::<i64>()
        .expect("invalid native result");

    let _ = std::fs::remove_file(&asm);
    let _ = std::fs::remove_file(&c_file);
    let _ = std::fs::remove_file(&exe);

    let expected: i64 = 200_401_300;

    println!("V3.0 expected: {}", expected);
    println!("V3.0 actual:   {}", actual);

    assert_eq!(actual, expected);
}


#[test]
fn v31_three_and_four_register_cycle_stress() {
    let moves = vec![
        // Three-register cycle
        RegisterMove {
            variable: "a".into(),
            from: StorageLocation::Register("r8".into()),
            to: StorageLocation::Register("r9".into()),
        },
        RegisterMove {
            variable: "b".into(),
            from: StorageLocation::Register("r9".into()),
            to: StorageLocation::Register("r10".into()),
        },
        RegisterMove {
            variable: "c".into(),
            from: StorageLocation::Register("r10".into()),
            to: StorageLocation::Register("r8".into()),
        },

        // Four-register cycle
        RegisterMove {
            variable: "d".into(),
            from: StorageLocation::Register("rcx".into()),
            to: StorageLocation::Register("rdi".into()),
        },
        RegisterMove {
            variable: "e".into(),
            from: StorageLocation::Register("rdi".into()),
            to: StorageLocation::Register("rsi".into()),
        },
        RegisterMove {
            variable: "f".into(),
            from: StorageLocation::Register("rsi".into()),
            to: StorageLocation::Register("rdx".into()),
        },
        RegisterMove {
            variable: "g".into(),
            from: StorageLocation::Register("rdx".into()),
            to: StorageLocation::Register("rcx".into()),
        },
    ];

    let resolved = resolve_parallel_moves(&moves)
        .expect("cycle stress resolution failed");

    let temporary_count = resolved.iter()
        .filter(|m| matches!(m.to, MoveLocation::Temporary(_)))
        .count();

    assert_eq!(
        temporary_count, 2,
        "Expected one temporary save per cycle"
    );

    let move_assembly = emit_resolved_moves(&resolved, 8)
        .expect("cycle stress emission failed");

    println!("V3.1 resolved moves:\n{:#?}", resolved);
    println!("V3.1 assembly:\n{}", move_assembly);

    let exe = temp_exe("v31_cycle_stress");
    let asm = exe.with_extension("s");
    let c_file = exe.with_extension("c");

    let assembly = format!(
        ".text\n\
         .globl nanogen_entry\n\
         .type nanogen_entry, @function\n\
         nanogen_entry:\n\
             pushq %rbp\n\
             movq %rsp, %rbp\n\
             subq $16, %rsp\n\
             movq $11, %r8\n\
             movq $22, %r9\n\
             movq $33, %r10\n\
             movq $44, %rcx\n\
             movq $55, %rdi\n\
             movq $66, %rsi\n\
             movq $77, %rdx\n\
         {}\
             movq %r8, %rax\n\
             imulq $10000000, %rax\n\
             movq %r9, %r11\n\
             imulq $1000000, %r11\n\
             addq %r11, %rax\n\
             movq %r10, %r11\n\
             imulq $100000, %r11\n\
             addq %r11, %rax\n\
             movq %rcx, %r11\n\
             imulq $10000, %r11\n\
             addq %r11, %rax\n\
             movq %rdi, %r11\n\
             imulq $1000, %r11\n\
             addq %r11, %rax\n\
             movq %rsi, %r11\n\
             imulq $100, %r11\n\
             addq %r11, %rax\n\
             addq %rdx, %rax\n\
             leave\n\
             ret\n\
         .size nanogen_entry, .-nanogen_entry\n",
        move_assembly
    );

    std::fs::write(&asm, assembly)
        .expect("assembly write failed");

    let harness = r#"
#include <stdio.h>
extern long long nanogen_entry(void);

int main(void) {
    printf("%lld\n", nanogen_entry());
    return 0;
}
"#;

    std::fs::write(&c_file, harness)
        .expect("C harness write failed");

    let gcc = Command::new("gcc")
        .arg("-no-pie")
        .arg(&asm)
        .arg(&c_file)
        .arg("-o")
        .arg(&exe)
        .output()
        .expect("GCC unavailable");

    assert!(
        gcc.status.success(),
        "GCC error:\n{}",
        String::from_utf8_lossy(&gcc.stderr)
    );

    let output = Command::new(&exe)
        .output()
        .expect("native execution failed");

    assert!(output.status.success());

    let actual = String::from_utf8_lossy(&output.stdout)
        .trim()
        .parse::<i64>()
        .expect("invalid native result");

    let _ = std::fs::remove_file(&asm);
    let _ = std::fs::remove_file(&c_file);
    let _ = std::fs::remove_file(&exe);

    let expected: i64 = 344_019_566;

    println!("V3.1 expected: {}", expected);
    println!("V3.1 actual:   {}", actual);

    assert_eq!(actual, expected);
}


#[test]
fn v32_randomized_parallel_copy_stress() {
    let register_names = [
        "r8", "r9", "r10", "rcx",
        "rdi", "rsi", "rdx", "rax",
    ];

    let mut seed: u64 = 0x123456789ABCDEF0;
    let mut total_cases = 0usize;

    for register_count in 2..=8 {
        for _case in 0..100 {
            let mut destinations: Vec<usize> =
                (0..register_count).collect();

            // Deterministic Fisher-Yates shuffle
            for i in (1..register_count).rev() {
                seed = seed
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);

                let j = (seed as usize) % (i + 1);
                destinations.swap(i, j);
            }

            let moves: Vec<RegisterMove> = (0..register_count)
                .map(|i| RegisterMove {
                    variable: format!("v{}", i),
                    from: StorageLocation::Register(
                        register_names[i].to_string()
                    ),
                    to: StorageLocation::Register(
                        register_names[destinations[i]].to_string()
                    ),
                })
                .collect();

            let resolved = resolve_parallel_moves(&moves)
                .unwrap_or_else(|e| {
                    panic!(
                        "Resolver failed: count={}, error={}",
                        register_count, e
                    )
                });

            // Initial register state
            let mut registers =
                std::collections::HashMap::<String, i64>::new();

            for i in 0..register_count {
                registers.insert(
                    register_names[i].to_string(),
                    (i as i64 + 1) * 111,
                );
            }

            let original = registers.clone();

            let mut temporaries =
                std::collections::HashMap::<String, i64>::new();

            // Execute resolved moves sequentially
            for movement in &resolved {
                let value = match &movement.from {
                    MoveLocation::Register(name) => {
                        *registers.get(name)
                            .expect("Missing source register")
                    }
                    MoveLocation::Temporary(name) => {
                        *temporaries.get(name)
                            .expect("Missing temporary source")
                    }
                    MoveLocation::Stack(_) => {
                        panic!("Unexpected stack location")
                    }
                };

                match &movement.to {
                    MoveLocation::Register(name) => {
                        registers.insert(name.clone(), value);
                    }
                    MoveLocation::Temporary(name) => {
                        temporaries.insert(name.clone(), value);
                    }
                    MoveLocation::Stack(_) => {
                        panic!("Unexpected stack destination")
                    }
                }
            }

            // Verify parallel assignment semantics
            for i in 0..register_count {
                let source = register_names[i];
                let destination = register_names[destinations[i]];

                let expected = original[source];
                let actual = registers[destination];

                assert_eq!(
                    actual,
                    expected,
                    "Mismatch: count={}, source={}, destination={}",
                    register_count,
                    source,
                    destination
                );
            }

            total_cases += 1;
        }
    }

    println!("V3.2 total randomized cases: {}", total_cases);
    assert_eq!(total_cases, 700);
}


#[test]

fn v33_randomized_native_parallel_copy_stress() {
    let register_names = [
        "r8", "r9", "r10", "rcx",
        "rdi", "rsi", "rdx", "rax",
    ];

    let mut seed: u64 = 0xABCDEF1234567890;
    let mut assembly = String::new();
    let mut total_cases = 0usize;

    assembly.push_str(
        ".text\n\
         .globl main\n\
         .type main, @function\n\
         main:\n\
             pushq %rbp\n\
             movq %rsp, %rbp\n\
             subq $16, %rsp\n"
    );

    for register_count in 2..=8 {
        for _case in 0..100 {
            let case_id = total_cases + 1;

            let mut destinations: Vec<usize> =
                (0..register_count).collect();

            for i in (1..register_count).rev() {
                seed = seed
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);

                let j = (seed as usize) % (i + 1);
                destinations.swap(i, j);
            }

            let moves: Vec<RegisterMove> = (0..register_count)
                .map(|i| RegisterMove {
                    variable: format!("v{}", i),
                    from: StorageLocation::Register(
                        register_names[i].to_string()
                    ),
                    to: StorageLocation::Register(
                        register_names[destinations[i]].to_string()
                    ),
                })
                .collect();

            let resolved = resolve_parallel_moves(&moves)
                .expect("resolver failed");

            // Initialize registers
            for i in 0..register_count {
                let value = (i as i64 + 1) * 111;

                assembly.push_str(&format!(
                    "    movq ${}, %{}\n",
                    value,
                    register_names[i]
                ));
            }

            // Emit native parallel-copy sequence
            let emitted = emit_resolved_moves(&resolved, 8)
                .expect("native move emission failed");

            assembly.push_str(&emitted);

            // Verify all destinations
            for i in 0..register_count {
                let expected = (i as i64 + 1) * 111;
                let destination = register_names[destinations[i]];

                assembly.push_str(&format!(
                    "    cmpq ${}, %{}\n    jne .Lnanogen_v33_fail_{}\n",
                    expected,
                    destination,
                    case_id
                ));
            }

            // One failure block per case
            assembly.push_str(&format!(
                "    jmp .Lnanogen_v33_next_{}\n\
                 .Lnanogen_v33_fail_{}:\n\
                     movl ${}, %eax\n\
                     leave\n\
                     ret\n\
                 .Lnanogen_v33_next_{}:\n",
                case_id,
                case_id,
                case_id,
                case_id
            ));

            total_cases += 1;
        }
    }

    assembly.push_str(
        "    xorl %eax, %eax\n\
             leave\n\
             ret\n\
         .size main, .-main\n\
         .section .note.GNU-stack,\"\",@progbits\n"
    );

    assert_eq!(total_cases, 700);

    println!("V3.3 generated native cases: {}", total_cases);

    let exe = temp_exe("v33_random_native");
    let asm = exe.with_extension("s");

    std::fs::write(&asm, assembly)
        .expect("assembly write failed");

    let gcc = Command::new("gcc")
        .arg("-no-pie")
        .arg(&asm)
        .arg("-o")
        .arg(&exe)
        .output()
        .expect("GCC unavailable");

    assert!(
        gcc.status.success(),
        "GCC error:\n{}",
        String::from_utf8_lossy(&gcc.stderr)
    );

    let output = Command::new(&exe)
        .output()
        .expect("native execution failed");

    let exit_code = output.status.code().unwrap_or(-1);

    println!("V3.3 native exit code: {}", exit_code);

    let _ = std::fs::remove_file(&asm);
    let _ = std::fs::remove_file(&exe);

    assert_eq!(
        exit_code,
        0,
        "Native parallel-copy mismatch in randomized case {}",
        exit_code
    );

    println!("V3.3 native cases passed: {}", total_cases);
}



#[test]
fn v34_randomized_register_stack_native_stress() {
    let locations = vec![
        StorageLocation::Register("r8".into()),
        StorageLocation::Register("r9".into()),
        StorageLocation::Register("r10".into()),
        StorageLocation::Register("rcx".into()),
        StorageLocation::Stack(16),
        StorageLocation::Stack(24),
        StorageLocation::Stack(32),
        StorageLocation::Stack(40),
    ];

    let operands = [
        "%r8", "%r9", "%r10", "%rcx",
        "-16(%rbp)", "-24(%rbp)",
        "-32(%rbp)", "-40(%rbp)",
    ];

    let mut seed: u64 = 0x987654321ABCDEF0;
    let mut assembly = String::new();

    assembly.push_str(
        ".text\n\
         .globl main\n\
         .type main, @function\n\
         main:\n\
             pushq %rbp\n\
             movq %rsp, %rbp\n\
             subq $64, %rsp\n"
    );

    for case_id in 1..=100 {
        let mut destinations: Vec<usize> = (0..8).collect();

        for i in (1..8).rev() {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);

            let j = (seed as usize) % (i + 1);
            destinations.swap(i, j);
        }

        let moves: Vec<RegisterMove> = (0..8)
            .map(|i| RegisterMove {
                variable: format!("v{}", i),
                from: locations[i].clone(),
                to: locations[destinations[i]].clone(),
            })
            .collect();

        let resolved = resolve_parallel_moves(&moves)
            .expect("mixed register-stack resolution failed");

        // Initialize all eight locations
        for i in 0..8 {
            let value = (i as i64 + 1) * 1000;

            assembly.push_str(&format!(
                "    movq ${}, {}\n",
                value,
                operands[i]
            ));
        }

        // Emit native instructions
        let emitted = emit_resolved_moves(&resolved, 8)
            .expect("mixed native move emission failed");

        assembly.push_str(&emitted);

        // Verify parallel assignment results
        for i in 0..8 {
            let expected = (i as i64 + 1) * 1000;
            let destination = operands[destinations[i]];

            assembly.push_str(&format!(
                "    cmpq ${}, {}\n    jne .Lnanogen_v34_fail_{}\n",
                expected,
                destination,
                case_id
            ));
        }

        // Unique failure label for each test case
        assembly.push_str(&format!(
            "    jmp .Lnanogen_v34_next_{}\n\
             .Lnanogen_v34_fail_{}:\n\
                 movl ${}, %eax\n\
                 leave\n\
                 ret\n\
             .Lnanogen_v34_next_{}:\n",
            case_id,
            case_id,
            case_id,
            case_id
        ));
    }

    assembly.push_str(
        "    xorl %eax, %eax\n\
             leave\n\
             ret\n\
         .size main, .-main\n\
         .section .note.GNU-stack,\"\",@progbits\n"
    );

    println!("V3.4 generated mixed-location cases: 100");

    let exe = temp_exe("v34_mixed_native");
    let asm = exe.with_extension("s");

    std::fs::write(&asm, assembly)
        .expect("assembly write failed");

    let gcc = Command::new("gcc")
        .arg("-no-pie")
        .arg(&asm)
        .arg("-o")
        .arg(&exe)
        .output()
        .expect("GCC unavailable");

    assert!(
        gcc.status.success(),
        "GCC error:\n{}",
        String::from_utf8_lossy(&gcc.stderr)
    );

    let output = Command::new(&exe)
        .output()
        .expect("native execution failed");

    let exit_code = output.status.code().unwrap_or(-1);

    println!("V3.4 native exit code: {}", exit_code);

    let _ = std::fs::remove_file(&asm);
    let _ = std::fs::remove_file(&exe);

    assert_eq!(
        exit_code,
        0,
        "Mixed register-stack test failed at case {}",
        exit_code
    );

    println!("V3.4 native mixed-location cases passed: 100");
}



#[test]
fn v35_branch_loop_with_i64_register_spilling() {
    for (flag, expected) in [(true, 114_i64), (false, 118_i64)] {
        let instructions = vec![
            // Initial state
            Instruction::LoadConst(IRConstant::Bool(flag)),
            Instruction::StoreVar("flag".into()),

            Instruction::LoadConst(IRConstant::Int(100)),
            Instruction::StoreVar("b".into()),

            Instruction::LoadConst(IRConstant::Int(0)),
            Instruction::StoreVar("i".into()),

            // Branch
            Instruction::Label(10),
            Instruction::LoadVar("flag".into()),
            Instruction::JumpIfFalse(30),

            // True path: a = 5
            Instruction::LoadConst(IRConstant::Int(5)),
            Instruction::StoreVar("a".into()),
            Instruction::Jump(40),

            // False path: a = 9
            Instruction::Label(30),
            Instruction::LoadConst(IRConstant::Int(9)),
            Instruction::StoreVar("a".into()),

            // Join block
            Instruction::Label(40),

            // while i < 3
            Instruction::Label(50),
            Instruction::LoadVar("i".into()),
            Instruction::LoadConst(IRConstant::Int(3)),
            Instruction::Binary("<".into()),
            Instruction::JumpIfFalse(60),

            // a = a + 1
            Instruction::LoadVar("a".into()),
            Instruction::LoadConst(IRConstant::Int(1)),
            Instruction::Binary("+".into()),
            Instruction::StoreVar("a".into()),

            // b = b + 2
            Instruction::LoadVar("b".into()),
            Instruction::LoadConst(IRConstant::Int(2)),
            Instruction::Binary("+".into()),
            Instruction::StoreVar("b".into()),

            // i = i + 1
            Instruction::LoadVar("i".into()),
            Instruction::LoadConst(IRConstant::Int(1)),
            Instruction::Binary("+".into()),
            Instruction::StoreVar("i".into()),

            Instruction::Jump(50),

            // Return a + b
            Instruction::Label(60),
            Instruction::LoadVar("a".into()),
            Instruction::LoadVar("b".into()),
            Instruction::Binary("+".into()),
            Instruction::Return,
        ];

        let (actual, assembly) = build_run_i64(
            &format!("v35_branch_loop_{}", flag),
            instructions,
            &["r8"],
        );

        println!(
            "V3.5 flag={} expected={} actual={}",
            flag, expected, actual
        );

        assert_eq!(
            actual,
            expected,
            "V3.5 branch/loop result mismatch for flag={}",
            flag
        );

        assert!(
            assembly.contains("QWORD PTR [rbp-"),
            "Expected stack spill/reload instructions for flag={}",
            flag
        );
    }
}
