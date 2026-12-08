use crate::world::{BlockSample, MiningWorldView};
use ir_core::{BlockPos, Inventory, ItemStack, QuarryId};
use ir_logistics::PoweredConveyorRun;
use serde::{Deserialize, Serialize};

/// Status of a compact `3x3x3` Deep Bore / Strip Drill.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StripDrillStatus {
    Drilling,
    PausedUnloaded,
    PausedBufferFull,
    StoppedAtLava(BlockPos),
    Complete,
}

/// Compact `3x3x3` Deep Bore / Strip Drill designed to be placed in dense parallel rows feeding
/// directly onto a shared Conveyor Bus (high throughput per minute at higher upfront capex).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeepBoreDrill {
    pub id: QuarryId,
    /// Center-bottom coordinate of the `3x3x3` drill rig (`x-1..=x+1`, `z-1..=z+1`).
    pub origin: BlockPos,
    /// Offset along the shared conveyor bus where this drill ejects mined resources.
    pub bus_output_offset_blocks: f32,
    pub min_dig_y: i32,
    pub cursor_y: i32,
    pub cell_index: u8, // 0..9 across the 3x3 vertical column
    pub status: StripDrillStatus,
    pub work_progress: f32,
    pub internal_buffer: Inventory,
    pub blocks_mined: u64,
    pub nominal_power_w: f32,
}

impl DeepBoreDrill {
    pub fn new(id: QuarryId, origin: BlockPos, bus_output_offset_blocks: f32, min_dig_y: i32) -> Self {
        Self {
            id,
            origin,
            bus_output_offset_blocks,
            min_dig_y,
            cursor_y: origin.y - 1,
            cell_index: 0,
            status: StripDrillStatus::Drilling,
            work_progress: 0.0,
            internal_buffer: Inventory::new(6, 64),
            blocks_mined: 0,
            nominal_power_w: 4_800.0,
        }
    }

    /// Returns the 27 world blocks occupied by the compact `3x3x3` rig above ground.
    pub fn rig_footprint_3x3x3(&self) -> Vec<BlockPos> {
        let mut out = Vec::with_capacity(27);
        for dy in 0..3 {
            for dz in -1..=1 {
                for dx in -1..=1 {
                    out.push(BlockPos::new(
                        self.origin.x + dx,
                        self.origin.y + dy,
                        self.origin.z + dz,
                    ));
                }
            }
        }
        out
    }

    fn current_target_pos(&self) -> BlockPos {
        let dx = (self.cell_index % 3) as i32 - 1;
        let dz = (self.cell_index / 3) as i32 - 1;
        BlockPos::new(self.origin.x + dx, self.cursor_y, self.origin.z + dz)
    }

    fn advance_cell(&mut self) {
        self.cell_index += 1;
        if self.cell_index >= 9 {
            self.cell_index = 0;
            self.cursor_y -= 1;
        }
    }

    /// Attempts to eject buffered mined stacks onto a shared conveyor bus without dropping items.
    pub fn flush_to_bus(&mut self, shared_bus: &mut PoweredConveyorRun) -> u32 {
        let mut pushed = 0;
        if let Some(peek) = self.internal_buffer.slots().iter().flatten().next().cloned() {
            let batch = ItemStack::new(peek.item.clone(), peek.count.min(4));
            if shared_bus.insert_at_offset(self.bus_output_offset_blocks, batch.clone()) {
                self.internal_buffer.extract_item(&batch.item, batch.count);
                pushed += batch.count;
            }
        }
        pushed
    }

    /// Ticks the drill: mines straight down through its `3x3` bore shaft and feeds `shared_bus`.
    pub fn tick(
        &mut self,
        power_speed_ratio: f32,
        world: &mut dyn MiningWorldView,
        mut shared_bus: Option<&mut PoweredConveyorRun>,
    ) -> u32 {
        let mut ejected = 0;
        if let Some(bus) = shared_bus.as_deref_mut() {
            ejected += self.flush_to_bus(bus);
        }

        if power_speed_ratio <= 0.0 {
            return ejected;
        }
        if matches!(
            self.status,
            StripDrillStatus::Complete | StripDrillStatus::StoppedAtLava(_)
        ) {
            return ejected;
        }

        if self.status == StripDrillStatus::PausedBufferFull {
            if !self.internal_buffer.is_full() {
                self.status = StripDrillStatus::Drilling;
            } else {
                return ejected;
            }
        }

        for _ in 0..9 {
            if self.cursor_y < self.min_dig_y {
                self.status = StripDrillStatus::Complete;
                return ejected;
            }

            let pos = self.current_target_pos();
            match world.sample_block(pos) {
                BlockSample::Air => self.advance_cell(),
                BlockSample::Unloaded => {
                    self.status = StripDrillStatus::PausedUnloaded;
                    return ejected;
                }
                BlockSample::Lava => {
                    self.status = StripDrillStatus::StoppedAtLava(pos);
                    return ejected;
                }
                BlockSample::Bedrock => {
                    self.status = StripDrillStatus::Complete;
                    return ejected;
                }
                BlockSample::Mineable { hardness, drops } => {
                    self.status = StripDrillStatus::Drilling;
                    if !drops.iter().all(|s| self.internal_buffer.can_insert(s)) {
                        self.status = StripDrillStatus::PausedBufferFull;
                        return ejected;
                    }
                    let needed = (hardness.max(0.5) * 3.0).max(1.0);
                    self.work_progress += power_speed_ratio * 2.5;
                    if self.work_progress >= needed {
                        self.work_progress = 0.0;
                        let actual_drops = world.break_block(pos);
                        for stack in actual_drops {
                            let leftover = self.internal_buffer.insert(stack);
                            debug_assert!(leftover.is_none());
                        }
                        self.blocks_mined += 1;
                        self.advance_cell();
                    }
                    break;
                }
            }
        }

        if let Some(bus) = shared_bus {
            ejected += self.flush_to_bus(bus);
        }
        ejected
    }
}
