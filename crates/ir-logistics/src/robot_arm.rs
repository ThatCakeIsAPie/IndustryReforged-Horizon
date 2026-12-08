use crate::conveyor::PoweredConveyorRun;
use ir_core::{BlockPos, Inventory, ItemId, ItemStack};
use serde::{Deserialize, Serialize};

/// Filter rule used by a [`FilterRobotArm`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItemFilter {
    Any,
    Whitelist(Vec<ItemId>),
    Blacklist(Vec<ItemId>),
}

impl ItemFilter {
    pub fn matches(&self, item: &ItemId) -> bool {
        match self {
            Self::Any => true,
            Self::Whitelist(list) => list.iter().any(|allowed| allowed == item),
            Self::Blacklist(list) => !list.iter().any(|blocked| blocked == item),
        }
    }
}

/// Smart electrical inserter that plucks specific filtered items off a passing conveyor and
/// inserts them into a target machine without ever overflowing the target inventory.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FilterRobotArm {
    pub pos: BlockPos,
    /// Offset along the adjacent conveyor run where this arm reaches.
    pub pickup_offset_blocks: f32,
    pub pickup_radius_blocks: f32,
    pub filter: ItemFilter,
    /// Maximum items transferred per swing.
    pub max_batch_size: u32,
    /// Ticks between swings at `1.0` nominal speed.
    pub cycle_ticks: u32,
    pub cooldown_progress: f32,
    /// Steady DC electronic power draw in Watts.
    pub power_draw_w: f32,
}

impl FilterRobotArm {
    pub fn new(pos: BlockPos, pickup_offset_blocks: f32, filter: ItemFilter) -> Self {
        Self {
            pos,
            pickup_offset_blocks,
            pickup_radius_blocks: 0.75,
            filter,
            max_batch_size: 4,
            cycle_ticks: 4,
            cooldown_progress: 0.0,
            power_draw_w: 180.0,
        }
    }

    /// Advances the arm by one tick. Returns the transferred [`ItemStack`] if an item was moved.
    ///
    /// Guarantees:
    /// - Extracts only items matching `self.filter`.
    /// - Never plucks an item if `target` cannot accept it (zero overflow).
    pub fn tick_transfer(
        &mut self,
        powered_speed: f32,
        belt: &mut PoweredConveyorRun,
        target: &mut Inventory,
    ) -> Option<ItemStack> {
        if powered_speed <= 0.0 || target.is_full() {
            return None;
        }
        self.cooldown_progress += powered_speed;
        if self.cooldown_progress < self.cycle_ticks as f32 {
            return None;
        }

        // Peek first so we never extract an item that cannot fit into `target`.
        let candidate_item = belt.items.iter().find_map(|entry| {
            let in_reach = (entry.position_blocks - self.pickup_offset_blocks).abs()
                <= self.pickup_radius_blocks;
            if !in_reach || !self.filter.matches(&entry.stack.item) {
                return None;
            }
            let probe = ItemStack::new(entry.stack.item.clone(), 1);
            if target.can_insert(&probe) {
                Some(entry.stack.item.clone())
            } else {
                None
            }
        })?;

        // Determine maximum count that fits cleanly into `target`.
        let mut fit_count = 0;
        for try_n in 1..=self.max_batch_size {
            if target.can_insert(&ItemStack::new(candidate_item.clone(), try_n)) {
                fit_count = try_n;
            } else {
                break;
            }
        }
        if fit_count == 0 {
            return None;
        }

        let single_filter = ItemFilter::Whitelist(vec![candidate_item]);
        let extracted = belt.extract_matching_near(
            self.pickup_offset_blocks,
            self.pickup_radius_blocks,
            &single_filter,
            fit_count,
        )?;
        let leftover = target.insert(extracted.clone());
        debug_assert!(leftover.is_none(), "FilterRobotArm must never overflow target");
        self.cooldown_progress = 0.0;
        Some(extracted)
    }
}
