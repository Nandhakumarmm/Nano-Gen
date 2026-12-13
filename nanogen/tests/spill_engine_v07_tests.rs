
use nanogen::compiler::backend::{
    build_allocated_executable,
    build_spill_plan,
    AllocatedX86_64Backend,
};
use nanogen::compiler::analysis::allocate_registers;
use nanogen::compiler::ir::{
    IRConstant, IRProgram, Instruction,
};
use std::collections::BTreeSet;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT_ID: AtomicUsize = AtomicUsize::new(0);

fn make_program(instructions: Vec<Instruction>) -> IRProgram {
    IRProgram {
        instructions,
        functions: vec![],
    }
}

fn temp_exe() -> std::path::PathBuf {
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "nanogen_v07_{}_{}",
        std::process::id(),
        id
    ))
}

#[test]
fn assigns_unique_aligned_slots() {
    let spills = ["alpha", "beta", "gamma"]
        .iter()
        .map(|s| s.to_string())
        .collect::<BTreeSet<_>>();

    let plan = build_spill_plan(&spills).unwrap();

    assert_eq!(plan.slot_count(), 3);
    assert_eq!(plan.frame_size % 16, 0);

    let mut offsets = Vec::new();

    for name in &spills {
        let slot = plan.slot(name).unwrap();
        assert_eq!(slot.size, 8);
        assert_eq!(slot.offset % 8, 0);
        offsets.push(slot.offset);
    }

    offsets.sort();
    offsets.dedup();
    assert_eq!(offsets.len(), 3);
}

#[test]
fn empty_spill_set_has_no_frame() {
    let plan = build_spill_plan(&BTreeSet::new()).unwrap();

    assert_eq!(plan.slot_count(), 0);
    assert_eq!(plan.frame_size, 0);
}

#[test]
fn every_spilled_variable_has_store_and_reload_code() {
    let mut instructions = Vec::new();

    // Keep all eight variables live together to force register pressure.
    for i in 1..=8 {
        instructions.push(Instruction::LoadConst(IRConstant::Int(i)));
        instructions.push(Instruction::StoreVar(format!("v{}", i)));
    }

    for i in 1..=8 {
        instructions.push(Instruction::LoadVar(format!("v{}", i)));
        if i != 8 {
            instructions.push(Instruction::Pop);
        }
    }

    let allocation = allocate_registers(
        &instructions,
        &["r8", "r9", "rsi", "rdi", "rcx"],
    ).unwrap();

    assert!(!allocation.spills.is_empty());

    let program = make_program(instructions);
    let output = AllocatedX86_64Backend::new()
        .emit_assembly(&program)
        .unwrap();

    for variable in &allocation.spills {
        let offset = output.stack_slots.get(variable).unwrap();

        let store = format!(
            "mov QWORD PTR [rbp-{}], r10",
            offset
        );
        let reload = format!(
            "push QWORD PTR [rbp-{}]",
            offset
        );

        assert!(
            output.assembly.contains(&store),
            "Missing spill store for {}",
            variable
        );

        assert!(
            output.assembly.contains(&reload),
            "Missing spill reload for {}",
            variable
        );
    }
}

#[test]
fn native_spill_reload_execution_returns_36() {
    let mut instructions = Vec::new();

    for i in 1..=8 {
        instructions.push(Instruction::LoadConst(IRConstant::Int(i)));
        instructions.push(Instruction::StoreVar(format!("v{}", i)));
    }

    instructions.push(Instruction::LoadVar("v1".into()));

    for i in 2..=8 {
        instructions.push(Instruction::LoadVar(format!("v{}", i)));
        instructions.push(Instruction::Binary("+".into()));
    }

    instructions.push(Instruction::Return);

    let program = make_program(instructions);
    let exe = temp_exe();

    let result = build_allocated_executable(&program, &exe);
    assert!(result.is_ok(), "native build failed: {:?}", result.err());

    let output = Command::new(&exe)
        .output()
        .expect("failed to run native executable");

    assert_eq!(output.status.code(), Some(36));

    let _ = std::fs::remove_file(&exe);
    let _ = std::fs::remove_file(exe.with_extension("s"));
}
