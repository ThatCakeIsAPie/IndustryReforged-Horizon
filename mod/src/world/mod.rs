//! Unified level-scoped runtime coordinating all 10 Industry Reforged simulation crates
//! (V1 Electrical/Logistics/Machines/Mining + V2 Oil/Rail/Raids/Roboports + V3 Space/Fusion)
//! with live Horizon `LevelRef` block reading/writing and `TicketController` chunkloading.

use crate::client::update_hud_snapshot;
use ir_core::{
    BlockPos, ConveyorId, Direction, IrConfig, ItemId, ItemStack, MOD_ID, MachineId,
    MaintenanceQueue, QuarryId, SignalChannel, items,
};
use ir_grid::{
    AlternatorState, BatteryBankState, BreakerPanelState, BridgeKind, ConductorKind,
    DisconnectSwitchState, GridNetwork, InsulationKind, InverterState, LightningArresterState,
    LoadCategory, MachineLoadState, MotorControllerState, NodeDevice, RectifierState,
    ShockProtection, SynchroscopeState, TopologyBuilder, TransformerState, VoltageTier, WireBlock,
    evaluate_shock_hazard,
};
use ir_logistics::{
    ConveyorEndMode, FilterRobotArm, LevelSensor, PoweredConveyorRun, SignalBus, VacuumItemPipe,
};
use ir_machines::{
    CoalSteamBoiler, GasTurbineGenerator, MachineKind, MachineScale, NuclearFissionReactor,
    PowerSupply, ProcessingMachine,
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
use mod_api::{BlockUpdateFlags, LevelRef, ServerHost, TicketController, TicketOwner};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// Complete V1 + V2 + V3 block registry under `industry_reforged:`.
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

/// Authoritative world runtime state holding all Industry Reforged systems.
#[derive(Debug)]
pub struct WorldRuntime {
    pub config: IrConfig,
    pub tick: u64,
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

    pub fn on_block_placed(&mut self, pos: BlockPos, block_path: &str, facing: Direction) {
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
        self.topology_dirty = true;
    }

    /// Evaluates shock hazard when an entity steps on `pos` (bare/damaged wire or electrified fence).
    pub fn check_step_shock(&mut self, pos: BlockPos) -> Option<String> {
        if let Some(fence) = self.fences.get(&pos) {
            let dmg = fence.contact_damage_hearts();
            if dmg > 0.0 {
                let msg = format!("SHOCK! Electrified Fence ({:.0} V) — {dmg:.1} hearts", fence.voltage_v);
                self.last_alert = Some(msg.clone());
                return Some(msg);
            }
        }
        if let Some(&nid) = self.grid.graph.pos_to_node.get(&pos)
            && let Some(node) = self.grid.node(nid)
            && let Some(hazard) =
                evaluate_shock_hazard(node.voltage_v, InsulationKind::Bare, ShockProtection::None)
        {
            let msg = format!(
                "SHOCK! {:.0} V exposed conductor ({:.1} hearts{})",
                hazard.voltage_v,
                hazard.hearts_damage,
                if hazard.sets_fire { ", IGNITED!" } else { "" }
            );
            self.last_alert = Some(msg.clone());
            return Some(msg);
        }
        None
    }

    /// Toggles a Disconnect Switch, resets a tripped Breaker Panel, or services a worn machine at `pos`.
    pub fn wrench_interact(&mut self, pos: BlockPos) -> Option<String> {
        if let Some(&nid) = self.grid.graph.pos_to_node.get(&pos)
            && let Some(node) = self.grid.node_mut(nid)
        {
            match &mut node.device {
                NodeDevice::BreakerPanel(panel) => {
                    let c = panel.primary_circuit_mut();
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
            return Some(format!("Serviced {} at {pos}", machine.kind.as_str()));
        }
        None
    }

    /// Samples the subsurface oil reservoir at `pos` (Core Sampler / Radar Survey Tower).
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

    /// Formats a live Multimeter / Engineer's Goggles telemetry string for `pos`.
    pub fn inspect_position(&self, pos: BlockPos) -> String {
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
                NodeDevice::Alternator(alt) => {
                    return format!(
                        "Alternator {:.0} V AC {:.1} Hz | {:.0}/{:.0} W",
                        alt.nominal_voltage_v,
                        alt.frequency_hz,
                        alt.output_power_w,
                        alt.max_power_w
                    );
                }
                _ => return format!("Grid Node {pos} | {:.0} V", node.voltage_v),
            }
        }
        if let Some(silo) = self.rocket_silos.get(&pos) {
            return format!(
                "Rocket Silo | {:.0}% assembled | Status: {:?}",
                silo.assembly_progress() * 100.0,
                silo.status
            );
        }
        format!("No energized Industry Reforged component at {pos}")
    }

    /// Runs one authoritative server tick for a live Horizon level (with real chunk forcing and
    /// real block breaking/placing for Gantry Quarries and Deep Bore Drills!).
    pub fn tick_level(&mut self, host: &mut dyn ServerHost, level: LevelRef) {
        self.tick += 1;
        if self.topology_dirty {
            self.grid = GridNetwork::from_graph(self.topology.build());
            self.topology_dirty = false;
        }

        // 1. Tick generators (Coal Boiler, Gas Turbine, Nuclear Reactor, He-3 Fusion).
        for boiler in self.boilers.values_mut() {
            let _ = boiler.tick();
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

        // 2. Solve collapsed electrical grid in O(nodes + edges).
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

        // 3. Tick V1/V2 processing machines + pumpjacks + refineries + rocket silos.
        for (pos, machine) in &mut self.machines {
            let supply = power_supply_at(&self.grid, *pos);
            if machine.tick(self.tick, supply, &self.config, &mut self.maintenance_queue) {
                self.heat_map
                    .emit_activity(*pos, machine.requested_power_w() / 1_000_000.0);
            }
        }
        for (pos, jack) in &mut self.pumpjacks {
            let speed = power_supply_at(&self.grid, *pos).speed_ratio;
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

        // 4. Tick Roboport automated maintenance dispatch + Heat Map decay.
        for roboport in self.roboports.values_mut() {
            let serviced = roboport.dispatch_repairs(true, &mut self.maintenance_queue);
            for ticket in serviced {
                if let Some(m) = self.machines.get_mut(&ticket.pos) {
                    m.wear.service();
                }
            }
        }
        self.heat_map.decay_tick();

        // 5. Tick conveyors.
        self.signal_bus.clear();
        for belt in self.conveyors.values_mut() {
            let _ = belt.tick(None);
        }

        // 6. Force quarry chunks via TicketController and tick Gantry Quarries & Deep Bore Drills
        //    against the REAL Horizon LevelRef!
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

        // 7. Update client Goggles HUD telemetry snapshot.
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

/// Real Horizon `LevelRef` implementation of [`MiningWorldView`] for Gantry Quarries and Deep Bore
/// Drills: inspects real loaded blocks, places real `industry_reforged:gantry_frame` blocks, and
/// breaks real blocks via `LevelRef::destroy_block`.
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
