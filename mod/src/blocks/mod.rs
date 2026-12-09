//! `BlockPart` and `ItemPart` registrations for Industry Reforged blocks & tools.

use crate::world::runtime;
use ir_core::BlockPos;
use ir_oil::ProspectingTier;
use mod_api::{
    BlockEntityEvent, BlockEntityPart, BlockPart, Compound, HostSide, InteractionResult, ItemPart,
    LevelSide, Text, UseItemEvent,
};

/// Shared `BlockPart` attached to all Industry Reforged industrial blocks.
pub struct IndustrialBlockPart {
    pub block_path: &'static str,
}

#[mod_api::horizon_part]
impl BlockPart for IndustrialBlockPart {}

/// Shared `BlockEntityPart` backing all Industry Reforged machines, generators, tanks, and
/// containers so Horizon allocates real `BlockEntity::Mod` instances for `ITEMS`/`FLUIDS`/`ENERGY`
/// and interactive `MOD_MENUS` GUIs.
pub struct IndustrialBlockEntityPart;

#[mod_api::horizon_part]
impl BlockPart for IndustrialBlockEntityPart {}

#[mod_api::horizon_part]
impl BlockEntityPart for IndustrialBlockEntityPart {
    fn block_entity(
        &self,
        _level: LevelSide<'_>,
        _event: &mut BlockEntityEvent<'_>,
    ) -> Option<Compound> {
        Some(Compound::new())
    }
}

/// `ItemPart` for the **Multimeter / Voltmeter** (inspects live V, A, W, Hz, AC/DC, wire temp).
pub struct MultimeterItem;

#[mod_api::horizon_part]
impl ItemPart for MultimeterItem {
    fn use_item(
        &self,
        host: HostSide<'_>,
        _event: &mut UseItemEvent<'_>,
    ) -> Option<InteractionResult> {
        if let HostSide::Server(server) = host
            && let Ok(rt) = runtime().lock()
        {
            let islands = rt.grid.islands.len();
            let pending_maint = rt.maintenance_queue.len();
            let _ = server.messages().broadcast(Text::literal(format!(
                "[Multimeter] Active grid islands: {islands} | Quarries: {} | Pending maintenance: {pending_maint}",
                rt.quarries.len() + rt.strip_drills.len()
            )));
            return Some(InteractionResult::Success);
        }
        None
    }
}

/// `ItemPart` for the **Engineer's Wrench** (rotates, resets breakers, and services worn machines).
pub struct EngineersWrenchItem;

#[mod_api::horizon_part]
impl ItemPart for EngineersWrenchItem {
    fn use_item(
        &self,
        host: HostSide<'_>,
        _event: &mut UseItemEvent<'_>,
    ) -> Option<InteractionResult> {
        if let HostSide::Server(server) = host
            && let Ok(mut rt) = runtime().lock()
        {
            let mut serviced = 0usize;
            let mut queue = std::mem::take(&mut rt.maintenance_queue);
            for machine in rt.machines.values_mut() {
                if machine.wear.wear > 0 {
                    machine.service(&mut queue);
                    serviced += 1;
                }
            }
            rt.maintenance_queue = queue;
            if serviced > 0 {
                let _ = server.messages().broadcast(Text::literal(format!(
                    "[Engineer's Wrench] Serviced {serviced} industrial machine(s)."
                )));
                return Some(InteractionResult::Success);
            }
            let summary = rt.inspect_position(BlockPos::ZERO);
            let _ = server
                .messages()
                .broadcast(Text::literal(format!("[Engineer's Wrench] {summary}")));
        }
        None
    }
}

/// `ItemPart` for the Age 3 **Handheld Core Sampler** (probes local subsurface oil reservoirs).
pub struct CoreSamplerItem;

#[mod_api::horizon_part]
impl ItemPart for CoreSamplerItem {
    fn use_item(
        &self,
        host: HostSide<'_>,
        _event: &mut UseItemEvent<'_>,
    ) -> Option<InteractionResult> {
        if let HostSide::Server(server) = host
            && let Ok(rt) = runtime().lock()
        {
            let report = rt.sample_oil_at(BlockPos::ZERO, ProspectingTier::HandheldCoreSampler);
            let _ = server
                .messages()
                .broadcast(Text::literal(format!("[Core Sampler] {report}")));
            return Some(InteractionResult::Success);
        }
        None
    }
}
