use crate::devices::{BridgeKind, NodeDevice};
use crate::physics::{AMBIENT_TEMP_C, ConductorKind, InsulationKind, WireThermalState};
use ir_core::{BlockPos, EdgeId, NodeId};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

/// A placed wire block in the world before graph collapse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct WireBlock {
    pub conductor: ConductorKind,
    pub insulation: InsulationKind,
}

impl WireBlock {
    pub const fn new(conductor: ConductorKind, insulation: InsulationKind) -> Self {
        Self {
            conductor,
            insulation,
        }
    }

    pub const fn default_for(conductor: ConductorKind) -> Self {
        Self {
            conductor,
            insulation: conductor.default_insulation(),
        }
    }
}

/// Node in the compressed electrical graph.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GraphNode {
    pub id: NodeId,
    pub pos: BlockPos,
    pub device: NodeDevice,
    pub voltage_v: f32,
}

/// Collapsed contiguous run of identical wire blocks between two [`GraphNode`]s.
///
/// A 1,000-block straight transmission line is represented as **1** `GraphEdge`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GraphEdge {
    pub id: EdgeId,
    pub from: NodeId,
    pub to: NodeId,
    pub length_blocks: u32,
    pub conductor: ConductorKind,
    pub insulation: InsulationKind,
    pub current_amps: f32,
    pub voltage_drop_v: f32,
    pub power_loss_w: f32,
    pub temp_c: f32,
    pub on_fire: bool,
}

impl GraphEdge {
    pub fn new(
        id: EdgeId,
        from: NodeId,
        to: NodeId,
        length_blocks: u32,
        conductor: ConductorKind,
        insulation: InsulationKind,
    ) -> Self {
        Self {
            id,
            from,
            to,
            length_blocks: length_blocks.max(1),
            conductor,
            insulation,
            current_amps: 0.0,
            voltage_drop_v: 0.0,
            power_loss_w: 0.0,
            temp_c: AMBIENT_TEMP_C,
            on_fire: false,
        }
    }

    /// Total electrical resistance `R_total = length_blocks * ohm_per_block` (Ω).
    #[inline]
    pub fn total_resistance_ohms(&self) -> f32 {
        self.length_blocks as f32 * self.conductor.ohm_per_block()
    }

    #[inline]
    pub fn thermal_state(&self) -> WireThermalState {
        WireThermalState::from_temp(self.temp_c, self.on_fire)
    }

    #[inline]
    pub fn other_end(&self, node: NodeId) -> Option<NodeId> {
        if self.from == node {
            Some(self.to)
        } else if self.to == node {
            Some(self.from)
        } else {
            None
        }
    }
}

/// Two-port bridge connecting two nodes (usually in different voltage/AC-DC islands).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GraphBridge {
    pub id: u32,
    pub pos: BlockPos,
    pub primary: NodeId,
    pub secondary: NodeId,
    pub kind: BridgeKind,
}

/// Result of collapsing block-level wire placements and devices into an `O(nodes + edges)` graph.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CollapsedGraph {
    pub nodes: Vec<GraphNode>,
    pub edges: Vec<GraphEdge>,
    pub bridges: Vec<GraphBridge>,
    pub pos_to_node: HashMap<BlockPos, NodeId>,
}

/// World-level wire/device placement builder that collapses contiguous runs of identical wire
/// blocks into single [`GraphEdge`]s on topology rebuild.
#[derive(Debug, Clone, Default)]
pub struct TopologyBuilder {
    wires: BTreeMap<BlockPos, WireBlock>,
    devices: BTreeMap<BlockPos, NodeDevice>,
    bridges: Vec<(BlockPos, BlockPos, BlockPos, BridgeKind)>,
}

impl TopologyBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn place_wire(&mut self, pos: BlockPos, wire: WireBlock) {
        self.devices.remove(&pos);
        self.wires.insert(pos, wire);
    }

    pub fn place_wire_line(
        &mut self,
        start: BlockPos,
        dir: ir_core::Direction,
        count: u32,
        wire: WireBlock,
    ) {
        for i in 0..count {
            self.place_wire(start.offset(dir, i as i32), wire);
        }
    }

    pub fn place_device(&mut self, pos: BlockPos, device: NodeDevice) {
        self.wires.remove(&pos);
        self.devices.insert(pos, device);
    }

    pub fn remove_block(&mut self, pos: BlockPos) {
        self.wires.remove(&pos);
        self.devices.remove(&pos);
    }

    /// Registers a 2-port bridge linking two placed terminal positions (`primary_pos`, `secondary_pos`).
    pub fn add_bridge(
        &mut self,
        bridge_pos: BlockPos,
        primary_pos: BlockPos,
        secondary_pos: BlockPos,
        kind: BridgeKind,
    ) {
        self.devices
            .entry(primary_pos)
            .or_insert(NodeDevice::Junction);
        self.devices
            .entry(secondary_pos)
            .or_insert(NodeDevice::Junction);
        self.bridges
            .push((bridge_pos, primary_pos, secondary_pos, kind));
    }

    /// Collapses all placed blocks into a minimal [`CollapsedGraph`].
    ///
    /// Every straight or cornered chain of identical degree-2 wire blocks between two endpoints
    /// becomes exactly 1 [`GraphEdge`] with `length_blocks` equal to the chain length.
    pub fn build(&self) -> CollapsedGraph {
        let mut graph = CollapsedGraph::default();
        let mut node_positions: HashSet<BlockPos> = HashSet::new();

        // 1. All placed devices are always graph nodes.
        for (&pos, device) in &self.devices {
            let id = NodeId(graph.nodes.len() as u32);
            graph.nodes.push(GraphNode {
                id,
                pos,
                device: device.clone(),
                voltage_v: 0.0,
            });
            graph.pos_to_node.insert(pos, id);
            node_positions.insert(pos);
        }

        // Helper: find all connected neighbor positions for a wire at `pos`.
        let wire_neighbors = |pos: BlockPos, wire: WireBlock| -> Vec<BlockPos> {
            let mut out = Vec::with_capacity(6);
            for (_, npos) in pos.neighbors_6() {
                if self.devices.contains_key(&npos) {
                    out.push(npos);
                } else if let Some(&nwire) = self.wires.get(&npos)
                    && nwire == wire
                {
                    out.push(npos);
                }
            }
            out
        };

        // 2. Promote any wire with degree != 2 (dead-ends, T-junctions, isolated wires) or touching
        //    a mismatched wire type into a Junction node.
        for (&pos, &wire) in &self.wires {
            let same_neighbors = wire_neighbors(pos, wire);
            let touches_mismatched_wire = pos.neighbors_6().iter().any(|(_, npos)| {
                self.wires
                    .get(npos)
                    .is_some_and(|&nwire| nwire != wire)
            });

            if same_neighbors.len() != 2 || touches_mismatched_wire {
                let id = NodeId(graph.nodes.len() as u32);
                graph.nodes.push(GraphNode {
                    id,
                    pos,
                    device: NodeDevice::Junction,
                    voltage_v: 0.0,
                });
                graph.pos_to_node.insert(pos, id);
                node_positions.insert(pos);
            }
        }

        // 3. Walk collapsed wire runs starting from every node.
        let mut visited_starts: HashSet<(BlockPos, BlockPos)> = HashSet::new();
        let all_node_positions: Vec<BlockPos> = graph.nodes.iter().map(|n| n.pos).collect();

        for start_pos in all_node_positions {
            let start_id = graph.pos_to_node[&start_pos];
            let start_wire = self.wires.get(&start_pos).copied();

            for (_, next_pos) in start_pos.neighbors_6() {
                if visited_starts.contains(&(start_pos, next_pos)) {
                    continue;
                }

                // Direct device-to-device adjacency (zero wire blocks, 1-block nominal contact).
                if let Some(&end_id) = graph.pos_to_node.get(&next_pos) {
                    if start_id < end_id {
                        let wire = start_wire
                            .or_else(|| self.wires.get(&next_pos).copied())
                            .unwrap_or_else(|| WireBlock::default_for(ConductorKind::CopperLv));
                        // Only link two nodes directly if at least one is a wire OR both are devices
                        // and they aren't mismatched wires.
                        let edge_id = EdgeId(graph.edges.len() as u32);
                        graph.edges.push(GraphEdge::new(
                            edge_id,
                            start_id,
                            end_id,
                            1,
                            wire.conductor,
                            wire.insulation,
                        ));
                    }
                    visited_starts.insert((start_pos, next_pos));
                    visited_starts.insert((next_pos, start_pos));
                    continue;
                }

                // Otherwise `next_pos` must be an interior degree-2 wire block.
                let Some(&wire) = self.wires.get(&next_pos) else {
                    continue;
                };
                if let Some(sw) = start_wire
                    && sw != wire
                {
                    continue;
                }

                let mut prev = start_pos;
                let mut curr = next_pos;
                let mut length_blocks: u32 = 1;
                if start_wire.is_some() {
                    // Start node itself was a promoted wire junction; include half-step attribution
                    // by counting actual wire blocks along the chain.
                    length_blocks += 1;
                }

                loop {
                    if let Some(&end_id) = graph.pos_to_node.get(&curr) {
                        visited_starts.insert((start_pos, next_pos));
                        visited_starts.insert((curr, prev));
                        let edge_id = EdgeId(graph.edges.len() as u32);
                        graph.edges.push(GraphEdge::new(
                            edge_id,
                            start_id,
                            end_id,
                            length_blocks,
                            wire.conductor,
                            wire.insulation,
                        ));
                        break;
                    }

                    // Advance along the degree-2 chain.
                    let mut next_step = None;
                    for (_, cand) in curr.neighbors_6() {
                        if cand == prev {
                            continue;
                        }
                        if self.devices.contains_key(&cand)
                            || self.wires.get(&cand).is_some_and(|&w| w == wire)
                        {
                            next_step = Some(cand);
                            break;
                        }
                    }

                    let Some(step) = next_step else {
                        break;
                    };
                    prev = curr;
                    curr = step;
                    if !self.devices.contains_key(&curr) {
                        length_blocks += 1;
                    }
                }
            }
        }

        // 4. Attach 2-port bridges.
        for (idx, (bridge_pos, primary_pos, secondary_pos, kind)) in
            self.bridges.iter().enumerate()
        {
            let primary = graph.pos_to_node[primary_pos];
            let secondary = graph.pos_to_node[secondary_pos];
            graph.bridges.push(GraphBridge {
                id: idx as u32,
                pos: *bridge_pos,
                primary,
                secondary,
                kind: kind.clone(),
            });
        }

        graph
    }
}
