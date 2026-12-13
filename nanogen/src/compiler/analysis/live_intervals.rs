use std::collections::BTreeMap;

use crate::compiler::ir::Instruction;
use super::liveness::analyze_liveness;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveInterval {
    pub variable: String,
    pub start: usize,
    pub end: usize,
}

pub fn build_live_intervals(
    instructions: &[Instruction],
) -> Result<Vec<LiveInterval>, String> {
    let analysis = analyze_liveness(instructions)?;
    let mut ranges: BTreeMap<String, (usize, usize)> = BTreeMap::new();

    for (position, instruction) in instructions.iter().enumerate() {
        let mut active = analysis.live_in[position].clone();
        active.extend(analysis.live_out[position].iter().cloned());

        match instruction {
            Instruction::LoadVar(name) => {
                active.insert(name.clone());
            }
            Instruction::StoreVar(name) => {
                active.insert(name.clone());
            }
            _ => {}
        }

        for variable in active {
            ranges
                .entry(variable)
                .and_modify(|range| {
                    range.0 = range.0.min(position);
                    range.1 = range.1.max(position);
                })
                .or_insert((position, position));
        }
    }

    let mut intervals: Vec<LiveInterval> = ranges
        .into_iter()
        .map(|(variable, (start, end))| LiveInterval {
            variable,
            start,
            end,
        })
        .collect();

    intervals.sort_by(|a, b| {
        a.start
            .cmp(&b.start)
            .then(a.end.cmp(&b.end))
            .then(a.variable.cmp(&b.variable))
    });

    Ok(intervals)
}
