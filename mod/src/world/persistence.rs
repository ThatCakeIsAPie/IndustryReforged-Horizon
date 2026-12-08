//! Level-scoped Save & Reload persistence using Horizon's `AttachmentType` on `Holder::Level`.
//!
//! Saves into each dimension's `data/horizon/attachments.dat` SavedData file so placing wires,
//! machines, quarries, prefab multiblocks, and depleting oil reservoirs all survive Save & Quit!

use ir_core::{BlockPos, Direction, MOD_ID, MaintenanceQueue, QuarryId};
use ir_machines::{CoalSteamBoiler, GasTurbineGenerator, NuclearFissionReactor, ProcessingMachine};
use ir_mining::{DeepBoreDrill, GantryQuarry};
use ir_oil::{CoalLiquefactionUnit, DistillationRefinery, OilReservoirMap, Pumpjack};
use ir_rail::TractionSubstation;
use ir_space::{EarthLandingPad, Helium3FusionReactor, RocketSilo};
use ir_world::{AutomatedTurret, ChargingPad, ElectrifiedFence, IndustrialHeatMap, Roboport};
use mod_api::{AttachmentCodec, AttachmentError, AttachmentType, Compound, Holder, ServerHost, Tag};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Persistent level attachment storing JSON-serialized Industry Reforged world state.
pub static IR_WORLD_STATE: AttachmentType<String> = AttachmentType {
    namespace: MOD_ID,
    name: "world_state",
    default: String::new,
    codec: Some(AttachmentCodec {
        encode: |json: &String| {
            let mut map = Compound::new();
            map.insert("json".into(), Tag::String(json.as_str().into()));
            Ok(map)
        },
        decode: |data: &Compound| match data.get(&"json".into()) {
            Some(Tag::String(s)) => Ok(s.to_string_lossy()),
            _ => Err(AttachmentError::Decode),
        },
    }),
    copy_on_death: false,
    sync: false,
};

/// Record of a placed Industry Reforged block needed to reconstruct the collapsed electrical graph
/// cleanly after a world reload.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlacedBlockRecord {
    pub pos: BlockPos,
    pub block_path: String,
    pub facing: Direction,
}

/// Complete serializable snapshot of [`super::WorldRuntime`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WorldSnapshot {
    pub tick: u64,
    pub placed_blocks: Vec<PlacedBlockRecord>,
    pub prefab_footprints: Vec<(BlockPos, Vec<BlockPos>)>,
    pub boilers: Vec<(BlockPos, CoalSteamBoiler)>,
    pub machines: Vec<(BlockPos, ProcessingMachine)>,
    pub quarries: Vec<(QuarryId, GantryQuarry)>,
    pub strip_drills: Vec<(QuarryId, DeepBoreDrill)>,
    pub maintenance_queue: MaintenanceQueue,
    pub oil_map: OilReservoirMap,
    pub pumpjacks: Vec<(BlockPos, Pumpjack)>,
    pub liquefaction_units: Vec<(BlockPos, CoalLiquefactionUnit)>,
    pub refineries: Vec<(BlockPos, DistillationRefinery)>,
    pub gas_turbines: Vec<(BlockPos, GasTurbineGenerator)>,
    pub nuclear_reactors: Vec<(BlockPos, NuclearFissionReactor)>,
    pub substations: Vec<(BlockPos, TractionSubstation)>,
    pub heat_map: IndustrialHeatMap,
    pub fences: Vec<(BlockPos, ElectrifiedFence)>,
    pub turrets: Vec<(BlockPos, AutomatedTurret)>,
    pub roboports: Vec<(BlockPos, Roboport)>,
    pub charging_pads: Vec<(BlockPos, ChargingPad)>,
    pub rocket_silos: Vec<(BlockPos, RocketSilo)>,
    pub landing_pads: Vec<(BlockPos, EarthLandingPad)>,
    pub fusion_reactors: Vec<(BlockPos, Helium3FusionReactor)>,
    pub next_machine_id: u64,
    pub next_quarry_id: u32,
}

/// Loads an existing [`WorldSnapshot`] from the active server level's saved attachment, if present.
pub fn load_world_snapshot(host: &mut dyn ServerHost) -> Option<WorldSnapshot> {
    let raw = IR_WORLD_STATE
        .get_existing(host, Holder::Level)
        .ok()
        .flatten()?;
    if raw.is_empty() {
        return None;
    }
    serde_json::from_str::<WorldSnapshot>(&raw).ok()
}

/// Saves [`WorldSnapshot`] into the active server level's persistent attachment.
pub fn save_world_snapshot(host: &mut dyn ServerHost, snapshot: &WorldSnapshot) {
    if let Ok(json) = serde_json::to_string(snapshot) {
        let _ = IR_WORLD_STATE.set(host, Holder::Level, json);
    }
}

/// Helper to convert a `HashMap<K, V>` into a `Vec<(K, V)>` for clean JSON serialization
/// (JSON objects only allow string keys, whereas `Vec<(K, V)>` preserves `BlockPos` keys cleanly!).
pub fn map_to_vec<K: Clone, V: Clone>(map: &HashMap<K, V>) -> Vec<(K, V)> {
    map.iter().map(|(k, v)| (k.clone(), v.clone())).collect()
}

pub fn vec_to_map<K: Eq + std::hash::Hash, V>(entries: Vec<(K, V)>) -> HashMap<K, V> {
    entries.into_iter().collect()
}
