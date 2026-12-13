use std::collections::{BTreeMap, BTreeSet};

use crate::compiler::analysis::cfg::{
    analyze_cfg_liveness,
    ControlFlowGraph,
};
use crate::compiler::backend::spill::{
    build_spill_plan,
    SpillPlan,
};
use crate::compiler::ir::Instruction;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum StorageLocation {
    Register(String),
    Stack(i32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockAllocation {
    pub block_id: usize,
    pub locations: BTreeMap<String, StorageLocation>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegisterMove {
    pub variable: String,
    pub from: StorageLocation,
    pub to: StorageLocation,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EdgeTransition {
    pub from_block: usize,
    pub to_block: usize,
    pub moves: Vec<RegisterMove>,
}

#[derive(Debug, Clone)]
pub struct SplitAllocationResult {
    pub cfg: ControlFlowGraph,
    pub blocks: Vec<BlockAllocation>,
    pub transitions: Vec<EdgeTransition>,
    pub spill_plan: SpillPlan,
    pub spilled_variables: BTreeSet<String>,
}

fn block_variables(
    block: &crate::compiler::analysis::cfg::BasicBlock,
) -> BTreeSet<String> {
    let mut variables = block.live_in.clone();
    variables.extend(block.live_out.iter().cloned());
    variables.extend(block.use_set.iter().cloned());
    variables.extend(block.def_set.iter().cloned());
    variables
}

pub fn allocate_split_ranges(
    instructions: &[Instruction],
    registers: &[&str],
) -> Result<SplitAllocationResult, String> {
    if registers.is_empty() {
        return Err("Register pool cannot be empty".into());
    }

    let cfg = analyze_cfg_liveness(instructions)?;

    let mut block_variables_list = Vec::new();
    let mut all_spills = BTreeSet::new();

    // Determine conservative block-local storage assignments.
    for block in &cfg.blocks {
        let variables = block_variables(block);
        let mut local_spills = BTreeSet::new();

        for (index, variable) in variables.iter().enumerate() {
            if index >= registers.len() {
                local_spills.insert(variable.clone());
            }
        }

        all_spills.extend(local_spills.iter().cloned());
        block_variables_list.push((variables, local_spills));
    }

    // One stable stack slot per variable spilled in any block.
    let spill_plan = build_spill_plan(&all_spills)?;

    let mut blocks = Vec::new();

    for (block, (variables, local_spills)) in
        cfg.blocks.iter().zip(block_variables_list.iter())
    {
        let mut locations = BTreeMap::new();

        for (index, variable) in variables.iter().enumerate() {
            if local_spills.contains(variable) {
                let slot = spill_plan.slots.get(variable)
                    .ok_or_else(|| format!(
                        "Missing spill slot for '{}'",
                        variable
                    ))?;

                locations.insert(
                    variable.clone(),
                    StorageLocation::Stack(slot.offset),
                );
            } else {
                locations.insert(
                    variable.clone(),
                    StorageLocation::Register(
                        registers[index].to_string()
                    ),
                );
            }
        }

        blocks.push(BlockAllocation {
            block_id: block.id,
            locations,
        });
    }

    // Build transfers for values live across CFG edges.
    let mut transitions = Vec::new();

    for block in &cfg.blocks {
        for successor_id in &block.successors {
            let successor = cfg.blocks.get(*successor_id)
                .ok_or_else(|| "Invalid CFG successor".to_string())?;

            let source_allocation = &blocks[block.id];
            let target_allocation = &blocks[*successor_id];

            let mut moves = Vec::new();

            for variable in block.live_out
                .intersection(&successor.live_in)
            {
                let from = source_allocation.locations.get(variable)
                    .ok_or_else(|| format!(
                        "Missing source location for '{}'",
                        variable
                    ))?;

                let to = target_allocation.locations.get(variable)
                    .ok_or_else(|| format!(
                        "Missing destination location for '{}'",
                        variable
                    ))?;

                if from != to {
                    moves.push(RegisterMove {
                        variable: variable.clone(),
                        from: from.clone(),
                        to: to.clone(),
                    });
                }
            }

            transitions.push(EdgeTransition {
                from_block: block.id,
                to_block: *successor_id,
                moves,
            });
        }
    }

    Ok(SplitAllocationResult {
        cfg,
        blocks,
        transitions,
        spill_plan,
        spilled_variables: all_spills,
    })
}
