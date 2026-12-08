//! Core shared types, configuration, inventories, wear/maintenance queues, and grid events for
//! **Industry Reforged**.
//!
//! This crate has zero dependency on Horizon's game engine so every simulation crate can be
//! compiled and tested headlessly via `cargo test --workspace`.

pub mod config;
pub mod events;
pub mod ids;
pub mod inventory;
pub mod maintenance;

pub use config::IrConfig;
pub use events::{BreakerTrippedEvent, GridEventLog, ShockHazard, TripReason, WireFireEvent};
pub use ids::{
    BlockId, BlockPos, ConveyorId, Direction, EdgeId, FluidId, IslandId, ItemId, MOD_ID,
    MachineId, NodeId, QuarryId, SignalChannel, fluids, items,
};
pub use inventory::{FluidStack, FluidTank, Inventory, ItemStack};
pub use maintenance::{MaintenancePart, MaintenanceQueue, MaintenanceStatus, MaintenanceTicket, WearState};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_disables_maintenance_for_v1() {
        let cfg = IrConfig::default();
        assert!(!cfg.maintenance_enabled);
        assert!(!cfg.industrial_raids_enabled);
        assert_eq!(cfg.grid_nominal_hz, 60.0);
        assert_eq!(cfg.quarry_max_size, 64);
        assert_eq!(cfg.quarry_default_chunks_xz, 3);
        assert_eq!(cfg.quarry_default_height, 16);
        assert_eq!(cfg.conveyor_max_length, 64);
    }

    #[test]
    fn wear_state_degrades_only_when_maintenance_enabled() {
        let mut wear = WearState::new();
        wear.record_cycle(7_500);
        assert_eq!(wear.status(false), MaintenanceStatus::Nominal);
        assert_eq!(wear.speed_multiplier(false), 1.0);

        assert_eq!(wear.status(true), MaintenanceStatus::Degraded);
        assert!((wear.speed_multiplier(true) - 0.85).abs() < 1e-6);

        wear.record_cycle(5_000);
        assert_eq!(wear.wear, WearState::MAX_WEAR);
        assert_eq!(wear.status(false), MaintenanceStatus::Nominal);
        assert_eq!(wear.status(true), MaintenanceStatus::NeedsMaintenance);
        assert_eq!(wear.speed_multiplier(true), 0.0);

        wear.service();
        assert_eq!(wear.wear, 0);
        assert_eq!(wear.status(true), MaintenanceStatus::Nominal);
    }

    #[test]
    fn maintenance_queue_deduplicates_and_prioritizes_urgent() {
        let mut queue = MaintenanceQueue::new();
        queue.enqueue_or_update(MaintenanceTicket {
            machine_id: MachineId(1),
            pos: BlockPos::new(10, 64, 10),
            machine_kind: "electric_crusher".into(),
            required_part: MaintenancePart::SteelBearing,
            urgent: false,
            created_tick: 100,
        });
        queue.enqueue_or_update(MaintenanceTicket {
            machine_id: MachineId(2),
            pos: BlockPos::new(12, 64, 10),
            machine_kind: "ore_washer".into(),
            required_part: MaintenancePart::Lubricant,
            urgent: false,
            created_tick: 110,
        });
        // Upgrade machine 2 to urgent without creating a duplicate.
        queue.enqueue_or_update(MaintenanceTicket {
            machine_id: MachineId(2),
            pos: BlockPos::new(12, 64, 10),
            machine_kind: "ore_washer".into(),
            required_part: MaintenancePart::Lubricant,
            urgent: true,
            created_tick: 200,
        });

        assert_eq!(queue.len(), 2);
        let first = queue.claim_next().expect("urgent ticket should come first");
        assert_eq!(first.machine_id, MachineId(2));
        assert!(first.urgent);
        assert!(queue.resolve(MachineId(1)));
        assert!(queue.is_empty());
    }

    #[test]
    fn inventory_insert_extract_and_fill_ratio() {
        let mut inv = Inventory::new(2, 64);
        assert!(inv.is_empty());
        assert_eq!(inv.fill_ratio(), 0.0);

        let leftover = inv.insert(ItemStack::new(items::raw_iron(), 100));
        assert!(leftover.is_none());
        assert_eq!(inv.count_of(&items::raw_iron()), 100);
        assert!((inv.fill_ratio() - (100.0 / 128.0)).abs() < 1e-5);

        let leftover = inv.insert(ItemStack::new(items::raw_iron(), 40));
        assert_eq!(leftover, Some(ItemStack::new(items::raw_iron(), 12)));
        assert!(inv.is_full());

        let taken = inv.extract_item(&items::raw_iron(), 50);
        assert_eq!(taken, 50);
        assert_eq!(inv.count_of(&items::raw_iron()), 78);
    }

    #[test]
    fn fluid_tank_rejects_mismatched_fluid() {
        let mut tank = FluidTank::new(4_000);
        assert_eq!(tank.insert(&FluidStack::new(fluids::water(), 2_500)), 2_500);
        assert_eq!(tank.insert(&FluidStack::new(fluids::steam(), 1_000)), 0);
        assert_eq!(tank.amount_mb(), 2_500);
        let out = tank.extract(Some(&fluids::water()), 1_000).unwrap();
        assert_eq!(out.amount_mb, 1_000);
        assert_eq!(tank.amount_mb(), 1_500);
    }

    #[test]
    fn block_pos_and_direction_helpers() {
        let p = BlockPos::new(1, 2, 3);
        assert_eq!(p.step(Direction::East).step(Direction::West), p);
        assert_eq!(Direction::North.rotate_y_cw(), Direction::East);
        assert_eq!(p.manhattan_distance(BlockPos::new(4, 2, -1)), 7);
    }
}
