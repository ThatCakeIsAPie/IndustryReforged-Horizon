//! Pure-Rust V1 metallurgy, tiered ore processing (`2x -> 3x`), zero-new-ore Hall-Heroult
//! aluminum electrolysis, standalone Coal Steam Boiler, wear/maintenance integration, and
//! one-click Prefab Industrial Multiblock abstractions for **Industry Reforged**.

pub mod advanced;
pub mod machine;
pub mod multiblock;
pub mod recipes;

pub use advanced::{
    AssemblerModule, GasTurbineGenerator, NuclearFissionReactor, evaluate_modules,
};
pub use machine::{CoalSteamBoiler, MachineRunState, PowerSupply, ProcessingMachine};
pub use multiblock::{MachineScale, MultiblockPort, PortRole, PrefabMultiblockSpec};
pub use recipes::{MachineKind, MachineRecipe, v1_recipes};

#[cfg(test)]
mod tests {
    use super::*;
    use ir_core::{
        BlockPos, FluidStack, IrConfig, ItemStack, MachineId, MaintenanceQueue, MaintenanceStatus,
        fluids, items,
    };

    #[test]
    fn ore_processing_pipeline_yields_2x_via_crusher_and_3x_via_washer() {
        let cfg = IrConfig::default();
        let mut queue = MaintenanceQueue::new();

        // Start with 1 Raw Iron -> Electric Crusher -> 2 Crushed Iron -> Electric Furnace -> 2 Ingots!
        let mut crusher = ProcessingMachine::new(
            MachineId(1),
            BlockPos::new(0, 64, 0),
            MachineKind::ElectricCrusher,
            MachineScale::Benchtop1x1,
        );
        crusher.input_inv.insert(ItemStack::new(items::raw_iron(), 2));

        for t in 1..=100 {
            crusher.tick(t, PowerSupply::ac_nominal(), &cfg, &mut queue);
        }
        assert_eq!(crusher.output_inv.count_of(&items::crushed_iron()), 4);

        // Route 2 Crushed Iron (from 1 raw iron) into Furnace -> 2 Iron Ingots (2x yield).
        let mut furnace_2x = ProcessingMachine::new(
            MachineId(2),
            BlockPos::new(2, 64, 0),
            MachineKind::ElectricFurnace,
            MachineScale::Benchtop1x1,
        );
        crusher.output_inv.extract_item(&items::crushed_iron(), 2);
        furnace_2x
            .input_inv
            .insert(ItemStack::new(items::crushed_iron(), 2));
        for t in 1..=100 {
            furnace_2x.tick(t, PowerSupply::ac_nominal(), &cfg, &mut queue);
        }
        assert_eq!(furnace_2x.output_inv.count_of(&items::iron_ingot()), 2);

        // Route the other 2 Crushed Iron (from 1 raw iron) into Ore Washer -> 3 Purified Dust -> 3 Ingots (3x yield!).
        let mut washer = ProcessingMachine::new(
            MachineId(3),
            BlockPos::new(4, 64, 0),
            MachineKind::OreWasher,
            MachineScale::Benchtop1x1,
        );
        washer
            .input_inv
            .insert(ItemStack::new(items::crushed_iron(), 2));
        washer
            .fluid_tank
            .insert(&FluidStack::new(fluids::water(), 1_000));
        for t in 1..=100 {
            washer.tick(t, PowerSupply::ac_nominal(), &cfg, &mut queue);
        }
        assert_eq!(washer.output_inv.count_of(&items::purified_iron_dust()), 3);

        let mut furnace_3x = ProcessingMachine::new(
            MachineId(4),
            BlockPos::new(6, 64, 0),
            MachineKind::ElectricFurnace,
            MachineScale::Benchtop1x1,
        );
        furnace_3x
            .input_inv
            .insert(ItemStack::new(items::purified_iron_dust(), 3));
        for t in 1..=100 {
            // Also verifies Electric Furnace works equally well on DC (Resistive load)!
            furnace_3x.tick(t, PowerSupply::dc_nominal(), &cfg, &mut queue);
        }
        assert_eq!(furnace_3x.output_inv.count_of(&items::iron_ingot()), 3);
    }

    #[test]
    fn zero_new_ore_aluminum_requires_clay_washing_carbon_and_rectified_dc() {
        let cfg = IrConfig::default();
        let mut queue = MaintenanceQueue::new();

        // 1. Crush Terracotta -> 2 Raw Clay Dust.
        let mut crusher = ProcessingMachine::new(
            MachineId(10),
            BlockPos::ZERO,
            MachineKind::ElectricCrusher,
            MachineScale::Benchtop1x1,
        );
        crusher
            .input_inv
            .insert(ItemStack::new(items::terracotta(), 1));
        for t in 1..=50 {
            crusher.tick(t, PowerSupply::ac_nominal(), &cfg, &mut queue);
        }
        assert_eq!(crusher.output_inv.count_of(&items::raw_clay_dust()), 2);

        // 2. Wash Raw Clay Dust -> 2 Alumina Powder.
        let mut washer = ProcessingMachine::new(
            MachineId(11),
            BlockPos::new(1, 0, 0),
            MachineKind::OreWasher,
            MachineScale::Benchtop1x1,
        );
        washer
            .input_inv
            .insert(ItemStack::new(items::raw_clay_dust(), 2));
        washer
            .fluid_tank
            .insert(&FluidStack::new(fluids::water(), 500));
        for t in 1..=80 {
            washer.tick(t, PowerSupply::ac_nominal(), &cfg, &mut queue);
        }
        assert_eq!(washer.output_inv.count_of(&items::alumina_powder()), 2);

        // 3. Hall-Heroult Cell:
        //    a) Alumina WITHOUT carbon -> produces 0 aluminum.
        let mut cell = ProcessingMachine::new(
            MachineId(12),
            BlockPos::new(2, 0, 0),
            MachineKind::HallHeroultCell,
            MachineScale::Benchtop1x1,
        );
        cell.input_inv
            .insert(ItemStack::new(items::alumina_powder(), 2));
        for t in 1..=100 {
            cell.tick(t, PowerSupply::dc_nominal(), &cfg, &mut queue);
        }
        assert_eq!(cell.output_inv.count_of(&items::aluminum_ingot()), 0);

        //    b) Add Carbon Anode, feed RAW AC -> wrong mode, heats up, produces 0 aluminum!
        cell.input_inv
            .insert(ItemStack::new(items::carbon_anode(), 1));
        for t in 101..=200 {
            cell.tick(t, PowerSupply::ac_nominal(), &cfg, &mut queue);
        }
        assert_eq!(cell.run_state, MachineRunState::WrongCurrentMode);
        assert!(cell.waste_heat_c > 100.0);
        assert_eq!(cell.output_inv.count_of(&items::aluminum_ingot()), 0);

        //    c) Switch to Rectified DC -> produces 2 Aluminum Ingots cleanly!
        for t in 201..=300 {
            cell.tick(t, PowerSupply::dc_nominal(), &cfg, &mut queue);
        }
        assert_eq!(cell.output_inv.count_of(&items::aluminum_ingot()), 2);
    }

    #[test]
    fn wear_increments_only_on_completion_and_respects_maintenance_flag() {
        let mut queue = MaintenanceQueue::new();
        let mut crusher = ProcessingMachine::new(
            MachineId(20),
            BlockPos::new(5, 64, 5),
            MachineKind::ElectricCrusher,
            MachineScale::Benchtop1x1,
        );

        // Idle machine never accumulates wear!
        let mut cfg_enabled = IrConfig::default();
        cfg_enabled.maintenance_enabled = true;
        for t in 1..=200 {
            crusher.tick(t, PowerSupply::ac_nominal(), &cfg_enabled, &mut queue);
        }
        assert_eq!(crusher.wear.wear, 0);
        assert!(queue.is_empty());

        // Advance wear to 7,480 -> completing 1 crush cycle (+25) crosses 75% (7,500) -> emits ticket!
        crusher.wear.wear = 7_480;
        crusher.input_inv.insert(ItemStack::new(items::raw_iron(), 1));
        for t in 201..=260 {
            crusher.tick(t, PowerSupply::ac_nominal(), &cfg_enabled, &mut queue);
        }
        assert_eq!(crusher.completed_cycles, 1);
        assert_eq!(crusher.wear.wear, 7_505);
        assert_eq!(crusher.wear.status(true), MaintenanceStatus::Degraded);
        assert!(queue.contains(MachineId(20)));
        assert!(!queue.pending()[0].urgent);

        // At 100% wear with maintenance_enabled = true -> pauses cleanly without destroying machine.
        crusher.wear.wear = 10_000;
        crusher.input_inv.insert(ItemStack::new(items::raw_iron(), 1));
        for t in 261..=320 {
            crusher.tick(t, PowerSupply::ac_nominal(), &cfg_enabled, &mut queue);
        }
        assert_eq!(crusher.run_state, MachineRunState::NeedsMaintenance);
        assert_eq!(crusher.completed_cycles, 1);
        assert!(queue.pending()[0].urgent);

        // With maintenance_enabled = false (V1 default), even at 100% wear it runs unimpeded!
        let cfg_disabled = IrConfig::default();
        assert!(!cfg_disabled.maintenance_enabled);
        for t in 321..=380 {
            crusher.tick(t, PowerSupply::ac_nominal(), &cfg_disabled, &mut queue);
        }
        assert_eq!(crusher.completed_cycles, 2);

        // Servicing resets wear and resolves queue ticket.
        crusher.service(&mut queue);
        assert_eq!(crusher.wear.wear, 0);
        assert!(queue.is_empty());
    }

    #[test]
    fn steel_arc_furnace_and_coal_boiler_fallback_work() {
        let cfg = IrConfig::default();
        let mut queue = MaintenanceQueue::new();

        // Standalone Coal Steam Boiler generates 12 kW when fed Coal + Water.
        let mut boiler = CoalSteamBoiler::new(MachineId(30), BlockPos::ZERO);
        boiler.fuel_inv.insert(ItemStack::new(items::coal(), 2));
        boiler
            .water_tank
            .insert(&FluidStack::new(fluids::water(), 4_000));
        let mut peak_w = 0.0_f32;
        for _ in 0..80 {
            peak_w = peak_w.max(boiler.tick());
        }
        assert!(peak_w >= 11_000.0);

        // Electric Arc Furnace recycles an Iron Pickaxe at 100% recovery (3 ingots) & makes Steel.
        let mut arc = ProcessingMachine::new(
            MachineId(31),
            BlockPos::new(10, 64, 0),
            MachineKind::ElectricArcFurnace,
            MachineScale::Prefab3x3x3,
        );
        arc.input_inv
            .insert(ItemStack::new(items::iron_pickaxe(), 1));
        for t in 1..=20 {
            arc.tick(t, PowerSupply::ac_nominal(), &cfg, &mut queue);
        }
        assert_eq!(arc.output_inv.count_of(&items::iron_ingot()), 3);

        // Prefab 5x5x5 footprint produces 125 occupied block positions and standardized ports.
        let spec = PrefabMultiblockSpec::for_machine(
            MachineKind::ElectricArcFurnace,
            MachineScale::Prefab5x5x5,
        );
        assert_eq!(spec.footprint_positions(BlockPos::ZERO).len(), 125);
        assert!(spec.can_deploy(BlockPos::ZERO, |_| true));
        assert!(!spec.can_deploy(BlockPos::ZERO, |p| p != BlockPos::new(2, 2, 2)));
    }

    #[test]
    fn chemical_leacher_yields_4x_ore_and_2x_bayer_alumina() {
        let cfg = IrConfig::default();
        let mut queue = MaintenanceQueue::new();

        let mut leacher = ProcessingMachine::new(
            MachineId(40),
            BlockPos::ZERO,
            MachineKind::ChemicalLeacher,
            MachineScale::Benchtop1x1,
        );
        // 3 Purified Iron Dust (from 1 Raw Iron) + Sulfuric Acid -> 4 Crystal Iron Clumps (4x yield!).
        leacher
            .input_inv
            .insert(ItemStack::new(items::purified_iron_dust(), 3));
        leacher
            .fluid_tank
            .insert(&FluidStack::new(fluids::sulfuric_acid(), 1_000));
        for t in 1..=80 {
            leacher.tick(t, PowerSupply::ac_nominal(), &cfg, &mut queue);
        }
        assert_eq!(leacher.output_inv.count_of(&items::crystal_iron_clump()), 4);

        // Bayer 2x Alumina: 2 Raw Clay Dust -> 4 Alumina Powder (double the Ore Washer yield).
        leacher
            .input_inv
            .insert(ItemStack::new(items::raw_clay_dust(), 2));
        for t in 81..=160 {
            leacher.tick(t, PowerSupply::ac_nominal(), &cfg, &mut queue);
        }
        assert_eq!(leacher.output_inv.count_of(&items::alumina_powder()), 4);
    }

    #[test]
    fn gas_turbine_and_nuclear_reactor_scram_safety() {
        let mut turbine = GasTurbineGenerator::new(MachineId(50), BlockPos::ZERO);
        turbine
            .fuel_tank
            .insert(&FluidStack::new(fluids::refined_fuel(), 1_000));
        assert_eq!(turbine.tick(), GasTurbineGenerator::RATED_OUTPUT_W);

        // Nuclear reactor generates 2.4 MW with water coolant, and trips SCRAM safely if coolant runs dry.
        let mut reactor = NuclearFissionReactor::new(MachineId(51), BlockPos::new(5, 64, 0));
        reactor
            .fuel_inv
            .insert(ItemStack::new(items::uranium_fuel_rod(), 1));
        reactor
            .coolant_tank
            .insert(&FluidStack::new(fluids::water(), 1_200));
        assert!(reactor.tick() >= 2_300_000.0);
        assert!(!reactor.scram_tripped);

        // Run without refilling water -> coolant runs dry -> automatic SCRAM trips safely!
        for _ in 0..80 {
            reactor.tick();
        }
        assert!(reactor.scram_tripped);
        assert_eq!(reactor.thermal_power_w, 0.0);

        let (spd, pwr, _wear) =
            evaluate_modules(&[AssemblerModule::Speed, AssemblerModule::Efficiency]);
        assert!((spd - 1.50).abs() < 1e-5);
        assert!((pwr - 1.10).abs() < 1e-5);
    }
}
