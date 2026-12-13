use nanogen::compiler::analysis::edge_lowering::{
    EdgeLoweringResult,
    LoweredEdge,
};
use nanogen::compiler::analysis::parallel_copy::{
    MoveLocation,
    ResolvedMove,
};
use nanogen::compiler::backend::branch_retarget::{
    plan_branch_retargeting,
    BranchSite,
};
use nanogen::compiler::ir::{
    IRConstant,
    Instruction,
};

fn one_move() -> Vec<ResolvedMove> {
    vec![
        ResolvedMove {
            from: MoveLocation::Register("r8".into()),
            to: MoveLocation::Register("r9".into()),
        },
    ]
}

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
fn retargets_conditional_branch_target() {
    let instructions = conditional_program();

    let lowering = EdgeLoweringResult {
        edges: vec![
            LoweredEdge {
                from_block: 0,
                to_block: 2,
                requires_critical_edge_split: false,
                moves: one_move(),
            },
        ],
        critical_edges: vec![],
        total_moves: 1,
    };

    let plan =
        plan_branch_retargeting(&instructions, &lowering).unwrap();

    assert_eq!(plan.patches.len(), 1);

    assert_eq!(
        plan.patches[0].site,
        BranchSite::ConditionalTarget {
            instruction_index: 2,
        }
    );

    assert_eq!(
        plan.patches[0].trampoline_label,
        ".Lnanogen_edge_0_2"
    );
}

#[test]
fn identifies_conditional_fallthrough_edge() {
    let instructions = conditional_program();

    let lowering = EdgeLoweringResult {
        edges: vec![
            LoweredEdge {
                from_block: 0,
                to_block: 1,
                requires_critical_edge_split: false,
                moves: one_move(),
            },
        ],
        critical_edges: vec![],
        total_moves: 1,
    };

    let plan =
        plan_branch_retargeting(&instructions, &lowering).unwrap();

    assert_eq!(
        plan.patches[0].site,
        BranchSite::Fallthrough {
            insert_after_instruction: 2,
        }
    );
}

#[test]
fn retargets_unconditional_jump() {
    let instructions = vec![
        Instruction::Label(0),
        Instruction::LoadConst(IRConstant::Int(5)),
        Instruction::Jump(1),
        Instruction::Label(1),
        Instruction::Return,
    ];

    let lowering = EdgeLoweringResult {
        edges: vec![
            LoweredEdge {
                from_block: 0,
                to_block: 1,
                requires_critical_edge_split: false,
                moves: one_move(),
            },
        ],
        critical_edges: vec![],
        total_moves: 1,
    };

    let plan =
        plan_branch_retargeting(&instructions, &lowering).unwrap();

    assert_eq!(
        plan.patches[0].site,
        BranchSite::UnconditionalTarget {
            instruction_index: 2,
        }
    );
}

#[test]
fn preserves_critical_edge_metadata() {
    let instructions = conditional_program();

    let lowering = EdgeLoweringResult {
        edges: vec![
            LoweredEdge {
                from_block: 0,
                to_block: 2,
                requires_critical_edge_split: true,
                moves: one_move(),
            },
        ],
        critical_edges: vec![(0, 2)],
        total_moves: 1,
    };

    let plan =
        plan_branch_retargeting(&instructions, &lowering).unwrap();

    assert!(plan.patches[0].critical_edge);
    assert_eq!(plan.critical_edges, vec![(0, 2)]);
}

#[test]
fn ignores_edges_without_moves() {
    let instructions = conditional_program();

    let lowering = EdgeLoweringResult {
        edges: vec![
            LoweredEdge {
                from_block: 0,
                to_block: 2,
                requires_critical_edge_split: false,
                moves: vec![],
            },
        ],
        critical_edges: vec![],
        total_moves: 0,
    };

    let plan =
        plan_branch_retargeting(&instructions, &lowering).unwrap();

    assert!(plan.patches.is_empty());
}

#[test]
fn rejects_edge_not_in_cfg() {
    let instructions = conditional_program();

    let lowering = EdgeLoweringResult {
        edges: vec![
            LoweredEdge {
                from_block: 0,
                to_block: 3,
                requires_critical_edge_split: false,
                moves: one_move(),
            },
        ],
        critical_edges: vec![],
        total_moves: 1,
    };

    assert!(
        plan_branch_retargeting(&instructions, &lowering).is_err()
    );
}
