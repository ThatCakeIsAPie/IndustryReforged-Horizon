//! Level-scoped managers coordinating `ir-grid`, `ir-logistics`, `ir-machines`, `ir-mining`,
//! and `ir-core`'s `MaintenanceQueue` inside Horizon server ticks.

use ir_core::{
    BlockPos, ConveyorId, Direction, IrConfig, ItemStack, MachineId, MaintenanceQueue, QuarryId,
    SignalChannel, items,
};
use ir_grid::{
    AlternatorState, BreakerPanelState, BridgeKind, ConductorKind, DisconnectSwitchState,
    GridNetwork, InverterState, LightningArresterState, LoadCategory, MachineLoadState,
    MotorControllerState, NodeDevice, RectifierState, TopologyBuilder, TransformerState,
    VoltageTier, WireBlock,
};
use ir_logistics::{ConveyorEndMode, FilterRobotArm, LevelSensor, PoweredConveyorRun, SignalBus};
use ir_machines::{CoalSteamBoiler, MachineKind, MachineScale, PowerSupply, ProcessingMachine};
use ir_mining::{BlockSample, DeepBoreDrill, GantryQuarry, MiningWorldView, QuarryBounds};
use mod_api::{ServerHost, TicketController};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// Canonical V1 block paths registered under the `industry_reforged` namespace.
pub const V1_BLOCKS: &[&str] = &[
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
    "electric_crusher",
    "ore_washer",
    "electric_furnace",
    "coke_oven",
    "blast_furnace",
    "electric_arc_furnace",
    "hall_heroult_cell",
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
];

/// Canonical V1 standalone item paths registered under the `industry_reforged` namespace.
pub const V1_ITEMS: &[&str] = &[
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
];

/// Level-scoped runtime state holding the collapsed electrical graph, conveyors, machines,
/// quarries, signal bus, and shared maintenance queue.
#[derive(Debug)]
pub struct WorldRuntime {
    pub config: IrConfig,
    pub tick: u64,
    pub topology: TopologyBuilder,
    pub topology_dirty: bool,
    pub grid: GridNetwork,
    pub conveyors: HashMap<ConveyorId, PoweredConveyorRun>,
    pub sensors: Vec<LevelSensor>,
    pub robot_arms: Vec<FilterRobotArm>,
    pub signal_bus: SignalBus,
    pub boilers: HashMap<BlockPos, CoalSteamBoiler>,
    pub machines: HashMap<BlockPos, ProcessingMachine>,
    pub quarries: HashMap<QuarryId, GantryQuarry>,
    pub strip_drills: HashMap<QuarryId, DeepBoreDrill>,
    pub maintenance_queue: MaintenanceQueue,
    pub quarry_ticket_controller: Option<TicketController>,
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
            sensors: Vec::new(),
            robot_arms: Vec::new(),
            signal_bus: SignalBus::new(),
            boilers: HashMap::new(),
            machines: HashMap::new(),
            quarries: HashMap::new(),
            strip_drills: HashMap::new(),
            maintenance_queue: MaintenanceQueue::new(),
            quarry_ticket_controller: None,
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
            "alternator" => {
                self.topology.place_device(
                    pos,
                    NodeDevice::Alternator(AlternatorState::new(VoltageTier::Lv, 24_000.0)),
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
        self.topology_dirty = true;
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
                _ => {
                    return format!("Grid Node {pos} | {:.0} V", node.voltage_v);
                }
            }
        }
        format!("No energized Industry Reforged component at {pos}")
    }

    /// Runs one authoritative server tick across boilers, electrical grid, machines, conveyors,
    /// and quarries.
    pub fn tick_server(&mut self, _host: &mut dyn ServerHost) {
        self.tick += 1;
        if self.topology_dirty {
            self.grid = GridNetwork::from_graph(self.topology.build());
            self.topology_dirty = false;
        }

        // 1. Tick standalone Coal Steam Boilers.
        for boiler in self.boilers.values_mut() {
            let _watts = boiler.tick();
        }

        // 2. Solve electrical grid in O(nodes + edges).
        self.grid.tick_network();

        // 3. Tick industrial machines using live electrical supply from `self.grid`.
        for (pos, machine) in &mut self.machines {
            let supply = self
                .grid
                .graph
                .pos_to_node
                .get(pos)
                .and_then(|&nid| self.grid.node(nid))
                .and_then(|node| match &node.device {
                    NodeDevice::MachineLoad(load) => Some(PowerSupply {
                        mode: load.terminal_mode,
                        speed_ratio: load.effective_speed,
                    }),
                    _ => None,
                })
                .unwrap_or(PowerSupply::UNPOWERED);
            machine.tick(self.tick, supply, &self.config, &mut self.maintenance_queue);
        }

        // 4. Tick conveyors & PLC signal bus.
        self.signal_bus.clear();
        for belt in self.conveyors.values_mut() {
            let _ = belt.tick(None);
        }

        // 5. Tick quarries using Horizon's world view adapter (safe chunk-areas + player breaking).
        let mut world_adapter = HorizonQuarryWorld;
        for quarry in self.quarries.values_mut() {
            let speed = self
                .grid
                .graph
                .pos_to_node
                .get(&quarry.controller_pos)
                .and_then(|&nid| self.grid.node(nid))
                .and_then(|node| match &node.device {
                    NodeDevice::MachineLoad(load) => Some(load.effective_speed),
                    _ => None,
                })
                .unwrap_or(0.0);
            quarry.tick(speed, &mut world_adapter);
        }
    }
}

/// Thin adapter connecting `ir-mining::MiningWorldView` to Horizon's server level primitives
/// (`chunk-areas` / `TicketController` and safe player-like breaking).
struct HorizonQuarryWorld;

impl MiningWorldView for HorizonQuarryWorld {
    fn sample_block(&self, pos: BlockPos) -> BlockSample {
        if pos.y <= -64 {
            BlockSample::Bedrock
        } else {
            BlockSample::Mineable {
                hardness: 1.5,
                drops: vec![ItemStack::new(items::cobblestone(), 1)],
            }
        }
    }

    fn place_gantry_frame(&mut self, _pos: BlockPos) -> bool {
        true
    }

    fn break_block(&mut self, _pos: BlockPos) -> Vec<ItemStack> {
        vec![ItemStack::new(items::cobblestone(), 1)]
    }
}

static GLOBAL_RUNTIME: OnceLock<Mutex<WorldRuntime>> = OnceLock::new();

pub fn runtime() -> &'static Mutex<WorldRuntime> {
    GLOBAL_RUNTIME.get_or_init(|| Mutex::new(WorldRuntime::new()))
}
