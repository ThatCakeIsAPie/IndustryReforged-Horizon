//! **Industry Reforged** — Horizon `mod_api` v0.2 dual WASM / Native entrypoint.
//!
//! All electrical, conveyor, metallurgy, mining, and Ponder simulation logic lives in the
//! pure-Rust workspace crates (`ir-core`, `ir-grid`, `ir-logistics`, `ir-machines`, `ir-mining`,
//! `ir-ponder`). This crate is the thin `mod_api` adapter with zero `[[native.mixin]]` patches.

pub mod blocks;
pub mod client;
pub mod compat;
pub mod world;

use crate::blocks::{EngineersWrenchItem, IndustrialBlockPart, MultimeterItem};
use crate::compat::create::register_create_compat;
use crate::world::{V1_BLOCKS, runtime};
use ir_core::{BlockPos, MOD_ID};
use mod_api::{
    Flow, FluidKey, Hooks, HostSide, InteractionResult, ModContainer, ModEnergyBuffer, ModFluidTanks,
    Registrar, RegistrationContext, RightClickBlockEvent, ServerHost, ServerTickEvent,
    ServerTickPhase, Text,
};
use std::sync::OnceLock;

#[derive(Default)]
pub struct IndustryReforgedMod {
    steam_fluid: OnceLock<FluidKey>,
}

fn sided_machine_container(input_slots: usize, output_slots: usize) -> ModContainer {
    let inputs: Vec<usize> = (0..input_slots).collect();
    let outputs: Vec<usize> = (input_slots..input_slots + output_slots).collect();
    let all: Vec<usize> = (0..input_slots + output_slots).collect();
    // Face order: Down, Up, North, South, West, East.
    // Top accepts inputs (end-dumping conveyors!), Bottom extracts outputs, Sides accept & extract.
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
        // 1. Register Steam tank-only fluid for the standalone Coal Steam Boiler.
        let _ = self.steam_fluid.set(registrar.declare_fluid("steam"));

        // 2. Attach BlockParts and sided ITEMS / FLUIDS / ENERGY capabilities to V1 blocks.
        for &block_path in V1_BLOCKS {
            let key = registrar.block_key(&format!("{MOD_ID}:{block_path}"));
            registrar.block_part(key, IndustrialBlockPart { block_path });

            match block_path {
                "electric_crusher" | "electric_furnace" | "coke_oven" => {
                    registrar.block_container(&key, sided_machine_container(2, 2));
                }
                "ore_washer" => {
                    registrar.block_container(&key, sided_machine_container(2, 2));
                    registrar.block_fluids(&key, single_tank_fluids(4_000, true, false));
                }
                "blast_furnace" | "electric_arc_furnace" | "hall_heroult_cell" => {
                    registrar.block_container(&key, sided_machine_container(3, 2));
                }
                "coal_steam_boiler" => {
                    registrar.block_container(&key, sided_machine_container(2, 0));
                    let mut boiler_tanks = ModFluidTanks::default();
                    boiler_tanks.tanks = vec![8_000, 8_000]; // tank 0 = water in, tank 1 = steam out
                    boiler_tanks.faces = [
                        vec![0],
                        vec![1],
                        vec![0, 1],
                        vec![0, 1],
                        vec![0, 1],
                        vec![0, 1],
                    ];
                    boiler_tanks.inputs = vec![0];
                    boiler_tanks.outputs = vec![1];
                    registrar.block_fluids(&key, boiler_tanks);
                }
                "powered_conveyor" => {
                    registrar.block_container(&key, sided_machine_container(2, 2));
                }
                "quarry_controller" | "deep_bore_drill" => {
                    registrar.block_container(&key, sided_machine_container(0, 18));
                }
                _ => {}
            }

            // Cross-mod ENERGY capability bridge for generators, storage, and electric machines.
            match block_path {
                "alternator" => {
                    registrar.block_energy(&key, energy_buffer(24_000, 0, 24_000));
                }
                "battery_bank" => {
                    registrar.block_energy(&key, energy_buffer(500_000, 24_000, 24_000));
                }
                "electric_crusher" | "ore_washer" | "electric_furnace" | "conveyor_motor"
                | "deep_bore_drill" => {
                    registrar.block_energy(&key, energy_buffer(24_000, 6_000, 0));
                }
                "electric_arc_furnace" | "hall_heroult_cell" | "quarry_controller" => {
                    registrar.block_energy(&key, energy_buffer(120_000, 30_000, 0));
                }
                _ => {}
            }
        }

        // 3. Attach ItemParts to V1 diagnostic & maintenance tools.
        let multimeter = registrar.item_key(&format!("{MOD_ID}:multimeter"));
        registrar.item_part(multimeter, MultimeterItem);

        let wrench = registrar.item_key(&format!("{MOD_ID}:engineers_wrench"));
        registrar.item_part(wrench, EngineersWrenchItem);

        // 4. Register Quarry chunkloading TicketController (`industry_reforged:quarry`).
        let controller = registrar.register_ticket_controller("quarry", false);
        if let Ok(mut rt) = runtime().lock() {
            rt.quarry_ticket_controller = Some(controller);
        }

        // 5. Register optional Create-Horizon compatibility bridge & Ponder storyboards.
        let _storyboards = register_create_compat(registrar);
    }

    fn server_tick(&self, host: &mut dyn ServerHost, event: &mut ServerTickEvent<'_>) {
        if !matches!(event.phase, ServerTickPhase::ServerTickEnd { .. }) {
            return;
        }
        if let Ok(mut rt) = runtime().lock() {
            rt.tick_server(host);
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
            if held_id == format!("{MOD_ID}:multimeter")
                && let Ok(rt) = runtime().lock()
            {
                let [x, y, z] = event.click.pos;
                let reading = rt.inspect_position(BlockPos::new(x, y, z));
                let _ = server
                    .messages()
                    .broadcast(Text::literal(format!("[Multimeter] {reading}")));
                *event.cancellation_result = InteractionResult::Success;
                return Flow::Cancel;
            }
        }
        Flow::Continue
    }
}
