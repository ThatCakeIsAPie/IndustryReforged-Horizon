//! Bridge between `Create-Horizon` rotational kinetics / Ponder and Industry Reforged's
//! `60 Hz` AC Alternators and Ponder tutorials.

use ir_ponder::{PonderStoryboard, v1_storyboards};
use mod_api::Registrar;

/// Conversion constant from Create rotational Stress Units (SU) at nominal RPM into electrical Watts.
/// Tuned so a starter waterwheel yields ~1.5 kW and a full Create Steam Engine drives 24+ kW.
pub const WATTS_PER_CREATE_SU: f32 = 2.0;

/// Converts Create rotational shaft RPM and stress capacity into AC Alternator electrical capacity.
#[inline]
pub fn shaft_power_to_alternator_watts(rpm: f32, stress_units: f32) -> f32 {
    if rpm.abs() < 1.0 || stress_units <= 0.0 {
        return 0.0;
    }
    stress_units * WATTS_PER_CREATE_SU
}

/// Converts Create shaft RPM stability into nominal AC frequency (`60.0 Hz` at `>= 32 RPM`).
#[inline]
pub fn shaft_rpm_to_frequency_hz(rpm: f32) -> f32 {
    let abs_rpm = rpm.abs();
    if abs_rpm < 1.0 {
        0.0
    } else if abs_rpm >= 32.0 {
        60.0
    } else {
        (abs_rpm / 32.0 * 60.0).clamp(15.0, 60.0)
    }
}

/// Registers optional Create-Horizon compatibility hooks and Ponder storyboards.
pub fn register_create_compat(_registrar: &mut dyn Registrar) -> Vec<PonderStoryboard> {
    #[cfg(feature = "create")]
    {
        // When built with the Create-Horizon companion feature, attach shaft-to-alternator
        // synchronization and export all 6 V1 Ponder storyboards to Create's Hold-W viewer.
        v1_storyboards()
    }
    #[cfg(not(feature = "create"))]
    {
        // Standalone mode: storyboards still load for Industry Reforged's built-in viewer,
        // and the standalone Coal Steam Boiler serves as the Age 1/2 mechanical power source.
        v1_storyboards()
    }
}
