use ir_core::{BlockPos, Inventory, ItemStack, items};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Sector coordinates (`8x8` chunks = `128x128` blocks) tracked by the Industrial Heat Map.
pub type SectorCoord = (i32, i32);

/// Configurable **Industrial Heat Map** (`DESIGN.md` Section 6.2):
/// Running MW factories, boilers, blast furnaces, and quarries raises the local sector's
/// industrial signature, attracting Pillager Raids from active outposts until cleared!
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct IndustrialHeatMap {
    pub sector_heat: HashMap<SectorCoord, f32>,
    pub intensity_multiplier: f32,
}

impl IndustrialHeatMap {
    pub fn new(intensity_multiplier: f32) -> Self {
        Self {
            sector_heat: HashMap::new(),
            intensity_multiplier: intensity_multiplier.max(0.0),
        }
    }

    pub fn sector_of(pos: BlockPos) -> SectorCoord {
        (pos.x.div_euclid(128), pos.z.div_euclid(128))
    }

    /// Emits industrial activity signature from an active factory, boiler, or quarry.
    pub fn emit_activity(&mut self, pos: BlockPos, megawatts_equivalent: f32) {
        let sector = Self::sector_of(pos);
        let entry = self.sector_heat.entry(sector).or_insert(0.0);
        *entry = (*entry + megawatts_equivalent.max(0.0) * 10.0 * self.intensity_multiplier)
            .min(10_000.0);
    }

    /// Natural heat dissipation over time.
    pub fn decay_tick(&mut self) {
        self.sector_heat.retain(|_, v| {
            *v = (*v - 0.5).max(0.0);
            *v > 0.01
        });
    }

    pub fn heat_at(&self, pos: BlockPos) -> f32 {
        self.sector_heat
            .get(&Self::sector_of(pos))
            .copied()
            .unwrap_or(0.0)
    }
}

/// Discoverable & clearable **Pillager Industrial Outpost** (located via Radar Survey Tower).
/// Clearing it permanently removes raid pressure in that sector and awards salvageable machines!
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PillagerOutpost {
    pub id: u32,
    pub pos: BlockPos,
    pub cleared: bool,
    pub raid_threshold_heat: f32,
    pub salvage_loot: Vec<ItemStack>,
}

impl PillagerOutpost {
    pub fn new(id: u32, pos: BlockPos) -> Self {
        Self {
            id,
            pos,
            cleared: false,
            raid_threshold_heat: 100.0,
            salvage_loot: vec![
                ItemStack::new(items::steel_ingot(), 24),
                ItemStack::new(items::electronic_circuit(), 4),
                ItemStack::new(items::iron_scrap(), 32),
            ],
        }
    }

    /// Returns `true` if `heat_map` triggers a raid wave from this active outpost.
    pub fn should_launch_raid(&self, raids_enabled: bool, heat_map: &IndustrialHeatMap) -> bool {
        if !raids_enabled || self.cleared {
            return false;
        }
        heat_map.heat_at(self.pos) >= self.raid_threshold_heat
    }

    /// Clears the outpost permanently and returns its salvageable industrial loot.
    pub fn clear(&mut self) -> Vec<ItemStack> {
        if self.cleared {
            return Vec::new();
        }
        self.cleared = true;
        std::mem::take(&mut self.salvage_loot)
    }
}

/// Restorable **Abandoned Mine, Ruined Quarry, or Old Refinery** discovered during exploration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RuinKind {
    AbandonedMine,
    DerelictQuarry,
    OldRefinery,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AbandonedSite {
    pub id: u32,
    pub pos: BlockPos,
    pub kind: RuinKind,
    pub restored: bool,
    pub required_repair_steel: u32,
    pub bonus_deposit_multiplier: f32,
}

impl AbandonedSite {
    pub fn new(id: u32, pos: BlockPos, kind: RuinKind) -> Self {
        Self {
            id,
            pos,
            kind,
            restored: false,
            required_repair_steel: 32,
            bonus_deposit_multiplier: 2.5,
        }
    }

    /// Repairs and reactivates the derelict site using Steel Ingots from `player_inv`.
    pub fn attempt_restore(&mut self, player_inv: &mut Inventory) -> bool {
        if self.restored {
            return true;
        }
        if player_inv.count_of(&items::steel_ingot()) < self.required_repair_steel {
            return false;
        }
        player_inv.extract_item(&items::steel_ingot(), self.required_repair_steel);
        self.restored = true;
        true
    }
}

/// Perimeter **Electrified Fence** wired into the LV/MV grid (breaker-protected).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ElectrifiedFence {
    pub pos: BlockPos,
    pub voltage_v: f32,
    pub energized: bool,
}

impl ElectrifiedFence {
    pub fn contact_damage_hearts(&self) -> f32 {
        if !self.energized || self.voltage_v < 120.0 {
            0.0
        } else if self.voltage_v >= 1_000.0 {
            6.0
        } else {
            2.5
        }
    }
}

/// Automated factory **Defense Turret** powered by the grid and fed ammo via conveyors/pipes.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutomatedTurret {
    pub pos: BlockPos,
    pub ammo_inv: Inventory,
    pub range_blocks: f32,
    pub damage_per_shot: f32,
    pub cooldown_ticks: u32,
    pub nominal_power_w: f32,
}

impl AutomatedTurret {
    pub fn new(pos: BlockPos) -> Self {
        Self {
            pos,
            ammo_inv: Inventory::new(2, 64),
            range_blocks: 24.0,
            damage_per_shot: 8.0,
            cooldown_ticks: 0,
            nominal_power_w: 1_200.0,
        }
    }

    /// Attempts to fire at a raider at `target_pos`. Returns damage dealt (`0.0` if out of range,
    /// unpowered, cooling down, or out of ammo).
    pub fn tick_fire(&mut self, powered: bool, target_pos: BlockPos) -> f32 {
        if self.cooldown_ticks > 0 {
            self.cooldown_ticks -= 1;
            return 0.0;
        }
        if !powered {
            return 0.0;
        }
        let dist = self.pos.manhattan_distance(target_pos) as f32;
        if dist > self.range_blocks {
            return 0.0;
        }
        if self.ammo_inv.extract_item(&items::turret_ammo(), 1) == 1 {
            self.cooldown_ticks = 6;
            self.damage_per_shot
        } else {
            0.0
        }
    }
}
