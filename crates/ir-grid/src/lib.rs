//! Graph-collapsed `O(nodes + edges)` AC/DC/`60 Hz` electrical grid simulation for
//! **Industry Reforged**.
//!
//! Implements the full Section 3 specification:
//! - Contiguous wire-run graph collapse (1,000 straight wire blocks => 1 edge)
//! - LV (`240 V`), MV (`2.4 kV`), HV (`33 kV`), EHV (`230 kV`), and Superconductor physics
//! - Exact `I²R` voltage drop and power loss
//! - AC vs. DC behavior: AC-only Transformers (DC core saturation), Rectifiers, Inverters,
//!   Synchroscope, Resistive / Inductive / Electrochemical-DC loads
//! - Inverse-time Circuit Breakers & Breaker Panels, Lockout Disconnects, Motor Controllers (VFDs),
//!   Lightning Arresters, persistent wire fires until powered down, and shock hazards.

pub mod devices;
pub mod physics;
pub mod solver;
pub mod topology;

pub use devices::{
    AlternatorState, BatteryBankState, BreakerCircuit, BreakerPanelState, BridgeKind,
    DisconnectSwitchState, InverterState, LightningArresterState, LoadCategory, MachineLoadState,
    MotorControllerState, NodeDevice, RectifierState, SolarPanelState, SynchroscopeState,
    TransformerState,
};
pub use physics::{
    AMBIENT_TEMP_C, ConductorKind, CurrentMode, InsulationKind, NOMINAL_FREQUENCY_HZ,
    ShockProtection, VoltageTier, WIRE_GLOW_TEMP_C, WIRE_IGNITION_TEMP_C, WIRE_SMOKE_TEMP_C,
    WireThermalState, evaluate_shock_hazard,
};
pub use solver::{GridNetwork, IslandSnapshot};
pub use topology::{CollapsedGraph, GraphBridge, GraphEdge, GraphNode, TopologyBuilder, WireBlock};

#[cfg(test)]
mod tests {
    use super::*;
    use ir_core::{BlockPos, Direction, TripReason};
    use std::time::Instant;

    #[test]
    fn i2r_loss_and_10x_step_up_reduces_loss_100x() {
        // 100-block LV copper run carrying 40 A (9.6 kW @ 240 V).
        let mut lv_builder = TopologyBuilder::new();
        let src_pos = BlockPos::new(0, 64, 0);
        let load_pos = BlockPos::new(101, 64, 0);
        lv_builder.place_device(
            src_pos,
            NodeDevice::Alternator(AlternatorState::new(VoltageTier::Lv, 20_000.0)),
        );
        lv_builder.place_wire_line(
            BlockPos::new(1, 64, 0),
            Direction::East,
            100,
            WireBlock::default_for(ConductorKind::CopperLv),
        );
        lv_builder.place_device(
            load_pos,
            NodeDevice::MachineLoad(MachineLoadState::new(
                LoadCategory::Resistive,
                VoltageTier::Lv,
                9_600.0,
            )),
        );

        let mut lv_net = GridNetwork::from_graph(lv_builder.build());
        assert_eq!(lv_net.graph.edges.len(), 1);
        assert_eq!(lv_net.graph.edges[0].length_blocks, 100);
        lv_net.tick_network();

        let lv_edge = &lv_net.graph.edges[0];
        // R = 100 * 0.020 = 2.0 Ω; I = 9600 / 240 = 40 A; V_drop = 80 V; P_loss = 3200 W.
        assert!((lv_edge.current_amps - 40.0).abs() < 1e-3);
        assert!((lv_edge.voltage_drop_v - 80.0).abs() < 1e-3);
        assert!((lv_edge.power_loss_w - 3_200.0).abs() < 1e-2);

        // Now step up 10x to MV (2,400 V) across a 100-block line of equal resistance (CopperLv
        // for pure 10x voltage comparison) AND also verify MV cable.
        let mut mv_builder = TopologyBuilder::new();
        let alt_pos = BlockPos::new(0, 64, 0);
        let xfmr_pri = BlockPos::new(1, 64, 0);
        let xfmr_sec = BlockPos::new(3, 64, 0);
        let mv_load_pos = BlockPos::new(104, 64, 0);

        mv_builder.place_device(
            alt_pos,
            NodeDevice::Alternator(AlternatorState::new(VoltageTier::Lv, 20_000.0)),
        );
        mv_builder.add_bridge(
            BlockPos::new(2, 64, 0),
            xfmr_pri,
            xfmr_sec,
            BridgeKind::Transformer(TransformerState::new(
                VoltageTier::Lv,
                VoltageTier::Mv,
                20_000.0,
            )),
        );
        mv_builder.place_wire_line(
            BlockPos::new(4, 64, 0),
            Direction::East,
            100,
            WireBlock::default_for(ConductorKind::CopperLv),
        );
        mv_builder.place_device(
            mv_load_pos,
            NodeDevice::MachineLoad(MachineLoadState::new(
                LoadCategory::Resistive,
                VoltageTier::Mv,
                9_600.0,
            )),
        );

        let mut mv_net = GridNetwork::from_graph(mv_builder.build());
        mv_net.tick_network();

        let mv_edge = mv_net
            .graph
            .edges
            .iter()
            .find(|e| e.length_blocks == 100)
            .expect("100-block MV edge should exist");
        // Current drops by 10x (~4 A) and resistive loss drops by ~100x (~32 W)!
        assert!((mv_edge.current_amps - 4.0).abs() < 0.05);
        assert!((mv_edge.power_loss_w - 32.0).abs() < 1.0);
        assert!(lv_edge.power_loss_w / mv_edge.power_loss_w > 95.0);
    }

    #[test]
    fn topology_collapses_1000_wires_to_1_edge_and_ticks_under_50us() {
        let mut builder = TopologyBuilder::new();
        builder.place_device(
            BlockPos::new(0, 64, 0),
            NodeDevice::Alternator(AlternatorState::new(VoltageTier::Hv, 5_000_000.0)),
        );
        builder.place_wire_line(
            BlockPos::new(1, 64, 0),
            Direction::East,
            1_000,
            WireBlock::default_for(ConductorKind::AcsrHv),
        );
        builder.place_device(
            BlockPos::new(1_001, 64, 0),
            NodeDevice::MachineLoad(MachineLoadState::new(
                LoadCategory::Resistive,
                VoltageTier::Hv,
                1_000_000.0,
            )),
        );

        let graph = builder.build();
        assert_eq!(graph.edges.len(), 1);
        assert_eq!(graph.edges[0].length_blocks, 1_000);
        assert_eq!(graph.nodes.len(), 2);

        let mut net = GridNetwork::from_graph(graph);
        // Warm up once, then measure 100 ticks to get reliable per-tick timing even in debug mode.
        net.tick_network();
        let start = Instant::now();
        let iters = 100;
        for _ in 0..iters {
            net.tick_network();
        }
        let avg_us = start.elapsed().as_secs_f64() * 1_000_000.0 / iters as f64;
        assert!(
            avg_us < 50.0,
            "Collapsed 1,000-block run should tick in < 50 µs, got {avg_us:.2} µs"
        );
    }

    #[test]
    fn dc_into_transformer_yields_zero_volts_and_heats_core() {
        let mut builder = TopologyBuilder::new();
        let bat_pos = BlockPos::new(0, 64, 0);
        let pri_pos = BlockPos::new(1, 64, 0);
        let sec_pos = BlockPos::new(3, 64, 0);
        let load_pos = BlockPos::new(4, 64, 0);

        builder.place_device(
            bat_pos,
            NodeDevice::BatteryBank(BatteryBankState::new(
                VoltageTier::Lv,
                50_000.0,
                50_000.0,
                10_000.0,
            )),
        );
        builder.add_bridge(
            BlockPos::new(2, 64, 0),
            pri_pos,
            sec_pos,
            BridgeKind::Transformer(TransformerState::new(
                VoltageTier::Lv,
                VoltageTier::Mv,
                10_000.0,
            )),
        );
        builder.place_device(
            load_pos,
            NodeDevice::MachineLoad(MachineLoadState::new(
                LoadCategory::Resistive,
                VoltageTier::Mv,
                2_000.0,
            )),
        );

        let mut net = GridNetwork::from_graph(builder.build());
        let load_id = net.graph.pos_to_node[&load_pos];
        let mut prev_temp = AMBIENT_TEMP_C;
        for _ in 0..5 {
            net.tick_network();
            let BridgeKind::Transformer(t) = &net.graph.bridges[0].kind else {
                panic!("expected transformer");
            };
            assert!(t.dc_saturated);
            assert_eq!(t.output_voltage_v, 0.0);
            assert!(t.core_temp_c > prev_temp);
            prev_temp = t.core_temp_c;

            let NodeDevice::MachineLoad(load) = &net.node(load_id).unwrap().device else {
                panic!("expected load");
            };
            assert_eq!(load.terminal_voltage_v, 0.0);
            assert_eq!(load.effective_speed, 0.0);
        }
    }

    #[test]
    fn ac_into_electrolysis_stutters_and_rectifier_restores_100_percent() {
        // Raw AC directly into ElectrochemicalDc cell.
        let mut raw_builder = TopologyBuilder::new();
        let alt_pos = BlockPos::new(0, 64, 0);
        let cell_pos = BlockPos::new(2, 64, 0);
        raw_builder.place_device(
            alt_pos,
            NodeDevice::Alternator(AlternatorState::new(VoltageTier::Mv, 100_000.0)),
        );
        raw_builder.place_wire(
            BlockPos::new(1, 64, 0),
            WireBlock::default_for(ConductorKind::InsulatedCopperMv),
        );
        raw_builder.place_device(
            cell_pos,
            NodeDevice::MachineLoad(MachineLoadState::new(
                LoadCategory::ElectrochemicalDc,
                VoltageTier::Mv,
                24_000.0,
            )),
        );

        let mut raw_net = GridNetwork::from_graph(raw_builder.build());
        let cell_id = raw_net.graph.pos_to_node[&cell_pos];
        for _ in 0..5 {
            raw_net.tick_network();
        }
        let NodeDevice::MachineLoad(cell) = &raw_net.node(cell_id).unwrap().device else {
            panic!("expected load");
        };
        assert!(cell.wrong_mode_stuttering);
        assert!(cell.effective_speed <= 0.35 && cell.effective_speed >= 0.20);
        assert!(cell.waste_heat_c > AMBIENT_TEMP_C + 20.0);

        // Now insert a Rectifier (AC -> DC) ahead of the cell.
        let mut rect_builder = TopologyBuilder::new();
        let pri_pos = BlockPos::new(1, 64, 0);
        let sec_pos = BlockPos::new(3, 64, 0);
        let rect_cell_pos = BlockPos::new(4, 64, 0);
        rect_builder.place_device(
            alt_pos,
            NodeDevice::Alternator(AlternatorState::new(VoltageTier::Mv, 100_000.0)),
        );
        rect_builder.add_bridge(
            BlockPos::new(2, 64, 0),
            pri_pos,
            sec_pos,
            BridgeKind::Rectifier(RectifierState::new(100_000.0)),
        );
        rect_builder.place_device(
            rect_cell_pos,
            NodeDevice::MachineLoad(MachineLoadState::new(
                LoadCategory::ElectrochemicalDc,
                VoltageTier::Mv,
                24_000.0,
            )),
        );

        let mut rect_net = GridNetwork::from_graph(rect_builder.build());
        let rect_cell_id = rect_net.graph.pos_to_node[&rect_cell_pos];
        rect_net.tick_network();
        let NodeDevice::MachineLoad(cell) = &rect_net.node(rect_cell_id).unwrap().device else {
            panic!("expected load");
        };
        assert!(!cell.wrong_mode_stuttering);
        assert!(cell.terminal_mode.is_dc());
        assert!(cell.effective_speed > 0.99);
    }

    #[test]
    fn battery_dc_through_inverter_syncs_60hz_and_drives_transformer() {
        let mut builder = TopologyBuilder::new();
        let bat_pos = BlockPos::new(0, 64, 0);
        let inv_pri = BlockPos::new(1, 64, 0);
        let inv_sec = BlockPos::new(3, 64, 0);
        let xfmr_pri = BlockPos::new(4, 64, 0);
        let xfmr_sec = BlockPos::new(6, 64, 0);
        let load_pos = BlockPos::new(7, 64, 0);

        builder.place_device(
            bat_pos,
            NodeDevice::BatteryBank(BatteryBankState::new(
                VoltageTier::Lv,
                50_000.0,
                50_000.0,
                10_000.0,
            )),
        );
        builder.add_bridge(
            BlockPos::new(2, 64, 0),
            inv_pri,
            inv_sec,
            BridgeKind::Inverter(InverterState::new(10_000.0)),
        );
        builder.add_bridge(
            BlockPos::new(5, 64, 0),
            xfmr_pri,
            xfmr_sec,
            BridgeKind::Transformer(TransformerState::new(
                VoltageTier::Lv,
                VoltageTier::Mv,
                10_000.0,
            )),
        );
        builder.place_device(
            load_pos,
            NodeDevice::MachineLoad(MachineLoadState::new(
                LoadCategory::Resistive,
                VoltageTier::Mv,
                2_400.0,
            )),
        );

        let mut net = GridNetwork::from_graph(builder.build());
        let load_id = net.graph.pos_to_node[&load_pos];
        net.tick_network();

        let NodeDevice::MachineLoad(load) = &net.node(load_id).unwrap().device else {
            panic!("expected load");
        };
        assert!(matches!(
            load.terminal_mode,
            CurrentMode::Ac { frequency_hz, .. } if (frequency_hz - 60.0).abs() < 1e-3
        ));
        assert!((load.terminal_voltage_v - 2_400.0).abs() < 25.0);
        assert!(load.effective_speed > 0.95);
    }

    #[test]
    fn protected_overload_trips_breaker_within_10_to_20_ticks_before_wire_smoke() {
        let mut builder = TopologyBuilder::new();
        let src_pos = BlockPos::new(0, 64, 0);
        let brk_pos = BlockPos::new(1, 64, 0);
        let load_pos = BlockPos::new(12, 64, 0);

        // 1.5x overload on a 60 A circuit => 90 A => 21.6 kW @ 240 V.
        builder.place_device(
            src_pos,
            NodeDevice::Alternator(AlternatorState::new(VoltageTier::Lv, 40_000.0)),
        );
        builder.place_device(
            brk_pos,
            NodeDevice::BreakerPanel(BreakerPanelState::single(60.0)),
        );
        builder.place_wire_line(
            BlockPos::new(2, 64, 0),
            Direction::East,
            10,
            WireBlock::default_for(ConductorKind::CopperLv),
        );
        builder.place_device(
            load_pos,
            NodeDevice::MachineLoad(MachineLoadState::new(
                LoadCategory::Resistive,
                VoltageTier::Lv,
                21_600.0,
            )),
        );

        let mut net = GridNetwork::from_graph(builder.build());
        let brk_id = net.graph.pos_to_node[&brk_pos];
        let load_id = net.graph.pos_to_node[&load_pos];

        let mut trip_tick = None;
        let mut peak_wire_temp = 0.0_f32;
        for t in 1..=25 {
            net.tick_network();
            for edge in &net.graph.edges {
                peak_wire_temp = peak_wire_temp.max(edge.temp_c);
            }
            if trip_tick.is_none() && !net.events.breaker_trips.is_empty() {
                trip_tick = Some(t);
            }
        }

        let tripped_at = trip_tick.expect("breaker must trip on 1.5x overload");
        assert!(
            (10..=20).contains(&tripped_at),
            "expected breaker trip in 10..=20 ticks, got tick {tripped_at}"
        );
        assert!(
            peak_wire_temp < WIRE_SMOKE_TEMP_C,
            "wire should remain below 120°C smoke threshold, peaked at {peak_wire_temp:.1}°C"
        );
        assert_eq!(net.events.breaker_trips[0].reason, TripReason::Overload);

        // Downstream power must now be 0.
        net.tick_network();
        let NodeDevice::BreakerPanel(panel) = &net.node(brk_id).unwrap().device else {
            panic!("expected breaker");
        };
        assert!(panel.primary_circuit().tripped);
        let NodeDevice::MachineLoad(load) = &net.node(load_id).unwrap().device else {
            panic!("expected load");
        };
        assert_eq!(load.supplied_power_w, 0.0);
        assert_eq!(load.terminal_voltage_v, 0.0);
    }

    #[test]
    fn unprotected_overload_catches_fire_and_stays_burning_until_disconnected() {
        let mut builder = TopologyBuilder::new();
        let src_pos = BlockPos::new(0, 64, 0);
        let disc_pos = BlockPos::new(1, 64, 0);
        let load_pos = BlockPos::new(12, 64, 0);

        // 1.8x overload on 60 A LV copper => 108 A => 25.92 kW @ 240 V, NO breaker!
        builder.place_device(
            src_pos,
            NodeDevice::Alternator(AlternatorState::new(VoltageTier::Lv, 50_000.0)),
        );
        builder.place_device(
            disc_pos,
            NodeDevice::DisconnectSwitch(DisconnectSwitchState::new(true)),
        );
        builder.place_wire_line(
            BlockPos::new(2, 64, 0),
            Direction::East,
            10,
            WireBlock::default_for(ConductorKind::CopperLv),
        );
        builder.place_device(
            load_pos,
            NodeDevice::MachineLoad(MachineLoadState::new(
                LoadCategory::Resistive,
                VoltageTier::Lv,
                25_920.0,
            )),
        );

        let mut net = GridNetwork::from_graph(builder.build());
        let disc_id = net.graph.pos_to_node[&disc_pos];

        for _ in 0..45 {
            net.tick_network();
        }
        let wire_edge_idx = net
            .graph
            .edges
            .iter()
            .position(|e| e.length_blocks == 10)
            .unwrap();
        assert!(net.graph.edges[wire_edge_idx].on_fire);
        assert!(net.graph.edges[wire_edge_idx].temp_c >= WIRE_IGNITION_TEMP_C);
        assert!(!net.events.wire_fires.is_empty());

        // Remains on fire across subsequent ticks while powered!
        for _ in 0..10 {
            net.tick_network();
            assert!(net.graph.edges[wire_edge_idx].on_fire);
        }

        // Open the upstream disconnect switch -> fire extinguishes cleanly!
        if let NodeDevice::DisconnectSwitch(sw) = &mut net.node_mut(disc_id).unwrap().device {
            sw.closed = false;
        }
        net.tick_network();
        assert!(!net.graph.edges[wire_edge_idx].on_fire);
    }

    #[test]
    fn voltage_sag_slows_unprotected_motor_while_vfd_holds_100_percent() {
        // 15% grid voltage sag: source delivering 204 V on a 240 V nominal LV circuit.
        let mut unprotected_builder = TopologyBuilder::new();
        let src_pos = BlockPos::new(0, 64, 0);
        let motor_pos = BlockPos::new(2, 64, 0);
        let mut sagged_alt = AlternatorState::new(VoltageTier::Lv, 20_000.0);
        sagged_alt.nominal_voltage_v = 240.0 * 0.85; // 15% sag
        unprotected_builder.place_device(src_pos, NodeDevice::Alternator(sagged_alt.clone()));
        unprotected_builder.place_wire(
            BlockPos::new(1, 64, 0),
            WireBlock::default_for(ConductorKind::CopperLv),
        );
        unprotected_builder.place_device(
            motor_pos,
            NodeDevice::MachineLoad(MachineLoadState::new(
                LoadCategory::InductiveMotor,
                VoltageTier::Lv,
                2_400.0,
            )),
        );

        let mut net_unprot = GridNetwork::from_graph(unprotected_builder.build());
        let motor_id = net_unprot.graph.pos_to_node[&motor_pos];
        net_unprot.tick_network();
        let NodeDevice::MachineLoad(motor) = &net_unprot.node(motor_id).unwrap().device else {
            panic!("expected motor");
        };
        assert!(
            (motor.effective_speed - 0.85).abs() < 0.02,
            "unprotected motor should slow by ~15%, got {}",
            motor.effective_speed
        );

        // Now place a Motor Controller (VFD) ahead of the motor under the exact same 15% sag.
        let mut vfd_builder = TopologyBuilder::new();
        let vfd_pri = BlockPos::new(1, 64, 0);
        let vfd_sec = BlockPos::new(3, 64, 0);
        let vfd_motor_pos = BlockPos::new(4, 64, 0);
        vfd_builder.place_device(src_pos, NodeDevice::Alternator(sagged_alt));
        vfd_builder.add_bridge(
            BlockPos::new(2, 64, 0),
            vfd_pri,
            vfd_sec,
            BridgeKind::MotorController(MotorControllerState::new(VoltageTier::Lv, 10_000.0)),
        );
        vfd_builder.place_device(
            vfd_motor_pos,
            NodeDevice::MachineLoad(MachineLoadState::new(
                LoadCategory::InductiveMotor,
                VoltageTier::Lv,
                2_400.0,
            )),
        );

        let mut net_vfd = GridNetwork::from_graph(vfd_builder.build());
        let vfd_motor_id = net_vfd.graph.pos_to_node[&vfd_motor_pos];
        for _ in 0..10 {
            net_vfd.tick_network();
        }
        let NodeDevice::MachineLoad(vfd_motor) = &net_vfd.node(vfd_motor_id).unwrap().device else {
            panic!("expected motor");
        };
        assert!(
            (vfd_motor.effective_speed - 1.0).abs() < 1e-4,
            "VFD-protected motor should hold 100% speed, got {}",
            vfd_motor.effective_speed
        );
    }

    #[test]
    fn lightning_arrester_shunts_surge_safely_while_unprotected_line_ignites() {
        // Protected pylon edge with grounded Lightning Arrester.
        let mut prot_builder = TopologyBuilder::new();
        let src = BlockPos::new(0, 64, 0);
        let arr = BlockPos::new(1, 64, 0);
        let load = BlockPos::new(12, 64, 0);
        prot_builder.place_device(
            src,
            NodeDevice::Alternator(AlternatorState::new(VoltageTier::Mv, 100_000.0)),
        );
        prot_builder.place_device(
            arr,
            NodeDevice::LightningArrester(LightningArresterState::new(VoltageTier::Mv, true)),
        );
        prot_builder.place_wire_line(
            BlockPos::new(2, 64, 0),
            Direction::East,
            10,
            WireBlock::default_for(ConductorKind::InsulatedCopperMv),
        );
        prot_builder.place_device(
            load,
            NodeDevice::MachineLoad(MachineLoadState::new(
                LoadCategory::Resistive,
                VoltageTier::Mv,
                10_000.0,
            )),
        );

        let mut prot_net = GridNetwork::from_graph(prot_builder.build());
        let line_edge_id = prot_net
            .graph
            .edges
            .iter()
            .find(|e| e.length_blocks == 10)
            .unwrap()
            .id;
        prot_net.inject_lightning_strike(line_edge_id, 5_000.0);
        prot_net.tick_network();

        assert!(prot_net.events.wire_fires.is_empty());
        assert!(!prot_net.edge(line_edge_id).unwrap().on_fire);
        let arr_id = prot_net.graph.pos_to_node[&arr];
        let NodeDevice::LightningArrester(arr_state) = &prot_net.node(arr_id).unwrap().device else {
            panic!("expected arrester");
        };
        assert_eq!(arr_state.shunt_count, 1);

        // Unprotected line (no arrester, no breaker) ignites on lightning strike!
        let mut unprot_builder = TopologyBuilder::new();
        unprot_builder.place_device(
            src,
            NodeDevice::Alternator(AlternatorState::new(VoltageTier::Mv, 100_000.0)),
        );
        unprot_builder.place_wire_line(
            BlockPos::new(1, 64, 0),
            Direction::East,
            10,
            WireBlock::default_for(ConductorKind::InsulatedCopperMv),
        );
        unprot_builder.place_device(
            BlockPos::new(11, 64, 0),
            NodeDevice::MachineLoad(MachineLoadState::new(
                LoadCategory::Resistive,
                VoltageTier::Mv,
                10_000.0,
            )),
        );

        let mut unprot_net = GridNetwork::from_graph(unprot_builder.build());
        let u_edge_id = unprot_net.graph.edges[0].id;
        unprot_net.inject_lightning_strike(u_edge_id, 5_000.0);
        unprot_net.tick_network();
        assert!(unprot_net.edge(u_edge_id).unwrap().on_fire);
        assert!(!unprot_net.events.wire_fires.is_empty());
    }

    #[test]
    fn shock_hazard_matches_design_spec() {
        let lv = evaluate_shock_hazard(240.0, InsulationKind::Bare, ShockProtection::None).unwrap();
        assert_eq!(lv.hearts_damage, 1.0);
        assert!(lv.brief_stun);
        assert!(!lv.sets_fire);

        let mv =
            evaluate_shock_hazard(2_400.0, InsulationKind::Damaged, ShockProtection::None).unwrap();
        assert_eq!(mv.hearts_damage, 5.0);
        assert!(mv.sets_fire);
        assert!(mv.knockback >= 1.0);

        let hv =
            evaluate_shock_hazard(33_000.0, InsulationKind::Bare, ShockProtection::None).unwrap();
        assert!(hv.instant_vaporize);
        assert!(
            evaluate_shock_hazard(33_000.0, InsulationKind::Bare, ShockProtection::RubberSuit)
                .is_none()
        );
        assert!(
            evaluate_shock_hazard(230_000.0, InsulationKind::Bare, ShockProtection::PowerArmor)
                .is_none()
        );
    }

    #[test]
    fn out_of_phase_raw_tie_trips_breaker_while_synchroscope_syncs_cleanly() {
        // Two live alternators 180 degrees out of phase slammed onto a common bus with a breaker.
        let mut raw_builder = TopologyBuilder::new();
        let alt1 = AlternatorState::new(VoltageTier::Lv, 10_000.0);
        let mut alt2 = AlternatorState::new(VoltageTier::Lv, 10_000.0);
        alt2.phase_rad = std::f32::consts::PI;

        raw_builder.place_device(BlockPos::new(0, 64, 0), NodeDevice::Alternator(alt1.clone()));
        raw_builder.place_device(
            BlockPos::new(1, 64, 0),
            NodeDevice::BreakerPanel(BreakerPanelState::single(60.0)),
        );
        raw_builder.place_device(BlockPos::new(2, 64, 0), NodeDevice::Alternator(alt2.clone()));
        raw_builder.place_device(
            BlockPos::new(3, 64, 0),
            NodeDevice::MachineLoad(MachineLoadState::new(
                LoadCategory::Resistive,
                VoltageTier::Lv,
                2_400.0,
            )),
        );

        let mut raw_net = GridNetwork::from_graph(raw_builder.build());
        raw_net.tick_network();
        assert!(
            raw_net
                .events
                .breaker_trips
                .iter()
                .any(|e| e.reason == TripReason::OutOfPhaseSync),
            "out-of-phase raw tie should trip breaker with OutOfPhaseSync"
        );

        // Two separate islands linked through an auto-sync Synchroscope bridge synchronize cleanly.
        let mut sync_builder = TopologyBuilder::new();
        sync_builder.place_device(BlockPos::new(0, 64, 0), NodeDevice::Alternator(alt1));
        sync_builder.place_device(BlockPos::new(4, 64, 0), NodeDevice::Alternator(alt2));
        sync_builder.add_bridge(
            BlockPos::new(2, 64, 0),
            BlockPos::new(1, 64, 0),
            BlockPos::new(3, 64, 0),
            BridgeKind::Synchroscope(SynchroscopeState::new(true)),
        );
        let mut sync_net = GridNetwork::from_graph(sync_builder.build());
        sync_net.tick_network();
        let BridgeKind::Synchroscope(sync) = &sync_net.graph.bridges[0].kind else {
            panic!("expected synchroscope");
        };
        assert!(sync.synchronized);
        assert!(sync.closed);
        assert!(sync_net.events.breaker_trips.is_empty());
    }

    #[test]
    fn severe_overload_causes_under_frequency_generator_trip() {
        let mut builder = TopologyBuilder::new();
        builder.place_device(
            BlockPos::new(0, 64, 0),
            NodeDevice::Alternator(AlternatorState::new(VoltageTier::Lv, 5_000.0)),
        );
        builder.place_device(
            BlockPos::new(1, 64, 0),
            NodeDevice::MachineLoad(MachineLoadState::new(
                LoadCategory::Resistive,
                VoltageTier::Lv,
                10_000.0, // 2x generator capacity -> freq drops below 52 Hz!
            )),
        );
        let mut net = GridNetwork::from_graph(builder.build());
        net.tick_network();
        assert!(
            net.events
                .breaker_trips
                .iter()
                .any(|e| e.reason == TripReason::UnderFrequency)
        );
    }
}
