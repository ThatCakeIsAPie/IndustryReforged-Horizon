//! Age 4 Space Age & Endgame (`DESIGN.md` Section 8 V3):
//! - Multiblock **Rocket Silo** (Low-Density Structures + Rocket Control Units + Refined Rocket Fuel)
//! - **Orbital / Asteroid Space Dimension** (`runtime-levels`) looking down at Earth
//! - **Manned Rocket Flight & Docking Clamps** for EVA mining of **Iridium, Titanium, Helium-3**
//! - **Automated Harvester Rockets & Earth Landing Pads** delivering asteroid ore onto conveyors
//! - **Helium-3 Fusion Reactor** (gigawatt power + Superconductor bus) & **Iridium Power Armor**.

use ir_core::{BlockPos, FluidTank, Inventory, ItemStack, MachineId, fluids, items};
use ir_grid::{InsulationKind, ShockProtection, evaluate_shock_hazard};
use ir_logistics::PoweredConveyorRun;
use serde::{Deserialize, Serialize};

/// Launch payload selected inside a [`RocketSilo`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RocketPayload {
    OrbitalSurveySatellite,
    MannedOrbitalCapsule,
    AutomatedHarvesterRocket,
}

/// Lifecycle of a rocket inside a [`RocketSilo`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SiloStatus {
    Assembling,
    ReadyToLaunch,
    Launching { ticks_remaining: u32 },
    InOrbit,
}

/// Multiblock **Rocket Silo** fed Low-Density Structures, Rocket Control Units, and Rocket Fuel.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RocketSilo {
    pub id: MachineId,
    pub pos: BlockPos,
    pub parts_inv: Inventory,
    pub fuel_tank: FluidTank,
    pub lds_loaded: u32,
    pub rcu_loaded: u32,
    pub payload: RocketPayload,
    pub status: SiloStatus,
    pub launches_completed: u32,
}

impl RocketSilo {
    pub const REQUIRED_LDS: u32 = 100;
    pub const REQUIRED_RCU: u32 = 50;
    pub const REQUIRED_FUEL_MB: u32 = 20_000;

    pub fn new(id: MachineId, pos: BlockPos, payload: RocketPayload) -> Self {
        Self {
            id,
            pos,
            parts_inv: Inventory::new(8, 64),
            fuel_tank: FluidTank::new(32_000),
            lds_loaded: 0,
            rcu_loaded: 0,
            payload,
            status: SiloStatus::Assembling,
            launches_completed: 0,
        }
    }

    pub fn assembly_progress(&self) -> f32 {
        let lds = (self.lds_loaded as f32 / Self::REQUIRED_LDS as f32).min(1.0);
        let rcu = (self.rcu_loaded as f32 / Self::REQUIRED_RCU as f32).min(1.0);
        let fuel = (self.fuel_tank.amount_mb() as f32 / Self::REQUIRED_FUEL_MB as f32).min(1.0);
        (lds + rcu + fuel) / 3.0
    }

    /// Consumes fed rocket components and advances launch countdown.
    pub fn tick(&mut self, powered: bool) -> Option<RocketPayload> {
        if !powered {
            return None;
        }
        match self.status {
            SiloStatus::Assembling => {
                if self.lds_loaded < Self::REQUIRED_LDS {
                    let need = (Self::REQUIRED_LDS - self.lds_loaded).min(4);
                    self.lds_loaded += self.parts_inv.extract_item(&items::low_density_structure(), need);
                }
                if self.rcu_loaded < Self::REQUIRED_RCU {
                    let need = (Self::REQUIRED_RCU - self.rcu_loaded).min(4);
                    self.rcu_loaded += self.parts_inv.extract_item(&items::rocket_control_unit(), need);
                }
                let fuel_ready = self.fuel_tank.fluid() == Some(&fluids::rocket_fuel())
                    && self.fuel_tank.amount_mb() >= Self::REQUIRED_FUEL_MB;
                if self.lds_loaded >= Self::REQUIRED_LDS
                    && self.rcu_loaded >= Self::REQUIRED_RCU
                    && fuel_ready
                {
                    self.status = SiloStatus::ReadyToLaunch;
                }
                None
            }
            SiloStatus::ReadyToLaunch | SiloStatus::InOrbit => None,
            SiloStatus::Launching { ticks_remaining } => {
                if ticks_remaining <= 1 {
                    self.status = SiloStatus::InOrbit;
                    self.launches_completed += 1;
                    Some(self.payload)
                } else {
                    self.status = SiloStatus::Launching {
                        ticks_remaining: ticks_remaining - 1,
                    };
                    None
                }
            }
        }
    }

    /// Ignites the rocket engines once fully assembled and fueled.
    pub fn ignite(&mut self) -> bool {
        if self.status != SiloStatus::ReadyToLaunch {
            return false;
        }
        self.fuel_tank
            .extract(Some(&fluids::rocket_fuel()), Self::REQUIRED_FUEL_MB);
        self.lds_loaded = 0;
        self.rcu_loaded = 0;
        self.status = SiloStatus::Launching { ticks_remaining: 60 };
        true
    }
}

/// Floating orbital asteroid inside Horizon's `runtime-levels` **Orbital Asteroid Space Dimension**.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrbitalAsteroid {
    pub id: u32,
    pub center: BlockPos,
    pub radius: u32,
    pub iridium_ore_remaining: u32,
    pub titanium_ore_remaining: u32,
    pub helium3_remaining: u32,
}

impl OrbitalAsteroid {
    /// Deterministically generates an orbital asteroid at index `idx` above Earth.
    pub fn generate(world_seed: u64, idx: u32) -> Self {
        let mut h = world_seed ^ (idx as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        h ^= h >> 30;
        h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let x = ((h % 1600) as i32) - 800;
        let z = (((h >> 16) % 1600) as i32) - 800;
        let y = 128 + (((h >> 32) % 96) as i32);
        Self {
            id: idx,
            center: BlockPos::new(x, y, z),
            radius: 10 + ((h >> 40) % 14) as u32,
            iridium_ore_remaining: 40 + ((h >> 8) % 80) as u32,
            titanium_ore_remaining: 80 + ((h >> 12) % 120) as u32,
            helium3_remaining: 30 + ((h >> 20) % 60) as u32,
        }
    }

    /// Mines one EVA / harvester haul from this asteroid.
    pub fn harvest_batch(&mut self, max_each: u32) -> Vec<ItemStack> {
        let mut out = Vec::new();
        let ir = self.iridium_ore_remaining.min(max_each);
        if ir > 0 {
            self.iridium_ore_remaining -= ir;
            out.push(ItemStack::new(items::iridium_ore(), ir));
        }
        let ti = self.titanium_ore_remaining.min(max_each);
        if ti > 0 {
            self.titanium_ore_remaining -= ti;
            out.push(ItemStack::new(items::titanium_ore(), ti));
        }
        let he3 = self.helium3_remaining.min(max_each);
        if he3 > 0 {
            self.helium3_remaining -= he3;
            out.push(ItemStack::new(items::helium3_canister(), he3));
        }
        out
    }
}

/// Manned spacecraft state in the **Orbital Asteroid Space Dimension** with **Rocket Docking Clamps**.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MannedSpacecraft {
    pub pos: BlockPos,
    pub docked_asteroid_id: Option<u32>,
    pub docking_clamp_engaged: bool,
    pub cargo_hold: Inventory,
}

impl MannedSpacecraft {
    pub fn new(pos: BlockPos) -> Self {
        Self {
            pos,
            docked_asteroid_id: None,
            docking_clamp_engaged: false,
            cargo_hold: Inventory::new(18, 64),
        }
    }

    /// Engages **Rocket Docking Clamps** onto an orbital asteroid within docking range.
    pub fn engage_docking_clamp(&mut self, asteroid: &OrbitalAsteroid) -> bool {
        let dist = self.pos.manhattan_distance(asteroid.center);
        if dist <= asteroid.radius + 16 {
            self.docked_asteroid_id = Some(asteroid.id);
            self.docking_clamp_engaged = true;
            true
        } else {
            false
        }
    }

    pub fn eva_mine(&mut self, asteroid: &mut OrbitalAsteroid, count: u32) -> Vec<ItemStack> {
        if !self.docking_clamp_engaged || self.docked_asteroid_id != Some(asteroid.id) {
            return Vec::new();
        }
        let mined = asteroid.harvest_batch(count);
        for stack in &mined {
            let _ = self.cargo_hold.insert(stack.clone());
        }
        mined
    }
}

/// **Earth Landing Pad** receiving payloads from **Automated Harvester Rockets** and feeding
/// asteroid ores directly onto factory conveyor buses.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EarthLandingPad {
    pub id: u32,
    pub pos: BlockPos,
    pub cargo_buffer: Inventory,
    pub deliveries_received: u32,
}

impl EarthLandingPad {
    pub fn new(id: u32, pos: BlockPos) -> Self {
        Self {
            id,
            pos,
            cargo_buffer: Inventory::new(27, 64),
            deliveries_received: 0,
        }
    }

    /// Receives an automated harvester rocket's haul from `asteroid` and stores it in `cargo_buffer`.
    pub fn receive_harvester_delivery(&mut self, asteroid: &mut OrbitalAsteroid) -> usize {
        let haul = asteroid.harvest_batch(16);
        let mut total = 0;
        for stack in haul {
            total += stack.count as usize;
            let _ = self.cargo_buffer.insert(stack);
        }
        if total > 0 {
            self.deliveries_received += 1;
        }
        total
    }

    /// Ejects landed asteroid ore straight onto an attached factory [`PoweredConveyorRun`].
    pub fn unload_to_conveyor(&mut self, belt: &mut PoweredConveyorRun) -> u32 {
        let mut moved = 0;
        if let Some(peek) = self.cargo_buffer.slots().iter().flatten().next().cloned() {
            let batch = ItemStack::new(peek.item.clone(), peek.count.min(8));
            if belt.insert_at_input(batch.clone()) {
                self.cargo_buffer.extract_item(&batch.item, batch.count);
                moved += batch.count;
            }
        }
        moved
    }
}

/// Endgame **Helium-3 Fusion Reactor** generating `500 MW` over Superconductor buses.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Helium3FusionReactor {
    pub id: MachineId,
    pub pos: BlockPos,
    pub fuel_inv: Inventory,
    pub ignition_temp_mk: f32,
    pub active_ticks_remaining: u32,
    pub output_power_w: f32,
}

impl Helium3FusionReactor {
    pub const RATED_OUTPUT_W: f32 = 500_000_000.0; // 500 MW clean aneutronic fusion

    pub fn new(id: MachineId, pos: BlockPos) -> Self {
        Self {
            id,
            pos,
            fuel_inv: Inventory::new(4, 64),
            ignition_temp_mk: 0.0,
            active_ticks_remaining: 0,
            output_power_w: 0.0,
        }
    }

    pub fn tick(&mut self, startup_power_available: bool) -> f32 {
        if self.active_ticks_remaining == 0 {
            if startup_power_available
                && self.fuel_inv.extract_item(&items::helium3_canister(), 1) == 1
            {
                self.active_ticks_remaining = 6_000;
                self.ignition_temp_mk = 180.0;
            } else {
                self.ignition_temp_mk = (self.ignition_temp_mk - 5.0).max(0.0);
                self.output_power_w = 0.0;
                return 0.0;
            }
        }
        self.active_ticks_remaining -= 1;
        self.output_power_w = Self::RATED_OUTPUT_W;
        self.output_power_w
    }
}

/// Endgame **Iridium Power Armor** (`DESIGN.md` Section 8 V3):
/// HV/EHV-immune, high-speed flight, integrated Personal Roboport power bus.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IridiumPowerArmor {
    pub stored_energy_j: u64,
    pub max_energy_j: u64,
    pub flight_enabled: bool,
    pub flight_speed_multiplier: f32,
}

impl Default for IridiumPowerArmor {
    fn default() -> Self {
        Self {
            stored_energy_j: 10_000_000,
            max_energy_j: 10_000_000,
            flight_enabled: true,
            flight_speed_multiplier: 3.0,
        }
    }
}

impl IridiumPowerArmor {
    /// Confirms full HV & EHV (`230 kV`) shock immunity while worn.
    pub fn is_immune_to_voltage(&self, voltage_v: f32) -> bool {
        evaluate_shock_hazard(voltage_v, InsulationKind::Bare, ShockProtection::PowerArmor)
            .is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ir_core::{ConveyorId, Direction, FluidStack};
    use ir_logistics::ConveyorEndMode;

    #[test]
    fn rocket_silo_launches_manned_flight_docks_and_mines_asteroid() {
        let mut silo = RocketSilo::new(
            MachineId(1),
            BlockPos::new(0, 64, 0),
            RocketPayload::MannedOrbitalCapsule,
        );
        silo.parts_inv
            .insert(ItemStack::new(items::low_density_structure(), 100));
        silo.parts_inv
            .insert(ItemStack::new(items::rocket_control_unit(), 50));
        silo.fuel_tank
            .insert(&FluidStack::new(fluids::rocket_fuel(), 20_000));

        for _ in 0..30 {
            silo.tick(true);
        }
        assert_eq!(silo.status, SiloStatus::ReadyToLaunch);
        assert!(silo.ignite());

        let mut launched = None;
        for _ in 0..65 {
            if let Some(payload) = silo.tick(true) {
                launched = Some(payload);
            }
        }
        assert_eq!(launched, Some(RocketPayload::MannedOrbitalCapsule));
        assert_eq!(silo.launches_completed, 1);

        // Orbit & dock onto an asteroid to mine Iridium, Titanium, and Helium-3!
        let mut asteroid = OrbitalAsteroid::generate(1337, 1);
        let mut craft = MannedSpacecraft::new(asteroid.center.offset(Direction::East, 8));
        assert!(craft.engage_docking_clamp(&asteroid));
        let mined = craft.eva_mine(&mut asteroid, 10);
        assert_eq!(mined.len(), 3);
        assert_eq!(craft.cargo_hold.count_of(&items::iridium_ore()), 10);
        assert_eq!(craft.cargo_hold.count_of(&items::titanium_ore()), 10);
        assert_eq!(craft.cargo_hold.count_of(&items::helium3_canister()), 10);
    }

    #[test]
    fn harvester_rocket_landing_pad_fusion_and_power_armor() {
        let mut asteroid = OrbitalAsteroid::generate(99, 2);
        let mut pad = EarthLandingPad::new(1, BlockPos::new(50, 64, 50));
        let received = pad.receive_harvester_delivery(&mut asteroid);
        assert!(received >= 48);

        let mut belt = PoweredConveyorRun::new(
            ConveyorId(1),
            BlockPos::new(51, 64, 50),
            Direction::East,
            4,
            ConveyorEndMode::SidePort,
        );
        assert!(pad.unload_to_conveyor(&mut belt) > 0);

        let mut fusion = Helium3FusionReactor::new(MachineId(99), BlockPos::new(0, 64, 0));
        fusion
            .fuel_inv
            .insert(ItemStack::new(items::helium3_canister(), 2));
        assert_eq!(fusion.tick(true), Helium3FusionReactor::RATED_OUTPUT_W);

        let armor = IridiumPowerArmor::default();
        assert!(armor.is_immune_to_voltage(33_000.0));
        assert!(armor.is_immune_to_voltage(230_000.0));
    }
}
