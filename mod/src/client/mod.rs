//! Client-side Engineer's Goggles HUD telemetry and built-in Ponder storyboard viewer registry.

use ir_ponder::{PonderStoryboard, v1_storyboards};
use std::sync::OnceLock;

/// Cached V1 Ponder storyboards available for Create-Horizon or built-in client viewing.
static PONDER_CACHE: OnceLock<Vec<PonderStoryboard>> = OnceLock::new();

pub fn storyboards() -> &'static [PonderStoryboard] {
    PONDER_CACHE.get_or_init(v1_storyboards)
}

/// Formats an in-world Engineer's Goggles HUD readout for an electrical measurement.
pub fn format_goggles_hud(
    title: &str,
    volts: f32,
    amps: f32,
    watts: f32,
    hz: Option<f32>,
    wire_temp_c: f32,
) -> String {
    let mode = match hz {
        Some(f) => format!("AC {f:.1} Hz"),
        None => "DC".to_string(),
    };
    format!(
        "{title} | {volts:.0} V {mode} | {amps:.1} A ({watts:.0} W) | Wire {wire_temp_c:.0}°C"
    )
}
