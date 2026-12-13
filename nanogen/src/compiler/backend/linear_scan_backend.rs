use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::Command;
use std::fs;

use crate::compiler::analysis::cfg_allocator::allocate_cfg_aware;
use crate::compiler::backend::spill::build_spill_plan;
use crate::compiler::ir::{IRConstant, IRProgram, Instruction};

const REGISTERS: &[&str] = &["r8", "r9", "rsi", "rdi", "rcx"];

#[derive(Debug, Clone)]
pub struct LinearScanBackendResult {
    pub assembly: String,
    pub assignments: BTreeMap<String, String>,
    pub spills: BTreeSet<String>,
    pub stack_slots: BTreeMap<String, i32>,
}

pub struct LinearScanX86_64Backend;

impl LinearScanX86_64Backend {
    pub fn new() -> Self {
        Self
    }

    pub fn emit_assembly(
        &self,
        program: &IRProgram,
    ) -> Result<LinearScanBackendResult, String> {
        if !program.functions.is_empty() {
            return Err(
                "V0.9 Linear Scan backend supports top-level code only".into()
            );
        }

        let cfg_result =
            allocate_cfg_aware(&program.instructions, REGISTERS)?;

        self.emit_assembly_with_allocation(
            program,
            cfg_result.allocation,
        )
    }

    pub fn emit_assembly_with_allocation(
        &self,
        program: &IRProgram,
        allocation: crate::compiler::analysis::linear_scan::LinearScanResult,
    ) -> Result<LinearScanBackendResult, String> {
        if !program.functions.is_empty() {
            return Err(
                "V0.9 Linear Scan backend supports top-level code only".into()
            );
        }

        crate::compiler::analysis::linear_scan::validate_linear_scan_result(
            &allocation
        )?;

        let assignments = allocation.assignments;
        let spills = allocation.spills;

        let spill_plan = build_spill_plan(&spills)?;

        let mut stack_slots = BTreeMap::new();
        for (name, slot) in &spill_plan.slots {
            stack_slots.insert(name.clone(), slot.offset);
        }

        let mut out = String::new();

        out.push_str(".intel_syntax noprefix\n");
        out.push_str(".text\n");
        out.push_str(".globl main\n");
        out.push_str(".type main, @function\n");
        out.push_str("main:\n");
        out.push_str("    push rbp\n");
        out.push_str("    mov rbp, rsp\n");

        if spill_plan.frame_size > 0 {
            out.push_str(&format!(
                "    sub rsp, {}\n",
                spill_plan.frame_size
            ));
        }

        for instruction in &program.instructions {
            match instruction {
                Instruction::LoadConst(value) => {
                    let immediate = match value {
                        IRConstant::Int(v) => *v,
                        IRConstant::Bool(v) => if *v { 1 } else { 0 },
                        IRConstant::None => 0,
                        IRConstant::Float(_) =>
                            return Err("V0.9 does not support float constants".into()),
                        IRConstant::String(_) =>
                            return Err("V0.9 does not support string constants".into()),
                    };

                    out.push_str(&format!("    mov r10, {}\n", immediate));
                    out.push_str("    push r10\n");
                }

                Instruction::LoadVar(name) => {
                    if let Some(reg) = assignments.get(name) {
                        out.push_str(&format!("    push {}\n", reg));
                    } else if let Some(offset) = stack_slots.get(name) {
                        out.push_str(&format!(
                            "    push QWORD PTR [rbp-{}]\n",
                            offset
                        ));
                    } else {
                        return Err(format!(
                            "No register or spill slot for variable '{}'",
                            name
                        ));
                    }
                }

                Instruction::StoreVar(name) => {
                    out.push_str("    pop r10\n");

                    if let Some(reg) = assignments.get(name) {
                        out.push_str(&format!("    mov {}, r10\n", reg));
                    } else if let Some(offset) = stack_slots.get(name) {
                        out.push_str(&format!(
                            "    mov QWORD PTR [rbp-{}], r10\n",
                            offset
                        ));
                    } else {
                        return Err(format!(
                            "No register or spill slot for variable '{}'",
                            name
                        ));
                    }
                }

                Instruction::Binary(op) => {
                    out.push_str("    pop r11\n");
                    out.push_str("    pop r10\n");

                    match op.as_str() {
                        "+" => out.push_str("    add r10, r11\n"),
                        "-" => out.push_str("    sub r10, r11\n"),
                        "*" => out.push_str("    imul r10, r11\n"),
                        "/" => {
                            out.push_str("    mov rax, r10\n");
                            out.push_str("    cqo\n");
                            out.push_str("    idiv r11\n");
                            out.push_str("    mov r10, rax\n");
                        }
                        "==" | "!=" | "<" | ">" | "<=" | ">=" => {
                            out.push_str("    cmp r10, r11\n");

                            let set = match op.as_str() {
                                "==" => "sete",
                                "!=" => "setne",
                                "<" => "setl",
                                ">" => "setg",
                                "<=" => "setle",
                                ">=" => "setge",
                                _ => unreachable!(),
                            };

                            out.push_str(&format!("    {} r10b\n", set));
                            out.push_str("    movzx r10, r10b\n");
                        }
                        _ => return Err(format!(
                            "Unsupported binary operator: {}",
                            op
                        )),
                    }

                    out.push_str("    push r10\n");
                }

                Instruction::Unary(op) => {
                    out.push_str("    pop r10\n");

                    match op.as_str() {
                        "-" => out.push_str("    neg r10\n"),
                        "!" | "not" => {
                            out.push_str("    test r10, r10\n");
                            out.push_str("    sete r10b\n");
                            out.push_str("    movzx r10, r10b\n");
                        }
                        _ => return Err(format!(
                            "Unsupported unary operator: {}",
                            op
                        )),
                    }

                    out.push_str("    push r10\n");
                }

                Instruction::Pop => {
                    out.push_str("    add rsp, 8\n");
                }

                Instruction::JumpIfFalse(target) => {
                    out.push_str("    pop r10\n");
                    out.push_str("    test r10, r10\n");
                    out.push_str(&format!("    jz .L{}\n", target));
                }

                Instruction::Jump(target) => {
                    out.push_str(&format!("    jmp .L{}\n", target));
                }

                Instruction::Label(label) => {
                    out.push_str(&format!(".L{}:\n", label));
                }

                Instruction::Return => {
                    out.push_str("    pop rax\n");
                    out.push_str("    jmp .Lnanogen_v09_epilogue\n");
                }

                Instruction::Call { name, .. } => {
                    return Err(format!(
                        "Function call '{}' is not supported by V0.9",
                        name
                    ));
                }
            }
        }

        out.push_str("    xor eax, eax\n");

        out.push_str(".Lnanogen_v09_epilogue:\n");
        out.push_str("    mov rsp, rbp\n");
        out.push_str("    pop rbp\n");
        out.push_str("    ret\n");
        out.push_str(".size main, .-main\n");

        Ok(LinearScanBackendResult {
            assembly: out,
            assignments,
            spills,
            stack_slots,
        })
    }
}

impl Default for LinearScanX86_64Backend {
    fn default() -> Self {
        Self::new()
    }
}

pub fn build_linear_scan_executable(
    program: &IRProgram,
    output_path: impl AsRef<Path>,
) -> Result<LinearScanBackendResult, String> {
    let output_path = output_path.as_ref();

    let backend = LinearScanX86_64Backend::new();
    let result = backend.emit_assembly(program)?;

    let asm_path = output_path.with_extension("s");

    fs::write(&asm_path, &result.assembly)
        .map_err(|e| format!("Failed to write assembly: {}", e))?;

    let gcc = Command::new("gcc")
        .arg("-no-pie")
        .arg(&asm_path)
        .arg("-o")
        .arg(output_path)
        .output()
        .map_err(|e| format!("Failed to start GCC: {}", e))?;

    if !gcc.status.success() {
        return Err(format!(
            "GCC failed:\n{}",
            String::from_utf8_lossy(&gcc.stderr)
        ));
    }

    Ok(result)
}
