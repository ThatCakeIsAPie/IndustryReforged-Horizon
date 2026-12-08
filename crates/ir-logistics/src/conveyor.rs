use crate::robot_arm::ItemFilter;
use ir_core::{BlockPos, ConveyorId, Direction, Inventory, ItemStack};
use serde::{Deserialize, Serialize};

/// Maximum contiguous belt blocks driven by a single Conveyor Motor in V1.
pub const MAX_CONVEYOR_LENGTH: u32 = 64;
/// Minimum longitudinal spacing between items queued on a belt (blocks).
pub const MIN_ITEM_SPACING_BLOCKS: f32 = 0.5;

/// How the output end of a powered conveyor interacts with downstream machines or belts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ConveyorEndMode {
    /// Output end overhangs an open Furnace, Crusher, Basin, or Hopper: items physically tip off.
    /// If the target is full while the belt keeps running, items spill onto the floor!
    OpenEndDump,
    /// Snaps directly into a machine side port: items backpressure/queue cleanly without spilling.
    SidePort,
    /// Hands off seamlessly to another IR Powered Conveyor or Create Belt/Funnel/Depot.
    BeltHandoff,
}

/// An item currently riding along a [`PoweredConveyorRun`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BeltItem {
    pub stack: ItemStack,
    /// Distance in blocks from the input end (`0.0..=length_blocks`).
    pub position_blocks: f32,
}

/// Emitted when an [`ConveyorEndMode::OpenEndDump`] belt overflows a full target inventory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpillEvent {
    pub conveyor_id: ConveyorId,
    pub drop_pos: BlockPos,
    pub stack: ItemStack,
}

/// Motor driving a [`PoweredConveyorRun`]. Power draw scales with length, carried load, and RPM.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConveyorMotor {
    /// Nominal belt speed at `1.0` RPM multiplier (blocks per game tick; `0.25` = 5 blocks/sec).
    pub base_speed_blocks_per_tick: f32,
    /// Live RPM / speed multiplier supplied by grid voltage/frequency or Motor Controller (VFD).
    pub speed_multiplier: f32,
    pub enabled: bool,
}

impl Default for ConveyorMotor {
    fn default() -> Self {
        Self {
            base_speed_blocks_per_tick: 0.25,
            speed_multiplier: 1.0,
            enabled: true,
        }
    }
}

impl ConveyorMotor {
    pub fn effective_speed_blocks_per_tick(&self) -> f32 {
        if !self.enabled {
            return 0.0;
        }
        (self.base_speed_blocks_per_tick * self.speed_multiplier.clamp(0.0, 2.0)).max(0.0)
    }

    /// Electrical power draw in Watts scaling with belt length, item count, and active speed.
    pub fn power_draw_w(&self, length_blocks: u32, carried_items: usize) -> f32 {
        if !self.enabled || self.speed_multiplier <= 0.001 {
            return 0.0;
        }
        let base_idle = 60.0;
        let length_friction = length_blocks as f32 * 12.0;
        let load_drag = carried_items as f32 * 8.0;
        (base_idle + length_friction + load_drag) * self.speed_multiplier.max(0.1)
    }
}

/// Result of ticking a [`PoweredConveyorRun`] for one game tick.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ConveyorTickResult {
    pub delivered: Vec<ItemStack>,
    pub spilled: Vec<SpillEvent>,
    pub power_draw_w: f32,
}

/// A contiguous run of powered conveyor belt blocks driven by one [`ConveyorMotor`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PoweredConveyorRun {
    pub id: ConveyorId,
    pub origin: BlockPos,
    pub direction: Direction,
    pub length_blocks: u32,
    pub end_mode: ConveyorEndMode,
    pub motor: ConveyorMotor,
    /// Items ordered from closest-to-output (front) to closest-to-input (back), or sorted each tick.
    pub items: Vec<BeltItem>,
}

impl PoweredConveyorRun {
    pub fn new(
        id: ConveyorId,
        origin: BlockPos,
        direction: Direction,
        length_blocks: u32,
        end_mode: ConveyorEndMode,
    ) -> Self {
        Self {
            id,
            origin,
            direction,
            length_blocks: length_blocks.clamp(1, MAX_CONVEYOR_LENGTH),
            end_mode,
            motor: ConveyorMotor::default(),
            items: Vec::new(),
        }
    }

    /// World position immediately past the output end (where end-dumped items fall).
    pub fn output_pos(&self) -> BlockPos {
        self.origin.offset(self.direction, self.length_blocks as i32)
    }

    /// Places an item onto the input end (`offset = 0.0`) if entry clearance is available.
    pub fn insert_at_input(&mut self, stack: ItemStack) -> bool {
        self.insert_at_offset(0.0, stack)
    }

    /// Places an item at a specific offset along the belt (e.g., from a side Strip Drill onto a shared bus).
    pub fn insert_at_offset(&mut self, offset_blocks: f32, stack: ItemStack) -> bool {
        if stack.is_empty() {
            return true;
        }
        let clamped = offset_blocks.clamp(0.0, self.length_blocks as f32);
        let blocked = self
            .items
            .iter()
            .any(|item| (item.position_blocks - clamped).abs() < MIN_ITEM_SPACING_BLOCKS * 0.9);
        if blocked {
            return false;
        }
        self.items.push(BeltItem {
            stack,
            position_blocks: clamped,
        });
        true
    }

    /// Extracts an item matching `filter` near `offset_blocks` (used by [`FilterRobotArm`](crate::FilterRobotArm)).
    pub fn extract_matching_near(
        &mut self,
        offset_blocks: f32,
        radius_blocks: f32,
        filter: &ItemFilter,
        max_count: u32,
    ) -> Option<ItemStack> {
        if max_count == 0 {
            return None;
        }
        let idx = self.items.iter().position(|item| {
            (item.position_blocks - offset_blocks).abs() <= radius_blocks
                && filter.matches(&item.stack.item)
        })?;

        let entry = &mut self.items[idx];
        let take = entry.stack.count.min(max_count);
        let item_id = entry.stack.item.clone();
        entry.stack.count -= take;
        if entry.stack.count == 0 {
            self.items.remove(idx);
        }
        Some(ItemStack::new(item_id, take))
    }

    /// Advances items along the belt for one tick and delivers or spills items at the output end.
    pub fn tick(&mut self, mut sink: Option<&mut Inventory>) -> ConveyorTickResult {
        let speed = self.motor.effective_speed_blocks_per_tick();
        let power_draw_w = self.motor.power_draw_w(self.length_blocks, self.items.len());
        let mut result = ConveyorTickResult {
            delivered: Vec::new(),
            spilled: Vec::new(),
            power_draw_w,
        };

        if speed <= 0.0 || self.items.is_empty() {
            return result;
        }

        // Sort descending by position so front-most items advance first and set spacing bounds.
        self.items.sort_by(|a, b| {
            b.position_blocks
                .partial_cmp(&a.position_blocks)
                .unwrap_or(std::cmp::Ordering::Equal)
        });

        let end_len = self.length_blocks as f32;
        let drop_pos = self.output_pos();
        let mut remaining = Vec::with_capacity(self.items.len());
        let mut front_limit = f32::INFINITY;

        for mut entry in std::mem::take(&mut self.items) {
            let proposed = (entry.position_blocks + speed).min(front_limit);
            if proposed >= end_len {
                // Item reached the output end of the conveyor.
                if let Some(inv) = sink.as_deref_mut() {
                    let original_count = entry.stack.count;
                    match inv.insert(entry.stack.clone()) {
                        None => {
                            result.delivered.push(entry.stack);
                            continue;
                        }
                        Some(leftover) => {
                            let accepted = original_count - leftover.count;
                            if accepted > 0 {
                                result
                                    .delivered
                                    .push(ItemStack::new(leftover.item.clone(), accepted));
                            }
                            entry.stack = leftover;
                        }
                    }
                }

                match self.end_mode {
                    ConveyorEndMode::OpenEndDump => {
                        // Target is full (or missing) while open-end belt kept running -> spill!
                        result.spilled.push(SpillEvent {
                            conveyor_id: self.id,
                            drop_pos,
                            stack: entry.stack,
                        });
                    }
                    ConveyorEndMode::SidePort | ConveyorEndMode::BeltHandoff => {
                        // Backpressure: hold at the end and block trailing items behind it.
                        entry.position_blocks = end_len.min(front_limit);
                        front_limit = (entry.position_blocks - MIN_ITEM_SPACING_BLOCKS).max(0.0);
                        remaining.push(entry);
                    }
                }
            } else {
                entry.position_blocks = proposed;
                front_limit = (entry.position_blocks - MIN_ITEM_SPACING_BLOCKS).max(0.0);
                remaining.push(entry);
            }
        }

        self.items = remaining;
        result
    }

    /// Hands off items at the end of `self` seamlessly onto the input of `downstream`.
    pub fn handoff_to_belt(&mut self, downstream: &mut PoweredConveyorRun) -> usize {
        let end_len = self.length_blocks as f32;
        let mut moved = 0;
        let mut i = 0;
        while i < self.items.len() {
            if self.items[i].position_blocks >= end_len - 1e-4
                && downstream.insert_at_input(self.items[i].stack.clone())
            {
                self.items.remove(i);
                moved += 1;
            } else {
                i += 1;
            }
        }
        moved
    }
}
