use ir_core::{FluidStack, ItemStack, fluids, items};
use serde::{Deserialize, Serialize};

/// Industrial machine types shipped in Version 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MachineKind {
    /// Standalone Create-free Age 1/2 Coal Steam Boiler powering an Alternator.
    CoalSteamBoiler,
    /// Tier 1 ore processing (`2x` crushed ore) + Clay/Terracotta/Red Sand -> Raw Clay Dust.
    ElectricCrusher,
    /// Tier 2 ore processing (`3x` purified dust) + Raw Clay Dust -> Alumina Powder.
    OreWasher,
    /// AC or DC resistive smelter.
    ElectricFurnace,
    /// Fuel-fired coal -> coal coke oven.
    CokeOven,
    /// Early Age 2 Iron + Coal Coke -> Steel.
    BlastFurnace,
    /// High-current MV AC fast Steel production & 100% iron scrap recycling.
    ElectricArcFurnace,
    /// Hall-Heroult DC electrolysis cell: Alumina + Carbon + Rectified DC -> Aluminum Ingots.
    HallHeroultCell,
    /// Age 3 Tier 3 Chemical Leacher: Sulfuric Acid -> 4x Crystal Clumps & 2x Bayer Alumina.
    ChemicalLeacher,
    /// Age 3 Automated Assembler: multi-ingredient crafting with Speed/Efficiency/Overclock Modules.
    AutomatedAssembler,
}

impl MachineKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::CoalSteamBoiler => "coal_steam_boiler",
            Self::ElectricCrusher => "electric_crusher",
            Self::OreWasher => "ore_washer",
            Self::ElectricFurnace => "electric_furnace",
            Self::CokeOven => "coke_oven",
            Self::BlastFurnace => "blast_furnace",
            Self::ElectricArcFurnace => "electric_arc_furnace",
            Self::HallHeroultCell => "hall_heroult_cell",
            Self::ChemicalLeacher => "chemical_leacher",
            Self::AutomatedAssembler => "automated_assembler",
        }
    }

    pub const fn requires_dc(self) -> bool {
        matches!(self, Self::HallHeroultCell | Self::AutomatedAssembler)
    }

    pub const fn is_electric(self) -> bool {
        !matches!(
            self,
            Self::CoalSteamBoiler | Self::CokeOven | Self::BlastFurnace
        )
    }

    pub const fn maintenance_part(self) -> ir_core::MaintenancePart {
        match self {
            Self::CoalSteamBoiler | Self::CokeOven | Self::BlastFurnace => {
                ir_core::MaintenancePart::Lubricant
            }
            Self::ElectricCrusher | Self::OreWasher | Self::ChemicalLeacher => {
                ir_core::MaintenancePart::SteelBearing
            }
            Self::ElectricFurnace | Self::ElectricArcFurnace => {
                ir_core::MaintenancePart::CopperCoil
            }
            Self::HallHeroultCell | Self::AutomatedAssembler => {
                ir_core::MaintenancePart::CarbonBrushes
            }
        }
    }

    /// Nominal electrical demand (Watts) for the `1x1` benchtop variant.
    pub const fn base_power_w(self) -> f32 {
        match self {
            Self::CoalSteamBoiler | Self::CokeOven | Self::BlastFurnace => 0.0,
            Self::ElectricCrusher => 1_200.0,
            Self::OreWasher => 1_800.0,
            Self::ElectricFurnace => 1_500.0,
            Self::ElectricArcFurnace => 24_000.0,
            Self::HallHeroultCell => 9_600.0,
            Self::ChemicalLeacher => 6_000.0,
            Self::AutomatedAssembler => 2_400.0,
        }
    }
}

/// A deterministic V1 processing recipe.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MachineRecipe {
    pub id: String,
    pub machine: MachineKind,
    pub item_inputs: Vec<ItemStack>,
    pub fluid_input: Option<FluidStack>,
    pub item_outputs: Vec<ItemStack>,
    pub duration_ticks: u32,
    /// Wear added to the machine's `WearState` upon recipe completion.
    pub wear_per_cycle: u16,
}

/// Complete built-in V1 recipe registry (zero-new-ore metallurgy, 2x/3x ore, steel, aluminum).
pub fn v1_recipes() -> Vec<MachineRecipe> {
    vec![
        // --- Tier 1: Electric Crusher (2x ores + Clay/Terracotta/Red Sand -> Raw Clay Dust) ---
        MachineRecipe {
            id: "crush_raw_iron".into(),
            machine: MachineKind::ElectricCrusher,
            item_inputs: vec![ItemStack::new(items::raw_iron(), 1)],
            fluid_input: None,
            item_outputs: vec![ItemStack::new(items::crushed_iron(), 2)],
            duration_ticks: 40,
            wear_per_cycle: 25,
        },
        MachineRecipe {
            id: "crush_raw_copper".into(),
            machine: MachineKind::ElectricCrusher,
            item_inputs: vec![ItemStack::new(items::raw_copper(), 1)],
            fluid_input: None,
            item_outputs: vec![ItemStack::new(items::crushed_copper(), 2)],
            duration_ticks: 40,
            wear_per_cycle: 25,
        },
        MachineRecipe {
            id: "crush_raw_gold".into(),
            machine: MachineKind::ElectricCrusher,
            item_inputs: vec![ItemStack::new(items::raw_gold(), 1)],
            fluid_input: None,
            item_outputs: vec![ItemStack::new(items::crushed_gold(), 2)],
            duration_ticks: 40,
            wear_per_cycle: 25,
        },
        MachineRecipe {
            id: "crush_clay_block".into(),
            machine: MachineKind::ElectricCrusher,
            item_inputs: vec![ItemStack::new(items::clay(), 1)],
            fluid_input: None,
            item_outputs: vec![ItemStack::new(items::raw_clay_dust(), 2)],
            duration_ticks: 30,
            wear_per_cycle: 20,
        },
        MachineRecipe {
            id: "crush_clay_balls".into(),
            machine: MachineKind::ElectricCrusher,
            item_inputs: vec![ItemStack::new(items::clay_ball(), 4)],
            fluid_input: None,
            item_outputs: vec![ItemStack::new(items::raw_clay_dust(), 2)],
            duration_ticks: 30,
            wear_per_cycle: 20,
        },
        MachineRecipe {
            id: "crush_terracotta".into(),
            machine: MachineKind::ElectricCrusher,
            item_inputs: vec![ItemStack::new(items::terracotta(), 1)],
            fluid_input: None,
            item_outputs: vec![ItemStack::new(items::raw_clay_dust(), 2)],
            duration_ticks: 35,
            wear_per_cycle: 25,
        },
        MachineRecipe {
            id: "crush_red_sand".into(),
            machine: MachineKind::ElectricCrusher,
            item_inputs: vec![ItemStack::new(items::red_sand(), 2)],
            fluid_input: None,
            item_outputs: vec![ItemStack::new(items::raw_clay_dust(), 1)],
            duration_ticks: 30,
            wear_per_cycle: 20,
        },
        // --- Tier 2: Ore Washer (2 crushed -> 3 purified = 3x per raw ore; Clay Dust -> Alumina) ---
        MachineRecipe {
            id: "wash_crushed_iron".into(),
            machine: MachineKind::OreWasher,
            item_inputs: vec![ItemStack::new(items::crushed_iron(), 2)],
            fluid_input: Some(FluidStack::new(fluids::water(), 250)),
            item_outputs: vec![ItemStack::new(items::purified_iron_dust(), 3)],
            duration_ticks: 50,
            wear_per_cycle: 30,
        },
        MachineRecipe {
            id: "wash_crushed_copper".into(),
            machine: MachineKind::OreWasher,
            item_inputs: vec![ItemStack::new(items::crushed_copper(), 2)],
            fluid_input: Some(FluidStack::new(fluids::water(), 250)),
            item_outputs: vec![ItemStack::new(items::purified_copper_dust(), 3)],
            duration_ticks: 50,
            wear_per_cycle: 30,
        },
        MachineRecipe {
            id: "wash_crushed_gold".into(),
            machine: MachineKind::OreWasher,
            item_inputs: vec![ItemStack::new(items::crushed_gold(), 2)],
            fluid_input: Some(FluidStack::new(fluids::water(), 250)),
            item_outputs: vec![ItemStack::new(items::purified_gold_dust(), 3)],
            duration_ticks: 50,
            wear_per_cycle: 30,
        },
        MachineRecipe {
            id: "wash_clay_to_alumina".into(),
            machine: MachineKind::OreWasher,
            item_inputs: vec![ItemStack::new(items::raw_clay_dust(), 2)],
            fluid_input: Some(FluidStack::new(fluids::water(), 250)),
            item_outputs: vec![ItemStack::new(items::alumina_powder(), 2)],
            duration_ticks: 50,
            wear_per_cycle: 30,
        },
        // --- Electric Furnace (AC or DC resistive smelting) ---
        MachineRecipe {
            id: "smelt_raw_iron".into(),
            machine: MachineKind::ElectricFurnace,
            item_inputs: vec![ItemStack::new(items::raw_iron(), 1)],
            fluid_input: None,
            item_outputs: vec![ItemStack::new(items::iron_ingot(), 1)],
            duration_ticks: 30,
            wear_per_cycle: 15,
        },
        MachineRecipe {
            id: "smelt_crushed_iron".into(),
            machine: MachineKind::ElectricFurnace,
            item_inputs: vec![ItemStack::new(items::crushed_iron(), 1)],
            fluid_input: None,
            item_outputs: vec![ItemStack::new(items::iron_ingot(), 1)],
            duration_ticks: 25,
            wear_per_cycle: 15,
        },
        MachineRecipe {
            id: "smelt_purified_iron".into(),
            machine: MachineKind::ElectricFurnace,
            item_inputs: vec![ItemStack::new(items::purified_iron_dust(), 1)],
            fluid_input: None,
            item_outputs: vec![ItemStack::new(items::iron_ingot(), 1)],
            duration_ticks: 20,
            wear_per_cycle: 15,
        },
        MachineRecipe {
            id: "smelt_crushed_copper".into(),
            machine: MachineKind::ElectricFurnace,
            item_inputs: vec![ItemStack::new(items::crushed_copper(), 1)],
            fluid_input: None,
            item_outputs: vec![ItemStack::new(items::copper_ingot(), 1)],
            duration_ticks: 25,
            wear_per_cycle: 15,
        },
        MachineRecipe {
            id: "smelt_purified_copper".into(),
            machine: MachineKind::ElectricFurnace,
            item_inputs: vec![ItemStack::new(items::purified_copper_dust(), 1)],
            fluid_input: None,
            item_outputs: vec![ItemStack::new(items::copper_ingot(), 1)],
            duration_ticks: 20,
            wear_per_cycle: 15,
        },
        MachineRecipe {
            id: "smelt_crushed_gold".into(),
            machine: MachineKind::ElectricFurnace,
            item_inputs: vec![ItemStack::new(items::crushed_gold(), 1)],
            fluid_input: None,
            item_outputs: vec![ItemStack::new(items::gold_ingot(), 1)],
            duration_ticks: 25,
            wear_per_cycle: 15,
        },
        MachineRecipe {
            id: "smelt_purified_gold".into(),
            machine: MachineKind::ElectricFurnace,
            item_inputs: vec![ItemStack::new(items::purified_gold_dust(), 1)],
            fluid_input: None,
            item_outputs: vec![ItemStack::new(items::gold_ingot(), 1)],
            duration_ticks: 20,
            wear_per_cycle: 15,
        },
        // --- Coke Oven & Blast Furnace (Early Age 2 Steel) ---
        MachineRecipe {
            id: "coke_coal".into(),
            machine: MachineKind::CokeOven,
            item_inputs: vec![ItemStack::new(items::coal(), 2)],
            fluid_input: None,
            item_outputs: vec![ItemStack::new(items::coal_coke(), 2)],
            duration_ticks: 80,
            wear_per_cycle: 10,
        },
        MachineRecipe {
            id: "blast_steel".into(),
            machine: MachineKind::BlastFurnace,
            item_inputs: vec![
                ItemStack::new(items::iron_ingot(), 1),
                ItemStack::new(items::coal_coke(), 1),
            ],
            fluid_input: None,
            item_outputs: vec![ItemStack::new(items::steel_ingot(), 1)],
            duration_ticks: 100,
            wear_per_cycle: 30,
        },
        // --- Electric Arc Furnace (MV AC Bulk Steel + 100% Scrap Recycling) ---
        MachineRecipe {
            id: "arc_steel".into(),
            machine: MachineKind::ElectricArcFurnace,
            item_inputs: vec![
                ItemStack::new(items::iron_ingot(), 2),
                ItemStack::new(items::coal_coke(), 1),
            ],
            fluid_input: None,
            item_outputs: vec![ItemStack::new(items::steel_ingot(), 2)],
            duration_ticks: 30,
            wear_per_cycle: 40,
        },
        MachineRecipe {
            id: "arc_recycle_iron_pickaxe".into(),
            machine: MachineKind::ElectricArcFurnace,
            item_inputs: vec![ItemStack::new(items::iron_pickaxe(), 1)],
            fluid_input: None,
            item_outputs: vec![ItemStack::new(items::iron_ingot(), 3)],
            duration_ticks: 25,
            wear_per_cycle: 20,
        },
        MachineRecipe {
            id: "arc_recycle_iron_chestplate".into(),
            machine: MachineKind::ElectricArcFurnace,
            item_inputs: vec![ItemStack::new(items::iron_chestplate(), 1)],
            fluid_input: None,
            item_outputs: vec![ItemStack::new(items::iron_ingot(), 8)],
            duration_ticks: 30,
            wear_per_cycle: 20,
        },
        MachineRecipe {
            id: "arc_recycle_iron_scrap".into(),
            machine: MachineKind::ElectricArcFurnace,
            item_inputs: vec![ItemStack::new(items::iron_scrap(), 1)],
            fluid_input: None,
            item_outputs: vec![ItemStack::new(items::iron_ingot(), 1)],
            duration_ticks: 15,
            wear_per_cycle: 15,
        },
        // --- Hall-Heroult Electrolysis Cell (Alumina + Carbon + Rectified DC -> Aluminum Ingots) ---
        MachineRecipe {
            id: "electrolysis_aluminum_anode".into(),
            machine: MachineKind::HallHeroultCell,
            item_inputs: vec![
                ItemStack::new(items::alumina_powder(), 2),
                ItemStack::new(items::carbon_anode(), 1),
            ],
            fluid_input: None,
            item_outputs: vec![ItemStack::new(items::aluminum_ingot(), 2)],
            duration_ticks: 60,
            wear_per_cycle: 50,
        },
        MachineRecipe {
            id: "electrolysis_aluminum_coke".into(),
            machine: MachineKind::HallHeroultCell,
            item_inputs: vec![
                ItemStack::new(items::alumina_powder(), 2),
                ItemStack::new(items::coal_coke(), 1),
            ],
            fluid_input: None,
            item_outputs: vec![ItemStack::new(items::aluminum_ingot(), 2)],
            duration_ticks: 80,
            wear_per_cycle: 60,
        },
        // --- Age 3 Tier 3: Chemical Leacher (3 purified -> 4 crystal clumps = 4x ore; Bayer 2x Alumina) ---
        MachineRecipe {
            id: "leach_iron_4x".into(),
            machine: MachineKind::ChemicalLeacher,
            item_inputs: vec![ItemStack::new(items::purified_iron_dust(), 3)],
            fluid_input: Some(FluidStack::new(fluids::sulfuric_acid(), 250)),
            item_outputs: vec![ItemStack::new(items::crystal_iron_clump(), 4)],
            duration_ticks: 60,
            wear_per_cycle: 40,
        },
        MachineRecipe {
            id: "leach_copper_4x".into(),
            machine: MachineKind::ChemicalLeacher,
            item_inputs: vec![ItemStack::new(items::purified_copper_dust(), 3)],
            fluid_input: Some(FluidStack::new(fluids::sulfuric_acid(), 250)),
            item_outputs: vec![ItemStack::new(items::crystal_copper_clump(), 4)],
            duration_ticks: 60,
            wear_per_cycle: 40,
        },
        MachineRecipe {
            id: "leach_gold_4x".into(),
            machine: MachineKind::ChemicalLeacher,
            item_inputs: vec![ItemStack::new(items::purified_gold_dust(), 3)],
            fluid_input: Some(FluidStack::new(fluids::sulfuric_acid(), 250)),
            item_outputs: vec![ItemStack::new(items::crystal_gold_clump(), 4)],
            duration_ticks: 60,
            wear_per_cycle: 40,
        },
        MachineRecipe {
            id: "leach_bayer_alumina_2x".into(),
            machine: MachineKind::ChemicalLeacher,
            item_inputs: vec![ItemStack::new(items::raw_clay_dust(), 2)],
            fluid_input: Some(FluidStack::new(fluids::sulfuric_acid(), 250)),
            item_outputs: vec![ItemStack::new(items::alumina_powder(), 4)],
            duration_ticks: 55,
            wear_per_cycle: 35,
        },
        // Smelting Tier 3 Crystal Clumps
        MachineRecipe {
            id: "smelt_crystal_iron".into(),
            machine: MachineKind::ElectricFurnace,
            item_inputs: vec![ItemStack::new(items::crystal_iron_clump(), 1)],
            fluid_input: None,
            item_outputs: vec![ItemStack::new(items::iron_ingot(), 1)],
            duration_ticks: 20,
            wear_per_cycle: 15,
        },
        MachineRecipe {
            id: "smelt_crystal_copper".into(),
            machine: MachineKind::ElectricFurnace,
            item_inputs: vec![ItemStack::new(items::crystal_copper_clump(), 1)],
            fluid_input: None,
            item_outputs: vec![ItemStack::new(items::copper_ingot(), 1)],
            duration_ticks: 20,
            wear_per_cycle: 15,
        },
        MachineRecipe {
            id: "smelt_crystal_gold".into(),
            machine: MachineKind::ElectricFurnace,
            item_inputs: vec![ItemStack::new(items::crystal_gold_clump(), 1)],
            fluid_input: None,
            item_outputs: vec![ItemStack::new(items::gold_ingot(), 1)],
            duration_ticks: 20,
            wear_per_cycle: 15,
        },
        // --- Age 3 Automated Assembler (Multi-ingredient electronics & rocket components) ---
        MachineRecipe {
            id: "assemble_electronic_circuit".into(),
            machine: MachineKind::AutomatedAssembler,
            item_inputs: vec![
                ItemStack::new(items::plastic_sheet(), 1),
                ItemStack::new(items::copper_ingot(), 2),
                ItemStack::new(items::gold_ingot(), 1),
            ],
            fluid_input: None,
            item_outputs: vec![ItemStack::new(items::electronic_circuit(), 2)],
            duration_ticks: 40,
            wear_per_cycle: 20,
        },
        MachineRecipe {
            id: "assemble_low_density_structure".into(),
            machine: MachineKind::AutomatedAssembler,
            item_inputs: vec![
                ItemStack::new(items::aluminum_ingot(), 4),
                ItemStack::new(items::steel_ingot(), 2),
                ItemStack::new(items::plastic_sheet(), 2),
            ],
            fluid_input: None,
            item_outputs: vec![ItemStack::new(items::low_density_structure(), 1)],
            duration_ticks: 80,
            wear_per_cycle: 30,
        },
        MachineRecipe {
            id: "assemble_rocket_control_unit".into(),
            machine: MachineKind::AutomatedAssembler,
            item_inputs: vec![
                ItemStack::new(items::electronic_circuit(), 4),
                ItemStack::new(items::aluminum_ingot(), 2),
            ],
            fluid_input: None,
            item_outputs: vec![ItemStack::new(items::rocket_control_unit(), 1)],
            duration_ticks: 80,
            wear_per_cycle: 30,
        },
        MachineRecipe {
            id: "assemble_superconductor_cable".into(),
            machine: MachineKind::AutomatedAssembler,
            item_inputs: vec![
                ItemStack::new(items::iridium_ingot(), 2),
                ItemStack::new(items::titanium_ingot(), 2),
                ItemStack::new(items::acsr_cable(), 4),
            ],
            fluid_input: None,
            item_outputs: vec![ItemStack::new(items::superconductor_cable(), 4)],
            duration_ticks: 100,
            wear_per_cycle: 35,
        },
    ]
}
