use std::collections::{BTreeMap, BTreeSet};

use crate::compiler::ir::Instruction;
use super::liveness::analyze_liveness;

pub type InterferenceGraph =
    BTreeMap<String, BTreeSet<String>>;

#[derive(Debug, Clone, Default)]
pub struct AllocationResult {
    pub assignments: BTreeMap<String, String>,
    pub spills: BTreeSet<String>,
    pub interference: InterferenceGraph,
}

fn add_node(graph: &mut InterferenceGraph, name: &str) {
    graph.entry(name.to_string()).or_default();
}

fn add_edge(
    graph: &mut InterferenceGraph,
    a: &str,
    b: &str,
) {
    if a == b {
        return;
    }

    graph.entry(a.to_string())
        .or_default()
        .insert(b.to_string());

    graph.entry(b.to_string())
        .or_default()
        .insert(a.to_string());
}

fn add_clique(
    graph: &mut InterferenceGraph,
    variables: &BTreeSet<String>,
) {
    let names: Vec<String> = variables.iter().cloned().collect();

    for name in &names {
        add_node(graph, name);
    }

    for i in 0..names.len() {
        for j in (i + 1)..names.len() {
            add_edge(graph, &names[i], &names[j]);
        }
    }
}

pub fn build_interference_graph(
    instructions: &[Instruction],
) -> Result<InterferenceGraph, String> {
    let analysis = analyze_liveness(instructions)?;

    let mut graph = InterferenceGraph::new();

    for index in 0..instructions.len() {
        let uses = &analysis.use_set[index];
        let defs = &analysis.def_set[index];
        let live_in = &analysis.live_in[index];
        let live_out = &analysis.live_out[index];

        for name in uses.iter().chain(defs.iter()) {
            add_node(&mut graph, name);
        }

        // Variables simultaneously live cannot share a register.
        add_clique(&mut graph, live_in);
        add_clique(&mut graph, live_out);

        // A newly defined variable interferes with values
        // that must remain live after this instruction.
        for defined in defs {
            for live in live_out {
                add_edge(&mut graph, defined, live);
            }
        }
    }

    Ok(graph)
}

/// Greedy graph coloring.
///
/// Registers are supplied by the target backend.
/// Variables that cannot be assigned a register are spilled.
pub fn allocate_registers(
    instructions: &[Instruction],
    registers: &[&str],
) -> Result<AllocationResult, String> {
    if registers.is_empty() {
        return Err("At least one register is required".to_string());
    }

    let graph = build_interference_graph(instructions)?;

    // Highest-degree variables are colored first.
    // Name ordering makes ties deterministic.
    let mut order: Vec<String> = graph.keys().cloned().collect();

    order.sort_by(|a, b| {
        let degree_a = graph[a].len();
        let degree_b = graph[b].len();

        degree_b.cmp(&degree_a).then_with(|| a.cmp(b))
    });

    let mut assignments = BTreeMap::<String, String>::new();
    let mut spills = BTreeSet::<String>::new();

    for variable in order {
        let neighbors = &graph[&variable];

        let used: BTreeSet<&str> = neighbors
            .iter()
            .filter_map(|neighbor| {
                assignments.get(neighbor).map(String::as_str)
            })
            .collect();

        let available = registers
            .iter()
            .find(|register| !used.contains(**register));

        match available {
            Some(register) => {
                assignments.insert(
                    variable,
                    (*register).to_string(),
                );
            }

            None => {
                spills.insert(variable);
            }
        }
    }

    Ok(AllocationResult {
        assignments,
        spills,
        interference: graph,
    })
}
