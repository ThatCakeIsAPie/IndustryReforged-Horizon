use serde::{Deserialize, Serialize};
use std::fmt;

/// The canonical Horizon mod identifier for Industry Reforged.
pub const MOD_ID: &str = "industry_reforged";

/// Integer block coordinates in a Horizon world.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize)]
pub struct BlockPos {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

impl BlockPos {
    pub const ZERO: Self = Self { x: 0, y: 0, z: 0 };

    #[inline]
    pub const fn new(x: i32, y: i32, z: i32) -> Self {
        Self { x, y, z }
    }

    #[inline]
    pub const fn offset(self, dir: Direction, distance: i32) -> Self {
        let (dx, dy, dz) = dir.delta();
        Self {
            x: self.x + dx * distance,
            y: self.y + dy * distance,
            z: self.z + dz * distance,
        }
    }

    #[inline]
    pub const fn step(self, dir: Direction) -> Self {
        self.offset(dir, 1)
    }

    #[inline]
    pub const fn manhattan_distance(self, other: Self) -> u32 {
        self.x.abs_diff(other.x) + self.y.abs_diff(other.y) + self.z.abs_diff(other.z)
    }

    #[inline]
    pub fn neighbors_6(self) -> [(Direction, Self); 6] {
        [
            (Direction::North, self.step(Direction::North)),
            (Direction::South, self.step(Direction::South)),
            (Direction::East, self.step(Direction::East)),
            (Direction::West, self.step(Direction::West)),
            (Direction::Up, self.step(Direction::Up)),
            (Direction::Down, self.step(Direction::Down)),
        ]
    }
}

impl fmt::Display for BlockPos {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "({}, {}, {})", self.x, self.y, self.z)
    }
}

/// Six cardinal block directions matching Minecraft/Horizon axes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Direction {
    North,
    South,
    East,
    West,
    Up,
    Down,
}

impl Direction {
    pub const ALL: [Self; 6] = [
        Self::North,
        Self::South,
        Self::East,
        Self::West,
        Self::Up,
        Self::Down,
    ];

    pub const HORIZONTAL: [Self; 4] = [Self::North, Self::East, Self::South, Self::West];

    #[inline]
    pub const fn delta(self) -> (i32, i32, i32) {
        match self {
            Self::North => (0, 0, -1),
            Self::South => (0, 0, 1),
            Self::East => (1, 0, 0),
            Self::West => (-1, 0, 0),
            Self::Up => (0, 1, 0),
            Self::Down => (0, -1, 0),
        }
    }

    #[inline]
    pub const fn opposite(self) -> Self {
        match self {
            Self::North => Self::South,
            Self::South => Self::North,
            Self::East => Self::West,
            Self::West => Self::East,
            Self::Up => Self::Down,
            Self::Down => Self::Up,
        }
    }

    #[inline]
    pub const fn rotate_y_cw(self) -> Self {
        match self {
            Self::North => Self::East,
            Self::East => Self::South,
            Self::South => Self::West,
            Self::West => Self::North,
            Self::Up => Self::Up,
            Self::Down => Self::Down,
        }
    }

    #[inline]
    pub const fn is_horizontal(self) -> bool {
        matches!(self, Self::North | Self::South | Self::East | Self::West)
    }
}

/// Identifier of an electrical graph node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize)]
pub struct NodeId(pub u32);

/// Identifier of a graph-collapsed electrical wire edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize)]
pub struct EdgeId(pub u32);

/// Identifier of a connected electrical island.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize)]
pub struct IslandId(pub u32);

/// Stable identifier of an industrial machine instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize)]
pub struct MachineId(pub u64);

/// Identifier of a powered conveyor run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize)]
pub struct ConveyorId(pub u32);

/// Identifier of a mining rig or quarry instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize)]
pub struct QuarryId(pub u32);

/// Multi-channel PLC signal wire channel (16 colors: 0..=15).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize)]
pub struct SignalChannel(pub u8);

impl SignalChannel {
    pub const DEFAULT: Self = Self(0);

    #[inline]
    pub const fn new(channel: u8) -> Self {
        Self(channel & 0x0F)
    }
}

/// Namespaced item identifier (e.g. `"minecraft:raw_iron"`, `"industry_reforged:steel_ingot"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ItemId(pub String);

impl ItemId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn ir(path: &str) -> Self {
        Self(format!("{MOD_ID}:{path}"))
    }

    pub fn mc(path: &str) -> Self {
        Self(format!("minecraft:{path}"))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ItemId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<&str> for ItemId {
    fn from(value: &str) -> Self {
        Self(value.to_string())
    }
}

/// Namespaced fluid identifier (e.g. `"minecraft:water"`, `"industry_reforged:steam"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct FluidId(pub String);

impl FluidId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn ir(path: &str) -> Self {
        Self(format!("{MOD_ID}:{path}"))
    }

    pub fn mc(path: &str) -> Self {
        Self(format!("minecraft:{path}"))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for FluidId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<&str> for FluidId {
    fn from(value: &str) -> Self {
        Self(value.to_string())
    }
}

/// Namespaced block identifier.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct BlockId(pub String);

impl BlockId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn ir(path: &str) -> Self {
        Self(format!("{MOD_ID}:{path}"))
    }

    pub fn mc(path: &str) -> Self {
        Self(format!("minecraft:{path}"))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for BlockId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<&str> for BlockId {
    fn from(value: &str) -> Self {
        Self(value.to_string())
    }
}

/// Canonical V1 item identifiers referenced across simulation crates and Horizon data packs.
pub mod items {
    use super::ItemId;

    // Vanilla inputs (zero-new-ore compatibility)
    pub fn raw_iron() -> ItemId { ItemId::mc("raw_iron") }
    pub fn raw_copper() -> ItemId { ItemId::mc("raw_copper") }
    pub fn raw_gold() -> ItemId { ItemId::mc("raw_gold") }
    pub fn iron_ingot() -> ItemId { ItemId::mc("iron_ingot") }
    pub fn copper_ingot() -> ItemId { ItemId::mc("copper_ingot") }
    pub fn gold_ingot() -> ItemId { ItemId::mc("gold_ingot") }
    pub fn coal() -> ItemId { ItemId::mc("coal") }
    pub fn charcoal() -> ItemId { ItemId::mc("charcoal") }
    pub fn clay_ball() -> ItemId { ItemId::mc("clay_ball") }
    pub fn clay() -> ItemId { ItemId::mc("clay") }
    pub fn terracotta() -> ItemId { ItemId::mc("terracotta") }
    pub fn red_sand() -> ItemId { ItemId::mc("red_sand") }
    pub fn cobblestone() -> ItemId { ItemId::mc("cobblestone") }
    pub fn iron_pickaxe() -> ItemId { ItemId::mc("iron_pickaxe") }
    pub fn iron_chestplate() -> ItemId { ItemId::mc("iron_chestplate") }

    // Industry Reforged V1 metallurgy & intermediates
    pub fn crushed_iron() -> ItemId { ItemId::ir("crushed_iron") }
    pub fn crushed_copper() -> ItemId { ItemId::ir("crushed_copper") }
    pub fn crushed_gold() -> ItemId { ItemId::ir("crushed_gold") }
    pub fn purified_iron_dust() -> ItemId { ItemId::ir("purified_iron_dust") }
    pub fn purified_copper_dust() -> ItemId { ItemId::ir("purified_copper_dust") }
    pub fn purified_gold_dust() -> ItemId { ItemId::ir("purified_gold_dust") }
    pub fn raw_clay_dust() -> ItemId { ItemId::ir("raw_clay_dust") }
    pub fn alumina_powder() -> ItemId { ItemId::ir("alumina_powder") }
    pub fn coal_coke() -> ItemId { ItemId::ir("coal_coke") }
    pub fn carbon_anode() -> ItemId { ItemId::ir("carbon_anode") }
    pub fn steel_ingot() -> ItemId { ItemId::ir("steel_ingot") }
    pub fn aluminum_ingot() -> ItemId { ItemId::ir("aluminum_ingot") }
    pub fn acsr_cable() -> ItemId { ItemId::ir("acsr_cable") }
    pub fn iron_scrap() -> ItemId { ItemId::ir("iron_scrap") }

    // V1 tools & maintenance consumables
    pub fn engineers_wrench() -> ItemId { ItemId::ir("engineers_wrench") }
    pub fn multimeter() -> ItemId { ItemId::ir("multimeter") }
    pub fn engineers_goggles() -> ItemId { ItemId::ir("engineers_goggles") }
    pub fn lubricant() -> ItemId { ItemId::ir("lubricant") }
    pub fn carbon_brushes() -> ItemId { ItemId::ir("carbon_brushes") }
    pub fn steel_bearing() -> ItemId { ItemId::ir("steel_bearing") }

    // V2: Oil 3-stream products, 4x leaching, assemblers, defense, tools
    pub fn rubber() -> ItemId { ItemId::ir("rubber") }
    pub fn plastic_sheet() -> ItemId { ItemId::ir("plastic_sheet") }
    pub fn sulfur() -> ItemId { ItemId::ir("sulfur") }
    pub fn crystal_iron_clump() -> ItemId { ItemId::ir("crystal_iron_clump") }
    pub fn crystal_copper_clump() -> ItemId { ItemId::ir("crystal_copper_clump") }
    pub fn crystal_gold_clump() -> ItemId { ItemId::ir("crystal_gold_clump") }
    pub fn electronic_circuit() -> ItemId { ItemId::ir("electronic_circuit") }
    pub fn speed_module() -> ItemId { ItemId::ir("speed_module") }
    pub fn efficiency_module() -> ItemId { ItemId::ir("efficiency_module") }
    pub fn overclock_module() -> ItemId { ItemId::ir("overclock_module") }
    pub fn uranium_fuel_rod() -> ItemId { ItemId::ir("uranium_fuel_rod") }
    pub fn turret_ammo() -> ItemId { ItemId::ir("turret_ammo") }
    pub fn core_sampler() -> ItemId { ItemId::ir("core_sampler") }
    pub fn electric_drill() -> ItemId { ItemId::ir("electric_drill") }
    pub fn electric_chainsaw() -> ItemId { ItemId::ir("electric_chainsaw") }
    pub fn electric_jetpack() -> ItemId { ItemId::ir("electric_jetpack") }
    pub fn rubber_suit() -> ItemId { ItemId::ir("rubber_suit") }

    // V3: Space Age, Rockets, Orbital Asteroids, Superconductors, Fusion, Power Armor
    pub fn low_density_structure() -> ItemId { ItemId::ir("low_density_structure") }
    pub fn rocket_control_unit() -> ItemId { ItemId::ir("rocket_control_unit") }
    pub fn orbital_survey_satellite() -> ItemId { ItemId::ir("orbital_survey_satellite") }
    pub fn iridium_ore() -> ItemId { ItemId::ir("iridium_ore") }
    pub fn iridium_ingot() -> ItemId { ItemId::ir("iridium_ingot") }
    pub fn titanium_ore() -> ItemId { ItemId::ir("titanium_ore") }
    pub fn titanium_ingot() -> ItemId { ItemId::ir("titanium_ingot") }
    pub fn helium3_canister() -> ItemId { ItemId::ir("helium3_canister") }
    pub fn superconductor_cable() -> ItemId { ItemId::ir("superconductor_cable") }
    pub fn iridium_power_armor() -> ItemId { ItemId::ir("iridium_power_armor") }
    pub fn personal_roboport() -> ItemId { ItemId::ir("personal_roboport") }
}

/// Canonical V1, V2, and V3 fluid identifiers.
pub mod fluids {
    use super::FluidId;

    pub fn water() -> FluidId { FluidId::mc("water") }
    pub fn steam() -> FluidId { FluidId::ir("steam") }
    pub fn crude_oil() -> FluidId { FluidId::ir("crude_oil") }
    pub fn refined_fuel() -> FluidId { FluidId::ir("refined_fuel") }
    pub fn sulfuric_acid() -> FluidId { FluidId::ir("sulfuric_acid") }
    pub fn rocket_fuel() -> FluidId { FluidId::ir("rocket_fuel") }
}
