//! Powered Conveyors, physical end-dumping, Level Sensors, PLC Signal Wires, and Smart Filter
//! Robot Arms for **Industry Reforged**.

pub mod conveyor;
pub mod robot_arm;
pub mod signals;
pub mod vacuum_pipe;

pub use conveyor::{
    BeltItem, ConveyorEndMode, ConveyorMotor, ConveyorTickResult, MAX_CONVEYOR_LENGTH,
    MIN_ITEM_SPACING_BLOCKS, PoweredConveyorRun, SpillEvent,
};
pub use robot_arm::{FilterRobotArm, ItemFilter};
pub use signals::{LevelSensor, SensorCondition, SignalBus};
pub use vacuum_pipe::{PneumaticPacket, VacuumItemPipe};

#[cfg(test)]
mod tests {
    use super::*;
    use ir_core::{BlockPos, ConveyorId, Direction, Inventory, ItemStack, SignalChannel, items};
    use ir_grid::{MotorControllerState, VoltageTier};

    #[test]
    fn items_advance_proportional_to_motor_rpm_and_tip_into_underlying_inventory() {
        let mut fast = PoweredConveyorRun::new(
            ConveyorId(1),
            BlockPos::ZERO,
            Direction::East,
            4,
            ConveyorEndMode::OpenEndDump,
        );
        let mut slow = fast.clone();
        fast.motor.speed_multiplier = 1.0; // 0.25 blocks/tick -> 16 ticks for 4 blocks
        slow.motor.speed_multiplier = 0.5; // 0.125 blocks/tick -> 32 ticks for 4 blocks

        assert!(fast.insert_at_input(ItemStack::new(items::raw_iron(), 4)));
        assert!(slow.insert_at_input(ItemStack::new(items::raw_iron(), 4)));

        let mut fast_inv = Inventory::new(1, 64);
        let mut slow_inv = Inventory::new(1, 64);

        for _ in 0..16 {
            fast.tick(Some(&mut fast_inv));
            slow.tick(Some(&mut slow_inv));
        }

        // Fast belt has already delivered all 4 items; half-speed belt is halfway there (pos == 2.0).
        assert_eq!(fast_inv.count_of(&items::raw_iron()), 4);
        assert_eq!(slow_inv.count_of(&items::raw_iron()), 0);
        assert!((slow.items[0].position_blocks - 2.0).abs() < 1e-4);

        for _ in 0..16 {
            slow.tick(Some(&mut slow_inv));
        }
        assert_eq!(slow_inv.count_of(&items::raw_iron()), 4);
    }

    #[test]
    fn open_end_dump_spills_without_sensor_and_pauses_cleanly_with_level_sensor() {
        // Case 1: Without a Level Sensor, continuing to feed a full furnace triggers spill events.
        let mut unguarded = PoweredConveyorRun::new(
            ConveyorId(10),
            BlockPos::ZERO,
            Direction::East,
            2,
            ConveyorEndMode::OpenEndDump,
        );
        let mut full_furnace = Inventory::new(1, 10);
        full_furnace.insert(ItemStack::new(items::raw_iron(), 10)); // 100% full

        assert!(unguarded.insert_at_input(ItemStack::new(items::raw_iron(), 3)));
        let mut total_spills = 0;
        for _ in 0..12 {
            let res = unguarded.tick(Some(&mut full_furnace));
            total_spills += res.spilled.len();
        }
        assert_eq!(total_spills, 1, "full open-end machine must trigger a spill");

        // Case 2: With a Level Sensor (>= 80% full) wired to the Motor Controller -> 0 spilled items!
        let mut guarded = PoweredConveyorRun::new(
            ConveyorId(11),
            BlockPos::ZERO,
            Direction::East,
            2,
            ConveyorEndMode::OpenEndDump,
        );
        let mut furnace_inv = Inventory::new(1, 10);
        let sensor = LevelSensor::new(
            BlockPos::new(2, 0, 0),
            SignalChannel::new(1),
            SensorCondition::AtOrAbovePercent(80),
        );
        let mut vfd = MotorControllerState::new(VoltageTier::Lv, 2_000.0);
        let mut bus = SignalBus::new();

        let mut spills = 0;
        let mut supplied = 0;
        for _ in 0..80 {
            // Keep feeding items onto the belt input while trying to overfill the furnace.
            if supplied < 20 && guarded.insert_at_input(ItemStack::new(items::raw_iron(), 2)) {
                supplied += 2;
            }
            bus.clear();
            bus.emit(sensor.channel, sensor.evaluate_inventory(&furnace_inv));
            bus.drive_vfd_stop_pin(sensor.channel, &mut vfd);
            guarded.motor.enabled = vfd.plc_enabled;

            let res = guarded.tick(Some(&mut furnace_inv));
            spills += res.spilled.len();
        }

        assert_eq!(spills, 0, "Level Sensor + VFD loop must prevent all spills");
        assert!(furnace_inv.fill_ratio() >= 0.80);
        assert!(!vfd.plc_enabled, "VFD should be paused once furnace hits >= 80%");
    }

    #[test]
    fn filter_robot_arm_extracts_only_whitelisted_items_and_stops_when_target_full() {
        let mut belt = PoweredConveyorRun::new(
            ConveyorId(20),
            BlockPos::ZERO,
            Direction::East,
            6,
            ConveyorEndMode::SidePort,
        );
        // Mixed items passing the arm at offset 2.0.
        assert!(belt.insert_at_offset(2.0, ItemStack::new(items::cobblestone(), 4)));
        assert!(belt.insert_at_offset(2.5, ItemStack::new(items::crushed_iron(), 6)));
        belt.motor.enabled = false; // hold items in arm's reach for deterministic pickup test

        let mut arm = FilterRobotArm::new(
            BlockPos::new(2, 0, 1),
            2.25,
            ItemFilter::Whitelist(vec![items::crushed_iron()]),
        );
        arm.max_batch_size = 4;
        arm.cycle_ticks = 2;

        // Target inventory holds at most 5 items.
        let mut target = Inventory::new(1, 5);
        for _ in 0..10 {
            arm.tick_transfer(1.0, &mut belt, &mut target);
        }

        // Only crushed_iron extracted, never cobblestone, and stopped cleanly at target capacity (5).
        assert_eq!(target.count_of(&items::crushed_iron()), 5);
        assert_eq!(target.count_of(&items::cobblestone()), 0);
        assert!(target.is_full());

        // Remaining on belt: 4 cobblestone + 1 leftover crushed_iron (nothing lost or overflowed!).
        let rem_cobble: u32 = belt
            .items
            .iter()
            .filter(|i| i.stack.item == items::cobblestone())
            .map(|i| i.stack.count)
            .sum();
        let rem_iron: u32 = belt
            .items
            .iter()
            .filter(|i| i.stack.item == items::crushed_iron())
            .map(|i| i.stack.count)
            .sum();
        assert_eq!(rem_cobble, 4);
        assert_eq!(rem_iron, 1);
    }

    #[test]
    fn belt_to_belt_handoff_transfers_seamlessly() {
        let mut belt_a = PoweredConveyorRun::new(
            ConveyorId(30),
            BlockPos::ZERO,
            Direction::East,
            2,
            ConveyorEndMode::BeltHandoff,
        );
        let mut belt_b = PoweredConveyorRun::new(
            ConveyorId(31),
            BlockPos::new(2, 0, 0),
            Direction::East,
            2,
            ConveyorEndMode::OpenEndDump,
        );
        let mut dest = Inventory::new(1, 64);
        assert!(belt_a.insert_at_input(ItemStack::new(items::steel_ingot(), 8)));

        for _ in 0..24 {
            belt_a.tick(None);
            belt_a.handoff_to_belt(&mut belt_b);
            belt_b.tick(Some(&mut dest));
        }
        assert_eq!(dest.count_of(&items::steel_ingot()), 8);
    }

    #[test]
    fn vacuum_item_pipe_transports_at_4x_speed_and_remains_sealed() {
        assert!(!VacuumItemPipe::ALLOWS_ROBOT_ARM_EXTRACTION);
        assert!(!VacuumItemPipe::ALLOWS_LEVEL_SENSOR_INSPECTION);

        let mut pipe = VacuumItemPipe::new(1, BlockPos::ZERO, BlockPos::new(20, 12, 0), 20);
        assert!(pipe.inject(ItemStack::new(items::raw_iron(), 64)));
        let mut dest = Inventory::new(2, 64);

        for _ in 0..20 {
            pipe.tick(1.0, &mut dest);
        }
        assert_eq!(dest.count_of(&items::raw_iron()), 64);
    }
}
