//! Bridge between `Create-Horizon` rotational kinetics / tracks / Ponder and Industry Reforged's
//! `60 Hz` AC Alternators, Catenary Masts, and Ponder tutorials.

use ir_ponder::{PonderStoryboard, all_storyboards};
use mod_api::Registrar;

/// Conversion constant from Create rotational Stress Units (SU) at nominal RPM into electrical Watts.
pub const WATTS_PER_CREATE_SU: f32 = 2.0;

#[inline]
pub fn shaft_power_to_alternator_watts(rpm: f32, stress_units: f32) -> f32 {
    if rpm.abs() < 1.0 || stress_units <= 0.0 {
        return 0.0;
    }
    stress_units * WATTS_PER_CREATE_SU
}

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

/// Registers optional Create-Horizon compatibility hooks and all 10 Ponder storyboards.
pub fn register_create_compat(_registrar: &mut dyn Registrar) -> Vec<PonderStoryboard> {
    #[cfg(feature = "create")]
    {
        all_storyboards()
    }
    #[cfg(not(feature = "create"))]
    {
        all_storyboards()
    }
}
