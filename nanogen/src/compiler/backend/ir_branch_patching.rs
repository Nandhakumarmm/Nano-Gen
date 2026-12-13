use std::collections::BTreeMap;

use crate::compiler::analysis::cfg::build_cfg;
use crate::compiler::backend::branch_retarget::{
    BranchRetargetPlan,
    BranchSite,
};
use crate::compiler::ir::Instruction;

#[derive(Debug, Clone, PartialEq)]
pub struct PatchedProgram {
    pub instructions: Vec<Instruction>,
    pub block_labels: BTreeMap<usize, usize>,
    pub trampoline_labels: BTreeMap<(usize, usize), usize>,
}

fn fresh_label(next: &mut usize) -> Result<usize, String> {
    let value = *next;
    *next = next.checked_add(1)
        .ok_or_else(|| "Label ID overflow".to_string())?;
    Ok(value)
}

/// Convert the V1.8 branch-retarget plan into actual IR instructions.
///
/// Every basic block receives a usable entry label.
/// Edges with moves are redirected to trampoline blocks.
/// Each trampoline jumps to the original destination block.
pub fn patch_ir_branches(
    instructions: &[Instruction],
    plan: &BranchRetargetPlan,
) -> Result<PatchedProgram, String> {
    let cfg = build_cfg(instructions)?;

    if instructions.is_empty() {
        if !plan.patches.is_empty() {
            return Err("Cannot patch an empty program".into());
        }

        return Ok(PatchedProgram {
            instructions: Vec::new(),
            block_labels: BTreeMap::new(),
            trampoline_labels: BTreeMap::new(),
        });
    }

    let mut next_label = instructions.iter()
        .filter_map(|instruction| match instruction {
            Instruction::Label(id) => Some(*id),
            Instruction::Jump(id) => Some(*id),
            Instruction::JumpIfFalse(id) => Some(*id),
            _ => None,
        })
        .max()
        .unwrap_or(0)
        .checked_add(1)
        .ok_or_else(|| "Label ID overflow".to_string())?;

    // Assign each block an entry label.
    let mut block_labels = BTreeMap::new();

    for block in &cfg.blocks {
        let label = match instructions.get(block.start) {
            Some(Instruction::Label(id)) => *id,
            _ => fresh_label(&mut next_label)?,
        };

        block_labels.insert(block.id, label);
    }

    // Assign numeric IDs to trampoline labels.
    let mut trampoline_labels = BTreeMap::new();

    for patch in &plan.patches {
        if patch.from_block >= cfg.blocks.len()
            || patch.to_block >= cfg.blocks.len()
        {
            return Err("Patch references an invalid CFG block".into());
        }

        if !cfg.blocks[patch.from_block]
            .successors
            .contains(&patch.to_block)
        {
            return Err(format!(
                "Patch edge {} -> {} is not in CFG",
                patch.from_block,
                patch.to_block
            ));
        }

        let key = (patch.from_block, patch.to_block);

        if trampoline_labels.contains_key(&key) {
            return Err(format!(
                "Duplicate trampoline patch for edge {} -> {}",
                patch.from_block,
                patch.to_block
            ));
        }

        trampoline_labels.insert(
            key,
            fresh_label(&mut next_label)?,
        );
    }

    let mut target_patches: BTreeMap<usize, usize> =
        BTreeMap::new();

    let mut fallthrough_patches: BTreeMap<usize, usize> =
        BTreeMap::new();

    for patch in &plan.patches {
        let trampoline = *trampoline_labels
            .get(&(patch.from_block, patch.to_block))
            .ok_or_else(|| "Missing trampoline label".to_string())?;

        match patch.site {
            BranchSite::UnconditionalTarget {
                instruction_index,
            }
            | BranchSite::ConditionalTarget {
                instruction_index,
            } => {
                if target_patches.insert(
                    instruction_index,
                    trampoline,
                ).is_some() {
                    return Err(
                        "Multiple target patches at one instruction".into()
                    );
                }
            }

            BranchSite::Fallthrough {
                insert_after_instruction,
            } => {
                if fallthrough_patches.insert(
                    insert_after_instruction,
                    trampoline,
                ).is_some() {
                    return Err(
                        "Multiple fallthrough patches at one instruction".into()
                    );
                }
            }
        }
    }

    let mut output = Vec::new();

    for (index, original) in instructions.iter().enumerate() {
        // Insert a label if this block has no explicit entry label.
        if let Some(block) = cfg.blocks.iter()
            .find(|block| block.start == index)
        {
            if !matches!(original, Instruction::Label(_)) {
                output.push(Instruction::Label(
                    block_labels[&block.id]
                ));
            }
        }

        let rewritten = match original {
            Instruction::Jump(_) => {
                if let Some(label) = target_patches.get(&index) {
                    Instruction::Jump(*label)
                } else {
                    original.clone()
                }
            }

            Instruction::JumpIfFalse(_) => {
                if let Some(label) = target_patches.get(&index) {
                    Instruction::JumpIfFalse(*label)
                } else {
                    original.clone()
                }
            }

            _ => {
                if target_patches.contains_key(&index) {
                    return Err(format!(
                        "Target patch at instruction {} is not a branch",
                        index
                    ));
                }
                original.clone()
            }
        };

        output.push(rewritten);

        // A jump after JumpIfFalse is executed only on its
        // fallthrough path. This redirects that edge safely.
        if let Some(label) = fallthrough_patches.get(&index) {
            output.push(Instruction::Jump(*label));
        }
    }

    // Append trampoline blocks.
    for ((from, to), trampoline_label) in &trampoline_labels {
        let destination = *block_labels.get(to)
            .ok_or_else(|| "Missing destination block label".to_string())?;

        output.push(Instruction::Label(*trampoline_label));
        output.push(Instruction::Jump(destination));

        let _ = from;
    }

    // Validate the transformed control-flow graph.
    build_cfg(&output)?;

    Ok(PatchedProgram {
        instructions: output,
        block_labels,
        trampoline_labels,
    })
}
