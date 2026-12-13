
use std::process::Command;

use nanogen::compiler::source_pipeline::compile_source_to_assembly;
use nanogen::compiler::backend::block_aware::BlockAwareX86_64Backend;
use nanogen::compiler::ir::Instruction;

#[test]
fn v37_source_to_native_execution() {
    let source = r#"
A = 10
B = 20
C = A + B * 2
"#;

    let result = compile_source_to_assembly(
        source,
        &["r8", "r9"],
    ).expect("Source compilation failed");

    assert!(result.validation.valid);

    let mut test_ir = result.ir.clone();

    // Test-only result extraction.
    // This is NOT NanoGen source syntax.
    test_ir.instructions.push(
        Instruction::LoadVar("C".to_string())
    );
    test_ir.instructions.push(Instruction::Return);

    let backend = BlockAwareX86_64Backend::new();

    let native = backend.emit_assembly(
        &test_ir,
        &["r8", "r9"],
    ).expect("Native backend failed");

    let exe = std::env::temp_dir().join(
        format!("nanogen_v37_{}", std::process::id())
    );

    let asm = exe.with_extension("s");
    let c_file = exe.with_extension("c");

    let native_asm = native.assembly
        .replace(".globl main", ".globl nanogen_entry")
        .replace(".type main, @function", ".type nanogen_entry, @function")
        .replace("main:", "nanogen_entry:")
        .replace(".size main, .-main", ".size nanogen_entry, .-nanogen_entry");

    std::fs::write(&asm, native_asm)
        .expect("Assembly write failed");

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
        .expect("Native execution failed");

    assert!(output.status.success());

    let actual = String::from_utf8_lossy(&output.stdout)
        .trim()
        .parse::<i64>()
        .expect("Invalid native result");

    println!("V3.7 Native result: {}", actual);

    assert_eq!(actual, 50);

    let _ = std::fs::remove_file(&asm);
    let _ = std::fs::remove_file(&c_file);
    let _ = std::fs::remove_file(&exe);
}
