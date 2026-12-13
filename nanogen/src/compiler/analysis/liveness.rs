use std::collections::{BTreeSet, HashMap, VecDeque};

use crate::compiler::ir::Instruction;

pub type LiveVariableSet = BTreeSet<String>;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LivenessResult {
    pub live_in: Vec<LiveVariableSet>,
    pub live_out: Vec<LiveVariableSet>,
    pub use_set: Vec<LiveVariableSet>,
    pub def_set: Vec<LiveVariableSet>,
}

fn build_successors(
    instructions: &[Instruction],
) -> Result<Vec<Vec<usize>>, String> {
    let mut labels = HashMap::<usize, usize>::new();

    for (index, instruction) in instructions.iter().enumerate() {
        if let Instruction::Label(label) = instruction {
            if labels.insert(*label, index).is_some() {
                return Err(format!("Duplicate label: {}", label));
            }
        }
    }

    let mut graph = vec![Vec::new(); instructions.len()];

    for (index, instruction) in instructions.iter().enumerate() {
        let next = index + 1;

        match instruction {
            Instruction::Jump(label) => {
                let target = *labels.get(label)
                    .ok_or_else(|| format!("Missing jump target: {}", label))?;
                graph[index].push(target);
            }

            Instruction::JumpIfFalse(label) => {
                let target = *labels.get(label)
                    .ok_or_else(|| format!("Missing jump target: {}", label))?;

                graph[index].push(target);

                if next < instructions.len() {
                    graph[index].push(next);
                }
            }

            Instruction::Return => {}

            _ => {
                if next < instructions.len() {
                    graph[index].push(next);
                }
            }
        }
    }

    Ok(graph)
}

pub fn analyze_liveness(
    instructions: &[Instruction],
) -> Result<LivenessResult, String> {
    let count = instructions.len();

    let graph = build_successors(instructions)?;

    let mut use_set = vec![LiveVariableSet::new(); count];
    let mut def_set = vec![LiveVariableSet::new(); count];

    for (index, instruction) in instructions.iter().enumerate() {
        match instruction {
            Instruction::LoadVar(name) => {
                use_set[index].insert(name.clone());
            }

            Instruction::StoreVar(name) => {
                def_set[index].insert(name.clone());
            }

            _ => {}
        }
    }

    let mut live_in = vec![LiveVariableSet::new(); count];
    let mut live_out = vec![LiveVariableSet::new(); count];

    // Backward fixed-point dataflow analysis.
    let mut queue: VecDeque<usize> = (0..count).rev().collect();
    let mut queued = vec![true; count];

    while let Some(index) = queue.pop_front() {
        queued[index] = false;

        let mut new_out = LiveVariableSet::new();

        for &successor in &graph[index] {
            new_out.extend(live_in[successor].iter().cloned());
        }

        let mut new_in = use_set[index].clone();

        for variable in &new_out {
            if !def_set[index].contains(variable) {
                new_in.insert(variable.clone());
            }
        }

        if new_in != live_in[index] || new_out != live_out[index] {
            live_in[index] = new_in;
            live_out[index] = new_out;

            // A change affects predecessors in backward analysis.
            for predecessor in 0..count {
                if graph[predecessor].contains(&index)
                    && !queued[predecessor]
                {
                    queue.push_back(predecessor);
                    queued[predecessor] = true;
                }
            }
        }
    }

    Ok(LivenessResult {
        live_in,
        live_out,
        use_set,
        def_set,
    })
}
