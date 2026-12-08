use crate::world::{BlockSample, MiningWorldView};
use ir_core::{BlockPos, Direction, Inventory, IrConfig, ItemStack, QuarryId};
use ir_logistics::PoweredConveyorRun;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Validation error returned when 4 Landmarks fail to form a valid rectangular quarry footprint.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum BoundsError {
    MismatchedY,
    NotARectangle,
    TooSmall { width: u32, depth: u32 },
    ExceedsMaxSize { width: u32, depth: u32, max_size: u32 },
}

/// Validated rectangular excavation & overhead Steel Gantry bounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuarryBounds {
    pub min_x: i32,
    pub max_x: i32,
    pub min_z: i32,
    pub max_z: i32,
    /// Ground/controller Y level where the gantry posts stand.
    pub base_y: i32,
    /// Overhead steel gantry rail Y (`base_y + frame_height - 1`).
    pub frame_top_y: i32,
    /// Lowest Y layer the drill will attempt before completing.
    pub min_dig_y: i32,
}

impl QuarryBounds {
    pub fn width(&self) -> u32 {
        (self.max_x - self.min_x + 1) as u32
    }

    pub fn depth(&self) -> u32 {
        (self.max_z - self.min_z + 1) as u32
    }

    pub fn frame_height(&self) -> u32 {
        (self.frame_top_y - self.base_y + 1) as u32
    }

    /// Quick single-block default prefab: `3x3` chunks (`48x48` X/Z) × `1` chunk (`16`) tall
    /// overhead Steel Gantry extending behind the Quarry Controller.
    pub fn default_prefab(controller_pos: BlockPos, facing: Direction, config: &IrConfig) -> Self {
        let size = (config.quarry_default_chunks_xz * 16)
            .clamp(3, config.quarry_max_size) as i32;
        let height = config.quarry_default_height.max(4) as i32;
        let (dx, _, dz) = facing.delta();

        // Anchor the 48x48 box directly in front of the controller's facing direction.
        let (min_x, max_x, min_z, max_z) = if dx > 0 {
            (
                controller_pos.x + 1,
                controller_pos.x + size,
                controller_pos.z - size / 2,
                controller_pos.z - size / 2 + size - 1,
            )
        } else if dx < 0 {
            (
                controller_pos.x - size,
                controller_pos.x - 1,
                controller_pos.z - size / 2,
                controller_pos.z - size / 2 + size - 1,
            )
        } else if dz > 0 {
            (
                controller_pos.x - size / 2,
                controller_pos.x - size / 2 + size - 1,
                controller_pos.z + 1,
                controller_pos.z + size,
            )
        } else {
            (
                controller_pos.x - size / 2,
                controller_pos.x - size / 2 + size - 1,
                controller_pos.z - size,
                controller_pos.z - 1,
            )
        };

        Self {
            min_x,
            max_x,
            min_z,
            max_z,
            base_y: controller_pos.y,
            frame_top_y: controller_pos.y + height - 1,
            min_dig_y: -64,
        }
    }

    /// Validates 4 placed Landmarks forming a custom axis-aligned rectangle up to `max_size`.
    pub fn from_landmarks(
        landmarks: &[BlockPos; 4],
        max_size: u32,
        frame_height: u32,
        min_dig_y: i32,
    ) -> Result<Self, BoundsError> {
        let y0 = landmarks[0].y;
        if landmarks.iter().any(|p| p.y != y0) {
            return Err(BoundsError::MismatchedY);
        }

        let xs: BTreeSet<i32> = landmarks.iter().map(|p| p.x).collect();
        let zs: BTreeSet<i32> = landmarks.iter().map(|p| p.z).collect();
        if xs.len() != 2 || zs.len() != 2 {
            return Err(BoundsError::NotARectangle);
        }

        let min_x = *xs.first().unwrap();
        let max_x = *xs.last().unwrap();
        let min_z = *zs.first().unwrap();
        let max_z = *zs.last().unwrap();

        let expected = [
            BlockPos::new(min_x, y0, min_z),
            BlockPos::new(max_x, y0, min_z),
            BlockPos::new(min_x, y0, max_z),
            BlockPos::new(max_x, y0, max_z),
        ];
        if !expected.iter().all(|corner| landmarks.contains(corner)) {
            return Err(BoundsError::NotARectangle);
        }

        let width = (max_x - min_x + 1) as u32;
        let depth = (max_z - min_z + 1) as u32;
        if width < 3 || depth < 3 {
            return Err(BoundsError::TooSmall { width, depth });
        }
        if width > max_size || depth > max_size {
            return Err(BoundsError::ExceedsMaxSize {
                width,
                depth,
                max_size,
            });
        }

        let height = frame_height.max(4) as i32;
        Ok(Self {
            min_x,
            max_x,
            min_z,
            max_z,
            base_y: y0,
            frame_top_y: y0 + height - 1,
            min_dig_y,
        })
    }

    /// Lists all chunk coordinates `(chunk_x, chunk_z)` overlapped by this quarry for Horizon's
    /// `chunk-areas` safe chunkloading primitive.
    pub fn chunk_coords(&self) -> Vec<(i32, i32)> {
        let min_cx = self.min_x.div_euclid(16);
        let max_cx = self.max_x.div_euclid(16);
        let min_cz = self.min_z.div_euclid(16);
        let max_cz = self.max_z.div_euclid(16);
        let mut chunks = Vec::new();
        for cz in min_cz..=max_cz {
            for cx in min_cx..=max_cx {
                chunks.push((cx, cz));
            }
        }
        chunks
    }

    /// Generates all Steel Gantry Frame coordinates (4 corner columns + base & top perimeter rails).
    pub fn gantry_frame_positions(&self) -> Vec<BlockPos> {
        let mut set = BTreeSet::new();
        // 4 vertical corner posts.
        for &(cx, cz) in &[
            (self.min_x, self.min_z),
            (self.max_x, self.min_z),
            (self.min_x, self.max_z),
            (self.max_x, self.max_z),
        ] {
            for y in self.base_y..=self.frame_top_y {
                set.insert(BlockPos::new(cx, y, cz));
            }
        }
        // Top and bottom rectangular gantry perimeter beams.
        for y in [self.base_y, self.frame_top_y] {
            for x in self.min_x..=self.max_x {
                set.insert(BlockPos::new(x, y, self.min_z));
                set.insert(BlockPos::new(x, y, self.max_z));
            }
            for z in self.min_z..=self.max_z {
                set.insert(BlockPos::new(self.min_x, y, z));
                set.insert(BlockPos::new(self.max_x, y, z));
            }
        }
        set.into_iter().collect()
    }
}

/// Lifecycle phase of a [`GantryQuarry`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum QuarryPhase {
    BuildingFrame,
    Excavating,
    PausedUnloaded,
    PausedBufferFull,
    StoppedAtLava(BlockPos),
    Complete,
}

/// Result of one quarry simulation tick.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuarryTickResult {
    pub frame_placed: Option<BlockPos>,
    pub block_broken: Option<BlockPos>,
    pub harvested: Vec<ItemStack>,
}

/// BuildCraft-spirited physical **Mechanical Gantry Drill Quarry** with an overhead steel gantry,
/// traversing X/Z trolley, extendable drill pipe, and spinning Create-style drill head.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GantryQuarry {
    pub id: QuarryId,
    pub controller_pos: BlockPos,
    pub bounds: QuarryBounds,
    pub phase: QuarryPhase,
    pub frame_positions: Vec<BlockPos>,
    pub frame_cursor: usize,
    /// Current target position of the spinning drill head inside the interior pit.
    pub drill_head_pos: BlockPos,
    /// Serpentine X traversal direction (`+1` or `-1`).
    pub scan_dir_x: i32,
    pub drill_spin_rad: f32,
    pub work_progress: f32,
    pub output_buffer: Inventory,
    pub blocks_mined: u64,
    /// Nominal MV AC power demand (`18 kW`).
    pub nominal_power_w: f32,
}

impl GantryQuarry {
    pub fn new(id: QuarryId, controller_pos: BlockPos, bounds: QuarryBounds) -> Self {
        let frame_positions = bounds.gantry_frame_positions();
        // Interior excavation bounds sit 1 block inside the steel gantry posts.
        let start_x = bounds.min_x + 1;
        let start_z = bounds.min_z + 1;
        let start_y = bounds.base_y - 1;
        Self {
            id,
            controller_pos,
            bounds,
            phase: QuarryPhase::BuildingFrame,
            frame_positions,
            frame_cursor: 0,
            drill_head_pos: BlockPos::new(start_x, start_y, start_z),
            scan_dir_x: 1,
            drill_spin_rad: 0.0,
            work_progress: 0.0,
            output_buffer: Inventory::new(18, 64),
            blocks_mined: 0,
            nominal_power_w: 18_000.0,
        }
    }

    pub fn is_frame_complete(&self) -> bool {
        self.frame_cursor >= self.frame_positions.len()
    }

    /// Pushes buffered harvested stacks out the controller onto an attached conveyor belt.
    pub fn push_to_conveyor(&mut self, belt: &mut PoweredConveyorRun) -> usize {
        let mut pushed = 0;
        while let Some(peek) = self.output_buffer.slots().iter().flatten().next().cloned() {
            let batch = ItemStack::new(peek.item.clone(), peek.count.min(4));
            if belt.insert_at_input(batch.clone()) {
                self.output_buffer.extract_item(&batch.item, batch.count);
                pushed += batch.count as usize;
            } else {
                break;
            }
        }
        pushed
    }

    /// Advances the gantry quarry by one tick given `power_speed_ratio` (`0.0` = unpowered, `1.0` = nominal MV).
    pub fn tick(
        &mut self,
        power_speed_ratio: f32,
        world: &mut dyn MiningWorldView,
    ) -> QuarryTickResult {
        let mut result = QuarryTickResult::default();
        if power_speed_ratio <= 0.0 {
            return result;
        }
        if matches!(
            self.phase,
            QuarryPhase::Complete | QuarryPhase::StoppedAtLava(_)
        ) {
            return result;
        }

        // Recover automatically from transient pause states once condition clears.
        if self.phase == QuarryPhase::PausedBufferFull {
            if !self.output_buffer.is_full() {
                self.phase = QuarryPhase::Excavating;
            } else {
                return result;
            }
        }

        // Phase 1: Erect overhead steel gantry frame before digging starts.
        if self.phase == QuarryPhase::BuildingFrame {
            if let Some(&pos) = self.frame_positions.get(self.frame_cursor) {
                if world.place_gantry_frame(pos) {
                    self.frame_cursor += 1;
                    result.frame_placed = Some(pos);
                }
            }
            if self.frame_cursor >= self.frame_positions.len() {
                self.phase = QuarryPhase::Excavating;
            }
            return result;
        }

        // Phase 2: Layer-by-layer spinning drill excavation.
        self.drill_spin_rad = (self.drill_spin_rad + 0.45 * power_speed_ratio) % std::f32::consts::TAU;

        // Skip Air blocks quickly (up to 16 air blocks scanned per tick for fast pit descent).
        for _ in 0..16 {
            if self.drill_head_pos.y < self.bounds.min_dig_y {
                self.phase = QuarryPhase::Complete;
                return result;
            }

            let sample = world.sample_block(self.drill_head_pos);
            match sample {
                BlockSample::Air => {
                    self.advance_drill_cursor();
                }
                BlockSample::Unloaded => {
                    self.phase = QuarryPhase::PausedUnloaded;
                    return result;
                }
                BlockSample::Lava => {
                    self.phase = QuarryPhase::StoppedAtLava(self.drill_head_pos);
                    return result;
                }
                BlockSample::Bedrock => {
                    // Clean stop at bedrock layer.
                    self.phase = QuarryPhase::Complete;
                    return result;
                }
                BlockSample::Mineable { hardness, drops } => {
                    self.phase = QuarryPhase::Excavating;
                    // Check buffer room before breaking block so nothing is ever lost.
                    if !drops.iter().all(|s| self.output_buffer.can_insert(s)) {
                        self.phase = QuarryPhase::PausedBufferFull;
                        return result;
                    }
                    let needed = (hardness.max(0.5) * 4.0).max(1.0);
                    self.work_progress += power_speed_ratio * 2.0;
                    if self.work_progress >= needed {
                        self.work_progress = 0.0;
                        let broken_pos = self.drill_head_pos;
                        let actual_drops = world.break_block(broken_pos);
                        for stack in &actual_drops {
                            let leftover = self.output_buffer.insert(stack.clone());
                            debug_assert!(leftover.is_none());
                        }
                        self.blocks_mined += 1;
                        result.block_broken = Some(broken_pos);
                        result.harvested = actual_drops;
                        self.advance_drill_cursor();
                    }
                    return result;
                }
            }
        }

        result
    }

    fn advance_drill_cursor(&mut self) {
        let inner_min_x = self.bounds.min_x + 1;
        let inner_max_x = self.bounds.max_x - 1;
        let inner_min_z = self.bounds.min_z + 1;
        let inner_max_z = self.bounds.max_z - 1;

        let next_x = self.drill_head_pos.x + self.scan_dir_x;
        if next_x >= inner_min_x && next_x <= inner_max_x {
            self.drill_head_pos.x = next_x;
            return;
        }

        // Flip serpentine direction and step Z.
        self.scan_dir_x = -self.scan_dir_x;
        let next_z = self.drill_head_pos.z + 1;
        if next_z <= inner_max_z {
            self.drill_head_pos.z = next_z;
            return;
        }

        // Completed this Y layer -> descend to next layer down!
        self.drill_head_pos.x = inner_min_x;
        self.drill_head_pos.z = inner_min_z;
        self.scan_dir_x = 1;
        self.drill_head_pos.y -= 1;
    }
}
