use std::collections::{BTreeMap, BTreeSet};

use crate::compiler::ir::Instruction;

use super::live_intervals::{
    build_live_intervals,
    LiveInterval,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinearScanResult {
    pub assignments: BTreeMap<String, String>,
    pub spills: BTreeSet<String>,
    pub intervals: Vec<LiveInterval>,
}

#[derive(Debug, Clone)]
struct ActiveInterval {
    variable: String,
    end: usize,
    register: String,
}

pub fn allocate_linear_scan(
    instructions: &[Instruction],
    registers: &[&str],
) -> Result<LinearScanResult, String> {
    let intervals = build_live_intervals(instructions)?;

    let mut assignments = BTreeMap::new();
    let mut spills = BTreeSet::new();
    let mut active: Vec<ActiveInterval> = Vec::new();

    let mut free_registers: BTreeSet<String> =
        registers.iter().map(|r| r.to_string()).collect();

    for current in &intervals {
        // Release registers belonging to expired intervals.
        let mut remaining = Vec::new();

        for item in active.drain(..) {
            if item.end < current.start {
                free_registers.insert(item.register);
            } else {
                remaining.push(item);
            }
        }

        active = remaining;

        if let Some(register) = free_registers.iter().next().cloned() {
            free_registers.remove(&register);

            assignments.insert(current.variable.clone(), register.clone());

            active.push(ActiveInterval {
                variable: current.variable.clone(),
                end: current.end,
                register,
            });
            continue;
        }

        // No free register: consider evicting the interval
        // whose next use is farthest away.
        let farthest = active
            .iter()
            .enumerate()
            .max_by_key(|(_, item)| (item.end, &item.variable))
            .map(|(index, _)| index);

        if let Some(index) = farthest {
            if active[index].end > current.end {
                let evicted = active.remove(index);

                assignments.remove(&evicted.variable);
                spills.insert(evicted.variable);

                assignments.insert(
                    current.variable.clone(),
                    evicted.register.clone(),
                );

                active.push(ActiveInterval {
                    variable: current.variable.clone(),
                    end: current.end,
                    register: evicted.register,
                });
            } else {
                spills.insert(current.variable.clone());
            }
        } else {
            spills.insert(current.variable.clone());
        }
    }

    Ok(LinearScanResult {
        assignments,
        spills,
        intervals,
    })
}


/// Validate that every live interval has exactly one storage location
/// and that overlapping intervals never share a physical register.
pub fn validate_linear_scan_result(
    result: &LinearScanResult,
) -> Result<(), String> {
    for interval in &result.intervals {
        if interval.start > interval.end {
            return Err(format!(
                "Invalid live interval for '{}': start > end",
                interval.variable
            ));
        }

        let has_register =
            result.assignments.contains_key(&interval.variable);
        let is_spilled =
            result.spills.contains(&interval.variable);

        if has_register == is_spilled {
            return Err(format!(
                "Variable '{}' must have exactly one storage location",
                interval.variable
            ));
        }
    }

    for variable in result.assignments.keys() {
        if result.spills.contains(variable) {
            return Err(format!(
                "Variable '{}' is both assigned and spilled",
                variable
            ));
        }
    }

    for (index, left) in result.intervals.iter().enumerate() {
        let Some(left_register) = result.assignments.get(&left.variable)
        else {
            continue;
        };

        for right in result.intervals.iter().skip(index + 1) {
            let Some(right_register) =
                result.assignments.get(&right.variable)
            else {
                continue;
            };

            let overlaps =
                left.start <= right.end && right.start <= left.end;

            if overlaps && left_register == right_register {
                return Err(format!(
                    "Register '{}' is shared by overlapping variables '{}' and '{}'",
                    left_register,
                    left.variable,
                    right.variable
                ));
            }
        }
    }

    Ok(())
}
