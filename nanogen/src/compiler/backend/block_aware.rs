
use crate::compiler::analysis::split_allocator::{
    allocate_split_ranges,
    SplitAllocationResult,
    StorageLocation,
};

use crate::compiler::analysis::edge_lowering::{
    lower_edge_transitions,
    EdgeLoweringResult,
};

use crate::compiler::analysis::parallel_copy::{
    MoveLocation,
    ResolvedMove,
};

use crate::compiler::ir::{
    IRConstant,
    IRProgram,
    Instruction,
};

const EPILOGUE: &str = ".Lnanogen_v22_epilogue";

#[derive(Debug, Clone)]
pub struct BlockAwareBackendResult {
    pub assembly: String,
    pub block_count: usize,
    pub edge_count: usize,
    pub move_count: usize,
    pub spill_count: usize,
    pub frame_size: i32,
}

pub struct BlockAwareX86_64Backend;

impl BlockAwareX86_64Backend {
    pub fn new() -> Self {
        Self
    }

    pub fn emit_assembly(
        &self,
        program: &IRProgram,
        registers: &[&str],
    ) -> Result<BlockAwareBackendResult, String> {
        if !program.functions.is_empty() {
            return Err(
                "V2.2 block-aware backend supports top-level code only".into()
            );
        }

        validate_register_pool(registers)?;

        let allocation =
            allocate_split_ranges(&program.instructions, registers)?;

        let lowering =
            lower_edge_transitions(&allocation)?;

        emit_block_aware(program, &allocation, &lowering)
    }
}

impl Default for BlockAwareX86_64Backend {
    fn default() -> Self {
        Self::new()
    }
}

fn validate_register_pool(registers: &[&str]) -> Result<(), String> {
    if registers.is_empty() {
        return Err("Register pool cannot be empty".into());
    }

    let mut seen = std::collections::BTreeSet::new();

    for register in registers {
        let valid = matches!(
            *register,
            "rbx" | "rcx" | "rdx" |
            "rsi" | "rdi" |
            "r8" | "r9" |
            "r12" | "r13" | "r14" | "r15"
        );

        if !valid {
            return Err(format!(
                "Unsupported allocated register: {}",
                register
            ));
        }

        if !seen.insert(*register) {
            return Err(format!(
                "Duplicate register in pool: {}",
                register
            ));
        }
    }

    Ok(())
}

fn block_label(block_id: usize) -> String {
    format!(".Lnanogen_v22_bb_{}", block_id)
}

fn edge_label(from: usize, to: usize) -> String {
    format!(".Lnanogen_v22_edge_{}_{}", from, to)
}

fn edge_target(
    from: usize,
    to: usize,
    lowering: &EdgeLoweringResult,
) -> String {
    let has_moves = lowering.edges.iter().any(|edge| {
        edge.from_block == from && edge.to_block == to
            && !edge.moves.is_empty()
    });

    if has_moves {
        edge_label(from, to)
    } else {
        block_label(to)
    }
}

fn location_operand(
    location: &MoveLocation,
    temporary_offset: i32,
) -> Result<String, String> {
    match location {
        MoveLocation::Register(name) => {
            validate_register_pool(&[name.as_str()])?;
            Ok(name.clone())
        }

        MoveLocation::Stack(offset) => {
            validate_stack_offset(*offset)?;
            Ok(format!("QWORD PTR [rbp-{}]", offset))
        }

        MoveLocation::Temporary(_) => {
            validate_stack_offset(temporary_offset)?;
            Ok(format!(
                "QWORD PTR [rbp-{}]",
                temporary_offset
            ))
        }
    }
}

fn validate_stack_offset(offset: i32) -> Result<(), String> {
    if offset <= 0 || offset % 8 != 0 {
        return Err(format!(
            "Invalid stack offset: {}",
            offset
        ));
    }

    Ok(())
}

fn emit_move(
    movement: &ResolvedMove,
    temporary_offset: i32,
) -> Result<String, String> {
    let source =
        location_operand(&movement.from, temporary_offset)?;

    let destination =
        location_operand(&movement.to, temporary_offset)?;

    if source == destination {
        return Ok(String::new());
    }

    let source_is_memory =
        source.starts_with("QWORD PTR");

    let destination_is_memory =
        destination.starts_with("QWORD PTR");

    let mut out = String::new();

    if source_is_memory && destination_is_memory {
        out.push_str(&format!("    mov r11, {}\n", source));
        out.push_str(&format!(
            "    mov {}, r11\n",
            destination
        ));
    } else {
        out.push_str(&format!(
            "    mov {}, {}\n",
            destination,
            source
        ));
    }

    Ok(out)
}

fn emit_moves(
    moves: &[ResolvedMove],
    temporary_offset: i32,
) -> Result<String, String> {
    let mut out = String::new();

    for movement in moves {
        out.push_str(&emit_move(
            movement,
            temporary_offset,
        )?);
    }

    Ok(out)
}

fn find_location<'a>(
    allocation: &'a SplitAllocationResult,
    block_id: usize,
    variable: &str,
) -> Result<&'a StorageLocation, String> {
    let block = allocation.blocks
        .get(block_id)
        .ok_or_else(|| format!(
            "Missing block allocation: {}",
            block_id
        ))?;

    block.locations.get(variable)
        .ok_or_else(|| format!(
            "Variable '{}' has no location in block {}",
            variable,
            block_id
        ))
}

fn emit_load_variable(
    out: &mut String,
    allocation: &SplitAllocationResult,
    block_id: usize,
    name: &str,
) -> Result<(), String> {
    match find_location(allocation, block_id, name)? {
        StorageLocation::Register(register) => {
            validate_register_pool(&[register.as_str()])?;
            out.push_str(&format!(
                "    push {}\n",
                register
            ));
        }

        StorageLocation::Stack(offset) => {
            validate_stack_offset(*offset)?;
            out.push_str(&format!(
                "    push QWORD PTR [rbp-{}]\n",
                offset
            ));
        }
    }

    Ok(())
}

fn emit_store_variable(
    out: &mut String,
    allocation: &SplitAllocationResult,
    block_id: usize,
    name: &str,
) -> Result<(), String> {
    out.push_str("    pop r10\n");

    match find_location(allocation, block_id, name)? {
        StorageLocation::Register(register) => {
            validate_register_pool(&[register.as_str()])?;
            out.push_str(&format!(
                "    mov {}, r10\n",
                register
            ));
        }

        StorageLocation::Stack(offset) => {
            validate_stack_offset(*offset)?;
            out.push_str(&format!(
                "    mov QWORD PTR [rbp-{}], r10\n",
                offset
            ));
        }
    }

    Ok(())
}

fn emit_instruction(
    out: &mut String,
    instruction: &Instruction,
    block_id: usize,
    allocation: &SplitAllocationResult,
    lowering: &EdgeLoweringResult,
    temporary_offset: i32,
) -> Result<(), String> {
    match instruction {
        Instruction::LoadConst(value) => {
            let immediate = match value {
                IRConstant::Int(value) => *value,
                IRConstant::Bool(value) => {
                    if *value { 1 } else { 0 }
                }
                IRConstant::None => 0,

                IRConstant::Float(_) => {
                    return Err(
                        "V2.2 does not support float constants yet".into()
                    );
                }

                IRConstant::String(_) => {
                    return Err(
                        "V2.2 does not support string constants yet".into()
                    );
                }
            };

            out.push_str(&format!(
                "    mov r10, {}\n",
                immediate
            ));
            out.push_str("    push r10\n");
        }

        Instruction::LoadVar(name) => {
            emit_load_variable(
                out,
                allocation,
                block_id,
                name,
            )?;
        }

        Instruction::StoreVar(name) => {
            emit_store_variable(
                out,
                allocation,
                block_id,
                name,
            )?;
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

                    out.push_str(&format!(
                        "    {} r10b\n",
                        set
                    ));
                    out.push_str("    movzx r10, r10b\n");
                }

                _ => {
                    return Err(format!(
                        "Unsupported binary operator: {}",
                        op
                    ));
                }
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

                _ => {
                    return Err(format!(
                        "Unsupported unary operator: {}",
                        op
                    ));
                }
            }

            out.push_str("    push r10\n");
        }

        Instruction::Pop => {
            out.push_str("    add rsp, 8\n");
        }

        Instruction::Label(_) => {
            // Basic block labels are emitted separately.
        }

        Instruction::Jump(_)
        | Instruction::JumpIfFalse(_) => {
            // Branches are emitted by the CFG-aware block driver.
        }

        Instruction::Return => {
            out.push_str("    pop rax\n");
            out.push_str(&format!(
                "    jmp {}\n",
                EPILOGUE
            ));
        }

        Instruction::Call { name, .. } => {
            return Err(format!(
                "V2.2 does not support function call '{}'",
                name
            ));
        }
    }

    let _ = lowering;
    let _ = temporary_offset;

    Ok(())
}

fn emit_block_aware(
    program: &IRProgram,
    allocation: &SplitAllocationResult,
    lowering: &EdgeLoweringResult,
) -> Result<BlockAwareBackendResult, String> {
    let base_frame = allocation.spill_plan.frame_size;

    let temporary_offset = base_frame
        .checked_add(8)
        .ok_or("Temporary stack offset overflow")?;

    let required_frame = temporary_offset
        .checked_add(15)
        .ok_or("Stack frame overflow")?
        / 16 * 16;

    let temporary_offset_i32 = i32::try_from(temporary_offset)
        .map_err(|_| "Temporary stack offset exceeds i32 range")?;

    let required_frame_i32 = i32::try_from(required_frame)
        .map_err(|_| "Stack frame exceeds i32 range")?;

    let mut out = String::new();

    out.push_str(".intel_syntax noprefix\n");
    out.push_str(".text\n");
    out.push_str(".globl main\n");
    out.push_str(".type main, @function\n");
    out.push_str("main:\n");
    out.push_str("    push rbp\n");
    out.push_str("    mov rbp, rsp\n");

    if required_frame > 0 {
        out.push_str(&format!(
            "    sub rsp, {}\n",
            required_frame
        ));
    }

    for block in &allocation.cfg.blocks {
        out.push_str(&format!(
            "{}:\n",
            block_label(block.id)
        ));

        for index in block.start..block.end {
            let instruction = &program.instructions[index];

            match instruction {
                Instruction::Jump(target) => {
                    let target_block = allocation.cfg
                        .label_to_block
                        .get(target)
                        .copied()
                        .ok_or_else(|| format!(
                            "Missing target block for label {}",
                            target
                        ))?;

                    let destination = edge_target(
                        block.id,
                        target_block,
                        lowering,
                    );

                    out.push_str(&format!(
                        "    jmp {}\n",
                        destination
                    ));
                }

                Instruction::JumpIfFalse(target) => {
                    let target_block = allocation.cfg
                        .label_to_block
                        .get(target)
                        .copied()
                        .ok_or_else(|| format!(
                            "Missing conditional target block {}",
                            target
                        ))?;

                    let destination = edge_target(
                        block.id,
                        target_block,
                        lowering,
                    );

                    out.push_str("    pop r10\n");
                    out.push_str("    test r10, r10\n");
                    out.push_str(&format!(
                        "    jz {}\n",
                        destination
                    ));

                    // The fallthrough is the next sequential basic block.
                    // It may be the same block as the explicit branch target.
                    let fallthrough = allocation.cfg.blocks
                        .iter()
                        .find(|candidate| {
                            candidate.start == block.end
                        })
                        .map(|candidate| candidate.id);

                    if let Some(successor) = fallthrough {
                        if !block.successors.contains(&successor) {
                            return Err(format!(
                                "Invalid fallthrough edge: {} -> {}",
                                block.id,
                                successor
                            ));
                        }

                        let destination = edge_target(
                            block.id,
                            successor,
                            lowering,
                        );

                        out.push_str(&format!(
                            "    jmp {}\n",
                            destination
                        ));
                    } else {
                        out.push_str("    xor eax, eax\n");
                        out.push_str(&format!(
                            "    jmp {}\n",
                            EPILOGUE
                        ));
                    }
                }

                _ => {
                    emit_instruction(
                        &mut out,
                        instruction,
                        block.id,
                        allocation,
                        lowering,
                        temporary_offset_i32,
                    )?;
                }
            }
        }

        let last = if block.end > block.start {
            Some(&program.instructions[block.end - 1])
        } else {
            None
        };

        let has_explicit_terminator = matches!(
            last,
            Some(
                Instruction::Jump(_)
                | Instruction::JumpIfFalse(_)
                | Instruction::Return
            )
        );

        if !has_explicit_terminator {
            match block.successors.len() {
                0 => {}

                1 => {
                    let successor =
                        *block.successors.iter().next().unwrap();

                    let destination = edge_target(
                        block.id,
                        successor,
                        lowering,
                    );

                    out.push_str(&format!(
                        "    jmp {}\n",
                        destination
                    ));
                }

                _ => {
                    return Err(format!(
                        "Block {} has multiple successors without an explicit branch",
                        block.id
                    ));
                }
            }
        }
    }

    // Emit edge trampolines after all basic blocks.
    for edge in &lowering.edges {
        if edge.moves.is_empty() {
            continue;
        }

        out.push_str(&format!(
            "{}:\n",
            edge_label(edge.from_block, edge.to_block)
        ));

        out.push_str(&emit_moves(
            &edge.moves,
            temporary_offset_i32,
        )?);

        out.push_str(&format!(
            "    jmp {}\n",
            block_label(edge.to_block)
        ));
    }

    out.push_str("    xor eax, eax\n");

    out.push_str(&format!("{}:\n", EPILOGUE));
    out.push_str("    mov rsp, rbp\n");
    out.push_str("    pop rbp\n");
    out.push_str("    ret\n");
    out.push_str(".size main, .-main\n");

    Ok(BlockAwareBackendResult {
        assembly: out,
        block_count: allocation.cfg.blocks.len(),
        edge_count: lowering.edges.len(),
        move_count: lowering.total_moves,
        spill_count: allocation.spilled_variables.len(),
        frame_size: required_frame_i32,
    })
}
