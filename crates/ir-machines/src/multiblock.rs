use crate::recipes::MachineKind;
use ir_core::{BlockPos, Direction, ItemId, ItemStack};
use serde::{Deserialize, Serialize};

/// Machine tier scale: compact `1x1` experimental benchtop vs. one-click prefab industrial
/// multiblocks (`3x3x3` or `5x5x5`) ticked by a single shared block entity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MachineScale {
    /// Tech-tier entry point for testing recipes and starter batches.
    Benchtop1x1,
    /// Mid-scale one-click prefab industrial multiblock (`3x3x3`).
    Prefab3x3x3,
    /// Full-scale factory hall prefab industrial multiblock (`5x5x5`).
    Prefab5x5x5,
}

impl MachineScale {
    pub const fn dimensions(self) -> (u32, u32, u32) {
        match self {
            Self::Benchtop1x1 => (1, 1, 1),
            Self::Prefab3x3x3 => (3, 3, 3),
            Self::Prefab5x5x5 => (5, 5, 5),
        }
    }

    pub const fn speed_multiplier(self) -> f32 {
        match self {
            Self::Benchtop1x1 => 1.0,
            Self::Prefab3x3x3 => 6.0,
            Self::Prefab5x5x5 => 20.0,
        }
    }

    pub const fn power_multiplier(self) -> f32 {
        match self {
            Self::Benchtop1x1 => 1.0,
            Self::Prefab3x3x3 => 5.0,
            Self::Prefab5x5x5 => 15.0,
        }
    }
}

/// Functional role of an external port on a prefab multiblock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PortRole {
    ItemInput,
    ItemOutput,
    FluidInput,
    FluidOutput,
    PowerTerminal,
    SignalPort,
}

/// Standardized port coordinate relative to the prefab multiblock's origin corner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MultiblockPort {
    pub local_x: i32,
    pub local_y: i32,
    pub local_z: i32,
    pub face: Direction,
    pub role: PortRole,
}

/// Blueprint & real bulk resource cost for a one-click prefab industrial multiblock.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrefabMultiblockSpec {
    pub machine: MachineKind,
    pub scale: MachineScale,
    pub material_cost: Vec<ItemStack>,
    pub ports: Vec<MultiblockPort>,
}

impl PrefabMultiblockSpec {
    /// Builds the standardized prefab specification (ghost footprint + material sink + ports).
    pub fn for_machine(machine: MachineKind, scale: MachineScale) -> Self {
        let (w, h, d) = scale.dimensions();
        let casing_blocks = match scale {
            MachineScale::Benchtop1x1 => 1,
            MachineScale::Prefab3x3x3 => 26,
            MachineScale::Prefab5x5x5 => 98,
        };
        let coil_blocks = match scale {
            MachineScale::Benchtop1x1 => 1,
            MachineScale::Prefab3x3x3 => 6,
            MachineScale::Prefab5x5x5 => 24,
        };

        let material_cost = vec![
            ItemStack::new(ItemId::ir("steel_casing"), casing_blocks),
            ItemStack::new(ItemId::ir("heavy_copper_coil"), coil_blocks),
            ItemStack::new(ItemId::ir("reinforced_concrete"), casing_blocks / 2 + 1),
        ];

        let mid_x = (w / 2) as i32;
        let mid_z = (d / 2) as i32;
        let top_y = (h - 1) as i32;

        let ports = vec![
            MultiblockPort {
                local_x: 0,
                local_y: 0,
                local_z: mid_z,
                face: Direction::West,
                role: PortRole::ItemInput,
            },
            MultiblockPort {
                local_x: (w - 1) as i32,
                local_y: 0,
                local_z: mid_z,
                face: Direction::East,
                role: PortRole::ItemOutput,
            },
            MultiblockPort {
                local_x: mid_x,
                local_y: 0,
                local_z: 0,
                face: Direction::North,
                role: PortRole::FluidInput,
            },
            MultiblockPort {
                local_x: mid_x,
                local_y: top_y,
                local_z: mid_z,
                face: Direction::Up,
                role: PortRole::PowerTerminal,
            },
            MultiblockPort {
                local_x: mid_x,
                local_y: 0,
                local_z: (d - 1) as i32,
                face: Direction::South,
                role: PortRole::SignalPort,
            },
        ];

        Self {
            machine,
            scale,
            material_cost,
            ports,
        }
    }

    /// Enumerates every world [`BlockPos`] occupied by the prefab footprint when placed at `origin`.
    pub fn footprint_positions(&self, origin: BlockPos) -> Vec<BlockPos> {
        let (w, h, d) = self.scale.dimensions();
        let mut out = Vec::with_capacity((w * h * d) as usize);
        for dy in 0..h as i32 {
            for dz in 0..d as i32 {
                for dx in 0..w as i32 {
                    out.push(BlockPos::new(origin.x + dx, origin.y + dy, origin.z + dz));
                }
            }
        }
        out
    }

    /// Validates whether all footprint blocks are clear using a caller-supplied occupancy predicate.
    pub fn can_deploy<F>(&self, origin: BlockPos, is_replaceable: F) -> bool
    where
        F: Fn(BlockPos) -> bool,
    {
        self.footprint_positions(origin)
            .into_iter()
            .all(is_replaceable)
    }
}
