use crate::reservoir::{OilReservoirMap, ReservoirSample};
use ir_core::{BlockPos, FluidStack, FluidTank, Inventory, ItemStack, MachineId, fluids, items};
use serde::{Deserialize, Serialize};

/// Surface **Pumpjack** extracting Crude Oil from the chunk's subsurface [`OilReservoirMap`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pumpjack {
    pub id: MachineId,
    pub pos: BlockPos,
    pub output_tank: FluidTank,
    pub nominal_power_w: f32,
    pub base_mb_per_tick: u32,
}

impl Pumpjack {
    pub fn new(id: MachineId, pos: BlockPos) -> Self {
        Self {
            id,
            pos,
            output_tank: FluidTank::new(16_000),
            nominal_power_w: 4_800.0,
            base_mb_per_tick: 25,
        }
    }

    pub fn tick(&mut self, power_speed: f32, map: &mut OilReservoirMap) -> u32 {
        if power_speed <= 0.0 {
            return 0;
        }
        let room = self.output_tank.capacity_mb().saturating_sub(self.output_tank.amount_mb());
        if room == 0 {
            return 0;
        }
        let cx = self.pos.x.div_euclid(16);
        let cz = self.pos.z.div_euclid(16);
        let req = ((self.base_mb_per_tick as f32 * power_speed).round() as u32).min(room);
        let extracted = map.extract(cx, cz, req);
        if extracted > 0 {
            self.output_tank
                .insert(&FluidStack::new(fluids::crude_oil(), extracted));
        }
        extracted
    }
}

/// **Coal Liquefaction Unit** converting bulk Coal + Steam + Power into Synthetic Crude Oil so
/// geography never soft-locks oil progression.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoalLiquefactionUnit {
    pub id: MachineId,
    pub pos: BlockPos,
    pub coal_inv: Inventory,
    pub steam_tank: FluidTank,
    pub oil_tank: FluidTank,
    pub progress_ticks: f32,
    pub nominal_power_w: f32,
}

impl CoalLiquefactionUnit {
    pub fn new(id: MachineId, pos: BlockPos) -> Self {
        Self {
            id,
            pos,
            coal_inv: Inventory::new(4, 64),
            steam_tank: FluidTank::new(16_000),
            oil_tank: FluidTank::new(16_000),
            progress_ticks: 0.0,
            nominal_power_w: 9_600.0,
        }
    }

    /// Converts `4 Coal + 500 mB Steam` -> `1,000 mB Crude Oil` per 40 ticks.
    pub fn tick(&mut self, power_speed: f32) -> bool {
        if power_speed <= 0.0 {
            return false;
        }
        let has_coal = self.coal_inv.count_of(&items::coal()) >= 4;
        let has_steam = self.steam_tank.fluid() == Some(&fluids::steam())
            && self.steam_tank.amount_mb() >= 500;
        let has_room = self.oil_tank.capacity_mb() - self.oil_tank.amount_mb() >= 1_000;
        if !has_coal || !has_steam || !has_room {
            return false;
        }

        self.progress_ticks += power_speed;
        if self.progress_ticks < 40.0 {
            return false;
        }
        self.progress_ticks = 0.0;
        self.coal_inv.extract_item(&items::coal(), 4);
        self.steam_tank.extract(Some(&fluids::steam()), 500);
        self.oil_tank
            .insert(&FluidStack::new(fluids::crude_oil(), 1_000));
        true
    }
}

/// Pressurized long-distance **Oil / Fluid Pipeline** moving crude oil or refined fluids from
/// remote pumpjack fields back to a central refinery.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OilPipeline {
    pub id: u32,
    pub length_blocks: u32,
    pub max_mb_per_tick: u32,
    pub buffer_tank: FluidTank,
}

impl OilPipeline {
    pub fn new(id: u32, length_blocks: u32) -> Self {
        Self {
            id,
            length_blocks: length_blocks.max(1),
            max_mb_per_tick: 500,
            buffer_tank: FluidTank::new(64_000),
        }
    }

    pub fn transfer(&mut self, source: &mut FluidTank, dest: &mut FluidTank, powered: bool) -> u32 {
        if !powered {
            return 0;
        }
        if let Some(inflow) = source.extract(None, self.max_mb_per_tick) {
            self.buffer_tank.insert(&inflow);
        }
        let Some(peek) = self.buffer_tank.contents().cloned() else {
            return 0;
        };
        let to_send = peek.amount_mb.min(self.max_mb_per_tick);
        let accepted = dest.insert(&FluidStack::new(peek.fluid.clone(), to_send));
        if accepted > 0 {
            self.buffer_tank.extract(Some(&peek.fluid), accepted);
        }
        accepted
    }
}

/// Clean **3-Stream Distillation Refinery** (`DESIGN.md` Section 5.3):
/// Crude Oil ->
/// 1. **Rubber & Plastic** (MV insulation, circuits, Low-Density Structures)
/// 2. **Refined Fuel** (Gas Turbines, Jetpacks, Rocket Fuel)
/// 3. **Sulfur / Sulfuric Acid** (`4x` Chemical Leaching, Batteries)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DistillationRefinery {
    pub id: MachineId,
    pub pos: BlockPos,
    pub crude_in: FluidTank,
    pub refined_fuel_out: FluidTank,
    pub sulfuric_acid_out: FluidTank,
    pub solids_out: Inventory, // Rubber, Plastic Sheet, Sulfur
    pub progress_ticks: f32,
    pub nominal_power_w: f32,
}

impl DistillationRefinery {
    pub fn new(id: MachineId, pos: BlockPos) -> Self {
        Self {
            id,
            pos,
            crude_in: FluidTank::new(32_000),
            refined_fuel_out: FluidTank::new(32_000),
            sulfuric_acid_out: FluidTank::new(32_000),
            solids_out: Inventory::new(8, 64),
            progress_ticks: 0.0,
            nominal_power_w: 16_000.0,
        }
    }

    /// Processes `1,000 mB Crude Oil` -> `2 Rubber + 2 Plastic + 500 mB Refined Fuel + 250 mB Sulfuric Acid + 1 Sulfur`.
    pub fn tick(&mut self, power_speed: f32) -> bool {
        if power_speed <= 0.0 {
            return false;
        }
        let has_crude = self.crude_in.fluid() == Some(&fluids::crude_oil())
            && self.crude_in.amount_mb() >= 1_000;
        let fuel_room =
            self.refined_fuel_out.capacity_mb() - self.refined_fuel_out.amount_mb() >= 500;
        let acid_room =
            self.sulfuric_acid_out.capacity_mb() - self.sulfuric_acid_out.amount_mb() >= 250;
        let solids_room = self
            .solids_out
            .can_insert(&ItemStack::new(items::rubber(), 2))
            && self
                .solids_out
                .can_insert(&ItemStack::new(items::plastic_sheet(), 2))
            && self
                .solids_out
                .can_insert(&ItemStack::new(items::sulfur(), 1));

        if !has_crude || !fuel_room || !acid_room || !solids_room {
            return false;
        }

        self.progress_ticks += power_speed;
        if self.progress_ticks < 40.0 {
            return false;
        }
        self.progress_ticks = 0.0;

        self.crude_in.extract(Some(&fluids::crude_oil()), 1_000);
        self.refined_fuel_out
            .insert(&FluidStack::new(fluids::refined_fuel(), 500));
        self.sulfuric_acid_out
            .insert(&FluidStack::new(fluids::sulfuric_acid(), 250));
        self.solids_out.insert(ItemStack::new(items::rubber(), 2));
        self.solids_out
            .insert(ItemStack::new(items::plastic_sheet(), 2));
        self.solids_out.insert(ItemStack::new(items::sulfur(), 1));
        true
    }
}

/// 3-Tier Prospecting progression (`DESIGN.md` Section 5.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ProspectingTier {
    /// Early Age 3: samples current chunk only.
    HandheldCoreSampler,
    /// Mid Age 3: MV-powered tower scanning a `1 km` (`~64` chunks) radius heatmap.
    RadarSurveyTower,
    /// Age 4 launch payload: unlocks global Earth resource heatmap.
    OrbitalSurveySatellite,
}

/// Runs a prospecting scan using the selected tier and returns rich chunk hits sorted by richness.
pub fn run_prospecting_scan(
    tier: ProspectingTier,
    origin: BlockPos,
    map: &OilReservoirMap,
) -> Vec<ReservoirSample> {
    let center_cx = origin.x.div_euclid(16);
    let center_cz = origin.z.div_euclid(16);

    match tier {
        ProspectingTier::HandheldCoreSampler => vec![map.sample_chunk(center_cx, center_cz)],
        ProspectingTier::RadarSurveyTower => {
            // 1 km radius = 64 chunks; sample every 4-chunk grid cell across [-64..=64].
            let mut hits = Vec::new();
            for dz in (-64..=64).step_by(4) {
                for dx in (-64..=64).step_by(4) {
                    if dx * dx + dz * dz <= 64 * 64 {
                        let s = map.sample_chunk(center_cx + dx, center_cz + dz);
                        if s.richness > 0.0 {
                            hits.push(s);
                        }
                    }
                }
            }
            hits.sort_by(|a, b| {
                b.richness
                    .partial_cmp(&a.richness)
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            hits
        }
        ProspectingTier::OrbitalSurveySatellite => {
            // Global Earth mega-basin survey!
            let mut hits: Vec<ReservoirSample> = crate::reservoir::EARTH_MEGA_BASINS
                .iter()
                .map(|b| map.sample_lat_lon(b.lat_deg, b.lon_deg))
                .collect();
            hits.sort_by(|a, b| {
                b.richness
                    .partial_cmp(&a.richness)
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            hits
        }
    }
}
