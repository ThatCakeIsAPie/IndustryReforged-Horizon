use crate::devices::{
    BreakerCircuit, BridgeKind, LoadCategory, NodeDevice,
};
use crate::physics::{
    AMBIENT_TEMP_C, CurrentMode, NOMINAL_FREQUENCY_HZ, WIRE_IGNITION_TEMP_C,
};
use crate::topology::{CollapsedGraph, GraphEdge};
use ir_core::{
    BreakerTrippedEvent, EdgeId, GridEventLog, IslandId, NodeId, TripReason, WireFireEvent,
};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};

/// Live summary of a solved connected electrical island (exposed to Goggles HUD & Multimeter).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IslandSnapshot {
    pub id: IslandId,
    pub mode: CurrentMode,
    pub source_voltage_v: f32,
    pub total_generation_capacity_w: f32,
    pub total_demand_w: f32,
    pub total_line_loss_w: f32,
    pub has_grounded_arrester: bool,
    pub node_count: usize,
    pub edge_count: usize,
}

/// Live electrical simulation running in `O(nodes + edges)` per tick over a [`CollapsedGraph`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GridNetwork {
    pub graph: CollapsedGraph,
    pub tick: u64,
    pub nominal_hz: f32,
    pub islands: Vec<IslandSnapshot>,
    pub events: GridEventLog,
    /// Optional pending lightning surge injections for the next tick: `(edge_id, surge_amps)`.
    pending_lightning: Vec<(EdgeId, f32)>,
    /// Precomputed adjacency list (`node_index -> Vec<edge_index>`) rebuilt lazily.
    #[serde(skip)]
    adjacency: Vec<Vec<usize>>,
}

impl GridNetwork {
    pub fn from_graph(graph: CollapsedGraph) -> Self {
        let mut net = Self {
            graph,
            tick: 0,
            nominal_hz: NOMINAL_FREQUENCY_HZ,
            islands: Vec::new(),
            events: GridEventLog::new(),
            pending_lightning: Vec::new(),
            adjacency: Vec::new(),
        };
        net.rebuild_adjacency();
        net
    }

    pub fn rebuild_adjacency(&mut self) {
        let n = self.graph.nodes.len();
        self.adjacency = vec![Vec::new(); n];
        for (edge_idx, edge) in self.graph.edges.iter().enumerate() {
            self.adjacency[edge.from.0 as usize].push(edge_idx);
            self.adjacency[edge.to.0 as usize].push(edge_idx);
        }
    }

    pub fn node(&self, id: NodeId) -> Option<&crate::topology::GraphNode> {
        self.graph.nodes.get(id.0 as usize)
    }

    pub fn node_mut(&mut self, id: NodeId) -> Option<&mut crate::topology::GraphNode> {
        self.graph.nodes.get_mut(id.0 as usize)
    }

    pub fn edge(&self, id: EdgeId) -> Option<&GraphEdge> {
        self.graph.edges.get(id.0 as usize)
    }

    pub fn edge_mut(&mut self, id: EdgeId) -> Option<&mut GraphEdge> {
        self.graph.edges.get_mut(id.0 as usize)
    }

    /// Injects a thunderstorm lightning transient onto a specific wire edge.
    ///
    /// Evaluated on the next [`tick_network`](Self::tick_network): if a grounded
    /// `LightningArrester` sits on the struck island, the surge is shunted cleanly to ground;
    /// otherwise downstream breakers trip and unprotected edges heat past ignition.
    pub fn inject_lightning_strike(&mut self, edge_id: EdgeId, surge_amps: f32) {
        self.pending_lightning.push((edge_id, surge_amps.max(0.0)));
    }

    /// Advances the entire electrical simulation by one game tick (`1/20 s`) in `O(nodes + edges)`.
    pub fn tick_network(&mut self) {
        self.tick += 1;
        if self.adjacency.len() != self.graph.nodes.len() {
            self.rebuild_adjacency();
        }

        // Reset per-tick edge electrical measurements (preserve `temp_c` and `on_fire`!).
        for edge in &mut self.graph.edges {
            edge.current_amps = 0.0;
            edge.voltage_drop_v = 0.0;
            edge.power_loss_w = 0.0;
        }
        for node in &mut self.graph.nodes {
            node.voltage_v = 0.0;
        }

        // 1. Discover connected conducting wire islands (open breakers & open disconnects split islands).
        let node_count = self.graph.nodes.len();
        let mut node_island: Vec<Option<usize>> = vec![None; node_count];
        let mut island_nodes: Vec<Vec<usize>> = Vec::new();
        let mut island_edges: Vec<Vec<usize>> = Vec::new();

        for start in 0..node_count {
            if node_island[start].is_some() {
                continue;
            }
            if !self.is_node_conducting(start) {
                // Non-conducting switch node stands isolated so downstream stays unpowered.
                let id = island_nodes.len();
                node_island[start] = Some(id);
                island_nodes.push(vec![start]);
                island_edges.push(Vec::new());
                continue;
            }

            let id = island_nodes.len();
            let mut queue = VecDeque::new();
            let mut nodes_in_island = Vec::new();
            let mut edges_in_island = Vec::new();
            let mut seen_edges = HashMap::<usize, ()>::new();

            node_island[start] = Some(id);
            queue.push_back(start);

            while let Some(u) = queue.pop_front() {
                nodes_in_island.push(u);
                for &edge_idx in &self.adjacency[u] {
                    let edge = &self.graph.edges[edge_idx];
                    let v = if edge.from.0 as usize == u {
                        edge.to.0 as usize
                    } else {
                        edge.from.0 as usize
                    };
                    if !self.is_node_conducting(v) {
                        continue;
                    }
                    if seen_edges.insert(edge_idx, ()).is_none() {
                        edges_in_island.push(edge_idx);
                    }
                    if node_island[v].is_none() {
                        node_island[v] = Some(id);
                        queue.push_back(v);
                    }
                }
            }

            island_nodes.push(nodes_in_island);
            island_edges.push(edges_in_island);
        }

        let island_count = island_nodes.len();
        // Virtual injections from upstream 2-port bridges into secondary islands:
        // `(voltage_v, mode, max_power_w, source_node_idx, is_vfd_regulated, vfd_speed)`.
        let mut bridge_sources: Vec<Vec<(f32, CurrentMode, f32, usize, bool, f32)>> =
            vec![Vec::new(); island_count];
        // Virtual loads drawn by downstream 2-port bridges on primary islands:
        // `(primary_node_idx, requested_power_w)`.
        let mut bridge_demands: Vec<Vec<(usize, f32)>> = vec![Vec::new(); island_count];

        // Estimate downstream island demand so upstream islands know how much power flows across
        // transformers/rectifiers/inverters/VFDs.
        let mut direct_island_demand = vec![0.0_f32; island_count];
        for (isl, nodes) in island_nodes.iter().enumerate() {
            let mut demand = 0.0;
            for &ni in nodes {
                if let NodeDevice::MachineLoad(load) = &self.graph.nodes[ni].device {
                    demand += load.requested_power_w.max(0.0);
                }
            }
            direct_island_demand[isl] = demand;
        }

        // Propagate demands backward across bridges (up to 4 hops handles LV->MV->LV->Rectifier->VFD).
        let mut total_downstream_demand = direct_island_demand.clone();
        for _ in 0..4 {
            for bridge in &self.graph.bridges {
                let p_isl = node_island[bridge.primary.0 as usize].unwrap();
                let s_isl = node_island[bridge.secondary.0 as usize].unwrap();
                if p_isl == s_isl {
                    continue;
                }
                let reflected = match &bridge.kind {
                    BridgeKind::Transformer(t) => {
                        let d = total_downstream_demand[s_isl].min(t.max_power_w);
                        if t.efficiency > 0.0 { d / t.efficiency } else { d }
                    }
                    BridgeKind::Rectifier(r) => {
                        let d = total_downstream_demand[s_isl].min(r.max_power_w);
                        if r.efficiency > 0.0 { d / r.efficiency } else { d }
                    }
                    BridgeKind::Inverter(inv) => {
                        let d = total_downstream_demand[s_isl].min(inv.max_power_w);
                        if inv.efficiency > 0.0 { d / inv.efficiency } else { d }
                    }
                    BridgeKind::MotorController(vfd) => {
                        if vfd.plc_enabled {
                            (total_downstream_demand[s_isl] * vfd.speed_dial).min(vfd.max_power_w)
                        } else {
                            0.0
                        }
                    }
                    BridgeKind::Synchroscope(_) => 0.0,
                };
                if reflected > 0.0 {
                    total_downstream_demand[p_isl] =
                        total_downstream_demand[p_isl].max(direct_island_demand[p_isl] + reflected);
                }
            }
        }

        // Multi-pass island solve so multi-stage chains (e.g. Battery -> Inverter -> Step-Up -> MV Line -> Step-Down -> Rectifier -> Cell)
        // settle in a single tick!
        let mut snapshots = vec![
            IslandSnapshot {
                id: IslandId(0),
                mode: CurrentMode::Unpowered,
                source_voltage_v: 0.0,
                total_generation_capacity_w: 0.0,
                total_demand_w: 0.0,
                total_line_loss_w: 0.0,
                has_grounded_arrester: false,
                node_count: 0,
                edge_count: 0,
            };
            island_count
        ];

        // Track whether each island is VFD-regulated (smooths voltage/frequency fluctuations).
        let mut island_vfd_speed: Vec<Option<f32>> = vec![None; island_count];

        // Compute lightning strikes per island first so we know which islands were struck this tick.
        let strikes = std::mem::take(&mut self.pending_lightning);
        let mut island_lightning_surge: HashMap<usize, f32> = HashMap::new();
        for (edge_id, surge_amps) in strikes {
            if let Some(edge) = self.graph.edges.get(edge_id.0 as usize)
                && let Some(isl) = node_island[edge.from.0 as usize]
            {
                let entry = island_lightning_surge.entry(isl).or_insert(0.0);
                *entry = entry.max(surge_amps);
            }
        }

        // Run 4 propagation passes to converge arbitrarily deep converter chains in 1 tick.
        let passes = if self.graph.bridges.is_empty() { 1 } else { 4 };
        for pass in 0..passes {
            let is_final_pass = pass + 1 == passes;

            // Clear per-pass edge/node values before solving.
            for edge in &mut self.graph.edges {
                edge.current_amps = 0.0;
                edge.voltage_drop_v = 0.0;
                edge.power_loss_w = 0.0;
            }
            for node in &mut self.graph.nodes {
                node.voltage_v = 0.0;
            }

            // Compute bridge demands on primary islands from current downstream requirements.
            for demands in &mut bridge_demands {
                demands.clear();
            }
            for bridge in &self.graph.bridges {
                let p_isl = node_island[bridge.primary.0 as usize].unwrap();
                let s_isl = node_island[bridge.secondary.0 as usize].unwrap();
                if p_isl == s_isl {
                    continue;
                }
                let reflected = match &bridge.kind {
                    BridgeKind::Transformer(t) => {
                        if t.dc_saturated {
                            // DC core saturation draws heavy magnetizing fault current on primary.
                            t.max_power_w * 0.25
                        } else {
                            let d = total_downstream_demand[s_isl].min(t.max_power_w);
                            if t.efficiency > 0.0 { d / t.efficiency } else { d }
                        }
                    }
                    BridgeKind::Rectifier(r) => {
                        let d = total_downstream_demand[s_isl].min(r.max_power_w);
                        if r.efficiency > 0.0 { d / r.efficiency } else { d }
                    }
                    BridgeKind::Inverter(inv) => {
                        let d = total_downstream_demand[s_isl].min(inv.max_power_w);
                        if inv.efficiency > 0.0 { d / inv.efficiency } else { d }
                    }
                    BridgeKind::MotorController(vfd) => {
                        if vfd.plc_enabled {
                            (total_downstream_demand[s_isl] * vfd.speed_dial).min(vfd.max_power_w)
                        } else {
                            0.0
                        }
                    }
                    BridgeKind::Synchroscope(_) => 0.0,
                };
                if reflected > 0.0 {
                    bridge_demands[p_isl].push((bridge.primary.0 as usize, reflected));
                }
            }

            // Solve every island.
            for isl in 0..island_count {
                let nodes = &island_nodes[isl];
                let edges = &island_edges[isl];

                let (
                    mode,
                    source_voltage_v,
                    total_gen_w,
                    root_source_node,
                    has_grounded_arrester,
                    out_of_phase_fault,
                ) = self.inspect_island_sources(nodes, &bridge_sources[isl]);

                // Collect node demands in this island.
                let mut node_demand_w: HashMap<usize, f32> = HashMap::new();
                let mut total_demand_w = 0.0_f32;
                for &ni in nodes {
                    if let NodeDevice::MachineLoad(load) = &self.graph.nodes[ni].device {
                        let req = load.requested_power_w.max(0.0);
                        *node_demand_w.entry(ni).or_insert(0.0) += req;
                        total_demand_w += req;
                    }
                }
                for &(p_ni, req) in &bridge_demands[isl] {
                    *node_demand_w.entry(p_ni).or_insert(0.0) += req;
                    total_demand_w += req;
                }

                // Frequency droop on overloaded AC islands.
                let effective_mode = match mode {
                    CurrentMode::Ac {
                        frequency_hz,
                        phase_rad,
                    } => {
                        let freq = if total_gen_w > 0.0 && total_demand_w > total_gen_w {
                            let overload = (total_demand_w - total_gen_w) / total_gen_w;
                            (frequency_hz - overload * 15.0).clamp(45.0, frequency_hz)
                        } else {
                            frequency_hz
                        };
                        CurrentMode::Ac {
                            frequency_hz: freq,
                            phase_rad,
                        }
                    }
                    other => other,
                };

                // Under-frequency generator trip (< 52.0 Hz) on final pass.
                let mut island_powered = source_voltage_v > 0.0 && !matches!(effective_mode, CurrentMode::Unpowered);
                if is_final_pass
                    && let CurrentMode::Ac { frequency_hz, .. } = effective_mode
                    && frequency_hz < 52.0
                {
                    for &ni in nodes {
                        let pos = self.graph.nodes[ni].pos;
                        if let NodeDevice::Alternator(alt) = &mut self.graph.nodes[ni].device
                            && alt.is_active()
                        {
                            alt.tripped_under_frequency = true;
                            self.events.push_breaker_trip(BreakerTrippedEvent {
                                pos,
                                circuit_index: 0,
                                rated_amps: alt.max_power_w / alt.nominal_voltage_v.max(1.0),
                                measured_amps: total_demand_w / alt.nominal_voltage_v.max(1.0),
                                reason: TripReason::UnderFrequency,
                                tick: self.tick,
                            });
                        }
                    }
                    island_powered = false;
                }

                // Build minimum-resistance spanning tree from the primary source root to compute
                // exact radial edge currents and voltage drops in O(nodes + edges).
                let mut total_line_loss_w = 0.0_f32;
                if island_powered
                    && let Some(root) = root_source_node
                {
                    let mut parent: HashMap<usize, (usize, usize)> = HashMap::new(); // child -> (parent, edge_idx)
                    let mut order: Vec<usize> = Vec::with_capacity(nodes.len());
                    let mut visited: HashMap<usize, ()> = HashMap::new();
                    let mut q = VecDeque::new();

                    visited.insert(root, ());
                    q.push_back(root);
                    while let Some(u) = q.pop_front() {
                        order.push(u);
                        for &edge_idx in &self.adjacency[u] {
                            let edge = &self.graph.edges[edge_idx];
                            let v = if edge.from.0 as usize == u {
                                edge.to.0 as usize
                            } else {
                                edge.from.0 as usize
                            };
                            if node_island[v] != Some(isl) || visited.contains_key(&v) {
                                continue;
                            }
                            visited.insert(v, ());
                            parent.insert(v, (u, edge_idx));
                            q.push_back(v);
                        }
                    }

                    // Bottom-up current accumulation: I_node = P_node / V_source.
                    let mut subtree_amps: HashMap<usize, f32> = HashMap::new();
                    let scale = if total_demand_w > 0.0 && total_gen_w > 0.0 && total_demand_w > total_gen_w {
                        // Generator still tries to deliver up to 1.5x short-term overload before tripping
                        // so breakers and wires feel real overloads!
                        (total_gen_w * 2.5 / total_demand_w).min(1.0)
                    } else {
                        1.0
                    };
                    let inrush_multiplier = if out_of_phase_fault { 10.0 } else { 1.0 };

                    for &u in order.iter().rev() {
                        let own_w = node_demand_w.get(&u).copied().unwrap_or(0.0) * scale;
                        let own_a = (own_w / source_voltage_v.max(1.0)) * inrush_multiplier;
                        let total_a = subtree_amps.get(&u).copied().unwrap_or(0.0) + own_a;
                        subtree_amps.insert(u, total_a);

                        if let Some(&(p, edge_idx)) = parent.get(&u) {
                            let edge = &mut self.graph.edges[edge_idx];
                            edge.current_amps = total_a;
                            let r = edge.total_resistance_ohms();
                            edge.voltage_drop_v = total_a * r;
                            edge.power_loss_w = total_a * total_a * r;
                            total_line_loss_w += edge.power_loss_w;
                            *subtree_amps.entry(p).or_insert(0.0) += total_a;
                        }
                    }

                    // Top-down terminal voltage propagation: V_child = max(0, V_parent - I * R).
                    self.graph.nodes[root].voltage_v = source_voltage_v;
                    for &u in &order {
                        if u == root {
                            continue;
                        }
                        if let Some(&(p, edge_idx)) = parent.get(&u) {
                            let v_parent = self.graph.nodes[p].voltage_v;
                            let v_drop = self.graph.edges[edge_idx].voltage_drop_v;
                            self.graph.nodes[u].voltage_v = (v_parent - v_drop).max(0.0);
                        }
                    }
                }

                // Apply lightning surge on final pass.
                if is_final_pass
                    && let Some(&surge_amps) = island_lightning_surge.get(&isl)
                {
                    if has_grounded_arrester {
                        // Grounded arrester shunts surge safely!
                        for &ni in nodes {
                            if let NodeDevice::LightningArrester(arr) =
                                &mut self.graph.nodes[ni].device
                                && arr.grounded
                            {
                                arr.shunt_count += 1;
                                arr.last_shunt_tick = Some(self.tick);
                            }
                        }
                    } else {
                        // Unarrested surge propagates through breakers and edges!
                        let mut any_breaker_tripped = false;
                        for &ni in nodes {
                            let pos = self.graph.nodes[ni].pos;
                            if let NodeDevice::BreakerPanel(panel) = &mut self.graph.nodes[ni].device
                            {
                                let c_idx = panel.active_circuit;
                                let circuit = panel.primary_circuit_mut();
                                if circuit.is_conducting() {
                                    circuit.tripped = true;
                                    circuit.closed = false;
                                    circuit.measured_amps = surge_amps;
                                    any_breaker_tripped = true;
                                    self.events.push_breaker_trip(BreakerTrippedEvent {
                                        pos,
                                        circuit_index: c_idx as u8,
                                        rated_amps: circuit.rated_amps,
                                        measured_amps: surge_amps,
                                        reason: TripReason::LightningSurge,
                                        tick: self.tick,
                                    });
                                }
                            }
                        }
                        if !any_breaker_tripped {
                            for &edge_idx in edges {
                                let edge = &mut self.graph.edges[edge_idx];
                                edge.current_amps = edge.current_amps.max(surge_amps);
                                edge.temp_c = edge.temp_c.max(WIRE_IGNITION_TEMP_C + 40.0);
                                edge.on_fire = true;
                                self.events.push_wire_fire(WireFireEvent {
                                    edge_id: edge.id,
                                    temperature_c: edge.temp_c,
                                    tick: self.tick,
                                });
                            }
                        }
                    }
                }

                // Final pass: evaluate Breaker Panels, Wire Thermal Fire, Battery drain, and Machine Loads.
                if is_final_pass {
                    let breaker_tripped_now = self.update_breakers_in_island(nodes, out_of_phase_fault);
                    if breaker_tripped_now {
                        // Breaker tripped before wire could overheat: cut downstream edge current to 0.
                        for &edge_idx in edges {
                            self.graph.edges[edge_idx].current_amps = 0.0;
                            self.graph.edges[edge_idx].voltage_drop_v = 0.0;
                            self.graph.edges[edge_idx].power_loss_w = 0.0;
                        }
                        for &ni in nodes {
                            if matches!(self.graph.nodes[ni].device, NodeDevice::MachineLoad(_)) {
                                self.graph.nodes[ni].voltage_v = 0.0;
                            }
                        }
                    }

                    // Drain batteries / record alternator dispatch.
                    for &ni in nodes {
                        match &mut self.graph.nodes[ni].device {
                            NodeDevice::Alternator(alt) if alt.is_active() => {
                                alt.output_power_w = total_demand_w.min(alt.max_power_w);
                            }
                            NodeDevice::SolarPanel(solar) => {
                                solar.output_power_w = total_demand_w.min(solar.available_power_w());
                            }
                            NodeDevice::BatteryBank(bat) => {
                                let used = total_demand_w.min(bat.available_discharge_w());
                                bat.consume_tick_power(used);
                            }
                            _ => {}
                        }
                    }

                    // Update MachineLoad states.
                    let vfd_override = island_vfd_speed[isl];
                    for &ni in nodes {
                        let v_term = self.graph.nodes[ni].voltage_v;
                        if let NodeDevice::MachineLoad(load) = &mut self.graph.nodes[ni].device {
                            load.terminal_voltage_v = v_term;
                            load.terminal_mode = if v_term > 1.0 && !breaker_tripped_now {
                                effective_mode
                            } else {
                                CurrentMode::Unpowered
                            };
                            Self::update_machine_load(load, vfd_override);
                        }
                    }
                }

                snapshots[isl] = IslandSnapshot {
                    id: IslandId(isl as u32),
                    mode: if island_powered {
                        effective_mode
                    } else {
                        CurrentMode::Unpowered
                    },
                    source_voltage_v: if island_powered { source_voltage_v } else { 0.0 },
                    total_generation_capacity_w: total_gen_w,
                    total_demand_w,
                    total_line_loss_w,
                    has_grounded_arrester,
                    node_count: nodes.len(),
                    edge_count: edges.len(),
                };
            }

            if is_final_pass {
                let all_edge_indices: Vec<usize> = (0..self.graph.edges.len()).collect();
                self.update_wire_thermals_in_island(&all_edge_indices);
            }

            // Evaluate 2-port bridges to feed secondary islands on the next pass.
            for sources in &mut bridge_sources {
                sources.clear();
            }
            island_vfd_speed.fill(None);

            for bridge in &mut self.graph.bridges {
                let p_idx = bridge.primary.0 as usize;
                let s_idx = bridge.secondary.0 as usize;
                let p_isl = node_island[p_idx].unwrap();
                let s_isl = node_island[s_idx].unwrap();
                let p_voltage = self.graph.nodes[p_idx].voltage_v;
                let p_mode = snapshots[p_isl].mode;
                let p_available_w = snapshots[p_isl].total_generation_capacity_w;

                match &mut bridge.kind {
                    BridgeKind::Transformer(t) => {
                        if p_voltage > 1.0 {
                            match p_mode {
                                CurrentMode::Ac {
                                    frequency_hz,
                                    phase_rad,
                                } => {
                                    t.dc_saturated = false;
                                    t.output_voltage_v = p_voltage * t.ratio();
                                    let power = p_available_w.min(t.max_power_w) * t.efficiency;
                                    t.throughput_power_w = total_downstream_demand[s_isl].min(power);
                                    if is_final_pass {
                                        t.core_temp_c = (t.core_temp_c - 1.5).max(AMBIENT_TEMP_C + 15.0);
                                    }
                                    bridge_sources[s_isl].push((
                                        t.output_voltage_v,
                                        CurrentMode::Ac {
                                            frequency_hz,
                                            phase_rad,
                                        },
                                        power,
                                        s_idx,
                                        false,
                                        1.0,
                                    ));
                                }
                                CurrentMode::Dc => {
                                    // War of the Currents: DC saturates the transformer core!
                                    // 0 V secondary output and rapid core heating every tick.
                                    t.dc_saturated = true;
                                    t.output_voltage_v = 0.0;
                                    t.throughput_power_w = 0.0;
                                    if is_final_pass {
                                        t.core_temp_c = (t.core_temp_c + 12.0).min(450.0);
                                    }
                                }
                                CurrentMode::Unpowered => {
                                    t.dc_saturated = false;
                                    t.output_voltage_v = 0.0;
                                    t.throughput_power_w = 0.0;
                                }
                            }
                        } else {
                            t.dc_saturated = false;
                            t.output_voltage_v = 0.0;
                            t.throughput_power_w = 0.0;
                            if is_final_pass {
                                t.core_temp_c = (t.core_temp_c - 2.0).max(AMBIENT_TEMP_C);
                            }
                        }
                    }
                    BridgeKind::Rectifier(r) => {
                        if p_voltage > 1.0 && !matches!(p_mode, CurrentMode::Unpowered) {
                            r.output_voltage_v = p_voltage;
                            let power = p_available_w.min(r.max_power_w) * r.efficiency;
                            r.throughput_power_w = total_downstream_demand[s_isl].min(power);
                            bridge_sources[s_isl].push((
                                r.output_voltage_v,
                                CurrentMode::Dc,
                                power,
                                s_idx,
                                false,
                                1.0,
                            ));
                        } else {
                            r.output_voltage_v = 0.0;
                            r.throughput_power_w = 0.0;
                        }
                    }
                    BridgeKind::Inverter(inv) => {
                        if p_voltage > 1.0 && matches!(p_mode, CurrentMode::Dc) {
                            inv.output_voltage_v = p_voltage;
                            let power = p_available_w.min(inv.max_power_w) * inv.efficiency;
                            inv.throughput_power_w = total_downstream_demand[s_isl].min(power);
                            bridge_sources[s_isl].push((
                                inv.output_voltage_v,
                                CurrentMode::Ac {
                                    frequency_hz: inv.target_frequency_hz,
                                    phase_rad: inv.target_phase_rad,
                                },
                                power,
                                s_idx,
                                false,
                                1.0,
                            ));
                        } else {
                            inv.output_voltage_v = 0.0;
                            inv.throughput_power_w = 0.0;
                        }
                    }
                    BridgeKind::MotorController(vfd) => {
                        if !vfd.plc_enabled || p_voltage <= 1.0 || matches!(p_mode, CurrentMode::Unpowered) {
                            vfd.regulated_voltage_v = 0.0;
                            vfd.regulated_speed = 0.0;
                            vfd.throughput_power_w = 0.0;
                        } else {
                            let v_ratio = (p_voltage / vfd.nominal_voltage_v.max(1.0)).clamp(0.0, 1.2);
                            let load_w = total_downstream_demand[s_isl].min(vfd.max_power_w);
                            // Capacitor buffer bridges up to 25% voltage/frequency sag smoothly.
                            let deficit_w = if v_ratio < 1.0 {
                                load_w * (1.0 - v_ratio)
                            } else {
                                0.0
                            };
                            let deficit_j = deficit_w / 20.0; // 1 tick = 0.05 s
                            let can_regulate = v_ratio >= 0.70 && vfd.buffer_j >= deficit_j;
                            if can_regulate {
                                if is_final_pass {
                                    if deficit_j > 0.0 {
                                        vfd.buffer_j = (vfd.buffer_j - deficit_j).max(0.0);
                                    } else {
                                        // Recharge capacitor buffer when line voltage is healthy.
                                        let recharge_j = (vfd.max_power_w * 0.25) / 20.0;
                                        vfd.buffer_j = (vfd.buffer_j + recharge_j).min(vfd.max_buffer_j);
                                    }
                                }
                                vfd.regulated_voltage_v = vfd.nominal_voltage_v;
                                vfd.regulated_speed = vfd.speed_dial;
                            } else {
                                vfd.regulated_voltage_v = p_voltage;
                                vfd.regulated_speed = v_ratio * vfd.speed_dial;
                            }
                            vfd.throughput_power_w = load_w;
                            island_vfd_speed[s_isl] = Some(vfd.regulated_speed);
                            let out_mode = CurrentMode::Ac {
                                frequency_hz: self.nominal_hz,
                                phase_rad: 0.0,
                            };
                            bridge_sources[s_isl].push((
                                vfd.regulated_voltage_v,
                                out_mode,
                                vfd.max_power_w,
                                s_idx,
                                true,
                                vfd.regulated_speed,
                            ));
                        }
                    }
                    BridgeKind::Synchroscope(sync) => {
                        let s_mode = snapshots[s_isl].mode;
                        if let (
                            CurrentMode::Ac {
                                frequency_hz: f1,
                                phase_rad: ph1,
                            },
                            CurrentMode::Ac {
                                frequency_hz: f2,
                                phase_rad: ph2,
                            },
                        ) = (p_mode, s_mode)
                        {
                            sync.freq_diff_hz = (f1 - f2).abs();
                            sync.phase_diff_rad = angle_diff(ph1, ph2).abs();
                            if sync.auto_sync {
                                sync.freq_diff_hz = 0.0;
                                sync.phase_diff_rad = 0.0;
                                sync.synchronized = true;
                                sync.closed = true;
                            } else {
                                sync.synchronized =
                                    sync.freq_diff_hz <= 0.5 && sync.phase_diff_rad <= 0.25;
                            }
                        } else {
                            sync.synchronized = false;
                        }
                    }
                }
            }
        }

        self.islands = snapshots;
    }

    fn is_node_conducting(&self, node_idx: usize) -> bool {
        match &self.graph.nodes[node_idx].device {
            NodeDevice::BreakerPanel(panel) => panel.is_conducting(),
            NodeDevice::DisconnectSwitch(sw) => sw.closed,
            _ => true,
        }
    }

    fn inspect_island_sources(
        &self,
        nodes: &[usize],
        bridge_sources: &[(f32, CurrentMode, f32, usize, bool, f32)],
    ) -> (CurrentMode, f32, f32, Option<usize>, bool, bool) {
        let mut mode = CurrentMode::Unpowered;
        let mut source_voltage_v = 0.0_f32;
        let mut total_gen_w = 0.0_f32;
        let mut root_node = None;
        let mut has_grounded_arrester = false;
        let mut first_ac_phase: Option<f32> = None;
        let mut out_of_phase_fault = false;

        for &ni in nodes {
            match &self.graph.nodes[ni].device {
                NodeDevice::Alternator(alt) if alt.is_active() => {
                    if let Some(prev_phase) = first_ac_phase {
                        if angle_diff(prev_phase, alt.phase_rad).abs() > 0.5 {
                            out_of_phase_fault = true;
                        }
                    } else {
                        first_ac_phase = Some(alt.phase_rad);
                    }
                    mode = CurrentMode::Ac {
                        frequency_hz: alt.frequency_hz,
                        phase_rad: alt.phase_rad,
                    };
                    source_voltage_v = source_voltage_v.max(alt.nominal_voltage_v);
                    total_gen_w += alt.max_power_w;
                    root_node.get_or_insert(ni);
                }
                NodeDevice::SolarPanel(solar) if solar.available_power_w() > 0.0 => {
                    if matches!(mode, CurrentMode::Unpowered) {
                        mode = CurrentMode::Dc;
                    }
                    source_voltage_v = source_voltage_v.max(solar.nominal_voltage_v);
                    total_gen_w += solar.available_power_w();
                    root_node.get_or_insert(ni);
                }
                NodeDevice::BatteryBank(bat) if bat.available_discharge_w() > 0.0 => {
                    if matches!(mode, CurrentMode::Unpowered) {
                        mode = CurrentMode::Dc;
                    }
                    source_voltage_v = source_voltage_v.max(bat.nominal_voltage_v);
                    total_gen_w += bat.available_discharge_w();
                    root_node.get_or_insert(ni);
                }
                NodeDevice::LightningArrester(arr) if arr.grounded => {
                    has_grounded_arrester = true;
                }
                _ => {}
            }
        }

        for &(v, b_mode, power, src_node, _, _) in bridge_sources {
            if v > 0.0 && power > 0.0 {
                if matches!(mode, CurrentMode::Unpowered) {
                    mode = b_mode;
                }
                source_voltage_v = source_voltage_v.max(v);
                total_gen_w += power;
                root_node.get_or_insert(src_node);
            }
        }

        (
            mode,
            source_voltage_v,
            total_gen_w,
            root_node,
            has_grounded_arrester,
            out_of_phase_fault,
        )
    }

    fn update_breakers_in_island(&mut self, nodes: &[usize], out_of_phase_fault: bool) -> bool {
        let mut any_tripped = false;
        for &ni in nodes {
            // Compute peak current flowing through incident edges of this breaker node.
            let measured_amps = self.adjacency[ni]
                .iter()
                .map(|&ei| self.graph.edges[ei].current_amps)
                .fold(0.0_f32, f32::max);

            let pos = self.graph.nodes[ni].pos;
            if let NodeDevice::BreakerPanel(panel) = &mut self.graph.nodes[ni].device {
                let c_idx = panel.active_circuit;
                let circuit = panel.primary_circuit_mut();
                circuit.measured_amps = measured_amps;
                if !circuit.is_conducting() {
                    continue;
                }

                if out_of_phase_fault && measured_amps > circuit.rated_amps {
                    circuit.tripped = true;
                    circuit.closed = false;
                    any_tripped = true;
                    self.events.push_breaker_trip(BreakerTrippedEvent {
                        pos,
                        circuit_index: c_idx as u8,
                        rated_amps: circuit.rated_amps,
                        measured_amps,
                        reason: TripReason::OutOfPhaseSync,
                        tick: self.tick,
                    });
                    continue;
                }

                let ratio = measured_amps / circuit.rated_amps;
                if ratio >= 4.0 {
                    // Instantaneous magnetic short-circuit trip.
                    circuit.tripped = true;
                    circuit.closed = false;
                    any_tripped = true;
                    self.events.push_breaker_trip(BreakerTrippedEvent {
                        pos,
                        circuit_index: c_idx as u8,
                        rated_amps: circuit.rated_amps,
                        measured_amps,
                        reason: TripReason::ShortCircuit,
                        tick: self.tick,
                    });
                } else if ratio > 1.0 {
                    // Inverse-time thermal trip curve: at 1.5x, adds 0.5/tick -> trips at tick 15.
                    circuit.trip_accumulator += ratio - 1.0;
                    if circuit.trip_accumulator >= BreakerCircuit::TRIP_THRESHOLD {
                        circuit.tripped = true;
                        circuit.closed = false;
                        any_tripped = true;
                        self.events.push_breaker_trip(BreakerTrippedEvent {
                            pos,
                            circuit_index: c_idx as u8,
                            rated_amps: circuit.rated_amps,
                            measured_amps,
                            reason: TripReason::Overload,
                            tick: self.tick,
                        });
                    }
                } else {
                    circuit.trip_accumulator = (circuit.trip_accumulator - 0.5).max(0.0);
                }
            }
        }
        any_tripped
    }

    fn update_wire_thermals_in_island(&mut self, edges: &[usize]) {
        for &edge_idx in edges {
            let edge = &mut self.graph.edges[edge_idx];
            let max_a = edge.conductor.max_safe_amps();
            let ratio = if max_a > 0.0 {
                edge.current_amps / max_a
            } else {
                0.0
            };

            if edge.on_fire {
                if edge.current_amps <= 0.01 {
                    // Upstream power disconnected: electrical fire extinguishes and wire cools.
                    edge.on_fire = false;
                    edge.temp_c = (edge.temp_c - 15.0).max(AMBIENT_TEMP_C);
                } else {
                    // Powered electrical fire stays burning!
                    edge.temp_c = (edge.temp_c + 4.0).clamp(WIRE_IGNITION_TEMP_C + 20.0, 600.0);
                }
                continue;
            }

            if ratio > 1.0 {
                let heat_rate = 4.0 * (ratio * ratio - 1.0);
                edge.temp_c += heat_rate;
                if edge.temp_c >= WIRE_IGNITION_TEMP_C {
                    edge.on_fire = true;
                    self.events.push_wire_fire(WireFireEvent {
                        edge_id: edge.id,
                        temperature_c: edge.temp_c,
                        tick: self.tick,
                    });
                }
            } else {
                // Normal operating warmth proportional to load^2, cooling gently back to ambient.
                let target_temp = AMBIENT_TEMP_C + 35.0 * ratio * ratio;
                if edge.temp_c > target_temp {
                    edge.temp_c = (edge.temp_c - 3.0).max(target_temp);
                } else {
                    edge.temp_c = (edge.temp_c + 1.0).min(target_temp);
                }
            }
        }
    }

    fn update_machine_load(
        load: &mut crate::devices::MachineLoadState,
        vfd_regulated_speed: Option<f32>,
    ) {
        if matches!(load.terminal_mode, CurrentMode::Unpowered) || load.terminal_voltage_v <= 1.0 {
            load.supplied_power_w = 0.0;
            load.effective_speed = 0.0;
            load.wrong_mode_stuttering = false;
            load.waste_heat_c = (load.waste_heat_c - 2.0).max(AMBIENT_TEMP_C);
            return;
        }

        let v_ratio = (load.terminal_voltage_v / load.nominal_voltage_v.max(1.0)).clamp(0.0, 1.25);

        match load.category {
            LoadCategory::Resistive => {
                // Works cleanly on either AC or DC.
                load.wrong_mode_stuttering = false;
                load.effective_speed = v_ratio;
                load.supplied_power_w = load.requested_power_w * v_ratio;
                load.waste_heat_c = (load.waste_heat_c - 2.0).max(AMBIENT_TEMP_C);
            }
            LoadCategory::InductiveMotor => {
                if let Some(vfd_speed) = vfd_regulated_speed {
                    load.wrong_mode_stuttering = false;
                    load.effective_speed = vfd_speed;
                    load.supplied_power_w = load.requested_power_w * vfd_speed;
                    load.waste_heat_c = (load.waste_heat_c - 2.0).max(AMBIENT_TEMP_C);
                } else {
                    match load.terminal_mode {
                        CurrentMode::Ac { frequency_hz, .. } => {
                            let f_ratio = (frequency_hz / NOMINAL_FREQUENCY_HZ).clamp(0.0, 1.1);
                            load.wrong_mode_stuttering = false;
                            load.effective_speed = v_ratio * f_ratio;
                            load.supplied_power_w = load.requested_power_w * load.effective_speed;
                            load.waste_heat_c = (load.waste_heat_c - 2.0).max(AMBIENT_TEMP_C);
                        }
                        CurrentMode::Dc => {
                            // AC motor fed DC stalls & heats up.
                            load.wrong_mode_stuttering = true;
                            load.effective_speed = 0.10;
                            load.supplied_power_w = load.requested_power_w * 0.25;
                            load.waste_heat_c = (load.waste_heat_c + 6.0).min(250.0);
                        }
                        CurrentMode::Unpowered => unreachable!(),
                    }
                }
            }
            LoadCategory::ElectrochemicalDc => match load.terminal_mode {
                CurrentMode::Dc => {
                    load.wrong_mode_stuttering = false;
                    load.effective_speed = v_ratio;
                    load.supplied_power_w = load.requested_power_w * v_ratio;
                    load.waste_heat_c = (load.waste_heat_c - 2.0).max(AMBIENT_TEMP_C);
                }
                CurrentMode::Ac { .. } => {
                    // Feeding raw AC into a DC electrochemical/electronic machine:
                    // stutters at 25% efficiency (within 20%–35% spec) and generates waste heat!
                    load.wrong_mode_stuttering = true;
                    load.effective_speed = (0.25 * v_ratio).min(0.35);
                    load.supplied_power_w = load.requested_power_w * load.effective_speed;
                    load.waste_heat_c = (load.waste_heat_c + 8.0).min(280.0);
                }
                CurrentMode::Unpowered => unreachable!(),
            },
        }
    }
}

fn angle_diff(a: f32, b: f32) -> f32 {
    let mut d = (a - b) % std::f32::consts::TAU;
    if d > std::f32::consts::PI {
        d -= std::f32::consts::TAU;
    } else if d < -std::f32::consts::PI {
        d += std::f32::consts::TAU;
    }
    d
}
