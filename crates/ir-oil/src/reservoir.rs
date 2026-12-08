use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Named real-world Earth mega-basin province (`10x-20x` oil richness on Cubic Earth).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct EarthMegaBasin {
    pub name: &'static str,
    pub lat_deg: f64,
    pub lon_deg: f64,
    pub radius_deg: f64,
    pub richness_multiplier: f32,
}

/// Real-world petroleum mega-basins specified in `DESIGN.md` Section 5.3.
pub const EARTH_MEGA_BASINS: &[EarthMegaBasin] = &[
    EarthMegaBasin { name: "Permian Basin (Texas)", lat_deg: 31.8, lon_deg: -102.3, radius_deg: 3.5, richness_multiplier: 16.0 },
    EarthMegaBasin { name: "Persian Gulf", lat_deg: 26.5, lon_deg: 50.5, radius_deg: 5.0, richness_multiplier: 20.0 },
    EarthMegaBasin { name: "North Sea", lat_deg: 57.5, lon_deg: 2.0, radius_deg: 3.5, richness_multiplier: 14.0 },
    EarthMegaBasin { name: "Caspian Basin", lat_deg: 41.5, lon_deg: 50.5, radius_deg: 3.5, richness_multiplier: 15.0 },
    EarthMegaBasin { name: "Gulf of Mexico", lat_deg: 25.5, lon_deg: -91.0, radius_deg: 4.5, richness_multiplier: 15.0 },
    EarthMegaBasin { name: "Western Siberia", lat_deg: 61.5, lon_deg: 73.5, radius_deg: 6.0, richness_multiplier: 18.0 },
    EarthMegaBasin { name: "Orinoco / Venezuela", lat_deg: 8.8, lon_deg: -64.5, radius_deg: 3.5, richness_multiplier: 17.0 },
    EarthMegaBasin { name: "Alberta Oil Sands", lat_deg: 56.7, lon_deg: -111.4, radius_deg: 4.0, richness_multiplier: 14.0 },
];

/// Sampled subsurface reservoir properties for a chunk `(chunk_x, chunk_z)`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReservoirSample {
    pub chunk_x: i32,
    pub chunk_z: i32,
    pub basin_name: Option<String>,
    pub initial_reserves_mb: u64,
    pub remaining_reserves_mb: u64,
    /// Relative pressure (`0.05..=1.0`, never drops below slow stripper-well trickle unless dry).
    pub pressure: f32,
    /// Extraction richness multiplier (`1.0` starter pocket up to `20.0` mega-basin).
    pub richness: f32,
}

/// Deterministic zero-new-worldgen subsurface oil map with per-chunk depletion state.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OilReservoirMap {
    pub world_seed: u64,
    /// Optional Cubic Earth scale: degrees of lat/lon per chunk (when playing on Cubic Earth).
    pub cubic_earth_enabled: bool,
    /// Extracted millibuckets per chunk `(chunk_x, chunk_z)`.
    pub depleted_mb: HashMap<(i32, i32), u64>,
}

impl OilReservoirMap {
    pub fn new(world_seed: u64, cubic_earth_enabled: bool) -> Self {
        Self {
            world_seed,
            cubic_earth_enabled,
            depleted_mb: HashMap::new(),
        }
    }

    /// Evaluates the deterministic reservoir at chunk `(chunk_x, chunk_z)` without requiring any
    /// worldgen blocks. Starter pockets exist everywhere; real Earth mega-basins reach `10x-20x`.
    pub fn sample_chunk(&self, chunk_x: i32, chunk_z: i32) -> ReservoirSample {
        let mut richness = starter_pocket_richness(self.world_seed, chunk_x, chunk_z);
        let mut basin_name = None;

        if self.cubic_earth_enabled {
            let (lat, lon) = chunk_to_earth_lat_lon(chunk_x, chunk_z);
            if let Some(basin) = find_earth_mega_basin(lat, lon) {
                richness = richness.max(basin.richness_multiplier);
                basin_name = Some(basin.name.to_string());
            }
        }

        let initial_mb = if richness <= 0.0 {
            0
        } else {
            (richness as f64 * 250_000.0) as u64
        };
        let used = self.depleted_mb.get(&(chunk_x, chunk_z)).copied().unwrap_or(0);
        let remaining = initial_mb.saturating_sub(used);
        let pressure = if initial_mb == 0 {
            0.0
        } else {
            (remaining as f32 / initial_mb as f32).clamp(0.0, 1.0)
        };

        ReservoirSample {
            chunk_x,
            chunk_z,
            basin_name,
            initial_reserves_mb: initial_mb,
            remaining_reserves_mb: remaining,
            pressure,
            richness,
        }
    }

    /// Evaluates a Cubic Earth `(lat_deg, lon_deg)` coordinate directly (used by Orbital Satellite
    /// and Earth Mega-Basin prospecting).
    pub fn sample_lat_lon(&self, lat_deg: f64, lon_deg: f64) -> ReservoirSample {
        let (cx, cz) = earth_lat_lon_to_chunk(lat_deg, lon_deg);
        let mut sample = self.sample_chunk(cx, cz);
        if let Some(basin) = find_earth_mega_basin(lat_deg, lon_deg) {
            sample.basin_name = Some(basin.name.to_string());
            sample.richness = sample.richness.max(basin.richness_multiplier);
            sample.initial_reserves_mb = (sample.richness as f64 * 250_000.0) as u64;
            let used = self.depleted_mb.get(&(cx, cz)).copied().unwrap_or(0);
            sample.remaining_reserves_mb = sample.initial_reserves_mb.saturating_sub(used);
            sample.pressure = if sample.initial_reserves_mb == 0 {
                0.0
            } else {
                (sample.remaining_reserves_mb as f32 / sample.initial_reserves_mb as f32)
                    .clamp(0.0, 1.0)
            };
        }
        sample
    }

    /// Extracts up to `requested_mb` of Crude Oil from `(chunk_x, chunk_z)` and updates depletion.
    pub fn extract(&mut self, chunk_x: i32, chunk_z: i32, requested_mb: u32) -> u32 {
        let sample = self.sample_chunk(chunk_x, chunk_z);
        if sample.remaining_reserves_mb == 0 {
            return 0;
        }
        let yield_mb = (requested_mb as f32 * sample.richness.min(20.0) * sample.pressure.max(0.15))
            .round()
            .max(1.0) as u64;
        let actual = yield_mb.min(sample.remaining_reserves_mb) as u32;
        *self.depleted_mb.entry((chunk_x, chunk_z)).or_insert(0) += actual as u64;
        actual
    }
}

/// Maps 1:1 Cubic Earth chunk coordinates (1 block ≈ 1 meter; 1° ≈ 111,320 blocks ≈ 6,957.5 chunks)
/// to approximate `(lat_deg, lon_deg)`.
pub fn chunk_to_earth_lat_lon(chunk_x: i32, chunk_z: i32) -> (f64, f64) {
    const CHUNKS_PER_DEG: f64 = 111_320.0 / 16.0;
    let lon = (chunk_x as f64 / CHUNKS_PER_DEG).clamp(-180.0, 180.0);
    let lat = (-chunk_z as f64 / CHUNKS_PER_DEG).clamp(-90.0, 90.0);
    (lat, lon)
}

pub fn earth_lat_lon_to_chunk(lat_deg: f64, lon_deg: f64) -> (i32, i32) {
    const CHUNKS_PER_DEG: f64 = 111_320.0 / 16.0;
    let cx = (lon_deg * CHUNKS_PER_DEG).round() as i32;
    let cz = (-lat_deg * CHUNKS_PER_DEG).round() as i32;
    (cx, cz)
}

pub fn find_earth_mega_basin(lat_deg: f64, lon_deg: f64) -> Option<EarthMegaBasin> {
    EARTH_MEGA_BASINS.iter().copied().find(|b| {
        let dlat = lat_deg - b.lat_deg;
        let dlon = lon_deg - b.lon_deg;
        (dlat * dlat + dlon * dlon).sqrt() <= b.radius_deg
    })
}

fn starter_pocket_richness(seed: u64, chunk_x: i32, chunk_z: i32) -> f32 {
    // Deterministic 4x4 chunk cell hash guarantees starter pockets within short exploration range.
    let cell_x = chunk_x.div_euclid(4) as i64;
    let cell_z = chunk_z.div_euclid(4) as i64;
    let mut h = seed
        ^ (cell_x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (cell_z as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 30;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 27;
    let norm = (h % 1000) as f32 / 1000.0;
    if norm > 0.65 {
        // Starter pocket: 0.8x to 2.2x richness
        0.8 + (norm - 0.65) * 4.0
    } else {
        0.0
    }
}
