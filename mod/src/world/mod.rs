//! Unified level-scoped runtime coordinating all 10 Industry Reforged simulation crates
//! with real Horizon `LevelRef` persistence, bidirectional `ITEMS`/`FLUIDS`/`ENERGY` block-entity
//! sync, one-click `3x3x3`/`5x5x5` prefab multiblock deployment, real quarry breaking/chunkloading,
//! live electrical shock damage, and real wire fires.

pub mod persistence;
pub mod sync;

use crate::client::update_hud_snapshot;
use crate::world::persistence::{
    PlacedBlockRecord, WorldSnapshot, load_world_snapshot, map_to_vec, save_world_snapshot,
    vec_to_map,
};
use crate::world::sync::{
    apply_live_hazards, pull_input_fluid, pull_input_items, pull_water_buckets, push_output_fluid,
    push_output_items, run_sync_transaction, sync_block_energy, sync_conveyor_with_world,
};
use ir_core::{
    BlockPos, ConveyorId, Direction, FluidStack, IrConfig, ItemId, ItemStack, MOD_ID, MachineId,
    MaintenanceQueue, QuarryId, SignalChannel, fluids, items,
};
use ir_grid::{
    AlternatorState, BatteryBankState, BreakerPanelState, BridgeKind, ConductorKind,
    DisconnectSwitchState, GridNetwork, InsulationKind, InverterState, LightningArresterState,
    LoadCategory, MachineLoadState, MotorControllerState, NodeDevice, RectifierState,
    SynchroscopeState, TopologyBuilder, TransformerState, VoltageTier, WireBlock,
};
use ir_logistics::{
    ConveyorEndMode, FilterRobotArm, LevelSensor, PoweredConveyorRun, SignalBus, VacuumItemPipe,
};
use ir_machines::{
    CoalSteamBoiler, GasTurbineGenerator, MachineKind, MachineScale, NuclearFissionReactor,
    PowerSupply, PrefabMultiblockSpec, ProcessingMachine,
};
use ir_mining::{BlockSample, DeepBoreDrill, GantryQuarry, MiningWorldView, QuarryBounds};
use ir_oil::{
    CoalLiquefactionUnit, DistillationRefinery, OilReservoirMap, ProspectingTier, Pumpjack,
    run_prospecting_scan,
};
use ir_rail::{CatenaryMast, TrackLayerKind, TractionSubstation};
use ir_space::{EarthLandingPad, Helium3FusionReactor, RocketPayload, RocketSilo};
use ir_world::{
    AutomatedTurret, ChargingPad, DroneTier, ElectrifiedFence, IndustrialHeatMap, Roboport,
};
use mod_api::{BlockUpdateFlags, LevelRef, ServerHost, TicketController, TicketOwner, WorldEpoch};
use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};

/// Complete V1 + V2 + V3 + Prefab Multiblock block registry under `industry_reforged:`.
pub const ALL_BLOCKS: &[&str] = &[
    // V1: Electrical & Generation
    "alternator",
    "coal_steam_boiler",
    "copper_wire_lv",
    "mv_cable",
    "transformer_lv_mv",
    "rectifier",
    "inverter",
    "battery_bank",
    "synchroscope",
    "breaker_panel",
    "disconnect_switch",
    "motor_controller",
    "lightning_arrester",
    // V1: Metallurgy & Machines
    "electric_crusher",
    "ore_washer",
    "electric_furnace",
    "coke_oven",
    "blast_furnace",
    "electric_arc_furnace",
    "hall_heroult_cell",
    // V1: Logistics & Mining
    "powered_conveyor",
    "conveyor_motor",
    "level_sensor",
    "signal_wire",
    "filter_robot_arm",
    "quarry_controller",
    "quarry_landmark",
    "gantry_frame",
    "deep_bore_drill",
    "steel_casing",
    "reinforced_concrete",
    // V1/V2: One-Click Prefab Industrial Multiblocks (3x3x3 and 5x5x5)
    "industrial_crusher_3x3",
    "industrial_arc_furnace_3x3",
    "industrial_arc_furnace_5x5",
    "aluminum_potline_5x5",
    // V2: HV/EHV, Oil, 4x Leaching, Assemblers, Nuclear, Rail, Defenses, Roboports
    "hv_pylon",
    "ehv_pylon",
    "vacuum_item_pipe",
    "pumpjack",
    "oil_pipeline",
    "coal_liquefaction_unit",
    "distillation_refinery",
    "radar_survey_tower",
    "chemical_leacher",
    "automated_assembler",
    "gas_turbine",
    "nuclear_reactor",
    "traction_substation",
    "catenary_mast",
    "ir_railroad_track",
    "electrified_fence",
    "automated_turret",
    "roboport",
    "charging_pad",
    // V3: Space Age & Endgame
    "rocket_silo",
    "earth_landing_pad",
    "fusion_reactor",
    "superconductor_bus",
];

/// Every block that carries Horizon `ITEMS`, `FLUIDS`, or `ENERGY` block-entity storage and
/// therefore needs a `BlockEntity::Mod` registered via `registrar.block_entity_type(...)`.
pub const BLOCK_ENTITY_BLOCKS: &[&str] = &[
    // Generators & storage
    "alternator",
    "coal_steam_boiler",
    "battery_bank",
    "gas_turbine",
    "nuclear_reactor",
    "fusion_reactor",
    "traction_substation",
    "charging_pad",
    // Processing machines & furnaces
    "electric_crusher",
    "ore_washer",
    "electric_furnace",
    "coke_oven",
    "blast_furnace",
    "electric_arc_furnace",
    "hall_heroult_cell",
    "automated_assembler",
    "chemical_leacher",
    "coal_liquefaction_unit",
    "distillation_refinery",
    // Prefab multiblocks
    "industrial_crusher_3x3",
    "industrial_arc_furnace_3x3",
    "industrial_arc_furnace_5x5",
    "aluminum_potline_5x5",
    // Logistics, mining, oil, defense & space
    "powered_conveyor",
    "conveyor_motor",
    "vacuum_item_pipe",
    "pumpjack",
    "oil_pipeline",
    "radar_survey_tower",
    "quarry_controller",
    "deep_bore_drill",
    "automated_turret",
    "roboport",
    "rocket_silo",
    "earth_landing_pad",
];

/// Every block backed by a `minecraft:furnace` / `minecraft:blast_furnace` template and a
/// `ModContainer` menu so right-clicking it opens an interactive slot GUI directly.
pub const GUI_CONTAINER_BLOCKS: &[&str] = &[
    "coal_steam_boiler",
    "electric_crusher",
    "ore_washer",
    "electric_furnace",
    "coke_oven",
    "blast_furnace",
    "electric_arc_furnace",
    "hall_heroult_cell",
    "automated_assembler",
    "coal_liquefaction_unit",
    "distillation_refinery",
    "chemical_leacher",
    "nuclear_reactor",
    "fusion_reactor",
    "quarry_controller",
    "deep_bore_drill",
    "automated_turret",
    "roboport",
    "rocket_silo",
    "earth_landing_pad",
    "industrial_crusher_3x3",
    "industrial_arc_furnace_3x3",
    "industrial_arc_furnace_5x5",
    "aluminum_potline_5x5",
];

/// Complete V1 + V2 + V3 standalone item registry under `industry_reforged:`.
pub const ALL_ITEMS: &[&str] = &[
    // V1
    "crushed_iron",
    "crushed_copper",
    "crushed_gold",
    "purified_iron_dust",
    "purified_copper_dust",
    "purified_gold_dust",
    "raw_clay_dust",
    "alumina_powder",
    "coal_coke",
    "carbon_anode",
    "steel_ingot",
    "aluminum_ingot",
    "acsr_cable",
    "iron_scrap",
    "heavy_copper_coil",
    "engineers_wrench",
    "multimeter",
    "engineers_goggles",
    "lubricant",
    "carbon_brushes",
    "steel_bearing",
    // V2
    "rubber",
    "plastic_sheet",
    "sulfur",
    "crystal_iron_clump",
    "crystal_copper_clump",
    "crystal_gold_clump",
    "electronic_circuit",
    "speed_module",
    "efficiency_module",
    "overclock_module",
    "uranium_fuel_rod",
    "turret_ammo",
    "core_sampler",
    "electric_drill",
    "electric_chainsaw",
    "electric_jetpack",
    "rubber_suit",
    // V3
    "low_density_structure",
    "rocket_control_unit",
    "orbital_survey_satellite",
    "iridium_ore",
    "iridium_ingot",
    "titanium_ore",
    "titanium_ingot",
    "helium3_canister",
    "superconductor_cable",
    "iridium_power_armor",
    "personal_roboport",
];

/// Maps a prefab multiblock block path to its `(MachineKind, MachineScale, LoadCategory, VoltageTier)`.
pub fn prefab_definition(
    block_path: &str,
) -> Option<(MachineKind, MachineScale, LoadCategory, VoltageTier)> {
    match block_path {
        "industrial_crusher_3x3" => Some((
            MachineKind::ElectricCrusher,
            MachineScale::Prefab3x3x3,
            LoadCategory::InductiveMotor,
            VoltageTier::Mv,
        )),
        "industrial_arc_furnace_3x3" => Some((
            MachineKind::ElectricArcFurnace,
            MachineScale::Prefab3x3x3,
            LoadCategory::Resistive,
            VoltageTier::Mv,
        )),
        "industrial_arc_furnace_5x5" => Some((
            MachineKind::ElectricArcFurnace,
            MachineScale::Prefab5x5x5,
            LoadCategory::Resistive,
            VoltageTier::Mv,
        )),
        "aluminum_potline_5x5" => Some((
            MachineKind::HallHeroultCell,
            MachineScale::Prefab5x5x5,
            LoadCategory::ElectrochemicalDc,
            VoltageTier::Mv,
        )),
        _ => None,
    }
}

/// Converts a Minecraft entity yaw (degrees) into the horizontal [`Direction`] the player is facing.
pub fn direction_from_yaw(yaw_deg: f32) -> Direction {
    let norm = yaw_deg.rem_euclid(360.0);
    if !(45.0..315.0).contains(&norm) {
        Direction::South
    } else if norm < 135.0 {
        Direction::West
    } else if norm < 225.0 {
        Direction::North
    } else {
        Direction::East
    }
}

/// Authoritative world runtime state holding all Industry Reforged systems.
#[derive(Debug)]
pub struct WorldRuntime {
    pub config: IrConfig,
    pub tick: u64,
    pub loaded_epoch: Option<WorldEpoch>,
    pub dirty_save: bool,
    /// Canonical list of placed blocks so the electrical graph reconstructs identically on reload.
    pub placed_blocks: HashMap<BlockPos, (String, Direction)>,
    /// Deployed `3x3x3` / `5x5x5` prefab multiblock casing blocks keyed by controller position.
    pub prefab_footprints: HashMap<BlockPos, Vec<BlockPos>>,
    /// Active fire positions spawned above burning wires so we can extinguish them cleanly.
    pub active_wire_fires: HashSet<BlockPos>,
    // V1 Electrical, Logistics, Machines, Mining
    pub topology: TopologyBuilder,
    pub topology_dirty: bool,
    pub grid: GridNetwork,
    pub conveyors: HashMap<ConveyorId, PoweredConveyorRun>,
    pub vacuum_pipes: Vec<VacuumItemPipe>,
    pub sensors: Vec<LevelSensor>,
    pub robot_arms: Vec<FilterRobotArm>,
    pub signal_bus: SignalBus,
    pub boilers: HashMap<BlockPos, CoalSteamBoiler>,
    pub machines: HashMap<BlockPos, ProcessingMachine>,
    pub quarries: HashMap<QuarryId, GantryQuarry>,
    pub strip_drills: HashMap<QuarryId, DeepBoreDrill>,
    pub maintenance_queue: MaintenanceQueue,
    pub quarry_ticket_controller: Option<TicketController>,
    // V2 Oil, Advanced Power, Rail, World Defenses & Roboports
    pub oil_map: OilReservoirMap,
    pub pumpjacks: HashMap<BlockPos, Pumpjack>,
    pub liquefaction_units: HashMap<BlockPos, CoalLiquefactionUnit>,
    pub refineries: HashMap<BlockPos, DistillationRefinery>,
    pub gas_turbines: HashMap<BlockPos, GasTurbineGenerator>,
    pub nuclear_reactors: HashMap<BlockPos, NuclearFissionReactor>,
    pub substations: HashMap<BlockPos, TractionSubstation>,
    pub catenary_masts: Vec<CatenaryMast>,
    pub heat_map: IndustrialHeatMap,
    pub fences: HashMap<BlockPos, ElectrifiedFence>,
    pub turrets: HashMap<BlockPos, AutomatedTurret>,
    pub roboports: HashMap<BlockPos, Roboport>,
    pub charging_pads: HashMap<BlockPos, ChargingPad>,
    // V3 Space Age
    pub rocket_silos: HashMap<BlockPos, RocketSilo>,
    pub landing_pads: HashMap<BlockPos, EarthLandingPad>,
    pub fusion_reactors: HashMap<BlockPos, Helium3FusionReactor>,
    pub last_alert: Option<String>,
    next_machine_id: u64,
    next_quarry_id: u32,
}

impl Default for WorldRuntime {
    fn default() -> Self {
        Self::new()
    }
}

impl WorldRuntime {
    pub fn new() -> Self {
        let topology = TopologyBuilder::new();
        let grid = GridNetwork::from_graph(topology.build());
        Self {
            config: IrConfig::default(),
            tick: 0,
            loaded_epoch: None,
            dirty_save: false,
            placed_blocks: HashMap::new(),
            prefab_footprints: HashMap::new(),
            active_wire_fires: HashSet::new(),
            topology,
            topology_dirty: false,
            grid,
            conveyors: HashMap::new(),
            vacuum_pipes: Vec::new(),
            sensors: Vec::new(),
            robot_arms: Vec::new(),
            signal_bus: SignalBus::new(),
            boilers: HashMap::new(),
            machines: HashMap::new(),
            quarries: HashMap::new(),
            strip_drills: HashMap::new(),
            maintenance_queue: MaintenanceQueue::new(),
            quarry_ticket_controller: None,
            oil_map: OilReservoirMap::new(0x1D05_781E, true),
            pumpjacks: HashMap::new(),
            liquefaction_units: HashMap::new(),
            refineries: HashMap::new(),
            gas_turbines: HashMap::new(),
            nuclear_reactors: HashMap::new(),
            substations: HashMap::new(),
            catenary_masts: Vec::new(),
            heat_map: IndustrialHeatMap::new(1.0),
            fences: HashMap::new(),
            turrets: HashMap::new(),
            roboports: HashMap::new(),
            charging_pads: HashMap::new(),
            rocket_silos: HashMap::new(),
            landing_pads: HashMap::new(),
            fusion_reactors: HashMap::new(),
            last_alert: None,
            next_machine_id: 1,
            next_quarry_id: 1,
        }
    }

    pub fn to_snapshot(&self) -> WorldSnapshot {
        WorldSnapshot {
            tick: self.tick,
            placed_blocks: self
                .placed_blocks
                .iter()
                .map(|(&pos, (path, facing))| PlacedBlockRecord {
                    pos,
                    block_path: path.clone(),
                    facing: *facing,
                })
                .collect(),
            prefab_footprints: map_to_vec(&self.prefab_footprints),
            boilers: map_to_vec(&self.boilers),
            machines: map_to_vec(&self.machines),
            quarries: map_to_vec(&self.quarries),
            strip_drills: map_to_vec(&self.strip_drills),
            maintenance_queue: self.maintenance_queue.clone(),
            oil_map: self.oil_map.clone(),
            pumpjacks: map_to_vec(&self.pumpjacks),
            liquefaction_units: map_to_vec(&self.liquefaction_units),
            refineries: map_to_vec(&self.refineries),
            gas_turbines: map_to_vec(&self.gas_turbines),
            nuclear_reactors: map_to_vec(&self.nuclear_reactors),
            substations: map_to_vec(&self.substations),
            heat_map: self.heat_map.clone(),
            fences: map_to_vec(&self.fences),
            turrets: map_to_vec(&self.turrets),
            roboports: map_to_vec(&self.roboports),
            charging_pads: map_to_vec(&self.charging_pads),
            rocket_silos: map_to_vec(&self.rocket_silos),
            landing_pads: map_to_vec(&self.landing_pads),
            fusion_reactors: map_to_vec(&self.fusion_reactors),
            next_machine_id: self.next_machine_id,
            next_quarry_id: self.next_quarry_id,
        }
    }

    pub fn restore_from_snapshot(&mut self, snap: WorldSnapshot) {
        let controller = self.quarry_ticket_controller;
        *self = Self::new();
        self.quarry_ticket_controller = controller;
        self.tick = snap.tick;

        // Re-register every placed block into topology & registries first.
        for rec in &snap.placed_blocks {
            self.on_block_placed(rec.pos, &rec.block_path, rec.facing);
        }

        // Overlay saved runtime state (wear, progress, tanks, quarry cursors, oil depletion).
        self.prefab_footprints = vec_to_map(snap.prefab_footprints);
        self.boilers = vec_to_map(snap.boilers);
        self.machines = vec_to_map(snap.machines);
        self.quarries = vec_to_map(snap.quarries);
        self.strip_drills = vec_to_map(snap.strip_drills);
        self.maintenance_queue = snap.maintenance_queue;
        self.oil_map = snap.oil_map;
        self.pumpjacks = vec_to_map(snap.pumpjacks);
        self.liquefaction_units = vec_to_map(snap.liquefaction_units);
        self.refineries = vec_to_map(snap.refineries);
        self.gas_turbines = vec_to_map(snap.gas_turbines);
        self.nuclear_reactors = vec_to_map(snap.nuclear_reactors);
        self.substations = vec_to_map(snap.substations);
        self.heat_map = snap.heat_map;
        self.fences = vec_to_map(snap.fences);
        self.turrets = vec_to_map(snap.turrets);
        self.roboports = vec_to_map(snap.roboports);
        self.charging_pads = vec_to_map(snap.charging_pads);
        self.rocket_silos = vec_to_map(snap.rocket_silos);
        self.landing_pads = vec_to_map(snap.landing_pads);
        self.fusion_reactors = vec_to_map(snap.fusion_reactors);
        self.next_machine_id = snap.next_machine_id;
        self.next_quarry_id = snap.next_quarry_id;
        self.topology_dirty = true;
        self.dirty_save = false;
    }

    /// Validates and deploys a one-click `3x3x3` or `5x5x5` prefab multiblock into the live level.
    pub fn deploy_prefab_multiblock(
        &mut self,
        host: &mut dyn ServerHost,
        level: LevelRef,
        origin: BlockPos,
        block_path: &str,
        facing: Direction,
    ) -> Result<usize, String> {
        let Some((kind, scale, category, tier)) = prefab_definition(block_path) else {
            return Err("Not a prefab multiblock".into());
        };
        let spec = PrefabMultiblockSpec::for_machine(kind, scale);
        let footprint = spec.footprint_positions(origin);

        // Verify all footprint blocks (other than the controller at `origin`) are air/replaceable.
        for &p in &footprint {
            if p == origin {
                continue;
            }
            let coords = [p.x, p.y, p.z];
            if let Some(block_key) = level.block(host, coords) {
                let id = block_key.id(host);
                if id != "minecraft:air" && id != "minecraft:cave_air" && id != "minecraft:void_air" {
                    return Err(format!(
                        "Blocked at {p} by {id}: clear a {}x{}x{} area to deploy {block_path}",
                        scale.dimensions().0,
                        scale.dimensions().1,
                        scale.dimensions().2
                    ));
                }
            }
        }

        // Deploy real `industry_reforged:steel_casing` structure blocks across the footprint!
        let mut deployed = Vec::new();
        if let Some(casing_state) = host.block_state_id(&format!("{MOD_ID}:steel_casing")) {
            for &p in &footprint {
                if p == origin {
                    continue;
                }
                if level
                    .set_block(host, [p.x, p.y, p.z], casing_state, BlockUpdateFlags::CLIENTS)
                    .unwrap_or(false)
                {
                    deployed.push(p);
                }
            }
        }

        let id = MachineId(self.next_machine_id);
        self.next_machine_id += 1;
        let machine = ProcessingMachine::new(id, origin, kind, scale);
        let power_w = machine.requested_power_w();
        self.machines.insert(origin, machine);
        self.topology.place_device(
            origin,
            NodeDevice::MachineLoad(MachineLoadState::new(category, tier, power_w)),
        );
        self.placed_blocks
            .insert(origin, (block_path.to_string(), facing));
        self.prefab_footprints.insert(origin, deployed.clone());
        self.topology_dirty = true;
        self.dirty_save = true;
        Ok(deployed.len() + 1)
    }

    /// Removes all deployed casing blocks when a prefab multiblock controller is broken.
    pub fn teardown_prefab_multiblock(
        &mut self,
        host: &mut dyn ServerHost,
        level: LevelRef,
        origin: BlockPos,
    ) {
        if let Some(casings) = self.prefab_footprints.remove(&origin)
            && let Some(air_state) = host.block_state_id("minecraft:air")
        {
            for p in casings {
                let coords = [p.x, p.y, p.z];
                if level
                    .block(host, coords)
                    .is_some_and(|b| b.id(host) == format!("{MOD_ID}:steel_casing"))
                {
                    let _ = level.set_block(host, coords, air_state, BlockUpdateFlags::CLIENTS);
                }
            }
        }
    }

    pub fn on_block_placed(&mut self, pos: BlockPos, block_path: &str, facing: Direction) {
        self.placed_blocks
            .insert(pos, (block_path.to_string(), facing));
        self.dirty_save = true;

        if let Some((kind, scale, category, tier)) = prefab_definition(block_path) {
            let id = MachineId(self.next_machine_id);
            self.next_machine_id += 1;
            let machine = ProcessingMachine::new(id, pos, kind, scale);
            let power_w = machine.requested_power_w();
            self.machines.insert(pos, machine);
            self.topology.place_device(
                pos,
                NodeDevice::MachineLoad(MachineLoadState::new(category, tier, power_w)),
            );
            self.topology_dirty = true;
            return;
        }

        let id = MachineId(self.next_machine_id);
        match block_path {
            "copper_wire_lv" => {
                self.topology
                    .place_wire(pos, WireBlock::default_for(ConductorKind::CopperLv));
                self.topology_dirty = true;
            }
            "mv_cable" => {
                self.topology
                    .place_wire(pos, WireBlock::default_for(ConductorKind::InsulatedCopperMv));
                self.topology_dirty = true;
            }
            "hv_pylon" => {
                self.topology
                    .place_wire(pos, WireBlock::default_for(ConductorKind::AcsrHv));
                self.topology_dirty = true;
            }
            "ehv_pylon" => {
                self.topology
                    .place_wire(pos, WireBlock::default_for(ConductorKind::BundledAcsrEhv));
                self.topology_dirty = true;
            }
            "superconductor_bus" => {
                self.topology
                    .place_wire(pos, WireBlock::default_for(ConductorKind::Superconductor));
                self.topology_dirty = true;
            }
            "alternator" => {
                self.topology.place_device(
                    pos,
                    NodeDevice::Alternator(AlternatorState::new(VoltageTier::Lv, 24_000.0)),
                );
                self.topology_dirty = true;
            }
            "battery_bank" => {
                self.topology.place_device(
                    pos,
                    NodeDevice::BatteryBank(BatteryBankState::new(
                        VoltageTier::Lv,
                        100_000.0,
                        100_000.0,
                        24_000.0,
                    )),
                );
                self.topology_dirty = true;
            }
            "coal_steam_boiler" => {
                self.next_machine_id += 1;
                self.boilers.insert(pos, CoalSteamBoiler::new(id, pos));
            }
            "breaker_panel" => {
                self.topology.place_device(
                    pos,
                    NodeDevice::BreakerPanel(BreakerPanelState::panel(&[20.0, 40.0, 60.0, 120.0])),
                );
                self.topology_dirty = true;
            }
            "disconnect_switch" => {
                self.topology.place_device(
                    pos,
                    NodeDevice::DisconnectSwitch(DisconnectSwitchState::new(true)),
                );
                self.topology_dirty = true;
            }
            "lightning_arrester" => {
                self.topology.place_device(
                    pos,
                    NodeDevice::LightningArrester(LightningArresterState::new(
                        VoltageTier::Mv,
                        true,
                    )),
                );
                self.topology_dirty = true;
            }
            "synchroscope" => {
                self.topology.add_bridge(
                    pos,
                    pos.step(facing.opposite()),
                    pos.step(facing),
                    BridgeKind::Synchroscope(SynchroscopeState::new(true)),
                );
                self.topology_dirty = true;
            }
            "transformer_lv_mv" => {
                self.topology.add_bridge(
                    pos,
                    pos.step(facing.opposite()),
                    pos.step(facing),
                    BridgeKind::Transformer(TransformerState::new(
                        VoltageTier::Lv,
                        VoltageTier::Mv,
                        100_000.0,
                    )),
                );
                self.topology_dirty = true;
            }
            "rectifier" => {
                self.topology.add_bridge(
                    pos,
                    pos.step(facing.opposite()),
                    pos.step(facing),
                    BridgeKind::Rectifier(RectifierState::new(100_000.0)),
                );
                self.topology_dirty = true;
            }
            "inverter" => {
                self.topology.add_bridge(
                    pos,
                    pos.step(facing.opposite()),
                    pos.step(facing),
                    BridgeKind::Inverter(InverterState::new(100_000.0)),
                );
                self.topology_dirty = true;
            }
            "motor_controller" => {
                self.topology.add_bridge(
                    pos,
                    pos.step(facing.opposite()),
                    pos.step(facing),
                    BridgeKind::MotorController(MotorControllerState::new(
                        VoltageTier::Lv,
                        12_000.0,
                    )),
                );
                self.topology_dirty = true;
            }
            "electric_crusher" => {
                self.insert_machine(pos, MachineKind::ElectricCrusher, LoadCategory::InductiveMotor, VoltageTier::Lv);
            }
            "ore_washer" => {
                self.insert_machine(pos, MachineKind::OreWasher, LoadCategory::InductiveMotor, VoltageTier::Lv);
            }
            "electric_furnace" => {
                self.insert_machine(pos, MachineKind::ElectricFurnace, LoadCategory::Resistive, VoltageTier::Lv);
            }
            "coke_oven" => {
                self.next_machine_id += 1;
                self.machines.insert(
                    pos,
                    ProcessingMachine::new(id, pos, MachineKind::CokeOven, MachineScale::Benchtop1x1),
                );
            }
            "blast_furnace" => {
                self.next_machine_id += 1;
                self.machines.insert(
                    pos,
                    ProcessingMachine::new(id, pos, MachineKind::BlastFurnace, MachineScale::Benchtop1x1),
                );
            }
            "electric_arc_furnace" => {
                self.insert_machine(pos, MachineKind::ElectricArcFurnace, LoadCategory::Resistive, VoltageTier::Mv);
            }
            "hall_heroult_cell" => {
                self.insert_machine(pos, MachineKind::HallHeroultCell, LoadCategory::ElectrochemicalDc, VoltageTier::Mv);
            }
            "chemical_leacher" => {
                self.insert_machine(pos, MachineKind::ChemicalLeacher, LoadCategory::InductiveMotor, VoltageTier::Mv);
            }
            "automated_assembler" => {
                self.insert_machine(pos, MachineKind::AutomatedAssembler, LoadCategory::ElectrochemicalDc, VoltageTier::Lv);
            }
            "quarry_controller" => {
                let qid = QuarryId(self.next_quarry_id);
                self.next_quarry_id += 1;
                let bounds = QuarryBounds::default_prefab(pos, facing, &self.config);
                self.quarries
                    .insert(qid, GantryQuarry::new(qid, pos, bounds));
                self.topology.place_device(
                    pos,
                    NodeDevice::MachineLoad(MachineLoadState::new(
                        LoadCategory::InductiveMotor,
                        VoltageTier::Mv,
                        18_000.0,
                    )),
                );
                self.topology_dirty = true;
            }
            "deep_bore_drill" => {
                let qid = QuarryId(self.next_quarry_id);
                self.next_quarry_id += 1;
                self.strip_drills
                    .insert(qid, DeepBoreDrill::new(qid, pos, 0.0, -64));
                self.topology.place_device(
                    pos,
                    NodeDevice::MachineLoad(MachineLoadState::new(
                        LoadCategory::InductiveMotor,
                        VoltageTier::Lv,
                        4_800.0,
                    )),
                );
                self.topology_dirty = true;
            }
            "powered_conveyor" => {
                let cid = ConveyorId(self.conveyors.len() as u32 + 1);
                self.conveyors.insert(
                    cid,
                    PoweredConveyorRun::new(cid, pos, facing, 1, ConveyorEndMode::OpenEndDump),
                );
            }
            "level_sensor" => {
                self.sensors.push(LevelSensor::new(
                    pos,
                    SignalChannel::DEFAULT,
                    ir_logistics::SensorCondition::AtOrAbovePercent(80),
                ));
            }
            "pumpjack" => {
                self.next_machine_id += 1;
                self.pumpjacks.insert(pos, Pumpjack::new(id, pos));
                self.topology.place_device(
                    pos,
                    NodeDevice::MachineLoad(MachineLoadState::new(
                        LoadCategory::InductiveMotor,
                        VoltageTier::Mv,
                        4_800.0,
                    )),
                );
                self.topology_dirty = true;
            }
            "coal_liquefaction_unit" => {
                self.next_machine_id += 1;
                self.liquefaction_units
                    .insert(pos, CoalLiquefactionUnit::new(id, pos));
            }
            "distillation_refinery" => {
                self.next_machine_id += 1;
                self.refineries
                    .insert(pos, DistillationRefinery::new(id, pos));
            }
            "gas_turbine" => {
                self.next_machine_id += 1;
                self.gas_turbines
                    .insert(pos, GasTurbineGenerator::new(id, pos));
                self.topology.place_device(
                    pos,
                    NodeDevice::Alternator(AlternatorState::new(
                        VoltageTier::Mv,
                        GasTurbineGenerator::RATED_OUTPUT_W,
                    )),
                );
                self.topology_dirty = true;
            }
            "nuclear_reactor" => {
                self.next_machine_id += 1;
                self.nuclear_reactors
                    .insert(pos, NuclearFissionReactor::new(id, pos));
                self.topology.place_device(
                    pos,
                    NodeDevice::Alternator(AlternatorState::new(
                        VoltageTier::Hv,
                        NuclearFissionReactor::RATED_THERMAL_W,
                    )),
                );
                self.topology_dirty = true;
            }
            "traction_substation" => {
                let sid = self.substations.len() as u32 + 1;
                self.substations
                    .insert(pos, TractionSubstation::new(sid, pos, 4_000_000.0));
            }
            "catenary_mast" => {
                self.catenary_masts.push(CatenaryMast {
                    pos,
                    track_layer: if cfg!(feature = "create") {
                        TrackLayerKind::CreateHorizonTrack
                    } else {
                        TrackLayerKind::IrBaselineTrack
                    },
                    substation_id: 1,
                    coverage_radius_blocks: 48,
                });
            }
            "electrified_fence" => {
                self.fences.insert(
                    pos,
                    ElectrifiedFence {
                        pos,
                        voltage_v: 240.0,
                        energized: true,
                    },
                );
            }
            "automated_turret" => {
                self.turrets.insert(pos, AutomatedTurret::new(pos));
            }
            "roboport" => {
                let rid = self.roboports.len() as u32 + 1;
                self.roboports
                    .insert(pos, Roboport::stationary(rid, pos, DroneTier::SteelAge3, 4));
            }
            "charging_pad" => {
                self.charging_pads.insert(pos, ChargingPad::new(pos));
            }
            "rocket_silo" => {
                self.next_machine_id += 1;
                self.rocket_silos.insert(
                    pos,
                    RocketSilo::new(id, pos, RocketPayload::MannedOrbitalCapsule),
                );
            }
            "earth_landing_pad" => {
                let pid = self.landing_pads.len() as u32 + 1;
                self.landing_pads.insert(pos, EarthLandingPad::new(pid, pos));
            }
            "fusion_reactor" => {
                self.next_machine_id += 1;
                self.fusion_reactors
                    .insert(pos, Helium3FusionReactor::new(id, pos));
                self.topology.place_device(
                    pos,
                    NodeDevice::Alternator(AlternatorState::new(
                        VoltageTier::Ehv,
                        Helium3FusionReactor::RATED_OUTPUT_W,
                    )),
                );
                self.topology_dirty = true;
            }
            _ => {}
        }
    }

    fn insert_machine(
        &mut self,
        pos: BlockPos,
        kind: MachineKind,
        category: LoadCategory,
        tier: VoltageTier,
    ) {
        let id = MachineId(self.next_machine_id);
        self.next_machine_id += 1;
        let machine = ProcessingMachine::new(id, pos, kind, MachineScale::Benchtop1x1);
        let power_w = machine.requested_power_w();
        self.machines.insert(pos, machine);
        self.topology.place_device(
            pos,
            NodeDevice::MachineLoad(MachineLoadState::new(category, tier, power_w)),
        );
        self.topology_dirty = true;
    }

    pub fn on_block_removed(&mut self, pos: BlockPos) {
        self.placed_blocks.remove(&pos);
        self.topology.remove_block(pos);
        self.boilers.remove(&pos);
        self.machines.remove(&pos);
        self.pumpjacks.remove(&pos);
        self.liquefaction_units.remove(&pos);
        self.refineries.remove(&pos);
        self.gas_turbines.remove(&pos);
        self.nuclear_reactors.remove(&pos);
        self.substations.remove(&pos);
        self.fences.remove(&pos);
        self.turrets.remove(&pos);
        self.roboports.remove(&pos);
        self.charging_pads.remove(&pos);
        self.rocket_silos.remove(&pos);
        self.landing_pads.remove(&pos);
        self.fusion_reactors.remove(&pos);
        self.quarries.retain(|_, q| q.controller_pos != pos);
        self.strip_drills.retain(|_, d| d.origin != pos);
        self.conveyors.retain(|_, c| c.origin != pos);
        self.topology_dirty = true;
        self.dirty_save = true;
    }

    /// Manually pours `1,000 mB` of Water from a vanilla Water Bucket into a Boiler, Ore Washer,
    /// or Nuclear Reactor so players can operate early-game fluid machines without pipes!
    pub fn try_fill_water_bucket(&mut self, pos: BlockPos) -> Option<String> {
        let water = FluidStack::new(fluids::water(), 1_000);
        if let Some(boiler) = self.boilers.get_mut(&pos) {
            let added = boiler.water_tank.insert(&water);
            if added > 0 {
                self.dirty_save = true;
                return Some(format!(
                    "Coal Steam Boiler water: {}/{} mB",
                    boiler.water_tank.amount_mb(),
                    boiler.water_tank.capacity_mb()
                ));
            }
        }
        if let Some(machine) = self.machines.get_mut(&pos)
            && machine.kind == MachineKind::OreWasher
        {
            let added = machine.fluid_tank.insert(&water);
            if added > 0 {
                self.dirty_save = true;
                return Some(format!(
                    "Ore Washer water: {}/{} mB",
                    machine.fluid_tank.amount_mb(),
                    machine.fluid_tank.capacity_mb()
                ));
            }
        }
        if let Some(reactor) = self.nuclear_reactors.get_mut(&pos) {
            let added = reactor.coolant_tank.insert(&water);
            if added > 0 {
                self.dirty_save = true;
                return Some(format!(
                    "Nuclear Reactor coolant: {}/{} mB",
                    reactor.coolant_tank.amount_mb(),
                    reactor.coolant_tank.capacity_mb()
                ));
            }
        }
        None
    }

    pub fn wrench_interact(&mut self, pos: BlockPos) -> Option<String> {
        if let Some(&nid) = self.grid.graph.pos_to_node.get(&pos)
            && let Some(node) = self.grid.node_mut(nid)
        {
            match &mut node.device {
                NodeDevice::BreakerPanel(panel) => {
                    let c = panel.primary_circuit_mut();
                    self.dirty_save = true;
                    if c.tripped {
                        c.reset();
                        return Some(format!("Reset Breaker Panel at {pos} ({:.0} A)", c.rated_amps));
                    } else {
                        c.closed = !c.closed;
                        return Some(format!(
                            "Toggled Breaker Panel at {pos} -> {}",
                            if c.closed { "CLOSED" } else { "OPEN" }
                        ));
                    }
                }
                NodeDevice::DisconnectSwitch(sw) => {
                    sw.closed = !sw.closed;
                    self.dirty_save = true;
                    return Some(format!(
                        "Disconnect Switch at {pos} -> {}",
                        if sw.closed { "CLOSED" } else { "LOCKED OPEN" }
                    ));
                }
                _ => {}
            }
        }
        if let Some(machine) = self.machines.get_mut(&pos) {
            machine.service(&mut self.maintenance_queue);
            self.dirty_save = true;
            return Some(format!("Serviced {} at {pos}", machine.kind.as_str()));
        }
        None
    }

    pub fn sample_oil_at(&self, pos: BlockPos, tier: ProspectingTier) -> String {
        let hits = run_prospecting_scan(tier, pos, &self.oil_map);
        match hits.first() {
            Some(best) if best.richness > 0.0 => format!(
                "Oil Survey: {} | Richness {:.1}x | Pressure {:.0}% | {} kB remaining",
                best.basin_name.as_deref().unwrap_or("Local Starter Pocket"),
                best.richness,
                best.pressure * 100.0,
                best.remaining_reserves_mb / 1_000
            ),
            _ => "Oil Survey: Dry strata here — explore further or use Coal Liquefaction!".into(),
        }
    }

    /// Lazily adopts an already-placed `industry_reforged:*` block into `WorldRuntime` (for example,
    /// blocks placed via `/setblock` or before a mod update) and ensures the grid graph is up to date.
    pub fn ensure_block_registered(&mut self, pos: BlockPos, block_path: &str, facing: Direction) {
        let already = self
            .placed_blocks
            .get(&pos)
            .is_some_and(|(p, _)| p == block_path);
        if !already {
            self.on_block_placed(pos, block_path, facing);
        }
        if self.topology_dirty {
            self.grid = GridNetwork::from_graph(self.topology.build());
            self.topology_dirty = false;
        }
    }

    pub fn inspect_position(&self, pos: BlockPos) -> String {
        if let Some(boiler) = self.boilers.get(&pos) {
            let hint = if boiler.water_tank.amount_mb() == 0 {
                " | Fill with Water Bucket (click or put in slot)"
            } else if boiler.burn_ticks_remaining == 0 && boiler.fuel_inv.is_empty() {
                " | Load Coal/Charcoal in slots 1-3"
            } else {
                ""
            };
            return format!(
                "Coal Steam Boiler | {:.0}°C | Water {}/{} mB | Steam {}/{} mB | Output {:.0} W{}",
                boiler.temperature_c,
                boiler.water_tank.amount_mb(),
                boiler.water_tank.capacity_mb(),
                boiler.steam_tank.amount_mb(),
                boiler.steam_tank.capacity_mb(),
                boiler.shaft_power_output_w,
                hint
            );
        }
        if let Some(machine) = self.machines.get(&pos) {
            let mut power_part = "Unpowered (connect LV/MV wire + Alternator)".to_string();
            if let Some(&node_id) = self.grid.graph.pos_to_node.get(&pos)
                && let Some(node) = self.grid.node(node_id)
                && let NodeDevice::MachineLoad(load) = &node.device
            {
                let mode_str = match load.terminal_mode {
                    ir_grid::CurrentMode::Ac { frequency_hz, .. } => {
                        format!("AC {frequency_hz:.1} Hz")
                    }
                    ir_grid::CurrentMode::Dc => "DC".to_string(),
                    ir_grid::CurrentMode::Unpowered => "OFF".to_string(),
                };
                power_part = format!(
                    "{:.0} V | {:.0} W | {} | Speed {:.0}%{}",
                    load.terminal_voltage_v,
                    load.supplied_power_w,
                    mode_str,
                    load.effective_speed * 100.0,
                    if load.wrong_mode_stuttering {
                        " [WRONG AC/DC MODE!]"
                    } else {
                        ""
                    }
                );
            }
            let fluid_part = if matches!(
                machine.kind,
                MachineKind::OreWasher | MachineKind::ChemicalLeacher
            ) {
                format!(
                    " | Fluid {}/{} mB",
                    machine.fluid_tank.amount_mb(),
                    machine.fluid_tank.capacity_mb()
                )
            } else {
                String::new()
            };
            return format!(
                "{} | Progress {} ticks | {}{}",
                machine.kind.as_str(),
                machine.progress_ticks,
                power_part,
                fluid_part
            );
        }
        if let Some(&node_id) = self.grid.graph.pos_to_node.get(&pos)
            && let Some(node) = self.grid.node(node_id)
        {
            match &node.device {
                NodeDevice::MachineLoad(load) => {
                    let mode_str = match load.terminal_mode {
                        ir_grid::CurrentMode::Ac { frequency_hz, .. } => {
                            format!("AC {frequency_hz:.1} Hz")
                        }
                        ir_grid::CurrentMode::Dc => "DC".to_string(),
                        ir_grid::CurrentMode::Unpowered => "OFF".to_string(),
                    };
                    return format!(
                        "{:.0} V | {:.0} W | {} | Speed {:.0}%{}",
                        load.terminal_voltage_v,
                        load.supplied_power_w,
                        mode_str,
                        load.effective_speed * 100.0,
                        if load.wrong_mode_stuttering {
                            " [WRONG MODE!]"
                        } else {
                            ""
                        }
                    );
                }
                NodeDevice::BreakerPanel(panel) => {
                    let c = panel.primary_circuit();
                    return format!(
                        "Breaker {:.0} A | {:.1} A | {}",
                        c.rated_amps,
                        c.measured_amps,
                        if c.tripped {
                            "TRIPPED"
                        } else if c.closed {
                            "CLOSED"
                        } else {
                            "OPEN"
                        }
                    );
                }
                NodeDevice::DisconnectSwitch(sw) => {
                    return format!(
                        "Disconnect Switch | {}",
                        if sw.closed { "CLOSED" } else { "LOCKED OPEN" }
                    );
                }
                NodeDevice::Alternator(alt) => {
                    return format!(
                        "Alternator {:.0} V AC {:.1} Hz | {:.0}/{:.0} W",
                        alt.nominal_voltage_v,
                        alt.frequency_hz,
                        alt.output_power_w,
                        alt.max_power_w
                    );
                }
                NodeDevice::BatteryBank(bat) => {
                    return format!(
                        "Battery Bank {:.0} V DC | {:.1}/{:.1} Wh ({:.0}%)",
                        bat.nominal_voltage_v,
                        bat.stored_wh,
                        bat.capacity_wh,
                        if bat.capacity_wh > 0.0 {
                            (bat.stored_wh / bat.capacity_wh) * 100.0
                        } else {
                            0.0
                        }
                    );
                }
                _ => return format!("Grid Node {pos} | {:.0} V", node.voltage_v),
            }
        }
        if let Some(jack) = self.pumpjacks.get(&pos) {
            return format!(
                "Oil Pumpjack | Crude {}/{} mB",
                jack.output_tank.amount_mb(),
                jack.output_tank.capacity_mb()
            );
        }
        if let Some(liq) = self.liquefaction_units.get(&pos) {
            return format!(
                "Coal Liquefaction Unit | Steam {}/{} mB | Oil {}/{} mB",
                liq.steam_tank.amount_mb(),
                liq.steam_tank.capacity_mb(),
                liq.oil_tank.amount_mb(),
                liq.oil_tank.capacity_mb()
            );
        }
        if let Some(refinery) = self.refineries.get(&pos) {
            return format!(
                "Distillation Refinery | Crude {} mB | Fuel {} mB | Acid {} mB",
                refinery.crude_in.amount_mb(),
                refinery.refined_fuel_out.amount_mb(),
                refinery.sulfuric_acid_out.amount_mb()
            );
        }
        if let Some(turbine) = self.gas_turbines.get(&pos) {
            return format!(
                "Gas Turbine | Fuel {}/{} mB",
                turbine.fuel_tank.amount_mb(),
                turbine.fuel_tank.capacity_mb()
            );
        }
        if let Some(reactor) = self.nuclear_reactors.get(&pos) {
            return format!(
                "Nuclear Fission Reactor | Coolant {}/{} mB | Temp {:.0}°C",
                reactor.coolant_tank.amount_mb(),
                reactor.coolant_tank.capacity_mb(),
                reactor.core_temp_c
            );
        }
        if let Some(fusion) = self.fusion_reactors.get(&pos) {
            return format!(
                "Helium-3 Fusion Reactor | {:.0} MW | {:.0} MK | Fuel: {}",
                fusion.output_power_w / 1_000_000.0,
                fusion.ignition_temp_mk,
                if fusion.active_ticks_remaining > 0 || !fusion.fuel_inv.is_empty() {
                    "loaded"
                } else {
                    "empty (load Helium-3 Canister)"
                }
            );
        }
        if let Some(silo) = self.rocket_silos.get(&pos) {
            return format!(
                "Rocket Silo | {:.0}% assembled | Fuel {}/{} mB | Status: {:?}",
                silo.assembly_progress() * 100.0,
                silo.fuel_tank.amount_mb(),
                silo.fuel_tank.capacity_mb(),
                silo.status
            );
        }
        if let Some(quarry) = self.quarries.values().find(|q| q.controller_pos == pos) {
            return format!(
                "Gantry Quarry | Phase {:?} | Mined {} blocks",
                quarry.phase, quarry.blocks_mined
            );
        }
        if let Some(drill) = self.strip_drills.values().find(|d| d.origin == pos) {
            return format!(
                "Deep Bore Strip Drill | Y={} | Mined {} blocks",
                drill.cursor_y, drill.blocks_mined
            );
        }
        if let Some((path, _)) = self.placed_blocks.get(&pos) {
            return format!("Industry Reforged: {path} at {pos} (ready)");
        }
        format!("No energized Industry Reforged component at {pos}")
    }

    /// Runs one full authoritative server tick for a live Horizon level:
    /// 1. Auto-restores saved state on first tick of a world epoch.
    /// 2. Syncs inputs FROM Horizon `ITEMS`/`FLUIDS` block-entity containers.
    /// 3. Solves `ir-grid` + ticks boilers/machines/oil/quarries/conveyors/roboports/silos.
    /// 4. Pushes outputs BACK to Horizon `ITEMS`/`FLUIDS`/`ENERGY` block-entity containers.
    /// 5. Applies real entity shock damage & wire fires in-world.
    /// 6. Persists `WorldSnapshot` cleanly to `Holder::Level`.
    pub fn tick_level(&mut self, host: &mut dyn ServerHost, level: LevelRef) {
        // 0. Load saved level state once per world open / epoch.
        let epoch = level.epoch();
        if self.loaded_epoch != Some(epoch) {
            if let Some(snap) = load_world_snapshot(host) {
                self.restore_from_snapshot(snap);
            }
            self.loaded_epoch = Some(epoch);
        }

        self.tick += 1;
        if self.topology_dirty {
            self.grid = GridNetwork::from_graph(self.topology.build());
            self.topology_dirty = false;
        }

        // 1. Pull real player/hopper/belt inputs from Horizon block-entity storage in 1 transaction.
        run_sync_transaction(host, |host, tx| {
            for (&pos, boiler) in &mut self.boilers {
                pull_water_buckets(host, tx, level, pos, &mut boiler.water_tank, 3, 3);
                pull_input_items(host, tx, level, pos, &mut boiler.fuel_inv, 3);
                pull_input_fluid(host, tx, level, pos, &mut boiler.water_tank, 0);
            }
            for (&pos, machine) in &mut self.machines {
                if machine.kind == MachineKind::OreWasher {
                    pull_water_buckets(host, tx, level, pos, &mut machine.fluid_tank, 3, 3);
                }
                pull_input_items(host, tx, level, pos, &mut machine.input_inv, 3);
                if matches!(
                    machine.kind,
                    MachineKind::OreWasher | MachineKind::ChemicalLeacher
                ) {
                    pull_input_fluid(host, tx, level, pos, &mut machine.fluid_tank, 0);
                }
            }
            for (&pos, liq) in &mut self.liquefaction_units {
                pull_input_items(host, tx, level, pos, &mut liq.coal_inv, 5);
                pull_input_fluid(host, tx, level, pos, &mut liq.steam_tank, 0);
            }
            for (&pos, refinery) in &mut self.refineries {
                pull_input_fluid(host, tx, level, pos, &mut refinery.crude_in, 0);
            }
            for (&pos, turbine) in &mut self.gas_turbines {
                pull_input_fluid(host, tx, level, pos, &mut turbine.fuel_tank, 0);
            }
            for (&pos, reactor) in &mut self.nuclear_reactors {
                pull_water_buckets(host, tx, level, pos, &mut reactor.coolant_tank, 3, 3);
                pull_input_items(host, tx, level, pos, &mut reactor.fuel_inv, 3);
                pull_input_fluid(host, tx, level, pos, &mut reactor.coolant_tank, 0);
            }
            for (&pos, silo) in &mut self.rocket_silos {
                pull_input_items(host, tx, level, pos, &mut silo.parts_inv, 9);
                pull_input_fluid(host, tx, level, pos, &mut silo.fuel_tank, 0);
            }
            for (&pos, fusion) in &mut self.fusion_reactors {
                pull_input_items(host, tx, level, pos, &mut fusion.fuel_inv, 5);
            }
        });

        // 2. Tick boilers & dynamically update adjacent standalone Alternator outputs!
        for (&boiler_pos, boiler) in &mut self.boilers {
            let watts = boiler.tick();
            for (_, adj) in boiler_pos.neighbors_6() {
                if let Some(&nid) = self.grid.graph.pos_to_node.get(&adj)
                    && let Some(node) = self.grid.node_mut(nid)
                    && let NodeDevice::Alternator(alt) = &mut node.device
                {
                    alt.max_power_w = watts.max(0.0);
                }
            }
        }
        for turbine in self.gas_turbines.values_mut() {
            let _ = turbine.tick();
        }
        for reactor in self.nuclear_reactors.values_mut() {
            let _ = reactor.tick();
        }
        for fusion in self.fusion_reactors.values_mut() {
            let _ = fusion.tick(true);
        }

        // 3. Solve collapsed electrical grid in O(nodes + edges).
        self.grid.tick_network();
        if let Some(fire) = self.grid.events.wire_fires.last() {
            self.last_alert = Some(format!(
                "FIRE! Edge #{} at {:.0}°C — cut power!",
                fire.edge_id.0, fire.temperature_c
            ));
        } else if let Some(trip) = self.grid.events.breaker_trips.last() {
            self.last_alert = Some(format!(
                "BREAKER TRIPPED at {} ({:?})",
                trip.pos, trip.reason
            ));
        }

        // 4. Tick industrial machines, pumpjacks, refineries, roboports, and silos.
        for (&pos, machine) in &mut self.machines {
            let supply = power_supply_at(&self.grid, pos);
            if machine.tick(self.tick, supply, &self.config, &mut self.maintenance_queue) {
                self.heat_map
                    .emit_activity(pos, machine.requested_power_w() / 1_000_000.0);
            }
        }
        for (&pos, jack) in &mut self.pumpjacks {
            let speed = power_supply_at(&self.grid, pos).speed_ratio;
            jack.tick(speed, &mut self.oil_map);
        }
        for liq in self.liquefaction_units.values_mut() {
            liq.tick(1.0);
        }
        for refinery in self.refineries.values_mut() {
            refinery.tick(1.0);
        }
        for silo in self.rocket_silos.values_mut() {
            let _ = silo.tick(true);
        }
        for roboport in self.roboports.values_mut() {
            let serviced = roboport.dispatch_repairs(true, &mut self.maintenance_queue);
            for ticket in serviced {
                if let Some(m) = self.machines.get_mut(&ticket.pos) {
                    m.wear.service();
                }
            }
        }
        self.heat_map.decay_tick();

        // 5. Force quarry chunks via TicketController & dig real Horizon blocks!
        if let Some(controller) = self.quarry_ticket_controller {
            for quarry in self.quarries.values() {
                let owner = TicketOwner::Block([
                    quarry.controller_pos.x,
                    quarry.controller_pos.y,
                    quarry.controller_pos.z,
                ]);
                for (cx, cz) in quarry.bounds.chunk_coords() {
                    if let Some(chunk) = level.chunk_ref(host, [cx, cz]) {
                        let _ = chunk.set_mod_forced(host, controller, owner, true, false);
                    }
                }
            }
        }
        let mut world_adapter = HorizonLevelMiningWorld::new(host, level);
        for quarry in self.quarries.values_mut() {
            let speed = power_supply_at(&self.grid, quarry.controller_pos).speed_ratio;
            quarry.tick(speed, &mut world_adapter);
        }
        for drill in self.strip_drills.values_mut() {
            let speed = power_supply_at(&self.grid, drill.origin).speed_ratio;
            drill.tick(speed, &mut world_adapter, None);
        }

        // 6. Push ALL produced items, fluids, and energy BACK into Horizon block entities & move belts!
        self.signal_bus.clear();
        run_sync_transaction(host, |host, tx| {
            for (&pos, boiler) in &mut self.boilers {
                push_output_fluid(host, tx, level, pos, &mut boiler.steam_tank, 1);
            }
            for (&pos, machine) in &mut self.machines {
                push_output_items(host, tx, level, pos, &mut machine.output_inv, 3);
                let supplied_w = power_supply_at(&self.grid, pos).speed_ratio * machine.requested_power_w();
                sync_block_energy(host, tx, level, pos, supplied_w);
            }
            for (&pos, jack) in &mut self.pumpjacks {
                push_output_fluid(host, tx, level, pos, &mut jack.output_tank, 0);
            }
            for (&pos, liq) in &mut self.liquefaction_units {
                push_output_fluid(host, tx, level, pos, &mut liq.oil_tank, 1);
            }
            for (&pos, refinery) in &mut self.refineries {
                push_output_items(host, tx, level, pos, &mut refinery.solids_out, 0);
                push_output_fluid(host, tx, level, pos, &mut refinery.refined_fuel_out, 1);
                push_output_fluid(host, tx, level, pos, &mut refinery.sulfuric_acid_out, 2);
            }
            for quarry in self.quarries.values_mut() {
                push_output_items(host, tx, level, quarry.controller_pos, &mut quarry.output_buffer, 0);
            }
            for drill in self.strip_drills.values_mut() {
                push_output_items(host, tx, level, drill.origin, &mut drill.internal_buffer, 0);
            }
            for belt in self.conveyors.values_mut() {
                sync_conveyor_with_world(host, tx, level, belt);
            }
        });

        // 7. Apply real entity shock damage & spawn/extinguish real `minecraft:fire` blocks every 5 ticks!
        if self.tick % 5 == 0 {
            let mut hazard_blocks = Vec::new();
            for (&pos, fence) in &self.fences {
                if fence.energized {
                    hazard_blocks.push((pos, fence.voltage_v, InsulationKind::Bare));
                }
            }
            let mut burning_now = HashSet::new();
            for edge in &self.grid.graph.edges {
                if let Some(from_node) = self.grid.node(edge.from) {
                    if edge.on_fire {
                        burning_now.insert(from_node.pos);
                    }
                    if from_node.voltage_v >= 120.0 && edge.insulation == InsulationKind::Bare {
                        hazard_blocks.push((from_node.pos, from_node.voltage_v, edge.insulation));
                    }
                }
            }
            let extinguished: Vec<BlockPos> = self
                .active_wire_fires
                .difference(&burning_now)
                .copied()
                .collect();
            let burning_vec: Vec<BlockPos> = burning_now.iter().copied().collect();
            apply_live_hazards(host, level, &hazard_blocks, &burning_vec, &extinguished);
            self.active_wire_fires = burning_now;
        }

        // 8. Periodically persist WorldRuntime into Horizon's level SavedData attachment.
        if self.dirty_save || self.tick % 100 == 0 {
            let snap = self.to_snapshot();
            save_world_snapshot(host, &snap);
            self.dirty_save = false;
        }

        // 9. Update client Engineer's Goggles HUD telemetry snapshot.
        let total_gen: f32 = self
            .grid
            .islands
            .iter()
            .map(|i| i.total_generation_capacity_w)
            .sum();
        let total_demand: f32 = self.grid.islands.iter().map(|i| i.total_demand_w).sum();
        let freq = self
            .grid
            .islands
            .iter()
            .map(|i| i.mode.frequency_hz())
            .find(|&f| f > 0.0)
            .unwrap_or(60.0);
        update_hud_snapshot(
            self.grid.islands.len(),
            total_gen,
            total_demand,
            freq,
            self.quarries.len() + self.strip_drills.len(),
            self.maintenance_queue.len(),
            self.last_alert.clone(),
        );
    }
}

fn power_supply_at(grid: &GridNetwork, pos: BlockPos) -> PowerSupply {
    grid.graph
        .pos_to_node
        .get(&pos)
        .and_then(|&nid| grid.node(nid))
        .and_then(|node| match &node.device {
            NodeDevice::MachineLoad(load) => Some(PowerSupply {
                mode: load.terminal_mode,
                speed_ratio: load.effective_speed,
            }),
            _ => None,
        })
        .unwrap_or(PowerSupply::UNPOWERED)
}

/// Real Horizon `LevelRef` implementation of [`MiningWorldView`] for Gantry Quarries and Deep Bore Drills.
struct HorizonLevelMiningWorld<'a> {
    host: &'a mut dyn ServerHost,
    level: LevelRef,
}

impl<'a> HorizonLevelMiningWorld<'a> {
    fn new(host: &'a mut dyn ServerHost, level: LevelRef) -> Self {
        Self { host, level }
    }
}

impl MiningWorldView for HorizonLevelMiningWorld<'_> {
    fn sample_block(&self, pos: BlockPos) -> BlockSample {
        let coords = [pos.x, pos.y, pos.z];
        if !self.level.is_loaded(self.host, coords) {
            return BlockSample::Unloaded;
        }
        let Some(block_key) = self.level.block(self.host, coords) else {
            return BlockSample::Air;
        };
        let id = block_key.id(self.host);
        match id.as_str() {
            "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air" => BlockSample::Air,
            "minecraft:bedrock" => BlockSample::Bedrock,
            "minecraft:lava" => BlockSample::Lava,
            _ => {
                let speed = self
                    .level
                    .block_break_speed(self.host, coords, None)
                    .unwrap_or(1.0);
                if speed <= 0.0 {
                    BlockSample::Bedrock
                } else {
                    let hardness = (1.5 / speed).clamp(0.5, 10.0);
                    BlockSample::Mineable {
                        hardness,
                        drops: vec![ItemStack::new(items::cobblestone(), 1)],
                    }
                }
            }
        }
    }

    fn place_gantry_frame(&mut self, pos: BlockPos) -> bool {
        let Some(frame_state) = self
            .host
            .block_state_id(&format!("{MOD_ID}:gantry_frame"))
        else {
            return false;
        };
        self.level
            .set_block(
                self.host,
                [pos.x, pos.y, pos.z],
                frame_state,
                BlockUpdateFlags::CLIENTS,
            )
            .unwrap_or(false)
    }

    fn break_block(&mut self, pos: BlockPos) -> Vec<ItemStack> {
        let Ok(Some(drops)) = self
            .level
            .destroy_block(self.host, [pos.x, pos.y, pos.z], false, None, true)
        else {
            return Vec::new();
        };
        drops
            .into_iter()
            .map(|stack| {
                let id = stack.item().id(self.host).to_string();
                let count = stack.count() as u32;
                ItemStack::new(ItemId::new(id), count)
            })
            .collect()
    }
}

static GLOBAL_RUNTIME: OnceLock<Mutex<WorldRuntime>> = OnceLock::new();

pub fn runtime() -> &'static Mutex<WorldRuntime> {
    GLOBAL_RUNTIME.get_or_init(|| Mutex::new(WorldRuntime::new()))
}
