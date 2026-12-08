use ir_core::{
    BlockId, BlockPos, BreakerTrippedEvent, Inventory, ItemId, ItemStack, MaintenancePart,
    MaintenanceQueue, MaintenanceTicket, items,
};
use serde::{Deserialize, Serialize};

/// Drone speed/tier distinguishing Age 3 Stationary Roboports from Age 4 Iridium Drones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DroneTier {
    /// Age 3 early slow construction/repair drones.
    SteelAge3,
    /// Age 4 fast Iridium construction & logistics drones.
    IridiumAge4,
}

impl DroneTier {
    pub const fn speed_blocks_per_tick(self) -> f32 {
        match self {
            Self::SteelAge3 => 0.35,
            Self::IridiumAge4 => 1.50,
        }
    }
}

/// Ghost blueprint entry for Personal Roboport / Roboport copy-paste & construction planning.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlueprintBlock {
    pub offset: BlockPos,
    pub block: BlockId,
    pub required_item: ItemId,
}

/// Reusable factory **Ghost Blueprint** (Copy/Paste & Deconstruction Planner).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FactoryBlueprint {
    pub name: String,
    pub blocks: Vec<BlueprintBlock>,
}

/// Stationary **Roboport** (Age 3/4) or **Personal Roboport Backpack** (Age 4) consuming the
/// shared [`MaintenanceQueue`] and executing ghost blueprint builds from linked logistics chests.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Roboport {
    pub id: u32,
    pub pos: BlockPos,
    pub tier: DroneTier,
    pub is_personal_backpack: bool,
    pub coverage_radius_blocks: u32,
    pub drone_count: u32,
    pub spare_parts_inv: Inventory,
    pub nominal_power_w: f32,
    pub serviced_tickets: u64,
    pub constructed_blocks: u64,
}

impl Roboport {
    pub fn stationary(id: u32, pos: BlockPos, tier: DroneTier, drone_count: u32) -> Self {
        Self {
            id,
            pos,
            tier,
            is_personal_backpack: false,
            coverage_radius_blocks: match tier {
                DroneTier::SteelAge3 => 48,
                DroneTier::IridiumAge4 => 96,
            },
            drone_count,
            spare_parts_inv: Inventory::new(12, 64),
            nominal_power_w: 3_600.0,
            serviced_tickets: 0,
            constructed_blocks: 0,
        }
    }

    pub fn personal_backpack(id: u32, drone_count: u32) -> Self {
        Self {
            id,
            pos: BlockPos::ZERO,
            tier: DroneTier::IridiumAge4,
            is_personal_backpack: true,
            coverage_radius_blocks: 32,
            drone_count,
            spare_parts_inv: Inventory::new(18, 64),
            nominal_power_w: 1_200.0,
            serviced_tickets: 0,
            constructed_blocks: 0,
        }
    }

    /// Dispatches available repair drones to service pending [`MaintenanceQueue`] tickets in range
    /// using spare parts stocked in `spare_parts_inv`. Returns tickets serviced this tick.
    pub fn dispatch_repairs(
        &mut self,
        powered: bool,
        queue: &mut MaintenanceQueue,
    ) -> Vec<MaintenanceTicket> {
        if !powered || self.drone_count == 0 {
            return Vec::new();
        }
        let mut completed = Vec::new();
        let max_ops = self.drone_count.min(4) as usize;
        for _ in 0..max_ops {
            let Some(ticket) = queue.pending().front().cloned() else {
                break;
            };
            if self.pos.manhattan_distance(ticket.pos) > self.coverage_radius_blocks * 2 {
                break;
            }
            let part_item = maintenance_part_item(ticket.required_part);
            if self.spare_parts_inv.extract_item(&part_item, 1) == 1 {
                if let Some(claimed) = queue.claim_next() {
                    self.serviced_tickets += 1;
                    completed.push(claimed);
                }
            } else {
                break;
            }
        }
        completed
    }

    /// Builds up to `drone_count` ghost blocks from `blueprint` using stocked materials.
    pub fn build_blueprint_step(
        &mut self,
        powered: bool,
        origin: BlockPos,
        blueprint: &mut Vec<BlueprintBlock>,
    ) -> Vec<(BlockPos, BlockId)> {
        if !powered || self.drone_count == 0 {
            return Vec::new();
        }
        let mut built = Vec::new();
        let budget = self.drone_count as usize;
        let mut remaining = Vec::with_capacity(blueprint.len());
        for entry in std::mem::take(blueprint) {
            if built.len() < budget
                && self.spare_parts_inv.extract_item(&entry.required_item, 1) == 1
            {
                let world_pos = BlockPos::new(
                    origin.x + entry.offset.x,
                    origin.y + entry.offset.y,
                    origin.z + entry.offset.z,
                );
                self.constructed_blocks += 1;
                built.push((world_pos, entry.block));
            } else {
                remaining.push(entry);
            }
        }
        *blueprint = remaining;
        built
    }
}

pub fn maintenance_part_item(part: MaintenancePart) -> ItemId {
    match part {
        MaintenancePart::Lubricant => items::lubricant(),
        MaintenancePart::CarbonBrushes => items::carbon_brushes(),
        MaintenancePart::SteelBearing => items::steel_bearing(),
        MaintenancePart::CopperCoil => ItemId::ir("heavy_copper_coil"),
        MaintenancePart::FuseCartridge => items::copper_ingot(),
    }
}

/// Optional **MineColonies Bridge** (`DESIGN.md` Section 6.1 & 8 V2):
/// Mechanic & Electrician colonists subscribe to the exact same `MaintenanceQueue` and
/// `BreakerTrippedEvent` stream (while still requiring food/energy/sleep).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MineColoniesBridge {
    pub mechanics_on_duty: u32,
    pub electricians_on_duty: u32,
    pub tickets_resolved: u64,
    pub breakers_reset: u64,
}

impl MineColoniesBridge {
    pub fn new(mechanics: u32, electricians: u32) -> Self {
        Self {
            mechanics_on_duty: mechanics,
            electricians_on_duty: electricians,
            tickets_resolved: 0,
            breakers_reset: 0,
        }
    }

    pub fn service_colony(
        &mut self,
        queue: &mut MaintenanceQueue,
        tripped_breakers: &mut Vec<BreakerTrippedEvent>,
    ) -> (usize, usize) {
        let mut fixed = 0;
        for _ in 0..self.mechanics_on_duty {
            if queue.claim_next().is_some() {
                self.tickets_resolved += 1;
                fixed += 1;
            }
        }
        let mut reset = 0;
        for _ in 0..self.electricians_on_duty {
            if tripped_breakers.pop().is_some() {
                self.breakers_reset += 1;
                reset += 1;
            }
        }
        (fixed, reset)
    }
}

/// Rechargeable **Electric Tools** (`ITEM_ENERGY` capability: Drill, Chainsaw, Jetpack) +
/// **Charging Pad** (`DESIGN.md` Section 8 V2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ElectricToolKind {
    ElectricDrill,
    ElectricChainsaw,
    ElectricJetpack,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RechargeableTool {
    pub kind: ElectricToolKind,
    pub stored_energy_j: u32,
    pub max_energy_j: u32,
    pub energy_per_use_j: u32,
}

impl RechargeableTool {
    pub fn new(kind: ElectricToolKind) -> Self {
        match kind {
            ElectricToolKind::ElectricDrill => Self {
                kind,
                stored_energy_j: 0,
                max_energy_j: 100_000,
                energy_per_use_j: 250,
            },
            ElectricToolKind::ElectricChainsaw => Self {
                kind,
                stored_energy_j: 0,
                max_energy_j: 80_000,
                energy_per_use_j: 200,
            },
            ElectricToolKind::ElectricJetpack => Self {
                kind,
                stored_energy_j: 0,
                max_energy_j: 250_000,
                energy_per_use_j: 500,
            },
        }
    }

    pub fn charge(&mut self, joules: u32) -> u32 {
        let room = self.max_energy_j.saturating_sub(self.stored_energy_j);
        let added = joules.min(room);
        self.stored_energy_j += added;
        added
    }

    pub fn try_use(&mut self) -> bool {
        if self.stored_energy_j < self.energy_per_use_j {
            return false;
        }
        self.stored_energy_j -= self.energy_per_use_j;
        true
    }
}

/// Powered **Charging Pad** recharging electric tools and jetpacks from the factory DC bus.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChargingPad {
    pub pos: BlockPos,
    pub charge_rate_j_per_tick: u32,
}

impl ChargingPad {
    pub fn new(pos: BlockPos) -> Self {
        Self {
            pos,
            charge_rate_j_per_tick: 2_500,
        }
    }

    pub fn tick_charge(&self, powered: bool, tool: &mut RechargeableTool) -> u32 {
        if !powered {
            return 0;
        }
        tool.charge(self.charge_rate_j_per_tick)
    }
}

/// Helper to create a spare-parts bundle for Roboports in tests or starter kits.
pub fn standard_spare_parts_bundle() -> Vec<ItemStack> {
    vec![
        ItemStack::new(items::lubricant(), 16),
        ItemStack::new(items::carbon_brushes(), 16),
        ItemStack::new(items::steel_bearing(), 16),
    ]
}
