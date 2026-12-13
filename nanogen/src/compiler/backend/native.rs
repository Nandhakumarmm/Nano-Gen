use std::fs;
use std::path::Path;
use std::process::Command;

use crate::compiler::ir::IRProgram;
use super::target::Target;
use super::x86_64::X86_64Backend;

/// Converts NanoGen IR into a Linux x86_64 native executable.
/// Requires GCC or a compatible GCC driver.
pub fn build_executable(
    program: &IRProgram,
    output_path: impl AsRef<Path>,
) -> Result<(), String> {
    if !cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        return Err(
            "Native backend V0.1 currently supports Linux x86_64 only."
                .to_string()
        );
    }

    let output_path = output_path.as_ref();

    let backend = X86_64Backend::new(Target::x86_64());

    let assembly = backend
        .emit_assembly(program)
        .map_err(|e| format!("Backend error: {}", e.message))?;

    let assembly_path = output_path.with_extension("s");

    if let Some(parent) = output_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Directory creation failed: {}", e))?;
    }

    fs::write(&assembly_path, assembly)
        .map_err(|e| format!("Assembly write failed: {}", e))?;

    let result = Command::new("gcc")
        .arg("-no-pie")
        .arg(&assembly_path)
        .arg("-o")
        .arg(output_path)
        .output()
        .map_err(|e| {
            format!("Could not start GCC. Install GCC first: {}", e)
        })?;

    if !result.status.success() {
        return Err(format!(
            "Native linking failed:\n{}",
            String::from_utf8_lossy(&result.stderr)
        ));
    }

    Ok(())
}
