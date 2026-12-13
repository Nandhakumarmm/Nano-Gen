use std::collections::{BTreeMap, BTreeSet};

use crate::compiler::ir::Instruction;

pub type BlockSet = BTreeSet<usize>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BasicBlock {
    pub id: usize,
    pub start: usize,
    pub end: usize,
    pub successors: BlockSet,
    pub predecessors: BlockSet,
    pub use_set: BTreeSet<String>,
    pub def_set: BTreeSet<String>,
    pub live_in: BTreeSet<String>,
    pub live_out: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControlFlowGraph {
    pub blocks: Vec<BasicBlock>,
    pub label_to_block: BTreeMap<usize, usize>,
}


pub fn build_cfg(
    instructions: &[Instruction],
) -> Result<ControlFlowGraph, String> {
    if instructions.is_empty() {
        return Ok(ControlFlowGraph {
            blocks: Vec::new(),
            label_to_block: BTreeMap::new(),
        });
    }

    let mut leaders = BTreeSet::new();
    leaders.insert(0usize);

    for (index, instruction) in instructions.iter().enumerate() {
        if matches!(instruction, Instruction::Label(_)) {
            leaders.insert(index);
        }

        if matches!(
            instruction,
            Instruction::Jump(_) |
            Instruction::JumpIfFalse(_) |
            Instruction::Return
        ) && index + 1 < instructions.len() {
            leaders.insert(index + 1);
        }
    }

    let starts: Vec<usize> = leaders.into_iter().collect();
    let mut instruction_to_block = vec![0usize; instructions.len()];

    let mut blocks = Vec::new();

    for (id, start) in starts.iter().copied().enumerate() {
        let end = starts
            .get(id + 1)
            .copied()
            .unwrap_or(instructions.len());

        for position in start..end {
            instruction_to_block[position] = id;
        }

        blocks.push(BasicBlock {
            id,
            start,
            end,
            successors: BTreeSet::new(),
            predecessors: BTreeSet::new(),
            use_set: BTreeSet::new(),
            def_set: BTreeSet::new(),
            live_in: BTreeSet::new(),
            live_out: BTreeSet::new(),
        });
    }

    let mut label_to_block = BTreeMap::new();

    for (position, instruction) in instructions.iter().enumerate() {
        if let Instruction::Label(label) = instruction {
            let block_id = instruction_to_block[position];

            if label_to_block.insert(*label, block_id).is_some() {
                return Err(format!("Duplicate label: {}", label));
            }
        }
    }

    // Build block-level USE and DEF sets.
    for block in &mut blocks {
        for instruction in &instructions[block.start..block.end] {
            match instruction {
                Instruction::LoadVar(name) => {
                    if !block.def_set.contains(name) {
                        block.use_set.insert(name.clone());
                    }
                }
                Instruction::StoreVar(name) => {
                    block.def_set.insert(name.clone());
                }
                _ => {}
            }
        }
    }

    // Build CFG edges from terminators and fallthrough.
    for id in 0..blocks.len() {
        let last = &instructions[blocks[id].end - 1];

        match last {
            Instruction::Jump(target) => {
                let target_block = *label_to_block
                    .get(target)
                    .ok_or_else(|| format!(
                        "Missing jump target label: {}",
                        target
                    ))?;

                blocks[id].successors.insert(target_block);
            }

            Instruction::JumpIfFalse(target) => {
                let target_block = *label_to_block
                    .get(target)
                    .ok_or_else(|| format!(
                        "Missing conditional jump target label: {}",
                        target
                    ))?;

                blocks[id].successors.insert(target_block);

                if id + 1 < blocks.len() {
                    blocks[id].successors.insert(id + 1);
                }
            }

            Instruction::Return => {}

            _ => {
                if id + 1 < blocks.len() {
                    blocks[id].successors.insert(id + 1);
                }
            }
        }
    }

    // Construct predecessor edges.
    for id in 0..blocks.len() {
        let successors: Vec<usize> =
            blocks[id].successors.iter().copied().collect();

        for successor in successors {
            blocks[successor].predecessors.insert(id);
        }
    }

    Ok(ControlFlowGraph {
        blocks,
        label_to_block,
    })
}

pub fn analyze_cfg_liveness(
    instructions: &[Instruction],
) -> Result<ControlFlowGraph, String> {
    let mut cfg = build_cfg(instructions)?;

    let mut changed = true;

    while changed {
        changed = false;

        for id in (0..cfg.blocks.len()).rev() {
            let mut new_out = BTreeSet::new();

            for successor in &cfg.blocks[id].successors {
                new_out.extend(
                    cfg.blocks[*successor].live_in.iter().cloned()
                );
            }

            let mut new_in = cfg.blocks[id].use_set.clone();

            for variable in &new_out {
                if !cfg.blocks[id].def_set.contains(variable) {
                    new_in.insert(variable.clone());
                }
            }

            if new_in != cfg.blocks[id].live_in ||
               new_out != cfg.blocks[id].live_out {
                cfg.blocks[id].live_in = new_in;
                cfg.blocks[id].live_out = new_out;
                changed = true;
            }
        }
    }

    Ok(cfg)
}
