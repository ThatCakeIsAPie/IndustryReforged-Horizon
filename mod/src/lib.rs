//! **Industry Reforged** — Horizon `mod_api` v0.2 dual WASM / Native entrypoint (Survival-Ready).
//!
//! Wires all 10 pure-Rust simulation crates into Horizon with:
//! - Interactive vanilla-backed machine GUIs (`MOD_MENUS`) & sided `ITEMS`/`FLUIDS`/`ENERGY`
//! - Level-scoped Save & Reload persistence (`IR_WORLD_STATE` attachment)
//! - One-click `3x3x3` / `5x5x5` prefab industrial multiblock deployment & teardown
//! - Live player-facing placement, manual Water Bucket filling, Multimeter/Wrench/Core Sampler
//! - Real `LevelRef` quarry digging & `TicketController` chunkloading
//! - Live electrical shock damage, wire fires, and Engineer's Goggles `DrawContext` HUD.

pub mod blocks;
pub mod client;
pub mod compat;
pub mod world;

use crate::blocks::{
    CoreSamplerItem, EngineersWrenchItem, IndustrialBlockEntityPart, IndustrialBlockPart,
    MultimeterItem,
};
use crate::client::draw_goggles_hud;
use crate::compat::create::register_create_compat;
use crate::world::sync::populate_key_cache;
use crate::world::{
    ALL_BLOCKS, ALL_ITEMS, BLOCK_ENTITY_BLOCKS, GUI_CONTAINER_BLOCKS, direction_from_yaw,
    prefab_definition, runtime,
};
use ir_core::{BlockPos, Direction, MOD_ID};
use ir_oil::ProspectingTier;
use mod_api::{
    BreakBlockEvent, ClientHost, EntityPlaceEvent, Flow, FluidKey, Hand, Hooks, HostSide,
    InteractionResult, LevelTickPostEvent, ModContainer, ModEnergyBuffer, ModFluidTanks, Registrar,
    RegistrationContext, RenderGuiPostEvent, RightClickBlockEvent, ServerHost, Text,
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

/// Builds a sided `ModContainer` backed by a real interactive Horizon `MOD_MENUS` GUI screen!
fn interactive_container(
    input_slots: usize,
    output_slots: usize,
    menu_id: &'static str,
) -> ModContainer {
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
        menu: Some(menu_id.to_string()),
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
        // 1. Register V1/V2/V3 tank fluids and populate the ItemKey/FluidKey lookup cache.
        let steam = registrar.declare_fluid("steam");
        let crude_oil = registrar.declare_fluid("crude_oil");
        let refined_fuel = registrar.declare_fluid("refined_fuel");
        let sulfuric_acid = registrar.declare_fluid("sulfuric_acid");
        let rocket_fuel = registrar.declare_fluid("rocket_fuel");
        let _ = self.steam_fluid.set(steam);
        let _ = self.crude_oil_fluid.set(crude_oil);
        let _ = self.refined_fuel_fluid.set(refined_fuel);
        let _ = self.sulfuric_acid_fluid.set(sulfuric_acid);
        let _ = self.rocket_fuel_fluid.set(rocket_fuel);

        populate_key_cache(
            registrar,
            ALL_BLOCKS,
            ALL_ITEMS,
            &[
                ("steam", steam),
                ("crude_oil", crude_oil),
                ("refined_fuel", refined_fuel),
                ("sulfuric_acid", sulfuric_acid),
                ("rocket_fuel", rocket_fuel),
            ],
        );

        // 2. Declare the `industry_reforged:machine` BlockEntityType so Horizon allocates real
        // `BlockEntity::Mod` instances (backing `ITEMS`/`FLUIDS`/`ENERGY` & `MOD_MENUS` GUIs!).
        let machine_be = registrar
            .block_entity_type("machine")
            .blocks(BLOCK_ENTITY_BLOCKS)
            .build();
        let _ = registrar.block_entity_part(&machine_be, IndustrialBlockEntityPart);

        // 3. Attach BlockParts, interactive MOD_MENUS containers, FLUIDS, and ENERGY to all blocks.
        for &block_path in ALL_BLOCKS {
            let key = registrar.block_key(&format!("{MOD_ID}:{block_path}"));
            registrar.block_part(key, IndustrialBlockPart { block_path });

            match block_path {
                // 5-slot hopper menu (slots 0..3 inputs, 3..5 outputs) -> instant survival GUI!
                "electric_crusher"
                | "electric_furnace"
                | "coke_oven"
                | "blast_furnace"
                | "electric_arc_furnace"
                | "hall_heroult_cell"
                | "automated_assembler"
                | "industrial_crusher_3x3"
                | "industrial_arc_furnace_3x3"
                | "industrial_arc_furnace_5x5"
                | "aluminum_potline_5x5" => {
                    registrar.block_container(&key, interactive_container(3, 2, "minecraft:hopper"));
                }
                "ore_washer" | "chemical_leacher" => {
                    registrar.block_container(&key, interactive_container(3, 2, "minecraft:hopper"));
                    registrar.block_fluids(&key, single_tank_fluids(4_000, true, false));
                }
                "coal_steam_boiler" | "nuclear_reactor" => {
                    registrar.block_container(&key, interactive_container(3, 2, "minecraft:hopper"));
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
                    registrar.block_container(&key, interactive_container(5, 0, "minecraft:hopper"));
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
                    registrar
                        .block_container(&key, interactive_container(0, 9, "minecraft:generic_3x3"));
                    let mut tanks = ModFluidTanks::default();
                    tanks.tanks = vec![32_000, 32_000, 32_000];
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
                    registrar
                        .block_container(&key, interactive_container(9, 0, "minecraft:generic_3x3"));
                    registrar.block_fluids(&key, single_tank_fluids(32_000, true, false));
                }
                "powered_conveyor" | "vacuum_item_pipe" => {
                    registrar.block_container(&key, interactive_container(3, 2, "minecraft:hopper"));
                }
                "quarry_controller" | "deep_bore_drill" | "roboport" | "earth_landing_pad" => {
                    registrar
                        .block_container(&key, interactive_container(0, 18, "minecraft:generic_9x2"));
                }
                "automated_turret" | "fusion_reactor" => {
                    registrar.block_container(&key, interactive_container(5, 0, "minecraft:hopper"));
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
                "electric_arc_furnace"
                | "hall_heroult_cell"
                | "quarry_controller"
                | "chemical_leacher"
                | "distillation_refinery"
                | "coal_liquefaction_unit"
                | "radar_survey_tower"
                | "rocket_silo"
                | "industrial_crusher_3x3"
                | "industrial_arc_furnace_3x3"
                | "industrial_arc_furnace_5x5"
                | "aluminum_potline_5x5" => {
                    registrar.block_energy(&key, energy_buffer(240_000, 60_000, 0));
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
        let Some(path) = block_id.strip_prefix(&format!("{MOD_ID}:")) else {
            return Flow::Continue;
        };
        let pos = BlockPos::new(event.pos.x, event.pos.y, event.pos.z);
        let facing = event
            .placer
            .and_then(|e| e.rotation(host))
            .map(|[yaw, _]| direction_from_yaw(yaw))
            .unwrap_or(Direction::East);

        if prefab_definition(path).is_some()
            && let Some(level) = host
                .levels()
                .list_levels()
                .into_iter()
                .find(|l| l.in_place(host))
            && let Ok(mut rt) = runtime().lock()
        {
            match rt.deploy_prefab_multiblock(host, level, pos, path, facing) {
                Ok(blocks) => {
                    let _ = host.messages().broadcast(Text::literal(format!(
                        "[Industry Reforged] Deployed {path} prefab multiblock ({blocks} blocks)!"
                    )));
                }
                Err(reason) => {
                    let _ = host
                        .messages()
                        .broadcast(Text::literal(format!("[Industry Reforged] {reason}")));
                    return Flow::Cancel;
                }
            }
            return Flow::Continue;
        }

        if let Ok(mut rt) = runtime().lock() {
            rt.on_block_placed(pos, path, facing);
        }
        Flow::Continue
    }

    fn break_block(&self, host: &mut dyn ServerHost, event: &mut BreakBlockEvent<'_>) -> Flow {
        let block_id = event.state.block().id(host);
        if block_id.starts_with(&format!("{MOD_ID}:"))
            && let Ok(mut rt) = runtime().lock()
        {
            let [x, y, z] = event.pos;
            let pos = BlockPos::new(x, y, z);
            if let Some(level) = host
                .levels()
                .list_levels()
                .into_iter()
                .find(|l| l.in_place(host))
            {
                rt.teardown_prefab_multiblock(host, level, pos);
            }
            rt.on_block_removed(pos);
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

    fn right_click_block(
        &self,
        host: HostSide<'_>,
        event: &mut RightClickBlockEvent<'_>,
    ) -> Flow {
        let HostSide::Server(server) = host else {
            return Flow::Continue;
        };
        if event.click.hand != Hand::Main {
            return Flow::Continue;
        }

        let coords = event.click.pos;
        let pos = BlockPos::new(coords[0], coords[1], coords[2]);
        let held_id = event.click.stack.as_ref().map(|s| s.item().id(server));

        // Identify the clicked block in the live level and lazily adopt it into WorldRuntime if needed.
        let clicked_path = server
            .levels()
            .list_levels()
            .into_iter()
            .find(|l| l.in_place(server))
            .and_then(|level| level.block(server, coords))
            .map(|b| b.id(server))
            .and_then(|id| id.strip_prefix(&format!("{MOD_ID}:")).map(str::to_string));

        if let Some(ref path) = clicked_path
            && let Ok(mut rt) = runtime().lock()
        {
            rt.ensure_block_registered(pos, path, Direction::East);
        }

        // 1. Special tools & manual Water Bucket filling work on any Industry Reforged block.
        if let Some(ref held) = held_id {
            if held == &format!("{MOD_ID}:multimeter")
                && let Ok(rt) = runtime().lock()
            {
                let reading = rt.inspect_position(pos);
                let _ = server
                    .messages()
                    .broadcast(Text::literal(format!("[Multimeter] {reading}")));
                *event.cancellation_result = InteractionResult::Success;
                return Flow::Cancel;
            }
            if held == &format!("{MOD_ID}:engineers_wrench")
                && let Ok(mut rt) = runtime().lock()
            {
                let msg = rt
                    .wrench_interact(pos)
                    .unwrap_or_else(|| rt.inspect_position(pos));
                let _ = server
                    .messages()
                    .broadcast(Text::literal(format!("[Engineer's Wrench] {msg}")));
                *event.cancellation_result = InteractionResult::Success;
                return Flow::Cancel;
            }
            if held == &format!("{MOD_ID}:core_sampler")
                && let Ok(rt) = runtime().lock()
            {
                let report = rt.sample_oil_at(pos, ProspectingTier::HandheldCoreSampler);
                let _ = server
                    .messages()
                    .broadcast(Text::literal(format!("[Core Sampler] {report}")));
                *event.cancellation_result = InteractionResult::Success;
                return Flow::Cancel;
            }
            if held == "minecraft:water_bucket"
                && let Ok(mut rt) = runtime().lock()
                && let Some(msg) = rt.try_fill_water_bucket(pos)
            {
                let _ = server
                    .messages()
                    .broadcast(Text::literal(format!("[Industry Reforged] {msg}")));
                *event.cancellation_result = InteractionResult::Success;
                return Flow::Cancel;
            }
        }

        // 2. Direct interaction with Industry Reforged blocks (no special tool held).
        let Some(ref path) = clicked_path else {
            return Flow::Continue;
        };

        // Breaker Panel & Disconnect Switch toggle directly on empty-hand right-click!
        if matches!(path.as_str(), "breaker_panel" | "disconnect_switch")
            && held_id.is_none()
            && let Ok(mut rt) = runtime().lock()
            && let Some(msg) = rt.wrench_interact(pos)
        {
            let _ = server
                .messages()
                .broadcast(Text::literal(format!("[Industry Reforged] {msg}")));
            *event.cancellation_result = InteractionResult::Success;
            return Flow::Cancel;
        }

        // GUI container machines: announce concise live status and let Horizon open the ModContainer GUI!
        if GUI_CONTAINER_BLOCKS.contains(&path.as_str()) {
            if let Ok(rt) = runtime().lock() {
                let status = rt.inspect_position(pos);
                let _ = server
                    .messages()
                    .broadcast(Text::literal(format!("[Industry Reforged] {status}")));
            }
            return Flow::Continue;
        }

        // All other non-container blocks (Alternator, Battery Bank, Transformer, Pumpjack, Wires, etc.):
        // empty-hand right-click prints live status & telemetry instead of doing nothing!
        if held_id.is_none()
            && let Ok(rt) = runtime().lock()
        {
            let status = rt.inspect_position(pos);
            let _ = server
                .messages()
                .broadcast(Text::literal(format!("[Industry Reforged] {status}")));
            *event.cancellation_result = InteractionResult::Success;
            return Flow::Cancel;
        }

        Flow::Continue
    }

    fn render_gui_post(&self, _host: &dyn ClientHost, event: &mut RenderGuiPostEvent<'_>) {
        draw_goggles_hud(event.draw);
    }
}
