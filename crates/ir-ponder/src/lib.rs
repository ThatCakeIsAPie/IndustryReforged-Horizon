//! Data-driven Ponder visual tutorial storyboards for **Industry Reforged**.
//!
//! Serializes cleanly to JSON so Create-Horizon's `Hold W` Ponder viewer (when installed) or
//! Industry Reforged's built-in fallback viewer can play all 6 core V1 animated lessons,
//! demonstrating both safe engineering and honest failure modes.

use ir_core::{BlockId, BlockPos, ItemId};
use serde::{Deserialize, Serialize};

/// Visual tone for an overlay callout box in a Ponder scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CalloutTone {
    Info,
    Safe,
    Warning,
    FailureMode,
}

/// Visual highlight overlay drawn over a block or wire run inside a Ponder diorama.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SceneHighlight {
    pub from: BlockPos,
    pub to: BlockPos,
    pub tone: CalloutTone,
    pub label: String,
}

/// A single timed beat inside a [`PonderStoryboard`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PonderStep {
    pub tick_offset: u32,
    pub duration_ticks: u32,
    pub caption: String,
    pub tone: CalloutTone,
    pub place_blocks: Vec<(BlockPos, BlockId)>,
    pub highlights: Vec<SceneHighlight>,
    /// Optional particle/audio cue identifier (e.g. `"breaker_clack"`, `"wire_fire"`, `"ac_hum"`).
    pub effect_cue: Option<String>,
}

/// Complete animated Ponder storyboard attached to one or more trigger items/blocks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PonderStoryboard {
    pub id: String,
    pub title: String,
    pub summary: String,
    pub triggers: Vec<ItemId>,
    /// Diorama footprint size `(width_x, height_y, depth_z)`.
    pub scene_size: (u32, u32, u32),
    pub shows_failure_mode: bool,
    pub steps: Vec<PonderStep>,
}

impl PonderStoryboard {
    pub fn total_duration_ticks(&self) -> u32 {
        self.steps
            .iter()
            .map(|s| s.tick_offset + s.duration_ticks)
            .max()
            .unwrap_or(0)
    }

    pub fn to_json_pretty(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }
}

/// Returns all 6 core Version 1 Ponder storyboards specified in `DESIGN.md` Section 8.
pub fn v1_storyboards() -> Vec<PonderStoryboard> {
    vec![
        your_first_alternator(),
        ac_vs_dc_and_rectifiers(),
        transformers_and_line_loss(),
        breaker_panels_vs_fires(),
        conveyors_and_level_sensors(),
        gantry_quarry_setup(),
    ]
}

fn your_first_alternator() -> PonderStoryboard {
    PonderStoryboard {
        id: "your_first_alternator".into(),
        title: "Your First Alternator".into(),
        summary: "Generate 60 Hz AC power from a Create Steam Engine shaft or a standalone Coal Steam Boiler."
            .into(),
        triggers: vec![
            ItemId::ir("alternator"),
            ItemId::ir("coal_steam_boiler"),
        ],
        scene_size: (7, 4, 5),
        shows_failure_mode: false,
        steps: vec![
            PonderStep {
                tick_offset: 0,
                duration_ticks: 60,
                caption: "Bolt an Alternator onto a Create Steam Engine shaft—or a standalone Coal Steam Boiler."
                    .into(),
                tone: CalloutTone::Info,
                place_blocks: vec![
                    (BlockPos::new(1, 1, 2), BlockId::ir("coal_steam_boiler")),
                    (BlockPos::new(2, 1, 2), BlockId::ir("alternator")),
                ],
                highlights: vec![SceneHighlight {
                    from: BlockPos::new(2, 1, 2),
                    to: BlockPos::new(2, 1, 2),
                    tone: CalloutTone::Safe,
                    label: "240 V AC • 60.0 Hz".into(),
                }],
                effect_cue: Some("alternator_hum".into()),
            },
            PonderStep {
                tick_offset: 60,
                duration_ticks: 70,
                caption: "Run LV Copper Wire through a Breaker Panel to your first Electric Furnace or Crusher."
                    .into(),
                tone: CalloutTone::Safe,
                place_blocks: vec![
                    (BlockPos::new(3, 1, 2), BlockId::ir("breaker_panel")),
                    (BlockPos::new(4, 1, 2), BlockId::ir("copper_wire_lv")),
                    (BlockPos::new(5, 1, 2), BlockId::ir("electric_furnace")),
                ],
                highlights: vec![SceneHighlight {
                    from: BlockPos::new(4, 1, 2),
                    to: BlockPos::new(5, 1, 2),
                    tone: CalloutTone::Safe,
                    label: "Resistive loads work on AC or DC".into(),
                }],
                effect_cue: None,
            },
        ],
    }
}

fn ac_vs_dc_and_rectifiers() -> PonderStoryboard {
    PonderStoryboard {
        id: "ac_vs_dc_and_rectifiers".into(),
        title: "AC vs DC & Rectifiers".into(),
        summary: "Why Hall-Heroult Aluminum Electrolysis needs Rectified DC—and what happens on raw AC."
            .into(),
        triggers: vec![
            ItemId::ir("rectifier"),
            ItemId::ir("hall_heroult_cell"),
            ItemId::ir("inverter"),
        ],
        scene_size: (7, 4, 5),
        shows_failure_mode: true,
        steps: vec![
            PonderStep {
                tick_offset: 0,
                duration_ticks: 70,
                caption: "Failure Mode: Wiring raw 60 Hz AC straight into a Hall-Heroult Electrolysis Cell makes it stutter, buzz, and overheat!"
                    .into(),
                tone: CalloutTone::FailureMode,
                place_blocks: vec![
                    (BlockPos::new(1, 1, 2), BlockId::ir("alternator")),
                    (BlockPos::new(2, 1, 2), BlockId::ir("mv_cable")),
                    (BlockPos::new(3, 1, 2), BlockId::ir("hall_heroult_cell")),
                ],
                highlights: vec![SceneHighlight {
                    from: BlockPos::new(3, 1, 2),
                    to: BlockPos::new(3, 1, 2),
                    tone: CalloutTone::FailureMode,
                    label: "Wrong Mode! Raw AC on DC Cell".into(),
                }],
                effect_cue: Some("ac_stutter_arc".into()),
            },
            PonderStep {
                tick_offset: 70,
                duration_ticks: 70,
                caption: "Fix: Insert a Rectifier (AC -> DC) inline to deliver clean DC and smelt Alumina + Carbon into Aluminum Ingots."
                    .into(),
                tone: CalloutTone::Safe,
                place_blocks: vec![
                    (BlockPos::new(2, 1, 2), BlockId::ir("rectifier")),
                    (BlockPos::new(3, 1, 2), BlockId::ir("mv_cable")),
                    (BlockPos::new(4, 1, 2), BlockId::ir("hall_heroult_cell")),
                ],
                highlights: vec![SceneHighlight {
                    from: BlockPos::new(2, 1, 2),
                    to: BlockPos::new(4, 1, 2),
                    tone: CalloutTone::Safe,
                    label: "Clean DC • 100% Electrolysis".into(),
                }],
                effect_cue: Some("rectifier_hum".into()),
            },
        ],
    }
}

fn transformers_and_line_loss() -> PonderStoryboard {
    PonderStoryboard {
        id: "transformers_and_line_loss".into(),
        title: "Transformers & Line Loss".into(),
        summary: "Step voltage up 10x to cut I²R heat loss by 100x—and never feed DC into an AC Transformer."
            .into(),
        triggers: vec![
            ItemId::ir("transformer_lv_mv"),
            ItemId::ir("mv_cable"),
        ],
        scene_size: (9, 4, 5),
        shows_failure_mode: true,
        steps: vec![
            PonderStep {
                tick_offset: 0,
                duration_ticks: 65,
                caption: "Long LV (240 V) runs carry high amps, wasting power as I²R heat and sagging voltage."
                    .into(),
                tone: CalloutTone::Warning,
                place_blocks: vec![
                    (BlockPos::new(1, 1, 2), BlockId::ir("alternator")),
                    (BlockPos::new(2, 1, 2), BlockId::ir("copper_wire_lv")),
                    (BlockPos::new(6, 1, 2), BlockId::ir("electric_crusher")),
                ],
                highlights: vec![SceneHighlight {
                    from: BlockPos::new(2, 1, 2),
                    to: BlockPos::new(5, 1, 2),
                    tone: CalloutTone::Warning,
                    label: "40 A -> Heavy I²R Drop".into(),
                }],
                effect_cue: None,
            },
            PonderStep {
                tick_offset: 65,
                duration_ticks: 70,
                caption: "Step up 10x to MV (2,400 V) with an AC Transformer: current drops 10x and line loss drops 100x!"
                    .into(),
                tone: CalloutTone::Safe,
                place_blocks: vec![
                    (BlockPos::new(2, 1, 2), BlockId::ir("transformer_lv_mv")),
                    (BlockPos::new(3, 1, 2), BlockId::ir("mv_cable")),
                    (BlockPos::new(6, 1, 2), BlockId::ir("transformer_lv_mv")),
                ],
                highlights: vec![SceneHighlight {
                    from: BlockPos::new(3, 1, 2),
                    to: BlockPos::new(5, 1, 2),
                    tone: CalloutTone::Safe,
                    label: "4 A @ 2.4 kV -> 100x Less Loss".into(),
                }],
                effect_cue: None,
            },
            PonderStep {
                tick_offset: 135,
                duration_ticks: 65,
                caption: "Failure Mode: Feeding DC (Battery/Solar without an Inverter) into a Transformer outputs 0 V and overheats the core!"
                    .into(),
                tone: CalloutTone::FailureMode,
                place_blocks: vec![
                    (BlockPos::new(1, 1, 2), BlockId::ir("battery_bank")),
                    (BlockPos::new(2, 1, 2), BlockId::ir("transformer_lv_mv")),
                ],
                highlights: vec![SceneHighlight {
                    from: BlockPos::new(2, 1, 2),
                    to: BlockPos::new(2, 1, 2),
                    tone: CalloutTone::FailureMode,
                    label: "DC Core Saturation! Add Inverter".into(),
                }],
                effect_cue: Some("transformer_dc_buzz".into()),
            },
        ],
    }
}

fn breaker_panels_vs_fires() -> PonderStoryboard {
    PonderStoryboard {
        id: "breaker_panels_vs_fires".into(),
        title: "Breaker Panels vs Electrical Fires".into(),
        summary: "Protect every circuit with a Breaker Panel or risk overloaded wires catching fire until powered down."
            .into(),
        triggers: vec![
            ItemId::ir("breaker_panel"),
            ItemId::ir("disconnect_switch"),
            ItemId::ir("lightning_arrester"),
        ],
        scene_size: (7, 4, 5),
        shows_failure_mode: true,
        steps: vec![
            PonderStep {
                tick_offset: 0,
                duration_ticks: 75,
                caption: "Failure Mode: Overloading an unprotected 60 A copper wire makes it smoke (120°C), glow orange (220°C), and catch fire (300°C) until you cut power!"
                    .into(),
                tone: CalloutTone::FailureMode,
                place_blocks: vec![
                    (BlockPos::new(1, 1, 1), BlockId::ir("alternator")),
                    (BlockPos::new(2, 1, 1), BlockId::ir("copper_wire_lv")),
                    (BlockPos::new(3, 1, 1), BlockId::ir("electric_arc_furnace")),
                ],
                highlights: vec![SceneHighlight {
                    from: BlockPos::new(2, 1, 1),
                    to: BlockPos::new(2, 1, 1),
                    tone: CalloutTone::FailureMode,
                    label: "ON FIRE! Cut upstream power!".into(),
                }],
                effect_cue: Some("wire_fire".into()),
            },
            PonderStep {
                tick_offset: 75,
                duration_ticks: 75,
                caption: "Safe Wiring: A 60 A Breaker Panel trips open with a loud CLACK before the wire ever reaches 120°C—saving your base."
                    .into(),
                tone: CalloutTone::Safe,
                place_blocks: vec![
                    (BlockPos::new(1, 1, 3), BlockId::ir("alternator")),
                    (BlockPos::new(2, 1, 3), BlockId::ir("breaker_panel")),
                    (BlockPos::new(3, 1, 3), BlockId::ir("copper_wire_lv")),
                    (BlockPos::new(4, 1, 3), BlockId::ir("electric_arc_furnace")),
                ],
                highlights: vec![SceneHighlight {
                    from: BlockPos::new(2, 1, 3),
                    to: BlockPos::new(2, 1, 3),
                    tone: CalloutTone::Safe,
                    label: "*CLACK* Tripped Safely".into(),
                }],
                effect_cue: Some("breaker_clack".into()),
            },
        ],
    }
}

fn conveyors_and_level_sensors() -> PonderStoryboard {
    PonderStoryboard {
        id: "conveyors_and_level_sensors".into(),
        title: "Conveyors & Level Sensors".into(),
        summary: "Prevent end-dumping belt spills with a Level Sensor, Signal Wire, and Motor Controller (VFD)."
            .into(),
        triggers: vec![
            ItemId::ir("powered_conveyor"),
            ItemId::ir("conveyor_motor"),
            ItemId::ir("level_sensor"),
            ItemId::ir("motor_controller"),
            ItemId::ir("filter_robot_arm"),
        ],
        scene_size: (7, 4, 5),
        shows_failure_mode: true,
        steps: vec![
            PonderStep {
                tick_offset: 0,
                duration_ticks: 65,
                caption: "Powered Conveyors tip items directly into open furnaces below—but if the furnace fills up, items spill onto the floor!"
                    .into(),
                tone: CalloutTone::FailureMode,
                place_blocks: vec![
                    (BlockPos::new(1, 2, 2), BlockId::ir("powered_conveyor")),
                    (BlockPos::new(2, 2, 2), BlockId::ir("powered_conveyor")),
                    (BlockPos::new(3, 1, 2), BlockId::ir("electric_furnace")),
                ],
                highlights: vec![SceneHighlight {
                    from: BlockPos::new(3, 2, 2),
                    to: BlockPos::new(3, 1, 2),
                    tone: CalloutTone::FailureMode,
                    label: "Overflow Spill!".into(),
                }],
                effect_cue: Some("item_spill".into()),
            },
            PonderStep {
                tick_offset: 65,
                duration_ticks: 75,
                caption: "Clip a Level Sensor (stop >= 80%) to the furnace and run Signal Wire to the Motor Controller (VFD): the belt pauses cleanly with zero spills!"
                    .into(),
                tone: CalloutTone::Safe,
                place_blocks: vec![
                    (BlockPos::new(3, 1, 3), BlockId::ir("level_sensor")),
                    (BlockPos::new(2, 1, 3), BlockId::ir("signal_wire")),
                    (BlockPos::new(1, 1, 3), BlockId::ir("motor_controller")),
                ],
                highlights: vec![SceneHighlight {
                    from: BlockPos::new(1, 1, 3),
                    to: BlockPos::new(3, 1, 3),
                    tone: CalloutTone::Safe,
                    label: "PLC Pause @ 80% + Sag Smoothing".into(),
                }],
                effect_cue: None,
            },
        ],
    }
}

fn gantry_quarry_setup() -> PonderStoryboard {
    PonderStoryboard {
        id: "gantry_quarry_setup".into(),
        title: "Setting Up a Gantry Quarry".into(),
        summary: "Deploy a 3x3 chunk Mechanical Gantry Drill Quarry (or 4-Landmark custom bounds) and route ore onto conveyors."
            .into(),
        triggers: vec![
            ItemId::ir("quarry_controller"),
            ItemId::ir("quarry_landmark"),
            ItemId::ir("deep_bore_drill"),
        ],
        scene_size: (9, 6, 9),
        shows_failure_mode: false,
        steps: vec![
            PonderStep {
                tick_offset: 0,
                duration_ticks: 65,
                caption: "Drop a Quarry Controller for an instant 3x3 chunk (48x48) gantry—or frame any rectangle up to 64x64 with 4 Landmarks."
                    .into(),
                tone: CalloutTone::Info,
                place_blocks: vec![
                    (BlockPos::new(1, 1, 4), BlockId::ir("quarry_controller")),
                    (BlockPos::new(2, 1, 2), BlockId::ir("quarry_landmark")),
                    (BlockPos::new(6, 1, 2), BlockId::ir("quarry_landmark")),
                    (BlockPos::new(2, 1, 6), BlockId::ir("quarry_landmark")),
                    (BlockPos::new(6, 1, 6), BlockId::ir("quarry_landmark")),
                ],
                highlights: vec![SceneHighlight {
                    from: BlockPos::new(2, 1, 2),
                    to: BlockPos::new(6, 5, 6),
                    tone: CalloutTone::Info,
                    label: "Steel Gantry Footprint".into(),
                }],
                effect_cue: None,
            },
            PonderStep {
                tick_offset: 65,
                duration_ticks: 75,
                caption: "Supply MV AC power and attach a Powered Conveyor to the controller: the gantry erects itself, spins its drill head, and stops cleanly at bedrock or lava."
                    .into(),
                tone: CalloutTone::Safe,
                place_blocks: vec![
                    (BlockPos::new(0, 1, 4), BlockId::ir("powered_conveyor")),
                    (BlockPos::new(1, 2, 4), BlockId::ir("mv_cable")),
                ],
                highlights: vec![SceneHighlight {
                    from: BlockPos::new(0, 1, 4),
                    to: BlockPos::new(1, 2, 4),
                    tone: CalloutTone::Safe,
                    label: "MV Power + Conveyor Output Bus".into(),
                }],
                effect_cue: Some("quarry_drill_spin".into()),
            },
        ],
    }
}

/// Returns all 10 Ponder storyboards across V1 (6 core), V2 (Oil, Rail, Roboports), and V3 (Space).
pub fn all_storyboards() -> Vec<PonderStoryboard> {
    let mut boards = v1_storyboards();
    boards.extend([
        oil_refinery_and_prospecting(),
        electrified_rail_and_regen(),
        roboports_and_maintenance(),
        rocket_silo_and_asteroids(),
    ]);
    boards
}

fn oil_refinery_and_prospecting() -> PonderStoryboard {
    PonderStoryboard {
        id: "oil_refinery_and_prospecting".into(),
        title: "Subsurface Oil & 3-Stream Refinery".into(),
        summary: "Prospect oil basins (or run Coal Liquefaction) and distill Crude Oil into Rubber/Plastic, Refined Fuel, and Sulfuric Acid."
            .into(),
        triggers: vec![
            ItemId::ir("pumpjack"),
            ItemId::ir("distillation_refinery"),
            ItemId::ir("coal_liquefaction_unit"),
            ItemId::ir("core_sampler"),
        ],
        scene_size: (9, 5, 5),
        shows_failure_mode: false,
        steps: vec![
            PonderStep {
                tick_offset: 0,
                duration_ticks: 65,
                caption: "Sample the ground with a Core Sampler or Radar Survey Tower to find oil pockets—or convert bulk Coal + Steam via Coal Liquefaction."
                    .into(),
                tone: CalloutTone::Info,
                place_blocks: vec![
                    (BlockPos::new(1, 1, 2), BlockId::ir("pumpjack")),
                    (BlockPos::new(2, 1, 2), BlockId::ir("oil_pipeline")),
                    (BlockPos::new(3, 1, 2), BlockId::ir("oil_pipeline")),
                ],
                highlights: vec![SceneHighlight {
                    from: BlockPos::new(1, 1, 2),
                    to: BlockPos::new(3, 1, 2),
                    tone: CalloutTone::Safe,
                    label: "Crude Oil -> Pressurized Pipeline".into(),
                }],
                effect_cue: None,
            },
            PonderStep {
                tick_offset: 65,
                duration_ticks: 70,
                caption: "The Distillation Refinery splits Crude Oil into 3 clean streams: Rubber/Plastic, Refined Fuel, and Sulfuric Acid (for 4x Leaching!)."
                    .into(),
                tone: CalloutTone::Safe,
                place_blocks: vec![
                    (BlockPos::new(4, 1, 2), BlockId::ir("distillation_refinery")),
                    (BlockPos::new(6, 1, 2), BlockId::ir("chemical_leacher")),
                ],
                highlights: vec![SceneHighlight {
                    from: BlockPos::new(4, 1, 2),
                    to: BlockPos::new(6, 1, 2),
                    tone: CalloutTone::Safe,
                    label: "3 Clean Streams • 4x Ore Leaching".into(),
                }],
                effect_cue: None,
            },
        ],
    }
}

fn electrified_rail_and_regen() -> PonderStoryboard {
    PonderStoryboard {
        id: "electrified_rail_and_regen".into(),
        title: "Electrified Rail & Regen Braking".into(),
        summary: "Wire HV power into Traction Substations and Overhead Catenary Masts to run electric freight trains with downhill regenerative braking."
            .into(),
        triggers: vec![
            ItemId::ir("traction_substation"),
            ItemId::ir("catenary_mast"),
            ItemId::ir("ir_railroad_track"),
        ],
        scene_size: (9, 5, 5),
        shows_failure_mode: false,
        steps: vec![
            PonderStep {
                tick_offset: 0,
                duration_ticks: 70,
                caption: "Connect a Trackside Traction Substation to your 33 kV HV line and place Catenary Masts along IR or Create-Horizon tracks."
                    .into(),
                tone: CalloutTone::Info,
                place_blocks: vec![
                    (BlockPos::new(1, 1, 1), BlockId::ir("traction_substation")),
                    (BlockPos::new(2, 1, 2), BlockId::ir("catenary_mast")),
                    (BlockPos::new(6, 1, 2), BlockId::ir("catenary_mast")),
                ],
                highlights: vec![SceneHighlight {
                    from: BlockPos::new(2, 1, 2),
                    to: BlockPos::new(6, 3, 2),
                    tone: CalloutTone::Safe,
                    label: "Overhead Catenary • Downhill Regen".into(),
                }],
                effect_cue: None,
            },
        ],
    }
}

fn roboports_and_maintenance() -> PonderStoryboard {
    PonderStoryboard {
        id: "roboports_and_maintenance".into(),
        title: "Roboports & Machine Maintenance".into(),
        summary: "Service worn machines manually with an Engineer's Wrench, with MineColonies colonists, or automatically via Roboport repair drones."
            .into(),
        triggers: vec![
            ItemId::ir("roboport"),
            ItemId::ir("engineers_wrench"),
            ItemId::ir("charging_pad"),
        ],
        scene_size: (7, 4, 5),
        shows_failure_mode: false,
        steps: vec![
            PonderStep {
                tick_offset: 0,
                duration_ticks: 70,
                caption: "Stock a Roboport with Lubricant, Carbon Brushes, and Bearings: repair drones automatically service worn machines before they pause."
                    .into(),
                tone: CalloutTone::Safe,
                place_blocks: vec![
                    (BlockPos::new(1, 1, 2), BlockId::ir("roboport")),
                    (BlockPos::new(4, 1, 2), BlockId::ir("electric_crusher")),
                ],
                highlights: vec![SceneHighlight {
                    from: BlockPos::new(1, 1, 2),
                    to: BlockPos::new(4, 1, 2),
                    tone: CalloutTone::Safe,
                    label: "Shared MaintenanceQueue Dispatch".into(),
                }],
                effect_cue: None,
            },
        ],
    }
}

fn rocket_silo_and_asteroids() -> PonderStoryboard {
    PonderStoryboard {
        id: "rocket_silo_and_asteroids".into(),
        title: "Rocket Silos & Orbital Asteroid Mining".into(),
        summary: "Assemble a rocket with Low-Density Structures, Rocket Control Units, and Rocket Fuel to dock onto orbital asteroids for Iridium, Titanium, and Helium-3."
            .into(),
        triggers: vec![
            ItemId::ir("rocket_silo"),
            ItemId::ir("earth_landing_pad"),
            ItemId::ir("fusion_reactor"),
        ],
        scene_size: (9, 7, 9),
        shows_failure_mode: false,
        steps: vec![
            PonderStep {
                tick_offset: 0,
                duration_ticks: 75,
                caption: "Feed Low-Density Structures, Rocket Control Units, and Rocket Fuel into the Rocket Silo, then launch into the Orbital Asteroid Dimension!"
                    .into(),
                tone: CalloutTone::Info,
                place_blocks: vec![
                    (BlockPos::new(4, 1, 4), BlockId::ir("rocket_silo")),
                    (BlockPos::new(1, 1, 4), BlockId::ir("earth_landing_pad")),
                ],
                highlights: vec![SceneHighlight {
                    from: BlockPos::new(4, 1, 4),
                    to: BlockPos::new(4, 6, 4),
                    tone: CalloutTone::Safe,
                    label: "Orbital Flight -> Iridium, Titanium & He-3".into(),
                }],
                effect_cue: Some("rocket_launch".into()),
            },
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn all_six_v1_storyboards_are_valid_and_roundtrip_json() {
        let v1 = v1_storyboards();
        assert_eq!(v1.len(), 6);

        let boards = all_storyboards();
        assert_eq!(boards.len(), 10);

        let mut ids = HashSet::new();
        for board in &boards {
            assert!(ids.insert(board.id.clone()), "duplicate storyboard id");
            assert!(!board.title.is_empty());
            assert!(!board.triggers.is_empty());
            assert!(!board.steps.is_empty());
            assert!(board.total_duration_ticks() > 0);

            let (sx, sy, sz) = board.scene_size;
            for step in &board.steps {
                assert!(!step.caption.is_empty());
                assert!(step.duration_ticks > 0);
                for (pos, _) in &step.place_blocks {
                    assert!(pos.x >= 0 && (pos.x as u32) < sx);
                    assert!(pos.y >= 0 && (pos.y as u32) < sy);
                    assert!(pos.z >= 0 && (pos.z as u32) < sz);
                }
            }

            let json = board.to_json_pretty().expect("serialize storyboard");
            let decoded: PonderStoryboard =
                serde_json::from_str(&json).expect("deserialize storyboard");
            assert_eq!(&decoded, board);
        }

        // At least 4 storyboards explicitly demonstrate honest failure modes.
        let failure_demos = v1.iter().filter(|b| b.shows_failure_mode).count();
        assert!(failure_demos >= 4);
    }
}
