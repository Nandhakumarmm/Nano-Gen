use crate::compiler::analysis::cfg::{
    build_cfg,
    ControlFlowGraph,
};
use crate::compiler::analysis::edge_lowering::{
    EdgeLoweringResult,
};
use crate::compiler::ir::Instruction;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BranchSite {
    UnconditionalTarget {
        instruction_index: usize,
    },
    ConditionalTarget {
        instruction_index: usize,
    },
    Fallthrough {
        insert_after_instruction: usize,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BranchPatch {
    pub from_block: usize,
    pub to_block: usize,
    pub site: BranchSite,
    pub trampoline_label: String,
    pub critical_edge: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BranchRetargetPlan {
    pub patches: Vec<BranchPatch>,
    pub critical_edges: Vec<(usize, usize)>,
}

fn trampoline_label(from: usize, to: usize) -> String {
    format!(".Lnanogen_edge_{}_{}", from, to)
}

fn explicit_target(
    instructions: &[Instruction],
    block_start: usize,
    block_end: usize,
    cfg: &ControlFlowGraph,
) -> Result<Option<(usize, bool)>, String> {
    if block_end == 0 || block_end <= block_start {
        return Ok(None);
    }

    let index = block_end - 1;

    match &instructions[index] {
        Instruction::Jump(label) => {
            let target = cfg.label_to_block.get(label)
                .copied()
                .ok_or_else(|| format!(
                    "Missing jump target label {}",
                    label
                ))?;

            Ok(Some((target, false)))
        }

        Instruction::JumpIfFalse(label) => {
            let target = cfg.label_to_block.get(label)
                .copied()
                .ok_or_else(|| format!(
                    "Missing conditional target label {}",
                    label
                ))?;

            Ok(Some((target, true)))
        }

        _ => Ok(None),
    }
}

/// Build branch-patching metadata for every edge that has moves.
///
/// Explicit jump edges are patched to their trampoline label.
/// Fallthrough edges receive an insertion point immediately after
/// the source block's final instruction.
pub fn plan_branch_retargeting(
    instructions: &[Instruction],
    lowering: &EdgeLoweringResult,
) -> Result<BranchRetargetPlan, String> {
    let cfg = build_cfg(instructions)?;
    let critical_edges = lowering.critical_edges.clone();

    let mut patches = Vec::new();

    for edge in &lowering.edges {
        if edge.moves.is_empty() {
            continue;
        }

        let source = cfg.blocks.get(edge.from_block)
            .ok_or_else(|| "Invalid source block in edge plan".to_string())?;

        let target = cfg.blocks.get(edge.to_block)
            .ok_or_else(|| "Invalid target block in edge plan".to_string())?;

        if !source.successors.contains(&edge.to_block) {
            return Err(format!(
                "Edge {} -> {} is not present in CFG",
                edge.from_block,
                edge.to_block
            ));
        }

        let explicit = explicit_target(
            instructions,
            source.start,
            source.end,
            &cfg,
        )?;

        let site = match explicit {
            Some((explicit_block, conditional))
                if explicit_block == edge.to_block =>
            {
                let index = source.end - 1;

                if conditional {
                    BranchSite::ConditionalTarget {
                        instruction_index: index,
                    }
                } else {
                    BranchSite::UnconditionalTarget {
                        instruction_index: index,
                    }
                }
            }

            Some((_, true)) => {
                BranchSite::Fallthrough {
                    insert_after_instruction: source.end - 1,
                }
            }

            Some((_, false)) => {
                return Err(format!(
                    "Unconditional jump in block {} cannot fall through",
                    edge.from_block
                ));
            }

            None => {
                BranchSite::Fallthrough {
                    insert_after_instruction: source.end - 1,
                }
            }
        };

        if target.id != edge.to_block {
            return Err("CFG target identity mismatch".into());
        }

        patches.push(BranchPatch {
            from_block: edge.from_block,
            to_block: edge.to_block,
            site,
            trampoline_label: trampoline_label(
                edge.from_block,
                edge.to_block,
            ),
            critical_edge: critical_edges.contains(&(
                edge.from_block,
                edge.to_block,
            )),
        });
    }

    patches.sort_by_key(|patch| (patch.from_block, patch.to_block));

    Ok(BranchRetargetPlan {
        patches,
        critical_edges,
    })
}
