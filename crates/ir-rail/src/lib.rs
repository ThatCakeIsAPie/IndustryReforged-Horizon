//! Electrified Rail, Overhead Catenary Masts, Trackside Traction Substations, Downhill
//! Regenerative Braking, Prebuilt Out-of-the-Box IR Trains, and `Create-Horizon` Track Upgrade.

use ir_core::{BlockPos, FluidTank, Inventory};
use ir_grid::VoltageTier;
use serde::{Deserialize, Serialize};

/// Whether a catenary mast is mounted on Industry Reforged's baseline track or snapped directly
/// onto a `Create-Horizon` track!
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TrackLayerKind {
    /// Standalone baseline IR Railroad Track.
    IrBaselineTrack,
    /// Unified `Create-Horizon` Track (primary layer when `Create-Horizon` is installed).
    CreateHorizonTrack,
}

/// Trackside **Traction Substation** converting HV (`33 kV`) grid power into catenary traction power
/// and absorbing downhill regenerative braking power back into the grid!
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TractionSubstation {
    pub id: u32,
    pub pos: BlockPos,
    pub supply_tier: VoltageTier,
    pub max_power_w: f32,
    pub energized: bool,
    pub net_power_draw_w: f32,
    /// Cumulative energy recovered from downhill regenerative braking (Wh).
    pub regen_recovered_wh: f32,
}

impl TractionSubstation {
    pub fn new(id: u32, pos: BlockPos, max_power_w: f32) -> Self {
        Self {
            id,
            pos,
            supply_tier: VoltageTier::Hv,
            max_power_w,
            energized: true,
            net_power_draw_w: 0.0,
            regen_recovered_wh: 0.0,
        }
    }

    /// Applies traction demand (`> 0`) or regenerative braking feedback (`< 0`) for one tick.
    pub fn apply_train_power(&mut self, power_w: f32) -> f32 {
        if !self.energized {
            return 0.0;
        }
        if power_w >= 0.0 {
            let delivered = power_w.min(self.max_power_w);
            self.net_power_draw_w += delivered;
            delivered
        } else {
            // Downhill regenerative braking returns electrical power to the substation!
            let regen_w = (-power_w).min(self.max_power_w * 0.85);
            self.net_power_draw_w -= regen_w;
            self.regen_recovered_wh += regen_w / 72_000.0;
            -regen_w
        }
    }

    pub fn begin_tick(&mut self) {
        self.net_power_draw_w = 0.0;
    }
}

/// Overhead **Catenary Mast** spanning a rail segment and carrying substation power to pantographs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatenaryMast {
    pub pos: BlockPos,
    pub track_layer: TrackLayerKind,
    pub substation_id: u32,
    pub coverage_radius_blocks: u32,
}

/// Intentionally compact out-of-the-box IR rolling stock roster (`DESIGN.md` Section 8 V2),
/// complemented by custom multiblock `Create-Horizon` Trains when Create is installed.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum RollingStock {
    /// Prebuilt Electric Freight Locomotive with high-torque pantograph drive.
    ElectricFreightLocomotive { rated_power_w: f32, mass_tons: f32 },
    /// Bulk Ore Hopper Car for quarries & mines.
    OreHopperCar { cargo: Inventory, empty_mass_tons: f32 },
    /// Pressurized Fluid Tanker Car for remote oil mega-basins.
    FluidTankerCar { tank: FluidTank, empty_mass_tons: f32 },
    /// Custom multiblock `Create-Horizon` train electrified via overhead Catenary Masts.
    CreateMultiblockTrain {
        carriage_count: u32,
        total_mass_tons: f32,
        rated_power_w: f32,
    },
}

impl RollingStock {
    pub fn electric_locomotive() -> Self {
        Self::ElectricFreightLocomotive {
            rated_power_w: 3_200_000.0, // 3.2 MW high-torque electric freight loco
            mass_tons: 95.0,
        }
    }

    pub fn ore_hopper() -> Self {
        Self::OreHopperCar {
            cargo: Inventory::new(27, 64),
            empty_mass_tons: 28.0,
        }
    }

    pub fn fluid_tanker() -> Self {
        Self::FluidTankerCar {
            tank: FluidTank::new(128_000),
            empty_mass_tons: 32.0,
        }
    }

    pub fn mass_tons(&self) -> f32 {
        match self {
            Self::ElectricFreightLocomotive { mass_tons, .. } => *mass_tons,
            Self::OreHopperCar {
                cargo,
                empty_mass_tons,
            } => *empty_mass_tons + cargo.total_items() as f32 * 0.04,
            Self::FluidTankerCar {
                tank,
                empty_mass_tons,
            } => *empty_mass_tons + tank.amount_mb() as f32 * 0.0008,
            Self::CreateMultiblockTrain { total_mass_tons, .. } => *total_mass_tons,
        }
    }

    pub fn traction_power_w(&self) -> f32 {
        match self {
            Self::ElectricFreightLocomotive { rated_power_w, .. }
            | Self::CreateMultiblockTrain { rated_power_w, .. } => *rated_power_w,
            Self::OreHopperCar { .. } | Self::FluidTankerCar { .. } => 0.0,
        }
    }
}

/// Complete train consist operating on electrified rail.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ElectricTrain {
    pub id: u32,
    pub track_layer: TrackLayerKind,
    pub consist: Vec<RollingStock>,
    /// Current forward speed in blocks/sec (`m/s`).
    pub speed_mps: f32,
    /// Target cruise speed in blocks/sec (`m/s`, up to `36 m/s`).
    pub target_speed_mps: f32,
    /// Distance traveled along the route in blocks.
    pub position_blocks: f32,
    /// Last tick's electrical power exchange (`> 0` draw, `< 0` regenerative braking).
    pub last_power_w: f32,
}

impl ElectricTrain {
    pub fn new(id: u32, track_layer: TrackLayerKind, consist: Vec<RollingStock>) -> Self {
        Self {
            id,
            track_layer,
            consist,
            speed_mps: 0.0,
            target_speed_mps: 24.0,
            position_blocks: 0.0,
            last_power_w: 0.0,
        }
    }

    pub fn total_mass_tons(&self) -> f32 {
        self.consist.iter().map(RollingStock::mass_tons).sum()
    }

    pub fn total_traction_power_w(&self) -> f32 {
        self.consist.iter().map(RollingStock::traction_power_w).sum()
    }

    /// Ticks train physics for `1/20 s` on a track with `grade` (`+0.04` = 4% uphill, `-0.04` = 4% downhill).
    ///
    /// - Uphill / accelerating draws high-torque power from `substation`.
    /// - Downhill / braking uses **regenerative braking** (`75%` efficiency) to feed power back!
    pub fn tick(&mut self, grade: f32, substation: &mut TractionSubstation) -> f32 {
        let mass_kg = (self.total_mass_tons() * 1_000.0).max(1_000.0);
        let max_power_w = self.total_traction_power_w();
        let dt = 0.05_f32;
        let g = 9.81_f32;

        // Rolling resistance + gravity component along slope.
        let rolling_n = mass_kg * g * 0.003;
        let gravity_n = mass_kg * g * grade; // positive uphill, negative downhill

        let speed_err = self.target_speed_mps - self.speed_mps;
        let desired_accel = (speed_err * 0.8).clamp(-1.8, 1.5);
        let required_force_n = mass_kg * desired_accel + rolling_n + gravity_n;

        let effective_v = self.speed_mps.max(1.5);
        let raw_power_w = required_force_n * effective_v;

        let applied_power_w = if raw_power_w >= 0.0 {
            let draw = raw_power_w.min(max_power_w);
            substation.apply_train_power(draw)
        } else {
            // Regenerative braking converts 75% of mechanical braking power back to the HV grid!
            let regen = raw_power_w * 0.75;
            substation.apply_train_power(regen)
        };

        // Recompute actual acceleration from delivered power (if substation is dead, train coasts/slows).
        let actual_force_n = if raw_power_w >= 0.0 {
            applied_power_w / effective_v
        } else if substation.energized {
            required_force_n
        } else {
            0.0
        };
        let net_force_n = actual_force_n - rolling_n - gravity_n;
        let accel = net_force_n / mass_kg;

        self.speed_mps = (self.speed_mps + accel * dt).clamp(0.0, 40.0);
        self.position_blocks += self.speed_mps * dt;
        self.last_power_w = applied_power_w;
        applied_power_w
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ir_core::{FluidStack, ItemStack, fluids, items};

    #[test]
    fn electric_freight_train_draws_power_uphill_and_regenerates_downhill() {
        let mut sub = TractionSubstation::new(1, BlockPos::new(0, 64, 0), 4_000_000.0);
        let mut hopper = RollingStock::ore_hopper();
        if let RollingStock::OreHopperCar { cargo, .. } = &mut hopper {
            cargo.insert(ItemStack::new(items::raw_iron(), 1_000));
        }
        let mut tanker = RollingStock::fluid_tanker();
        if let RollingStock::FluidTankerCar { tank, .. } = &mut tanker {
            tank.insert(&FluidStack::new(fluids::crude_oil(), 100_000));
        }

        let mut train = ElectricTrain::new(
            1,
            TrackLayerKind::IrBaselineTrack,
            vec![RollingStock::electric_locomotive(), hopper, tanker],
        );

        // Accelerate uphill on a +3% grade -> draws positive power from HV substation.
        let mut uphill_draw = 0.0_f32;
        for _ in 0..80 {
            sub.begin_tick();
            uphill_draw = uphill_draw.max(train.tick(0.03, &mut sub));
        }
        assert!(uphill_draw > 100_000.0);
        assert!(train.speed_mps > 5.0);

        // Descend a -5% mountain grade holding cruise speed -> regenerative braking feeds power back!
        train.target_speed_mps = 10.0;
        train.speed_mps = 14.0;
        let mut saw_regen = false;
        for _ in 0..40 {
            sub.begin_tick();
            let p = train.tick(-0.05, &mut sub);
            if p < 0.0 {
                saw_regen = true;
            }
        }
        assert!(saw_regen, "downhill braking must feed power back via regen");
        assert!(sub.regen_recovered_wh > 0.0);
    }

    #[test]
    fn create_horizon_track_catenary_electrifies_custom_multiblock_trains() {
        let mast = CatenaryMast {
            pos: BlockPos::new(10, 64, 0),
            track_layer: TrackLayerKind::CreateHorizonTrack,
            substation_id: 1,
            coverage_radius_blocks: 48,
        };
        assert_eq!(mast.track_layer, TrackLayerKind::CreateHorizonTrack);

        let mut sub = TractionSubstation::new(1, BlockPos::ZERO, 3_000_000.0);
        let mut create_train = ElectricTrain::new(
            2,
            TrackLayerKind::CreateHorizonTrack,
            vec![RollingStock::CreateMultiblockTrain {
                carriage_count: 6,
                total_mass_tons: 240.0,
                rated_power_w: 2_000_000.0,
            }],
        );
        for _ in 0..60 {
            sub.begin_tick();
            create_train.tick(0.0, &mut sub);
        }
        assert!(create_train.speed_mps > 3.0);
        assert!(create_train.position_blocks > 5.0);
    }
}
