use std::collections::{HashMap, VecDeque};
use std::fmt::Write;

use crate::compiler::ir::{IRConstant, IRProgram, Instruction};
use super::target::Target;

#[derive(Debug)]
pub struct BackendError {
    pub message: String,
}

impl BackendError {
    fn new(message: impl Into<String>) -> Self {
        Self { message: message.into() }
    }
}

pub struct X86_64Backend {
    target: Target,
}

impl X86_64Backend {
    pub fn new(target: Target) -> Self {
        Self { target }
    }

    fn analyze_stack(
        instructions: &[Instruction],
    ) -> Result<usize, BackendError> {
        let mut labels = HashMap::<usize, usize>::new();

        for (index, instruction) in instructions.iter().enumerate() {
            if let Instruction::Label(label) = instruction {
                if labels.insert(*label, index).is_some() {
                    return Err(BackendError::new(
                        format!("Duplicate label: {}", label)
                    ));
                }
            }
        }

        let mut depths = vec![None; instructions.len() + 1];
        let mut queue = VecDeque::new();

        depths[0] = Some(0);
        queue.push_back(0usize);

        while let Some(index) = queue.pop_front() {
            let depth = depths[index].unwrap();

            if index == instructions.len() {
                continue;
            }

            let instruction = &instructions[index];

            let next_depth = match instruction {
                Instruction::LoadConst(_)
                | Instruction::LoadVar(_) => depth + 1,

                Instruction::StoreVar(_)
                | Instruction::Pop
                | Instruction::JumpIfFalse(_) => {
                    if depth < 1 {
                        return Err(BackendError::new(
                            format!("Stack underflow at instruction {}", index)
                        ));
                    }
                    depth - 1
                }

                Instruction::Binary(_) => {
                    if depth < 2 {
                        return Err(BackendError::new(
                            format!("Binary stack underflow at instruction {}", index)
                        ));
                    }
                    depth - 1
                }

                Instruction::Jump(_)
                | Instruction::Label(_) => depth,

                other => {
                    return Err(BackendError::new(format!(
                        "Unsupported instruction: {:?}", other
                    )));
                }
            };

            let mut successors = Vec::new();

            match instruction {
                Instruction::Jump(label) => {
                    let target = *labels.get(label).ok_or_else(|| {
                        BackendError::new(
                            format!("Missing jump target: {}", label)
                        )
                    })?;
                    successors.push(target);
                }

                Instruction::JumpIfFalse(label) => {
                    let target = *labels.get(label).ok_or_else(|| {
                        BackendError::new(
                            format!("Missing jump target: {}", label)
                        )
                    })?;
                    successors.push(target);
                    successors.push(index + 1);
                }

                _ => successors.push(index + 1),
            }

            for successor in successors {
                match depths[successor] {
                    None => {
                        depths[successor] = Some(next_depth);
                        queue.push_back(successor);
                    }

                    Some(existing) if existing != next_depth => {
                        return Err(BackendError::new(format!(
                            "Inconsistent stack depth at instruction {}: {} vs {}",
                            successor, existing, next_depth
                        )));
                    }

                    _ => {}
                }
            }
        }

        let mut exit_depth = None;

        if let Some(depth) = depths[instructions.len()] {
            exit_depth = Some(depth);
        }

        Ok(exit_depth.unwrap_or(0))
    }

    pub fn emit_assembly(
        &self,
        program: &IRProgram,
    ) -> Result<String, BackendError> {
        let _ = self.target;

        let final_depth = Self::analyze_stack(&program.instructions)?;

        if final_depth > 1 {
            return Err(BackendError::new(
                "More than one value remains on the final evaluation stack"
            ));
        }

        let mut output = String::new();
        let mut variables = HashMap::<String, i32>::new();
        let mut next_offset: i32 = 8;

        for instruction in &program.instructions {
            if let Instruction::StoreVar(name) = instruction {
                if !variables.contains_key(name) {
                    variables.insert(name.clone(), next_offset);
                    next_offset += 8;
                }
            }
        }

        let local_bytes = (next_offset - 8) as usize;
        let frame_size = ((local_bytes + 15) / 16) * 16;

        writeln!(output, ".intel_syntax noprefix").unwrap();
        writeln!(output, ".global main").unwrap();
        writeln!(output, ".text").unwrap();
        writeln!(output, "main:").unwrap();
        writeln!(output, "    push rbp").unwrap();
        writeln!(output, "    mov rbp, rsp").unwrap();

        if frame_size > 0 {
            writeln!(output, "    sub rsp, {}", frame_size).unwrap();
        }

        for (index, instruction) in program.instructions.iter().enumerate() {
            match instruction {
                Instruction::LoadConst(IRConstant::Int(value)) => {
                    writeln!(output, "    mov rax, {}", value).unwrap();
                    writeln!(output, "    push rax").unwrap();
                }

                Instruction::LoadVar(name) => {
                    let offset = *variables.get(name).ok_or_else(|| {
                        BackendError::new(format!("Unknown variable: {}", name))
                    })?;

                    writeln!(output, "    mov rax, [rbp-{}]", offset).unwrap();
                    writeln!(output, "    push rax").unwrap();
                }

                Instruction::StoreVar(name) => {
                    let offset = *variables.get(name).ok_or_else(|| {
                        BackendError::new(format!("Unknown variable slot: {}", name))
                    })?;

                    writeln!(output, "    pop rax").unwrap();
                    writeln!(output, "    mov [rbp-{}], rax", offset).unwrap();
                }

                Instruction::Binary(op) => {
                    writeln!(output, "    pop rbx").unwrap();
                    writeln!(output, "    pop rax").unwrap();

                    match op.as_str() {
                        "+" => writeln!(output, "    add rax, rbx").unwrap(),
                        "-" => writeln!(output, "    sub rax, rbx").unwrap(),
                        "*" => writeln!(output, "    imul rax, rbx").unwrap(),

                        "**" => {
                            writeln!(output, "    test rbx, rbx").unwrap();
                            writeln!(output, "    js .L_power_invalid_{}", index).unwrap();

                            // Result starts at 1.
                            writeln!(output, "    mov rcx, 1").unwrap();
                            writeln!(output, ".L_power_loop_{}:", index).unwrap();
                            writeln!(output, "    test rbx, rbx").unwrap();
                            writeln!(output, "    jz .L_power_done_{}", index).unwrap();
                            writeln!(output, "    imul rcx, rax").unwrap();
                            writeln!(output, "    jo .L_arithmetic_overflow").unwrap();
                            writeln!(output, "    dec rbx").unwrap();
                            writeln!(output, "    jmp .L_power_loop_{}", index).unwrap();
                            writeln!(output, ".L_power_done_{}:", index).unwrap();
                            writeln!(output, "    mov rax, rcx").unwrap();
                            writeln!(output, "    jmp .L_power_end_{}", index).unwrap();

                            writeln!(output, ".L_power_invalid_{}:", index).unwrap();
                            writeln!(output, "    xor eax, eax").unwrap();
                            writeln!(output, "    mov rsp, rbp").unwrap();
                            writeln!(output, "    pop rbp").unwrap();
                            writeln!(output, "    ret").unwrap();

                            writeln!(output, ".L_power_end_{}:", index).unwrap();
                        }

                        "/" | "//" | "%" => {
                            writeln!(output, "    test rbx, rbx").unwrap();
                            writeln!(output, "    jz .L_arithmetic_div_zero").unwrap();

                            if op == "//" {
                                writeln!(output, "    mov rcx, rax").unwrap();
                            }

                            writeln!(output, "    cqo").unwrap();
                            writeln!(output, "    idiv rbx").unwrap();

                            match op.as_str() {
                                "//" => {
                                    // Floor division: truncating quotient minus one
                                    // when remainder is nonzero and signs differ.
                                    writeln!(output, "    test rdx, rdx").unwrap();
                                    writeln!(output, "    jz .L_floor_done_{}", index).unwrap();
                                    writeln!(output, "    xor rcx, rbx").unwrap();
                                    writeln!(output, "    test rcx, rcx").unwrap();
                                    writeln!(output, "    jns .L_floor_done_{}", index).unwrap();
                                    writeln!(output, "    dec rax").unwrap();
                                    writeln!(output, ".L_floor_done_{}:", index).unwrap();
                                }
                                "%" => {
                                    writeln!(output, "    mov rax, rdx").unwrap();
                                }
                                _ => {}
                            }
                        }

                        "==" | "!=" | "<" | ">" | "<=" | ">=" => {
                            writeln!(output, "    cmp rax, rbx").unwrap();

                            let condition = match op.as_str() {
                                "==" => "sete",
                                "!=" => "setne",
                                "<" => "setl",
                                ">" => "setg",
                                "<=" => "setle",
                                ">=" => "setge",
                                _ => unreachable!(),
                            };

                            writeln!(output, "    {} al", condition).unwrap();
                            writeln!(output, "    movzx rax, al").unwrap();
                        }

                        _ => {
                            return Err(BackendError::new(format!(
                                "Unsupported operator: {}", op
                            )));
                        }
                    }

                    writeln!(output, "    push rax").unwrap();
                }

                Instruction::JumpIfFalse(label) => {
                    writeln!(output, "    pop rax").unwrap();
                    writeln!(output, "    test rax, rax").unwrap();
                    writeln!(output, "    je .L{}", label).unwrap();
                }

                Instruction::Jump(label) => {
                    writeln!(output, "    jmp .L{}", label).unwrap();
                }

                Instruction::Label(label) => {
                    writeln!(output, ".L{}:", label).unwrap();
                }

                Instruction::Pop => {
                    writeln!(output, "    pop rax").unwrap();
                }

                other => {
                    return Err(BackendError::new(format!(
                        "Unsupported instruction: {:?}", other
                    )));
                }
            }
        }

        // Preserve the final expression result.
        if final_depth == 1 {
            writeln!(output, "    pop rax").unwrap();
        } else {
            writeln!(output, "    xor eax, eax").unwrap();
        }

        writeln!(output, "    mov rsp, rbp").unwrap();
        writeln!(output, "    pop rbp").unwrap();
        writeln!(output, "    ret").unwrap();

        // Shared arithmetic error handlers.
        writeln!(output, ".L_arithmetic_overflow:").unwrap();
        writeln!(output, "    mov eax, 2").unwrap();
        writeln!(output, "    mov rsp, rbp").unwrap();
        writeln!(output, "    pop rbp").unwrap();
        writeln!(output, "    ret").unwrap();

        writeln!(output, ".L_arithmetic_div_zero:").unwrap();
        writeln!(output, "    mov eax, 1").unwrap();
        writeln!(output, "    mov rsp, rbp").unwrap();
        writeln!(output, "    pop rbp").unwrap();
        writeln!(output, "    ret").unwrap();

        Ok(output)
    }
}
