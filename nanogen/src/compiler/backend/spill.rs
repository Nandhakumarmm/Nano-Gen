
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpillSlot {
    pub variable: String,
    pub offset: i32,
    pub size: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpillPlan {
    pub slots: BTreeMap<String, SpillSlot>,
    pub frame_size: usize,
}

impl SpillPlan {
    pub fn slot(&self, variable: &str) -> Option<&SpillSlot> {
        self.slots.get(variable)
    }

    pub fn slot_count(&self) -> usize {
        self.slots.len()
    }
}

/// Assign one deterministic 8-byte stack slot to every spilled variable.
/// The total stack frame is rounded up to a 16-byte boundary.
pub fn build_spill_plan(spills: &BTreeSet<String>) -> Result<SpillPlan, String> {
    let mut slots = BTreeMap::new();

    for (index, variable) in spills.iter().enumerate() {
        let offset = (index + 1)
            .checked_mul(8)
            .ok_or_else(|| "Spill slot offset overflow".to_string())?;

        let offset = i32::try_from(offset)
            .map_err(|_| "Spill slot offset exceeds i32".to_string())?;

        slots.insert(
            variable.clone(),
            SpillSlot {
                variable: variable.clone(),
                offset,
                size: 8,
            },
        );
    }

    let raw_size = slots.len()
        .checked_mul(8)
        .ok_or_else(|| "Spill frame size overflow".to_string())?;

    let frame_size = raw_size
        .checked_add(15)
        .ok_or_else(|| "Spill frame alignment overflow".to_string())?
        / 16 * 16;

    Ok(SpillPlan {
        slots,
        frame_size,
    })
}
