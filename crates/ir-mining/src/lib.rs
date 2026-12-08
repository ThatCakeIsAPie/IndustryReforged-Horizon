//! Dual mining systems for **Industry Reforged**:
//! - Massive **Mechanical Gantry Drill Quarry** (`3x3` chunk default prefab or 4-Landmark custom
//!   bounds up to `64x64`, overhead steel gantry builder, spinning drill head traversal, bedrock/lava/unloaded safety stops)
//! - Compact **`3x3x3` Deep Bore / Strip Drills** feeding parallel rows onto a shared conveyor bus.

pub mod quarry;
pub mod strip_drill;
pub mod world;

pub use quarry::{BoundsError, GantryQuarry, QuarryBounds, QuarryPhase, QuarryTickResult};
pub use strip_drill::{DeepBoreDrill, StripDrillStatus};
pub use world::{BlockSample, MemoryMiningWorld, MiningWorldView};

#[cfg(test)]
mod tests {
    use super::*;
    use ir_core::{
        BlockPos, ConveyorId, Direction, Inventory, IrConfig, ItemStack, QuarryId, items,
    };
    use ir_logistics::{ConveyorEndMode, PoweredConveyorRun};

    #[test]
    fn landmarks_validate_rectangle_bounds_and_default_prefab_is_3x3_chunks() {
        let cfg = IrConfig::default();
        let prefab = QuarryBounds::default_prefab(BlockPos::new(0, 64, 0), Direction::East, &cfg);
        assert_eq!(prefab.width(), 48);
        assert_eq!(prefab.depth(), 48);
        assert_eq!(prefab.frame_height(), 16);
        assert!(prefab.chunk_coords().len() >= 9);

        // Valid 4-Landmark 5x5 rectangle.
        let valid = QuarryBounds::from_landmarks(
            &[
                BlockPos::new(0, 64, 0),
                BlockPos::new(4, 64, 0),
                BlockPos::new(0, 64, 4),
                BlockPos::new(4, 64, 4),
            ],
            cfg.quarry_max_size,
            16,
            0,
        )
        .expect("valid 5x5 rectangle should pass");
        assert_eq!(valid.width(), 5);
        assert_eq!(valid.depth(), 5);

        // Oversized (> 64) rejected cleanly.
        let oversized = QuarryBounds::from_landmarks(
            &[
                BlockPos::new(0, 64, 0),
                BlockPos::new(70, 64, 0),
                BlockPos::new(0, 64, 10),
                BlockPos::new(70, 64, 10),
            ],
            64,
            16,
            0,
        );
        assert!(matches!(oversized, Err(BoundsError::ExceedsMaxSize { .. })));

        // Mismatched Y rejected cleanly.
        let bad_y = QuarryBounds::from_landmarks(
            &[
                BlockPos::new(0, 64, 0),
                BlockPos::new(4, 65, 0),
                BlockPos::new(0, 64, 4),
                BlockPos::new(4, 64, 4),
            ],
            64,
            16,
            0,
        );
        assert_eq!(bad_y, Err(BoundsError::MismatchedY));
    }

    #[test]
    fn gantry_quarry_builds_frame_digs_layer_by_layer_and_stops_at_bedrock_lava_unloaded() {
        let bounds = QuarryBounds::from_landmarks(
            &[
                BlockPos::new(0, 10, 0),
                BlockPos::new(4, 10, 0),
                BlockPos::new(0, 10, 4),
                BlockPos::new(4, 10, 4),
            ],
            64,
            5,
            0,
        )
        .unwrap();

        let mut world = MemoryMiningWorld::new();
        // Interior pit is x in 1..=3, z in 1..=3 (9 blocks per layer).
        // Layer y=9: raw iron ore; Layer y=8: cobblestone; Layer y=7: bedrock!
        world.fill_box(
            1,
            3,
            9,
            9,
            1,
            3,
            BlockSample::Mineable {
                hardness: 1.0,
                drops: vec![ItemStack::new(items::raw_iron(), 1)],
            },
        );
        world.fill_box(
            1,
            3,
            8,
            8,
            1,
            3,
            BlockSample::Mineable {
                hardness: 1.0,
                drops: vec![ItemStack::new(items::cobblestone(), 1)],
            },
        );
        world.fill_box(1, 3, 7, 7, 1, 3, BlockSample::Bedrock);

        let mut quarry = GantryQuarry::new(QuarryId(1), BlockPos::new(-1, 10, 2), bounds);
        let expected_frame_len = quarry.frame_positions.len();

        // Step 1: Must erect entire steel gantry frame BEFORE breaking any pit block.
        for _ in 0..expected_frame_len {
            let res = quarry.tick(1.0, &mut world);
            assert!(res.frame_placed.is_some());
            assert!(res.block_broken.is_none());
        }
        assert!(quarry.is_frame_complete());
        assert_eq!(world.placed_frames.len(), expected_frame_len);
        assert_eq!(quarry.phase, QuarryPhase::Excavating);

        // Step 2: Excavate both layers until hitting bedrock at y=7.
        for _ in 0..200 {
            quarry.tick(1.0, &mut world);
            if quarry.phase == QuarryPhase::Complete {
                break;
            }
        }
        assert_eq!(quarry.phase, QuarryPhase::Complete);
        assert_eq!(quarry.blocks_mined, 18);
        assert_eq!(quarry.output_buffer.count_of(&items::raw_iron()), 9);
        assert_eq!(quarry.output_buffer.count_of(&items::cobblestone()), 9);

        // Verify layer-by-layer order: all y=9 blocks broken before any y=8 block.
        let first_9 = &world.broken_positions[..9];
        let next_9 = &world.broken_positions[9..18];
        assert!(first_9.iter().all(|p| p.y == 9));
        assert!(next_9.iter().all(|p| p.y == 8));

        // Step 3: Verify lava and unloaded-chunk stop conditions.
        let mut lava_world = MemoryMiningWorld::new();
        lava_world.set_block(BlockPos::new(1, 9, 1), BlockSample::Lava);
        let mut lava_quarry = GantryQuarry::new(QuarryId(2), BlockPos::new(-1, 10, 2), bounds);
        lava_quarry.phase = QuarryPhase::Excavating;
        lava_quarry.tick(1.0, &mut lava_world);
        assert_eq!(
            lava_quarry.phase,
            QuarryPhase::StoppedAtLava(BlockPos::new(1, 9, 1))
        );

        let mut unloaded_world = MemoryMiningWorld::new();
        unloaded_world.set_block(BlockPos::new(1, 9, 1), BlockSample::Unloaded);
        let mut unloaded_quarry = GantryQuarry::new(QuarryId(3), BlockPos::new(-1, 10, 2), bounds);
        unloaded_quarry.phase = QuarryPhase::Excavating;
        unloaded_quarry.tick(1.0, &mut unloaded_world);
        assert_eq!(unloaded_quarry.phase, QuarryPhase::PausedUnloaded);
    }

    #[test]
    fn multiple_strip_drills_feed_shared_conveyor_bus_without_dropping_items() {
        let mut world = MemoryMiningWorld::new();
        // 3 parallel 3x3x3 Deep Bore Drills placed at x=2, x=6, x=10 along a shared 16-block bus!
        let drill_xs = [2, 6, 10];
        let mut drills = Vec::new();
        for (idx, &x) in drill_xs.iter().enumerate() {
            // 2 layers of iron ore (9 * 2 = 18 blocks per drill => 54 total), then bedrock at y=7.
            world.fill_box(
                x - 1,
                x + 1,
                8,
                9,
                -1,
                1,
                BlockSample::Mineable {
                    hardness: 0.8,
                    drops: vec![ItemStack::new(items::raw_iron(), 1)],
                },
            );
            world.fill_box(x - 1, x + 1, 7, 7, -1, 1, BlockSample::Bedrock);
            let drill = DeepBoreDrill::new(QuarryId(10 + idx as u32), BlockPos::new(x, 10, 0), x as f32, 0);
            assert_eq!(drill.rig_footprint_3x3x3().len(), 27);
            drills.push(drill);
        }

        let mut shared_bus = PoweredConveyorRun::new(
            ConveyorId(100),
            BlockPos::new(0, 10, 2),
            Direction::East,
            16,
            ConveyorEndMode::SidePort,
        );
        let mut collector = Inventory::new(4, 64);

        let mut total_spills = 0;
        for _ in 0..300 {
            for drill in &mut drills {
                drill.tick(1.0, &mut world, Some(&mut shared_bus));
            }
            let res = shared_bus.tick(Some(&mut collector));
            total_spills += res.spilled.len();
        }

        assert_eq!(total_spills, 0, "shared bus must never drop items");
        assert!(drills.iter().all(|d| d.status == StripDrillStatus::Complete));
        assert_eq!(
            collector.count_of(&items::raw_iron()),
            54,
            "all 54 mined ores from 3 parallel Strip Drills must reach the collector cleanly"
        );
    }
}
