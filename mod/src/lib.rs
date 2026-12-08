//! **Industry Reforged** — Horizon `mod_api` v0.2 dual WASM / Native entrypoint (V1 + V2 + V3).
//!
//! All simulation math lives in the 10 pure-Rust workspace crates under `crates/`. This crate is
//! the thin `mod_api` adapter with zero `[[native.mixin]]` patches.

pub mod blocks;
pub mod client;
pub mod compat;
pub mod world;

use crate::blocks::{CoreSamplerItem, EngineersWrenchItem, IndustrialBlockPart, MultimeterItem};
use crate::client::draw_goggles_hud;
use crate::compat::create::register_create_compat;
use crate::world::{ALL_BLOCKS, runtime};
use ir_core::{BlockPos, Direction, MOD_ID};
use ir_oil::ProspectingTier;
use mod_api::{
    BlockStepOnEvent, BreakBlockEvent, ClientHost, EntityPlaceEvent, Flow, FluidKey, Hooks,
    HostSide, InteractionResult, LevelTickPostEvent, ModContainer, ModEnergyBuffer, ModFluidTanks,
    Registrar, RegistrationContext, RenderGuiPostEvent, RightClickBlockEvent, ServerHost, Text,
};
use std::sync::OnceLock;

#[derive(Default)]
pub struct IndustryReforgedMod {
    steam_fluid: OnceLock<FluidKey>,
    crude_oil_fluid: OnceLock<FluidKey>,
    refined_fuel_fluid: OnceLock<FluidKey>,
    sulfuric_acid_fluid: OnceLock<FluidKey>,
    rocket_fuel_fluid: OnceLock<FluidKey>,
}

fn sided_machine_container(input_slots: usize, output_slots: usize) -> ModContainer {
    let inputs: Vec<usize> = (0..input_slots).collect();
    let outputs: Vec<usize> = (input_slots..input_slots + output_slots).collect();
    let all: Vec<usize> = (0..input_slots + output_slots).collect();
    ModContainer {
        slots: input_slots + output_slots,
        faces: [
            outputs.clone(), // Down: output extraction
            inputs.clone(),  // Up: physical conveyor end-dumping & hoppers
            all.clone(),
            all.clone(),
            all.clone(),
            all,
        ],
        inputs,
        outputs,
        menu: None,
    }
}

fn single_tank_fluids(capacity_mb: i32, accepts_input: bool, allows_output: bool) -> ModFluidTanks {
    let mut tanks = ModFluidTanks::default();
    tanks.tanks = vec![capacity_mb];
    tanks.faces = [vec![0], vec![0], vec![0], vec![0], vec![0], vec![0]];
    if accepts_input {
        tanks.inputs = vec![0];
    }
    if allows_output {
        tanks.outputs = vec![0];
    }
    tanks
}

fn energy_buffer(capacity: i32, max_insert: i32, max_extract: i32) -> ModEnergyBuffer {
    ModEnergyBuffer {
        capacity,
        max_insert,
        max_extract,
        insert_faces: [max_insert > 0; 6],
        extract_faces: [max_extract > 0; 6],
    }
}

#[mod_api::horizon_mod]
impl Hooks for IndustryReforgedMod {
    fn register(&self, registrar: &mut dyn Registrar, _cx: &RegistrationContext) {
        // 1. Register V1/V2/V3 tank fluids.
        let _ = self.steam_fluid.set(registrar.declare_fluid("steam"));
        let _ = self.crude_oil_fluid.set(registrar.declare_fluid("crude_oil"));
        let _ = self
            .refined_fuel_fluid
            .set(registrar.declare_fluid("refined_fuel"));
        let _ = self
            .sulfuric_acid_fluid
            .set(registrar.declare_fluid("sulfuric_acid"));
        let _ = self
            .rocket_fuel_fluid
            .set(registrar.declare_fluid("rocket_fuel"));

        // 2. Attach BlockParts and sided ITEMS / FLUIDS / ENERGY capabilities to all blocks.
        for &block_path in ALL_BLOCKS {
            let key = registrar.block_key(&format!("{MOD_ID}:{block_path}"));
            registrar.block_part(key, IndustrialBlockPart { block_path });

            match block_path {
                "electric_crusher" | "electric_furnace" | "coke_oven" => {
                    registrar.block_container(&key, sided_machine_container(2, 2));
                }
                "ore_washer" | "chemical_leacher" => {
                    registrar.block_container(&key, sided_machine_container(2, 2));
                    registrar.block_fluids(&key, single_tank_fluids(4_000, true, false));
                }
                "blast_furnace" | "electric_arc_furnace" | "hall_heroult_cell"
                | "automated_assembler" => {
                    registrar.block_container(&key, sided_machine_container(4, 2));
                }
                "coal_steam_boiler" | "nuclear_reactor" => {
                    registrar.block_container(&key, sided_machine_container(2, 0));
                    let mut tanks = ModFluidTanks::default();
                    tanks.tanks = vec![16_000, 16_000];
                    tanks.faces = [
                        vec![0],
                        vec![1],
                        vec![0, 1],
                        vec![0, 1],
                        vec![0, 1],
                        vec![0, 1],
                    ];
                    tanks.inputs = vec![0];
                    tanks.outputs = vec![1];
                    registrar.block_fluids(&key, tanks);
                }
                "pumpjack" => {
                    registrar.block_fluids(&key, single_tank_fluids(16_000, false, true));
                }
                "oil_pipeline" => {
                    registrar.block_fluids(&key, single_tank_fluids(32_000, true, true));
                }
                "coal_liquefaction_unit" => {
                    registrar.block_container(&key, sided_machine_container(4, 0));
                    let mut tanks = ModFluidTanks::default();
                    tanks.tanks = vec![16_000, 16_000];
                    tanks.faces = [
                        vec![0],
                        vec![1],
                        vec![0, 1],
                        vec![0, 1],
                        vec![0, 1],
                        vec![0, 1],
                    ];
                    tanks.inputs = vec![0];
                    tanks.outputs = vec![1];
                    registrar.block_fluids(&key, tanks);
                }
                "distillation_refinery" => {
                    registrar.block_container(&key, sided_machine_container(0, 8));
                    let mut tanks = ModFluidTanks::default();
                    tanks.tanks = vec![32_000, 32_000, 32_000]; // crude in, fuel out, acid out
                    tanks.faces = [
                        vec![1, 2],
                        vec![0],
                        vec![0, 1, 2],
                        vec![0, 1, 2],
                        vec![0, 1, 2],
                        vec![0, 1, 2],
                    ];
                    tanks.inputs = vec![0];
                    tanks.outputs = vec![1, 2];
                    registrar.block_fluids(&key, tanks);
                }
                "gas_turbine" => {
                    registrar.block_fluids(&key, single_tank_fluids(16_000, true, false));
                }
                "rocket_silo" => {
                    registrar.block_container(&key, sided_machine_container(8, 0));
                    registrar.block_fluids(&key, single_tank_fluids(32_000, true, false));
                }
                "powered_conveyor" | "vacuum_item_pipe" => {
                    registrar.block_container(&key, sided_machine_container(2, 2));
                }
                "quarry_controller" | "deep_bore_drill" | "roboport" | "earth_landing_pad" => {
                    registrar.block_container(&key, sided_machine_container(0, 18));
                }
                "automated_turret" | "fusion_reactor" => {
                    registrar.block_container(&key, sided_machine_container(4, 0));
                }
                _ => {}
            }

            match block_path {
                "alternator" => {
                    registrar.block_energy(&key, energy_buffer(24_000, 0, 24_000));
                }
                "gas_turbine" => {
                    registrar.block_energy(&key, energy_buffer(240_000, 0, 240_000));
                }
                "nuclear_reactor" | "fusion_reactor" => {
                    registrar.block_energy(&key, energy_buffer(2_400_000, 0, 2_400_000));
                }
                "battery_bank" | "traction_substation" => {
                    registrar.block_energy(&key, energy_buffer(500_000, 48_000, 48_000));
                }
                "electric_crusher" | "ore_washer" | "electric_furnace" | "conveyor_motor"
                | "deep_bore_drill" | "automated_assembler" | "pumpjack" | "automated_turret"
                | "roboport" | "charging_pad" => {
                    registrar.block_energy(&key, energy_buffer(24_000, 6_000, 0));
                }
                "electric_arc_furnace" | "hall_heroult_cell" | "quarry_controller"
                | "chemical_leacher" | "distillation_refinery" | "coal_liquefaction_unit"
                | "radar_survey_tower" | "rocket_silo" => {
                    registrar.block_energy(&key, energy_buffer(120_000, 30_000, 0));
                }
                _ => {}
            }
        }

        // 3. Attach ItemParts to V1/V2 diagnostic, maintenance, and prospecting tools.
        let multimeter = registrar.item_key(&format!("{MOD_ID}:multimeter"));
        registrar.item_part(multimeter, MultimeterItem);

        let wrench = registrar.item_key(&format!("{MOD_ID}:engineers_wrench"));
        registrar.item_part(wrench, EngineersWrenchItem);

        let sampler = registrar.item_key(&format!("{MOD_ID}:core_sampler"));
        registrar.item_part(sampler, CoreSamplerItem);

        // 4. Register Quarry chunkloading TicketController (`industry_reforged:quarry`).
        let controller = registrar.register_ticket_controller("quarry", false);
        if let Ok(mut rt) = runtime().lock() {
            rt.quarry_ticket_controller = Some(controller);
        }

        // 5. Register optional Create-Horizon compatibility bridge & all 10 Ponder storyboards.
        let _storyboards = register_create_compat(registrar);
    }

    fn entity_place(&self, host: &mut dyn ServerHost, event: &mut EntityPlaceEvent) -> Flow {
        let block_id = event.state.block().id(host);
        if let Some(path) = block_id.strip_prefix(&format!("{MOD_ID}:"))
            && let Ok(mut rt) = runtime().lock()
        {
            let pos = BlockPos::new(event.pos.x, event.pos.y, event.pos.z);
            rt.on_block_placed(pos, path, Direction::East);
        }
        Flow::Continue
    }

    fn break_block(&self, host: &mut dyn ServerHost, event: &mut BreakBlockEvent<'_>) -> Flow {
        let block_id = event.state.block().id(host);
        if block_id.starts_with(&format!("{MOD_ID}:"))
            && let Ok(mut rt) = runtime().lock()
        {
            let [x, y, z] = event.pos;
            rt.on_block_removed(BlockPos::new(x, y, z));
        }
        Flow::Continue
    }

    fn level_tick_post(&self, host: HostSide<'_>, event: &mut LevelTickPostEvent) {
        if let HostSide::Server(server) = host
            && let Ok(mut rt) = runtime().lock()
        {
            rt.tick_level(server, event.level);
        }
    }

    fn block_step_on(&self, event: &mut BlockStepOnEvent<'_>) {
        let [x, y, z] = event.position;
        if let Ok(mut rt) = runtime().lock() {
            let _ = rt.check_step_shock(BlockPos::new(x, y, z));
        }
    }

    fn right_click_block(
        &self,
        host: HostSide<'_>,
        event: &mut RightClickBlockEvent<'_>,
    ) -> Flow {
        if let HostSide::Server(server) = host
            && let Some(stack) = event.click.stack.as_ref()
        {
            let held_id = stack.item().id(server);
            let [x, y, z] = event.click.pos;
            let pos = BlockPos::new(x, y, z);

            if held_id == format!("{MOD_ID}:multimeter")
                && let Ok(rt) = runtime().lock()
            {
                let reading = rt.inspect_position(pos);
                let _ = server
                    .messages()
                    .broadcast(Text::literal(format!("[Multimeter] {reading}")));
                *event.cancellation_result = InteractionResult::Success;
                return Flow::Cancel;
            }
            if held_id == format!("{MOD_ID}:engineers_wrench")
                && let Ok(mut rt) = runtime().lock()
                && let Some(msg) = rt.wrench_interact(pos)
            {
                let _ = server
                    .messages()
                    .broadcast(Text::literal(format!("[Engineer's Wrench] {msg}")));
                *event.cancellation_result = InteractionResult::Success;
                return Flow::Cancel;
            }
            if held_id == format!("{MOD_ID}:core_sampler")
                && let Ok(rt) = runtime().lock()
            {
                let report = rt.sample_oil_at(pos, ProspectingTier::HandheldCoreSampler);
                let _ = server
                    .messages()
                    .broadcast(Text::literal(format!("[Core Sampler] {report}")));
                *event.cancellation_result = InteractionResult::Success;
                return Flow::Cancel;
            }
        }
        Flow::Continue
    }

    fn render_gui_post(&self, _host: &dyn ClientHost, event: &mut RenderGuiPostEvent<'_>) {
        draw_goggles_hud(event.draw);
    }
}
