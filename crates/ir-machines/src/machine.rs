use crate::multiblock::MachineScale;
use crate::recipes::{MachineKind, MachineRecipe, v1_recipes};
use ir_core::{
    BlockPos, FluidStack, FluidTank, Inventory, IrConfig, MachineId, MaintenanceQueue,
    MaintenanceStatus, MaintenanceTicket, WearState, fluids, items,
};
use ir_grid::CurrentMode;
use serde::{Deserialize, Serialize};

/// Electrical supply context provided to a machine on each tick from `ir-grid`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PowerSupply {
    pub mode: CurrentMode,
    /// Effective speed ratio (`0.0..=1.5`) computed by `ir-grid` (e.g., `1.0` nominal, `0.85` sagged).
    pub speed_ratio: f32,
}

impl PowerSupply {
    pub const UNPOWERED: Self = Self {
        mode: CurrentMode::Unpowered,
        speed_ratio: 0.0,
    };

    pub const fn ac_nominal() -> Self {
        Self {
            mode: CurrentMode::ac_nominal(),
            speed_ratio: 1.0,
        }
    }

    pub const fn dc_nominal() -> Self {
        Self {
            mode: CurrentMode::Dc,
            speed_ratio: 1.0,
        }
    }
}

/// Operational status snapshot of a processing machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MachineRunState {
    Idle,
    Running,
    /// Wrong current mode (e.g., raw AC fed into a DC Hall-Heroult Electrolysis Cell).
    WrongCurrentMode,
    /// Waiting for output inventory room.
    OutputFull,
    /// Paused at `100%` wear when `config.maintenance_enabled == true`.
    NeedsMaintenance,
}

/// Unified state machine for all V1 processing machines (Benchtop `1x1` or Prefab Multiblock).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProcessingMachine {
    pub id: MachineId,
    pub pos: BlockPos,
    pub kind: MachineKind,
    pub scale: MachineScale,
    pub input_inv: Inventory,
    pub output_inv: Inventory,
    pub fluid_tank: FluidTank,
    pub wear: WearState,
    pub active_recipe_id: Option<String>,
    pub progress_ticks: f32,
    pub run_state: MachineRunState,
    pub completed_cycles: u64,
    pub waste_heat_c: f32,
}

impl ProcessingMachine {
    pub fn new(id: MachineId, pos: BlockPos, kind: MachineKind, scale: MachineScale) -> Self {
        let slots = match scale {
            MachineScale::Benchtop1x1 => 4,
            MachineScale::Prefab3x3x3 => 8,
            MachineScale::Prefab5x5x5 => 16,
        };
        let tank_mb = match scale {
            MachineScale::Benchtop1x1 => 4_000,
            MachineScale::Prefab3x3x3 => 16_000,
            MachineScale::Prefab5x5x5 => 64_000,
        };
        Self {
            id,
            pos,
            kind,
            scale,
            input_inv: Inventory::new(slots, 64),
            output_inv: Inventory::new(slots, 64),
            fluid_tank: FluidTank::new(tank_mb),
            wear: WearState::new(),
            active_recipe_id: None,
            progress_ticks: 0.0,
            run_state: MachineRunState::Idle,
            completed_cycles: 0,
            waste_heat_c: 20.0,
        }
    }

    pub fn requested_power_w(&self) -> f32 {
        if matches!(self.run_state, MachineRunState::NeedsMaintenance) {
            return 0.0;
        }
        self.kind.base_power_w() * self.scale.power_multiplier()
    }

    /// Services the machine (player Wrench, MineColonies NPC, or Roboport drone) and clears any
    /// open ticket in `queue`.
    pub fn service(&mut self, queue: &mut MaintenanceQueue) {
        self.wear.service();
        queue.resolve(self.id);
        if self.run_state == MachineRunState::NeedsMaintenance {
            self.run_state = MachineRunState::Idle;
        }
    }

    /// Ticks the machine using the default V1 recipe table.
    pub fn tick(
        &mut self,
        tick: u64,
        power: PowerSupply,
        config: &IrConfig,
        maintenance_queue: &mut MaintenanceQueue,
    ) -> bool {
        let recipes = v1_recipes();
        self.tick_with_recipes(tick, power, config, maintenance_queue, &recipes)
    }

    /// Ticks the machine against an explicit recipe list. Returns `true` if a recipe completed.
    pub fn tick_with_recipes(
        &mut self,
        tick: u64,
        power: PowerSupply,
        config: &IrConfig,
        maintenance_queue: &mut MaintenanceQueue,
        recipes: &[MachineRecipe],
    ) -> bool {
        // 1. Check maintenance status (graceful degradation only when `maintenance_enabled`).
        let wear_status = self.wear.status(config.maintenance_enabled);
        if wear_status == MaintenanceStatus::NeedsMaintenance {
            self.run_state = MachineRunState::NeedsMaintenance;
            maintenance_queue.enqueue_or_update(MaintenanceTicket {
                machine_id: self.id,
                pos: self.pos,
                machine_kind: self.kind.as_str().to_string(),
                required_part: self.kind.maintenance_part(),
                urgent: true,
                created_tick: tick,
            });
            return false;
        }
        if wear_status == MaintenanceStatus::Degraded {
            maintenance_queue.enqueue_or_update(MaintenanceTicket {
                machine_id: self.id,
                pos: self.pos,
                machine_kind: self.kind.as_str().to_string(),
                required_part: self.kind.maintenance_part(),
                urgent: false,
                created_tick: tick,
            });
        }

        // 2. Find matching recipe for current inputs.
        let Some(recipe) = self.find_matching_recipe(recipes) else {
            self.active_recipe_id = None;
            self.progress_ticks = 0.0;
            self.run_state = MachineRunState::Idle;
            self.waste_heat_c = (self.waste_heat_c - 2.0).max(20.0);
            return false;
        };

        // 3. Check output space before committing work.
        if !recipe
            .item_outputs
            .iter()
            .all(|out| self.output_inv.can_insert(out))
        {
            self.run_state = MachineRunState::OutputFull;
            return false;
        }

        // 4. Validate electrical supply & AC/DC compatibility.
        let effective_speed = if self.kind.is_electric() {
            if matches!(power.mode, CurrentMode::Unpowered) || power.speed_ratio <= 0.0 {
                self.run_state = MachineRunState::Idle;
                return false;
            }
            if self.kind.requires_dc() && !power.mode.is_dc() {
                // Hall-Heroult DC Electrolysis fed raw AC cannot complete cathodic reduction:
                // it hums, stutters, and runs hot until a Rectifier supplies DC!
                self.run_state = MachineRunState::WrongCurrentMode;
                self.waste_heat_c = (self.waste_heat_c + 6.0).min(260.0);
                return false;
            }
            self.waste_heat_c = (self.waste_heat_c - 2.0).max(20.0);
            power.speed_ratio
        } else {
            1.0
        };

        // 5. Advance recipe progress.
        self.active_recipe_id = Some(recipe.id.clone());
        self.run_state = MachineRunState::Running;
        let wear_mult = self.wear.speed_multiplier(config.maintenance_enabled);
        let step = effective_speed * self.scale.speed_multiplier() * wear_mult;
        self.progress_ticks += step;

        if self.progress_ticks < recipe.duration_ticks as f32 {
            return false;
        }

        // 6. Consume inputs, produce outputs, and record wear ONLY on completion.
        for req in &recipe.item_inputs {
            let taken = self.input_inv.extract_item(&req.item, req.count);
            debug_assert_eq!(taken, req.count);
        }
        if let Some(fluid_req) = &recipe.fluid_input {
            let taken = self
                .fluid_tank
                .extract(Some(&fluid_req.fluid), fluid_req.amount_mb);
            debug_assert!(taken.is_some());
        }
        for out in &recipe.item_outputs {
            let leftover = self.output_inv.insert(out.clone());
            debug_assert!(leftover.is_none());
        }

        self.progress_ticks = 0.0;
        self.completed_cycles += 1;
        self.wear.record_cycle(recipe.wear_per_cycle);

        // Immediately emit/upgrade maintenance ticket if this completion crossed 75% or 100%.
        let post_status = self.wear.status(config.maintenance_enabled);
        if post_status != MaintenanceStatus::Nominal {
            maintenance_queue.enqueue_or_update(MaintenanceTicket {
                machine_id: self.id,
                pos: self.pos,
                machine_kind: self.kind.as_str().to_string(),
                required_part: self.kind.maintenance_part(),
                urgent: post_status == MaintenanceStatus::NeedsMaintenance,
                created_tick: tick,
            });
            if post_status == MaintenanceStatus::NeedsMaintenance {
                self.run_state = MachineRunState::NeedsMaintenance;
            }
        }

        true
    }

    fn find_matching_recipe<'a>(&self, recipes: &'a [MachineRecipe]) -> Option<&'a MachineRecipe> {
        recipes.iter().find(|r| {
            if r.machine != self.kind {
                return false;
            }
            let items_ok = r
                .item_inputs
                .iter()
                .all(|req| self.input_inv.count_of(&req.item) >= req.count);
            if !items_ok {
                return false;
            }
            if let Some(fluid_req) = &r.fluid_input {
                self.fluid_tank.fluid() == Some(&fluid_req.fluid)
                    && self.fluid_tank.amount_mb() >= fluid_req.amount_mb
            } else {
                true
            }
        })
    }
}

/// Standalone Create-free Age 1/2 **Coal Steam Boiler** feeding an attached AC Alternator.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoalSteamBoiler {
    pub id: MachineId,
    pub pos: BlockPos,
    pub fuel_inv: Inventory,
    pub water_tank: FluidTank,
    pub steam_tank: FluidTank,
    pub burn_ticks_remaining: u32,
    pub temperature_c: f32,
    /// Mechanical/steam output delivered to a bolted-on Alternator (Watts).
    pub shaft_power_output_w: f32,
}

impl CoalSteamBoiler {
    pub const BOILING_TEMP_C: f32 = 100.0;
    pub const MAX_TEMP_C: f32 = 300.0;
    /// Output power at full steam pressure (`12 kW`, enough to drive starter LV factories).
    pub const MAX_POWER_OUTPUT_W: f32 = 12_000.0;

    pub fn new(id: MachineId, pos: BlockPos) -> Self {
        Self {
            id,
            pos,
            fuel_inv: Inventory::new(2, 64),
            water_tank: FluidTank::new(8_000),
            steam_tank: FluidTank::new(8_000),
            burn_ticks_remaining: 0,
            temperature_c: 20.0,
            shaft_power_output_w: 0.0,
        }
    }

    /// Ticks the boiler: consumes coal/charcoal/coal_coke + water, heats up, emits steam and
    /// mechanical power for an attached Alternator.
    pub fn tick(&mut self) -> f32 {
        if self.burn_ticks_remaining == 0 {
            if self.fuel_inv.extract_item(&items::coal_coke(), 1) == 1 {
                self.burn_ticks_remaining = 320;
            } else if self.fuel_inv.extract_item(&items::coal(), 1) == 1 {
                self.burn_ticks_remaining = 160;
            } else if self.fuel_inv.extract_item(&items::charcoal(), 1) == 1 {
                self.burn_ticks_remaining = 160;
            }
        }

        if self.burn_ticks_remaining > 0 {
            self.burn_ticks_remaining -= 1;
            self.temperature_c = (self.temperature_c + 4.0).min(Self::MAX_TEMP_C);
        } else {
            self.temperature_c = (self.temperature_c - 1.5).max(20.0);
        }

        if self.temperature_c >= Self::BOILING_TEMP_C
            && self.water_tank.extract(Some(&fluids::water()), 10).is_some()
        {
            self.steam_tank.insert(&FluidStack::new(fluids::steam(), 40));
            let heat_factor = ((self.temperature_c - Self::BOILING_TEMP_C)
                / (Self::MAX_TEMP_C - Self::BOILING_TEMP_C))
                .clamp(0.25, 1.0);
            self.shaft_power_output_w = Self::MAX_POWER_OUTPUT_W * heat_factor;
        } else {
            self.shaft_power_output_w = 0.0;
        }

        self.shaft_power_output_w
    }
}
