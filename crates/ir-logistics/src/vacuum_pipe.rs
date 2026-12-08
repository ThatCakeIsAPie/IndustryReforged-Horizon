use ir_core::{BlockPos, Inventory, ItemStack};
use serde::{Deserialize, Serialize};

/// Packet traveling inside a sealed [`VacuumItemPipe`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PneumaticPacket {
    pub stack: ItemStack,
    pub progress_blocks: f32,
}

/// Sealed **Vacuum / Pneumatic Item Pipe** ("fast & dumb" bulk point-to-point transport).
///
/// Design balance vs. [`PoweredConveyorRun`](crate::PoweredConveyorRun):
/// - Moves bulk items at **4x** conveyor speed (`1.0` block/tick = 20 blocks/s) over long and
///   vertical/ceiling runs.
/// - Because the pipe is physically sealed, **Filter Robot Arms cannot pull from it** and
///   **Level Sensors cannot inspect what is inside** (strictly point-to-point bulk expressway).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VacuumItemPipe {
    pub id: u32,
    pub start: BlockPos,
    pub end: BlockPos,
    pub length_blocks: u32,
    /// Transit speed in blocks per tick (default `1.0` = 20 blocks/sec).
    pub speed_blocks_per_tick: f32,
    pub packets: Vec<PneumaticPacket>,
    pub power_draw_w: f32,
}

impl VacuumItemPipe {
    /// Sealed pneumatic pipes explicitly forbid mid-run Filter Robot Arm extraction.
    pub const ALLOWS_ROBOT_ARM_EXTRACTION: bool = false;
    /// Sealed pneumatic pipes explicitly forbid mid-run Level Sensor inspection.
    pub const ALLOWS_LEVEL_SENSOR_INSPECTION: bool = false;

    pub fn new(id: u32, start: BlockPos, end: BlockPos, length_blocks: u32) -> Self {
        Self {
            id,
            start,
            end,
            length_blocks: length_blocks.max(1),
            speed_blocks_per_tick: 1.0,
            packets: Vec::new(),
            power_draw_w: 360.0 + length_blocks as f32 * 6.0,
        }
    }

    /// Injects a bulk stack into the sealed pipe inlet.
    pub fn inject(&mut self, stack: ItemStack) -> bool {
        if stack.is_empty() || self.packets.len() >= 128 {
            return false;
        }
        self.packets.push(PneumaticPacket {
            stack,
            progress_blocks: 0.0,
        });
        true
    }

    /// Advances all pneumatic packets and delivers arriving stacks into `destination`.
    pub fn tick(&mut self, powered_speed: f32, destination: &mut Inventory) -> Vec<ItemStack> {
        let mut delivered = Vec::new();
        if powered_speed <= 0.0 || self.packets.is_empty() {
            return delivered;
        }
        let step = self.speed_blocks_per_tick * powered_speed;
        let len = self.length_blocks as f32;
        let mut remaining = Vec::with_capacity(self.packets.len());

        for mut pkt in std::mem::take(&mut self.packets) {
            pkt.progress_blocks += step;
            if pkt.progress_blocks >= len {
                match destination.insert(pkt.stack.clone()) {
                    None => delivered.push(pkt.stack),
                    Some(leftover) => {
                        let accepted = pkt.stack.count - leftover.count;
                        if accepted > 0 {
                            delivered.push(ItemStack::new(leftover.item.clone(), accepted));
                        }
                        // Backpressure at outlet without spilling out of a sealed tube.
                        pkt.stack = leftover;
                        pkt.progress_blocks = len;
                        remaining.push(pkt);
                    }
                }
            } else {
                remaining.push(pkt);
            }
        }
        self.packets = remaining;
        delivered
    }
}
