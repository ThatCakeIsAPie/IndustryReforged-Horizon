//! Age 3 power generation & module upgrades:
//! - [`AssemblerModule`] (`Speed`, `Efficiency`, `Overclock`)
//! - [`GasTurbineGenerator`] (Refined Fuel -> high-output MV/HV AC generation)
//! - [`NuclearFissionReactor`] (Uranium fuel rods + Water cooling -> massive Steam heat source)

use ir_core::{BlockPos, FluidStack, FluidTank, Inventory, MachineId, fluids, items};
use serde::{Deserialize, Serialize};

/// Plug-in upgrade module for an Automated Assembler or industrial machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AssemblerModule {
    /// `+50%` crafting speed, `+35%` power draw.
    Speed,
    /// `-25%` power draw, unchanged speed.
    Efficiency,
    /// `+120%` crafting speed, `+150%` power draw, `+50%` wear.
    Overclock,
}

/// Computes combined `(speed_multiplier, power_multiplier, wear_multiplier)` for installed modules.
pub fn evaluate_modules(modules: &[AssemblerModule]) -> (f32, f32, f32) {
    let mut speed = 1.0_f32;
    let mut power = 1.0_f32;
    let mut wear = 1.0_f32;
    for &m in modules {
        match m {
            AssemblerModule::Speed => {
                speed += 0.50;
                power += 0.35;
            }
            AssemblerModule::Efficiency => {
                power = (power - 0.25).max(0.25);
            }
            AssemblerModule::Overclock => {
                speed += 1.20;
                power += 1.50;
                wear += 0.50;
            }
        }
    }
    (speed, power, wear)
}

/// High-output Age 3 **Gas Turbine Generator** burning Refined Fuel into `240 kW` MV/HV AC.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GasTurbineGenerator {
    pub id: MachineId,
    pub pos: BlockPos,
    pub fuel_tank: FluidTank,
    pub enabled: bool,
    pub output_power_w: f32,
}

impl GasTurbineGenerator {
    pub const RATED_OUTPUT_W: f32 = 240_000.0;
    pub const FUEL_MB_PER_TICK: u32 = 8;

    pub fn new(id: MachineId, pos: BlockPos) -> Self {
        Self {
            id,
            pos,
            fuel_tank: FluidTank::new(16_000),
            enabled: true,
            output_power_w: 0.0,
        }
    }

    pub fn tick(&mut self) -> f32 {
        if !self.enabled {
            self.output_power_w = 0.0;
            return 0.0;
        }
        if self
            .fuel_tank
            .extract(Some(&fluids::refined_fuel()), Self::FUEL_MB_PER_TICK)
            .is_some()
        {
            self.output_power_w = Self::RATED_OUTPUT_W;
        } else {
            self.output_power_w = 0.0;
        }
        self.output_power_w
    }
}

/// Age 3 **Nuclear Fission Reactor** (Steam heat source with control-rod thermal throttling &
/// safe SCRAM trip—never silently craters your base without warning!).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NuclearFissionReactor {
    pub id: MachineId,
    pub pos: BlockPos,
    pub fuel_inv: Inventory,
    pub coolant_tank: FluidTank,
    pub steam_tank: FluidTank,
    /// Control rod insertion `0.0` (full power) .. `1.0` (shut down).
    pub control_rod_insertion: f32,
    pub core_temp_c: f32,
    pub scram_tripped: bool,
    pub fuel_ticks_remaining: u32,
    pub steam_output_mb_per_tick: u32,
    /// Equivalent electrical turbine output (Watts) when driving HV steam turbines (`2.4 MW` rated).
    pub thermal_power_w: f32,
}

impl NuclearFissionReactor {
    pub const SCRAM_TEMP_C: f32 = 850.0;
    pub const RATED_THERMAL_W: f32 = 2_400_000.0;

    pub fn new(id: MachineId, pos: BlockPos) -> Self {
        Self {
            id,
            pos,
            fuel_inv: Inventory::new(4, 16),
            coolant_tank: FluidTank::new(32_000),
            steam_tank: FluidTank::new(32_000),
            control_rod_insertion: 0.0,
            core_temp_c: 25.0,
            scram_tripped: false,
            fuel_ticks_remaining: 0,
            steam_output_mb_per_tick: 0,
            thermal_power_w: 0.0,
        }
    }

    pub fn reset_scram(&mut self) {
        if self.core_temp_c < 200.0 {
            self.scram_tripped = false;
        }
    }

    pub fn tick(&mut self) -> f32 {
        if self.scram_tripped {
            self.core_temp_c = (self.core_temp_c - 8.0).max(25.0);
            self.steam_output_mb_per_tick = 0;
            self.thermal_power_w = 0.0;
            return 0.0;
        }

        let reactivity = (1.0 - self.control_rod_insertion.clamp(0.0, 1.0)).max(0.0);
        if reactivity <= 0.01 {
            self.core_temp_c = (self.core_temp_c - 6.0).max(25.0);
            self.steam_output_mb_per_tick = 0;
            self.thermal_power_w = 0.0;
            return 0.0;
        }

        if self.fuel_ticks_remaining == 0
            && self.fuel_inv.extract_item(&items::uranium_fuel_rod(), 1) == 1
        {
            self.fuel_ticks_remaining = 4_800;
        }

        if self.fuel_ticks_remaining == 0 {
            self.core_temp_c = (self.core_temp_c - 5.0).max(25.0);
            self.steam_output_mb_per_tick = 0;
            self.thermal_power_w = 0.0;
            return 0.0;
        }

        self.fuel_ticks_remaining -= 1;
        self.core_temp_c += 18.0 * reactivity;

        // Water coolant boils into high-pressure Steam, removing core heat!
        let coolant_needed = (120.0 * reactivity).round().max(10.0) as u32;
        if let Some(water) = self.coolant_tank.extract(Some(&fluids::water()), coolant_needed) {
            let cooling_ratio = water.amount_mb as f32 / coolant_needed as f32;
            self.core_temp_c = (self.core_temp_c - 17.5 * reactivity * cooling_ratio).max(120.0);
            let steam_out = water.amount_mb * 4;
            self.steam_tank
                .insert(&FluidStack::new(fluids::steam(), steam_out));
            self.steam_output_mb_per_tick = steam_out;
            self.thermal_power_w = Self::RATED_THERMAL_W * reactivity * cooling_ratio;
        } else {
            // Loss of coolant -> core temperature climbs until automatic SCRAM trips safely!
            self.steam_output_mb_per_tick = 0;
            self.thermal_power_w = 0.0;
        }

        if self.core_temp_c >= Self::SCRAM_TEMP_C {
            self.scram_tripped = true;
            self.control_rod_insertion = 1.0;
            self.thermal_power_w = 0.0;
        }

        self.thermal_power_w
    }
}
