//! Living World systems for **Industry Reforged** (Age 3 & Age 4):
//! - Chunk-region Industrial Heat Map & configurable Pillager Raids
//! - Clearable Pillager Industrial Outposts & Restorable Abandoned Mines / Derelict Quarries
//! - Electrified Fences & Automated Defense Turrets
//! - Stationary Roboports, Fast Iridium Drones, Personal Roboport Backpacks & Ghost Blueprints
//! - MineColonies Electrician / Mechanic Bridge
//! - Rechargeable Electric Tools (`ITEM_ENERGY`) & Charging Pads.

pub mod drones_and_tools;
pub mod raids_and_defense;

pub use drones_and_tools::{
    BlueprintBlock, ChargingPad, DroneTier, ElectricToolKind, FactoryBlueprint, MineColoniesBridge,
    RechargeableTool, Roboport, maintenance_part_item, standard_spare_parts_bundle,
};
pub use raids_and_defense::{
    AbandonedSite, AutomatedTurret, ElectrifiedFence, IndustrialHeatMap, PillagerOutpost, RuinKind,
    SectorCoord,
};

#[cfg(test)]
mod tests {
    use super::*;
    use ir_core::{
        BlockId, BlockPos, BreakerTrippedEvent, Inventory, ItemStack, MachineId, MaintenancePart,
        MaintenanceQueue, MaintenanceTicket, TripReason, items,
    };

    #[test]
    fn industrial_heat_map_triggers_raids_until_outpost_cleared_and_defenses_fire() {
        let mut heat = IndustrialHeatMap::new(1.0);
        let base_pos = BlockPos::new(16, 64, 16);
        let mut outpost = PillagerOutpost::new(1, BlockPos::new(40, 64, 40));

        // Peaceful mode (`raids_enabled = false`) never launches raids.
        heat.emit_activity(base_pos, 25.0);
        assert!(!outpost.should_launch_raid(false, &heat));
        assert!(outpost.should_launch_raid(true, &heat));

        // Automated Turret & Electrified Fence repel raiders.
        let mut turret = AutomatedTurret::new(base_pos);
        turret.ammo_inv.insert(ItemStack::new(items::turret_ammo(), 10));
        assert!(turret.tick_fire(true, BlockPos::new(26, 64, 16)) > 0.0);

        let fence = ElectrifiedFence {
            pos: BlockPos::new(20, 64, 16),
            voltage_v: 2_400.0,
            energized: true,
        };
        assert_eq!(fence.contact_damage_hearts(), 6.0);

        // Clearing outpost permanently stops sector raids and awards salvage loot.
        let loot = outpost.clear();
        assert!(!loot.is_empty());
        assert!(!outpost.should_launch_raid(true, &heat));

        // Restorable Abandoned Mine repairs with Steel Ingots.
        let mut ruin = AbandonedSite::new(1, BlockPos::new(100, 64, 0), RuinKind::DerelictQuarry);
        let mut inv = Inventory::new(2, 64);
        inv.insert(ItemStack::new(items::steel_ingot(), 32));
        assert!(ruin.attempt_restore(&mut inv));
        assert!(ruin.restored);
    }

    #[test]
    fn roboports_minecolonies_and_rechargeable_tools_share_contracts() {
        let mut queue = MaintenanceQueue::new();
        queue.enqueue_or_update(MaintenanceTicket {
            machine_id: MachineId(1),
            pos: BlockPos::new(5, 64, 5),
            machine_kind: "electric_crusher".into(),
            required_part: MaintenancePart::SteelBearing,
            urgent: true,
            created_tick: 100,
        });
        queue.enqueue_or_update(MaintenanceTicket {
            machine_id: MachineId(2),
            pos: BlockPos::new(8, 64, 5),
            machine_kind: "ore_washer".into(),
            required_part: MaintenancePart::Lubricant,
            urgent: false,
            created_tick: 120,
        });

        // Stationary Roboport claims and services the first ticket using stocked Steel Bearings.
        let mut roboport = Roboport::stationary(1, BlockPos::new(0, 64, 0), DroneTier::SteelAge3, 2);
        roboport
            .spare_parts_inv
            .insert(ItemStack::new(items::steel_bearing(), 4));
        let fixed = roboport.dispatch_repairs(true, &mut queue);
        assert_eq!(fixed.len(), 1);
        assert_eq!(fixed[0].machine_id, MachineId(1));

        // MineColonies Mechanic & Electrician handle the remaining ticket and a tripped breaker!
        let mut colony = MineColoniesBridge::new(1, 1);
        let mut trips = vec![BreakerTrippedEvent {
            pos: BlockPos::new(2, 64, 2),
            circuit_index: 0,
            rated_amps: 60.0,
            measured_amps: 95.0,
            reason: TripReason::Overload,
            tick: 150,
        }];
        let (maint_done, breakers_done) = colony.service_colony(&mut queue, &mut trips);
        assert_eq!((maint_done, breakers_done), (1, 1));
        assert!(queue.is_empty());

        // Personal Roboport builds ghost blueprint blocks.
        let mut personal = Roboport::personal_backpack(2, 4);
        personal
            .spare_parts_inv
            .insert(ItemStack::new(items::steel_ingot(), 4));
        let mut ghost = vec![BlueprintBlock {
            offset: BlockPos::new(1, 0, 0),
            block: BlockId::ir("steel_casing"),
            required_item: items::steel_ingot(),
        }];
        let placed = personal.build_blueprint_step(true, BlockPos::new(10, 64, 10), &mut ghost);
        assert_eq!(placed.len(), 1);
        assert!(ghost.is_empty());

        // Charging Pad recharges an Electric Drill for mining use.
        let pad = ChargingPad::new(BlockPos::ZERO);
        let mut drill = RechargeableTool::new(ElectricToolKind::ElectricDrill);
        assert!(!drill.try_use());
        assert_eq!(pad.tick_charge(true, &mut drill), 2_500);
        assert!(drill.try_use());
    }
}
