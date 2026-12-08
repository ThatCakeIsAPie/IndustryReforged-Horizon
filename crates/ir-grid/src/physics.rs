use ir_core::ShockHazard;
use serde::{Deserialize, Serialize};

/// Nominal AC grid frequency in Hertz.
pub const NOMINAL_FREQUENCY_HZ: f32 = 60.0;
/// Ambient wire / core temperature in degrees Celsius.
pub const AMBIENT_TEMP_C: f32 = 20.0;
/// Temperature at which an overloaded wire begins smoking.
pub const WIRE_SMOKE_TEMP_C: f32 = 120.0;
/// Temperature at which an overloaded wire glows orange and sparks.
pub const WIRE_GLOW_TEMP_C: f32 = 220.0;
/// Temperature at which an overloaded wire ignites and stays on fire until powered down.
pub const WIRE_IGNITION_TEMP_C: f32 = 300.0;

/// Voltage tier classification from `DESIGN.md` Section 3.3.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum VoltageTier {
    /// Low Voltage (`240 V`) — household wiring, lighting, small machines.
    Lv,
    /// Medium Voltage (`2,400 V`) — factory feeders, quarries, arc furnaces, electrolysis.
    Mv,
    /// High Voltage (`33,000 V`) — regional ACSR transmission pylons.
    Hv,
    /// Extra High Voltage (`230,000 V`) — continental Earth backbone.
    Ehv,
    /// Cryo-cooled Superconductor (Age 4 endgame).
    Superconductor,
}

impl VoltageTier {
    #[inline]
    pub const fn nominal_voltage_v(self) -> f32 {
        match self {
            Self::Lv => 240.0,
            Self::Mv => 2_400.0,
            Self::Hv => 33_000.0,
            Self::Ehv => 230_000.0,
            Self::Superconductor => 33_000.0,
        }
    }

    /// Classifies an arbitrary voltage magnitude into the corresponding voltage tier.
    #[inline]
    pub fn from_voltage(voltage_v: f32) -> Self {
        let v = voltage_v.abs();
        if v >= 100_000.0 {
            Self::Ehv
        } else if v >= 10_000.0 {
            Self::Hv
        } else if v >= 1_000.0 {
            Self::Mv
        } else {
            Self::Lv
        }
    }
}

/// Physical conductor material and gauge determining ampacity and per-block resistance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ConductorKind {
    /// Vanilla Copper LV wire: `240 V`, `60 A` (`14.4 kW`), `0.020 Ω/block`.
    CopperLv,
    /// Insulated Copper / Gold-Alloy MV cable: `2.4 kV`, `120 A` (`288 kW`), `0.008 Ω/block`.
    InsulatedCopperMv,
    /// Steel-Core Aluminum (ACSR) HV line: `33 kV`, `250 A` (`8.25 MW`), `0.0015 Ω/block`.
    AcsrHv,
    /// Bundled ACSR EHV line: `230 kV`, `600 A` (`138 MW`), `0.0004 Ω/block`.
    BundledAcsrEhv,
    /// Cryo-cooled Iridium-Titanium Superconductor: `5,000 A`, `0.0 Ω/block`.
    Superconductor,
}

impl ConductorKind {
    #[inline]
    pub const fn tier(self) -> VoltageTier {
        match self {
            Self::CopperLv => VoltageTier::Lv,
            Self::InsulatedCopperMv => VoltageTier::Mv,
            Self::AcsrHv => VoltageTier::Hv,
            Self::BundledAcsrEhv => VoltageTier::Ehv,
            Self::Superconductor => VoltageTier::Superconductor,
        }
    }

    #[inline]
    pub const fn max_safe_amps(self) -> f32 {
        match self {
            Self::CopperLv => 60.0,
            Self::InsulatedCopperMv => 120.0,
            Self::AcsrHv => 250.0,
            Self::BundledAcsrEhv => 600.0,
            Self::Superconductor => 5_000.0,
        }
    }

    #[inline]
    pub const fn ohm_per_block(self) -> f32 {
        match self {
            Self::CopperLv => 0.020,
            Self::InsulatedCopperMv => 0.008,
            Self::AcsrHv => 0.0015,
            Self::BundledAcsrEhv => 0.0004,
            Self::Superconductor => 0.0,
        }
    }

    #[inline]
    pub const fn default_insulation(self) -> InsulationKind {
        match self {
            Self::CopperLv => InsulationKind::Bare,
            Self::InsulatedCopperMv => InsulationKind::RubberInsulated,
            Self::AcsrHv | Self::BundledAcsrEhv => InsulationKind::Bare,
            Self::Superconductor => InsulationKind::CryoInsulated,
        }
    }
}

/// Insulation state of a wire run affecting shock hazard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum InsulationKind {
    Bare,
    RubberInsulated,
    CeramicInsulator,
    CryoInsulated,
    Damaged,
}

/// Electrical current mode carried by an island.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum CurrentMode {
    Unpowered,
    /// Alternating Current with live frequency (nominal `60.0 Hz`) and phase angle in radians.
    Ac { frequency_hz: f32, phase_rad: f32 },
    /// Direct Current (`0 Hz`).
    Dc,
}

impl CurrentMode {
    #[inline]
    pub const fn ac_nominal() -> Self {
        Self::Ac {
            frequency_hz: NOMINAL_FREQUENCY_HZ,
            phase_rad: 0.0,
        }
    }

    #[inline]
    pub const fn is_ac(self) -> bool {
        matches!(self, Self::Ac { .. })
    }

    #[inline]
    pub const fn is_dc(self) -> bool {
        matches!(self, Self::Dc)
    }

    #[inline]
    pub const fn frequency_hz(self) -> f32 {
        match self {
            Self::Ac { frequency_hz, .. } => frequency_hz,
            Self::Dc | Self::Unpowered => 0.0,
        }
    }
}

/// Visual/thermal danger state of a collapsed wire edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum WireThermalState {
    Cool,
    Warm,
    /// `>= 120 °C` — emits dark smoke particles.
    Smoking,
    /// `>= 220 °C` — glows orange and throws electrical sparks.
    Glowing,
    /// `>= 300 °C` — catches fire and stays burning until power is disconnected.
    OnFire,
}

impl WireThermalState {
    #[inline]
    pub fn from_temp(temp_c: f32, on_fire: bool) -> Self {
        if on_fire || temp_c >= WIRE_IGNITION_TEMP_C {
            Self::OnFire
        } else if temp_c >= WIRE_GLOW_TEMP_C {
            Self::Glowing
        } else if temp_c >= WIRE_SMOKE_TEMP_C {
            Self::Smoking
        } else if temp_c >= 60.0 {
            Self::Warm
        } else {
            Self::Cool
        }
    }
}

/// Protective gear worn by a player when evaluating shock hazards.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum ShockProtection {
    #[default]
    None,
    RubberSuit,
    PowerArmor,
}

/// Evaluates the shock hazard when a player touches (or comes near) an energized conductor.
pub fn evaluate_shock_hazard(
    voltage_v: f32,
    insulation: InsulationKind,
    protection: ShockProtection,
) -> Option<ShockHazard> {
    let v = voltage_v.abs();
    if v < 30.0 {
        return None;
    }

    // Intact insulation appropriate for the tier makes contact safe.
    match insulation {
        InsulationKind::RubberInsulated if v <= 2_600.0 => return None,
        InsulationKind::CryoInsulated => return None,
        _ => {}
    }

    // Power armor is HV/EHV immune; Rubber Suit protects against LV/MV/HV contact.
    if protection == ShockProtection::PowerArmor {
        return None;
    }

    let tier = VoltageTier::from_voltage(v);
    match tier {
        VoltageTier::Lv => {
            if protection == ShockProtection::RubberSuit {
                return None;
            }
            Some(ShockHazard {
                voltage_v: v,
                hearts_damage: 1.0,
                knockback: 0.25,
                brief_stun: true,
                sets_fire: false,
                instant_vaporize: false,
                arc_jump_radius_blocks: 0.0,
            })
        }
        VoltageTier::Mv => {
            if protection == ShockProtection::RubberSuit {
                return None;
            }
            Some(ShockHazard {
                voltage_v: v,
                hearts_damage: 5.0,
                knockback: 1.5,
                brief_stun: true,
                sets_fire: true,
                instant_vaporize: false,
                arc_jump_radius_blocks: 0.0,
            })
        }
        VoltageTier::Hv => {
            if protection == ShockProtection::RubberSuit {
                return None;
            }
            Some(ShockHazard {
                voltage_v: v,
                hearts_damage: 1_000.0,
                knockback: 3.0,
                brief_stun: true,
                sets_fire: true,
                instant_vaporize: true,
                arc_jump_radius_blocks: 0.5,
            })
        }
        VoltageTier::Ehv => Some(ShockHazard {
            voltage_v: v,
            hearts_damage: 10_000.0,
            knockback: 4.0,
            brief_stun: true,
            sets_fire: true,
            instant_vaporize: true,
            arc_jump_radius_blocks: 2.5,
        }),
        VoltageTier::Superconductor => None,
    }
}
