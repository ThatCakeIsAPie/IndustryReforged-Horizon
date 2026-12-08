use serde::{Deserialize, Serialize};

/// World/server configuration for Industry Reforged.
///
/// Matches the V1 defaults specified in `DESIGN.md` (notably `maintenance_enabled = false` by
/// default while keeping the maintenance queue and event plumbing active).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IrConfig {
    /// When `false` (V1 default), machine wear is still tracked on cycle completion,
    /// but wear never degrades speed or pauses machines.
    pub maintenance_enabled: bool,
    /// Industrial heat-map driven Pillager raids (V2 feature; disabled by default in V1).
    pub industrial_raids_enabled: bool,
    /// Nominal AC grid frequency in Hertz (`60.0 Hz`).
    pub grid_nominal_hz: f32,
    /// Maximum custom rectangular X or Z extent (in blocks) for a 4-Landmark Gantry Quarry.
    pub quarry_max_size: u32,
    /// Default prefab Gantry Quarry footprint in chunks along X and Z (`3` => `48x48` blocks).
    pub quarry_default_chunks_xz: u32,
    /// Default prefab Gantry Quarry overhead gantry height in blocks (`16` => 1 chunk tall).
    pub quarry_default_height: u32,
    /// Maximum contiguous belt blocks driven by a single Conveyor Motor.
    pub conveyor_max_length: u32,
    /// Whether thunderstorm lightning transients strike exposed outdoor power lines.
    pub lightning_surge_enabled: bool,
}

impl Default for IrConfig {
    fn default() -> Self {
        Self {
            maintenance_enabled: false,
            industrial_raids_enabled: false,
            grid_nominal_hz: 60.0,
            quarry_max_size: 64,
            quarry_default_chunks_xz: 3,
            quarry_default_height: 16,
            conveyor_max_length: 64,
            lightning_surge_enabled: true,
        }
    }
}
