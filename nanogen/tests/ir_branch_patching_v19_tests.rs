use nanogen::compiler::backend::branch_retarget::{
    BranchPatch,
    BranchRetargetPlan,
    BranchSite,
};
use nanogen::compiler::backend::ir_branch_patching::{
    patch_ir_branches,
};
use nanogen::compiler::analysis::cfg::build_cfg;
use nanogen::compiler::ir::{
    IRConstant,
    Instruction,
};

fn conditional_program() -> Vec<Instruction> {
    vec![
        Instruction::Label(0),
        Instruction::LoadConst(IRConstant::Bool(true)),
        Instruction::JumpIfFalse(2),

        Instruction::Label(1),
        Instruction::LoadConst(IRConstant::Int(10)),
        Instruction::Jump(3),

        Instruction::Label(2),
        Instruction::LoadConst(IRConstant::Int(20)),

        Instruction::Label(3),
        Instruction::Return,
    ]
}

#[test]
fn patches_conditional_target_to_trampoline() {
    let program = conditional_program();

    let plan = BranchRetargetPlan {
        patches: vec![
            BranchPatch {
                from_block: 0,
                to_block: 2,
                site: BranchSite::ConditionalTarget {
                    instruction_index: 2,
                },
                trampoline_label: ".Lnanogen_edge_0_2".into(),
                critical_edge: false,
            },
        ],
        critical_edges: vec![],
    };

    let result = patch_ir_branches(&program, &plan).unwrap();

    let trampoline = result.trampoline_labels[&(0, 2)];

    assert_eq!(
        result.instructions[2],
        Instruction::JumpIfFalse(trampoline)
    );

    assert!(result.instructions.contains(
        &Instruction::Label(trampoline)
    ));
}

#[test]
fn patches_conditional_fallthrough_with_jump() {
    let program = conditional_program();

    let plan = BranchRetargetPlan {
        patches: vec![
            BranchPatch {
                from_block: 0,
                to_block: 1,
                site: BranchSite::Fallthrough {
                    insert_after_instruction: 2,
                },
                trampoline_label: ".Lnanogen_edge_0_1".into(),
                critical_edge: false,
            },
        ],
        critical_edges: vec![],
    };

    let result = patch_ir_branches(&program, &plan).unwrap();

    let trampoline = result.trampoline_labels[&(0, 1)];

    assert_eq!(
        result.instructions[3],
        Instruction::Jump(trampoline)
    );
}

#[test]
fn patches_unconditional_jump() {
    let program = vec![
        Instruction::Label(0),
        Instruction::LoadConst(IRConstant::Int(5)),
        Instruction::Jump(1),
        Instruction::Label(1),
        Instruction::Return,
    ];

    let plan = BranchRetargetPlan {
        patches: vec![
            BranchPatch {
                from_block: 0,
                to_block: 1,
                site: BranchSite::UnconditionalTarget {
                    instruction_index: 2,
                },
                trampoline_label: ".Lnanogen_edge_0_1".into(),
                critical_edge: false,
            },
        ],
        critical_edges: vec![],
    };

    let result = patch_ir_branches(&program, &plan).unwrap();

    let trampoline = result.trampoline_labels[&(0, 1)];

    assert_eq!(
        result.instructions[2],
        Instruction::Jump(trampoline)
    );
}

#[test]
fn patched_program_has_valid_cfg() {
    let program = conditional_program();

    let plan = BranchRetargetPlan {
        patches: vec![
            BranchPatch {
                from_block: 0,
                to_block: 2,
                site: BranchSite::ConditionalTarget {
                    instruction_index: 2,
                },
                trampoline_label: ".Lnanogen_edge_0_2".into(),
                critical_edge: false,
            },
            BranchPatch {
                from_block: 0,
                to_block: 1,
                site: BranchSite::Fallthrough {
                    insert_after_instruction: 2,
                },
                trampoline_label: ".Lnanogen_edge_0_1".into(),
                critical_edge: false,
            },
        ],
        critical_edges: vec![(0, 1), (0, 2)],
    };

    let result = patch_ir_branches(&program, &plan).unwrap();

    assert!(build_cfg(&result.instructions).is_ok());
}

#[test]
fn empty_program_returns_empty_result() {
    let result = patch_ir_branches(
        &[],
        &BranchRetargetPlan {
            patches: vec![],
            critical_edges: vec![],
        },
    ).unwrap();

    assert!(result.instructions.is_empty());
}

#[test]
fn rejects_invalid_edge() {
    let program = conditional_program();

    let plan = BranchRetargetPlan {
        patches: vec![
            BranchPatch {
                from_block: 0,
                to_block: 99,
                site: BranchSite::ConditionalTarget {
                    instruction_index: 2,
                },
                trampoline_label: ".Linvalid".into(),
                critical_edge: false,
            },
        ],
        critical_edges: vec![],
    };

    assert!(patch_ir_branches(&program, &plan).is_err());
}
