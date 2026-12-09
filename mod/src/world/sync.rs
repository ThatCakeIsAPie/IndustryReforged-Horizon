//! Live bidirectional synchronization between Horizon block entities (`ITEMS`, `FLUIDS`, `ENERGY`)
//! and Industry Reforged's pure-Rust simulation structs, plus real in-world shock damage and wire fires.

use ir_core::{BlockPos, FluidId, FluidStack, FluidTank, Inventory, ItemId, ItemStack, MOD_ID};
use ir_grid::{InsulationKind, ShockProtection, evaluate_shock_hazard};
use ir_logistics::{ConveyorEndMode, PoweredConveyorRun};
use mod_api::{
    BlockUpdateFlags, ENERGY, FLUIDS, FluidKey, FluidResource, HostTransaction, ITEMS, ItemKey,
    ItemResource, LevelRef, Registrar, ServerHost, Transaction,
};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// Cached registry mapping namespaced item/fluid strings (`"minecraft:raw_iron"`,
/// `"industry_reforged:steel_ingot"`) to Horizon process-local `ItemKey` / `FluidKey` handles.
#[derive(Debug, Default)]
pub struct KeyCache {
    pub items: HashMap<String, ItemKey>,
    pub fluids: HashMap<String, FluidKey>,
}

static KEY_CACHE: OnceLock<Mutex<KeyCache>> = OnceLock::new();

pub fn key_cache() -> &'static Mutex<KeyCache> {
    KEY_CACHE.get_or_init(|| Mutex::new(KeyCache::default()))
}

/// Vanilla items referenced in Industry Reforged recipes so we can resolve their `ItemKey`s cleanly.
const VANILLA_RECIPE_ITEMS: &[&str] = &[
    "minecraft:raw_iron",
    "minecraft:raw_copper",
    "minecraft:raw_gold",
    "minecraft:iron_ingot",
    "minecraft:copper_ingot",
    "minecraft:gold_ingot",
    "minecraft:coal",
    "minecraft:charcoal",
    "minecraft:clay",
    "minecraft:clay_ball",
    "minecraft:terracotta",
    "minecraft:red_sand",
    "minecraft:cobblestone",
    "minecraft:iron_pickaxe",
    "minecraft:iron_chestplate",
    "minecraft:bucket",
    "minecraft:water_bucket",
    "minecraft:redstone",
    "minecraft:diamond",
];

/// Populates [`KEY_CACHE`] during `Hooks::register` for every vanilla input and IR item/block/fluid.
pub fn populate_key_cache(
    registrar: &mut dyn Registrar,
    blocks: &[&str],
    items: &[&str],
    fluids: &[(&str, FluidKey)],
) {
    let Ok(mut cache) = key_cache().lock() else {
        return;
    };
    for &id in VANILLA_RECIPE_ITEMS {
        cache.items.insert(id.to_string(), registrar.item_key(id));
    }
    for &path in items {
        let full = format!("{MOD_ID}:{path}");
        cache.items.insert(full.clone(), registrar.item_key(&full));
    }
    for &path in blocks {
        let full = format!("{MOD_ID}:{path}");
        cache.items.insert(full.clone(), registrar.item_key(&full));
    }
    cache
        .fluids
        .insert("minecraft:water".to_string(), registrar.fluid_key("minecraft:water"));
    for &(path, key) in fluids {
        cache.fluids.insert(format!("{MOD_ID}:{path}"), key);
    }
}

fn lookup_item_resource(item_id: &ItemId) -> Option<ItemResource> {
    let key = key_cache().lock().ok()?.items.get(item_id.as_str()).copied()?;
    let stack = mod_api::ItemStack::of(key);
    Some(ItemResource::of(&stack))
}

fn lookup_fluid_resource(fluid_id: &FluidId) -> Option<FluidResource> {
    let key = key_cache()
        .lock()
        .ok()?
        .fluids
        .get(fluid_id.as_str())
        .copied()?;
    let stack = mod_api::FluidStack::new(key, 1);
    Some(FluidResource::of(&stack))
}

/// Pulls items from the input slots (`0..input_slot_count`) of a Horizon block's `ITEMS` capability
/// into an Industry Reforged [`Inventory`] so players can feed machines via GUI or hoppers/Create belts!
pub fn pull_input_items(
    host: &mut dyn ServerHost,
    tx: &Transaction,
    level: LevelRef,
    pos: BlockPos,
    dest: &mut Inventory,
    input_slot_count: usize,
) {
    let Some(cap) = level.capability(host, &ITEMS, [pos.x, pos.y, pos.z], None) else {
        return;
    };
    let size = cap.size(host).min(input_slot_count);
    for slot in 0..size {
        let Some(resource) = cap.resource(host, slot) else {
            continue;
        };
        let avail = cap.amount(host, slot);
        if avail == 0 {
            continue;
        }
        let item_id = ItemId::new(resource.item().id(host));
        if item_id.as_str() == "minecraft:water_bucket" {
            continue;
        }
        // Pull up to 8 items per tick if our simulation inventory has room.
        let batch = avail.min(8);
        if dest.can_insert(&ItemStack::new(item_id.clone(), batch)) {
            let taken = cap.extract(host, tx, slot, &resource, batch);
            if taken > 0 {
                let _ = dest.insert(ItemStack::new(item_id, taken));
            }
        }
    }
}

/// Drains `minecraft:water_bucket` items placed in a machine's input GUI slots into its water tank
/// (+1,000 mB per bucket) and places an empty `minecraft:bucket` in the machine's output slots.
pub fn pull_water_buckets(
    host: &mut dyn ServerHost,
    tx: &Transaction,
    level: LevelRef,
    pos: BlockPos,
    tank: &mut FluidTank,
    input_slot_count: usize,
    output_start_slot: usize,
) {
    if tank.capacity_mb().saturating_sub(tank.amount_mb()) < 1_000 {
        return;
    }
    let Some(cap) = level.capability(host, &ITEMS, [pos.x, pos.y, pos.z], None) else {
        return;
    };
    let Some(empty_bucket) = lookup_item_resource(&ItemId::new("minecraft:bucket")) else {
        return;
    };
    let size = cap.size(host);
    for slot in 0..size.min(input_slot_count) {
        if tank.capacity_mb().saturating_sub(tank.amount_mb()) < 1_000 {
            break;
        }
        let Some(resource) = cap.resource(host, slot) else {
            continue;
        };
        if resource.item().id(host) != "minecraft:water_bucket" || cap.amount(host, slot) == 0 {
            continue;
        }
        // Ensure an output slot can hold the returned empty bucket before consuming the water bucket.
        let mut bucket_placed = false;
        for out_slot in output_start_slot..size {
            if cap.insert(host, tx, out_slot, &empty_bucket, 1) == 1 {
                bucket_placed = true;
                break;
            }
        }
        if bucket_placed {
            let taken = cap.extract(host, tx, slot, &resource, 1);
            if taken == 1 {
                tank.insert(&FluidStack::new(ir_core::fluids::water(), 1_000));
            }
        }
    }
}

/// Pushes produced outputs from an Industry Reforged [`Inventory`] into the output slots
/// (`output_start_slot..size`) of a Horizon block's `ITEMS` capability so players & hoppers can take them!
pub fn push_output_items(
    host: &mut dyn ServerHost,
    tx: &Transaction,
    level: LevelRef,
    pos: BlockPos,
    source: &mut Inventory,
    output_start_slot: usize,
) {
    if source.is_empty() {
        return;
    }
    let Some(cap) = level.capability(host, &ITEMS, [pos.x, pos.y, pos.z], None) else {
        return;
    };
    let size = cap.size(host);
    if output_start_slot >= size {
        return;
    }

    let snapshot: Vec<ItemStack> = source.slots().iter().flatten().cloned().collect();
    for stack in snapshot {
        let Some(resource) = lookup_item_resource(&stack.item) else {
            continue;
        };
        let mut remaining = stack.count;
        for slot in output_start_slot..size {
            if remaining == 0 {
                break;
            }
            let moved = cap.insert(host, tx, slot, &resource, remaining);
            if moved > 0 {
                source.extract_item(&stack.item, moved);
                remaining -= moved;
            }
        }
    }
}

/// Pulls fluids from a Horizon block's `FLUIDS` capability tank into an Industry Reforged [`FluidTank`].
pub fn pull_input_fluid(
    host: &mut dyn ServerHost,
    tx: &Transaction,
    level: LevelRef,
    pos: BlockPos,
    dest: &mut FluidTank,
    tank_index: usize,
) {
    let room = dest.capacity_mb().saturating_sub(dest.amount_mb());
    if room == 0 {
        return;
    }
    let Some(cap) = level.capability(host, &FLUIDS, [pos.x, pos.y, pos.z], None) else {
        return;
    };
    if tank_index >= cap.size(host) {
        return;
    }
    let Some(resource) = cap.resource(host, tank_index) else {
        return;
    };
    let avail = cap.amount(host, tank_index);
    if avail == 0 {
        return;
    }
    let Some(fluid_key) = resource.fluid().key() else {
        return;
    };
    let fluid_id = FluidId::new(fluid_key.id(host));
    let want = avail.min(room).min(500);
    if want == 0 {
        return;
    }
    // Check compatibility before extracting.
    if dest.fluid().is_some_and(|f| f != &fluid_id) {
        return;
    }
    let taken = cap.extract(host, tx, tank_index, &resource, want);
    if taken > 0 {
        dest.insert(&FluidStack::new(fluid_id, taken));
    }
}

/// Pushes produced fluids from an Industry Reforged [`FluidTank`] into a Horizon block's `FLUIDS` tank.
pub fn push_output_fluid(
    host: &mut dyn ServerHost,
    tx: &Transaction,
    level: LevelRef,
    pos: BlockPos,
    source: &mut FluidTank,
    tank_index: usize,
) {
    let Some(contents) = source.contents().cloned() else {
        return;
    };
    if contents.amount_mb == 0 {
        return;
    }
    let Some(resource) = lookup_fluid_resource(&contents.fluid) else {
        return;
    };
    let Some(cap) = level.capability(host, &FLUIDS, [pos.x, pos.y, pos.z], None) else {
        return;
    };
    if tank_index >= cap.size(host) {
        return;
    }
    let send = contents.amount_mb.min(500);
    let moved = cap.insert(host, tx, tank_index, &resource, send);
    if moved > 0 {
        source.extract(Some(&contents.fluid), moved);
    }
}

/// Syncs live electrical power delivery into a Horizon block's `ENERGY` buffer for cross-mod interop.
pub fn sync_block_energy(
    host: &mut dyn ServerHost,
    tx: &Transaction,
    level: LevelRef,
    pos: BlockPos,
    watts: f32,
) {
    if watts <= 0.0 {
        return;
    }
    if let Some(cap) = level.capability(host, &ENERGY, [pos.x, pos.y, pos.z], None) {
        let energy_tick = (watts / 20.0).round().max(1.0) as u32;
        let _ = cap.insert(host, tx, energy_tick);
    }
}

/// Bridges a live [`PoweredConveyorRun`] with adjacent Horizon `ITEMS` capabilities:
/// - Pulls items from its own container or the block behind its input end.
/// - Delivers items at its output end into the block ahead OR directly below (physical end-dumping!).
pub fn sync_conveyor_with_world(
    host: &mut dyn ServerHost,
    tx: &Transaction,
    level: LevelRef,
    belt: &mut PoweredConveyorRun,
) {
    // 1. Pull from block behind input end (or belt's own container slots) if entry has clearance.
    let back_pos = belt.origin.step(belt.direction.opposite());
    for probe_pos in [back_pos, belt.origin] {
        if let Some(cap) = level.capability(host, &ITEMS, [probe_pos.x, probe_pos.y, probe_pos.z], None) {
            let size = cap.size(host);
            let mut pulled = false;
            for slot in 0..size {
                let Some(res) = cap.resource(host, slot) else {
                    continue;
                };
                let avail = cap.amount(host, slot);
                if avail == 0 {
                    continue;
                }
                let item_id = ItemId::new(res.item().id(host));
                let batch = avail.min(4);
                if belt.insert_at_input(ItemStack::new(item_id, batch)) {
                    let _ = cap.extract(host, tx, slot, &res, batch);
                    pulled = true;
                    break;
                }
            }
            if pulled {
                break;
            }
        }
    }

    // 2. Tick the conveyor into a small staging sink and push into the target block!
    let mut staging = Inventory::new(4, 64);
    let _res = belt.tick(Some(&mut staging));
    if staging.is_empty() {
        return;
    }

    let front_pos = belt.output_pos();
    let below_pos = front_pos.step(ir_core::Direction::Down);
    let targets = match belt.end_mode {
        ConveyorEndMode::OpenEndDump => [below_pos, front_pos],
        ConveyorEndMode::SidePort | ConveyorEndMode::BeltHandoff => [front_pos, below_pos],
    };

    for target_pos in targets {
        if staging.is_empty() {
            break;
        }
        push_output_items(host, tx, level, target_pos, &mut staging, 0);
    }

    // Any items that didn't fit into adjacent inventories stay safely queued at the belt end.
    for stack in staging.slots().iter().flatten().cloned() {
        let _ = belt.insert_at_offset(belt.length_blocks as f32 - 0.1, stack);
    }
}

/// Applies real Horizon entity shock damage, knockback, and ignition near bare energized wires &
/// electrified fences, and spawns/extinguishes real `minecraft:fire` blocks above burning wires!
pub fn apply_live_hazards(
    host: &mut dyn ServerHost,
    level: LevelRef,
    energized_hazard_blocks: &[(BlockPos, f32, InsulationKind)],
    burning_positions: &[BlockPos],
    extinguished_positions: &[BlockPos],
) {
    // 1. Live electrical shock on entities touching bare energized wires or electrified fences.
    for &(pos, voltage_v, insulation) in energized_hazard_blocks {
        let Some(hazard) = evaluate_shock_hazard(voltage_v, insulation, ShockProtection::None)
        else {
            continue;
        };
        let r = 0.6 + hazard.arc_jump_radius_blocks as f64;
        let min = [pos.x as f64 - r, pos.y as f64 - 0.2, pos.z as f64 - r];
        let max = [
            pos.x as f64 + 1.0 + r,
            pos.y as f64 + 1.2 + r,
            pos.z as f64 + 1.0 + r,
        ];
        if let Some(entities) = level.entities_in(host, min, max) {
            for entity in entities {
                let hp = hazard.hearts_damage * 2.0;
                let _ = entity.hurt(host, "minecraft:lightning_bolt", hp, None, None);
                if hazard.knockback > 0.0 {
                    let _ = entity.push(host, [0.0, (0.25 * hazard.knockback as f64).min(1.0), 0.0]);
                }
                if hazard.sets_fire {
                    let _ = entity.set_remaining_fire_ticks(host, 100);
                }
            }
        }
    }

    // 2. Spawn real `minecraft:fire` above burning overloaded wires!
    if !burning_positions.is_empty()
        && let Some(fire_state) = host.block_state_id("minecraft:fire")
    {
        for &pos in burning_positions {
            let above = [pos.x, pos.y + 1, pos.z];
            if level
                .block(host, above)
                .is_some_and(|b| b.id(host) == "minecraft:air")
            {
                let _ = level.set_block(host, above, fire_state, BlockUpdateFlags::CLIENTS);
            }
        }
    }

    // 3. Extinguish electrical fires once upstream power is cut!
    if !extinguished_positions.is_empty()
        && let Some(air_state) = host.block_state_id("minecraft:air")
    {
        for &pos in extinguished_positions {
            let above = [pos.x, pos.y + 1, pos.z];
            if level
                .block(host, above)
                .is_some_and(|b| b.id(host) == "minecraft:fire")
            {
                let _ = level.set_block(host, above, air_state, BlockUpdateFlags::CLIENTS);
            }
        }
    }
}

/// Runs a capability sync closure inside a single Horizon transaction.
pub fn run_sync_transaction<F>(host: &mut dyn ServerHost, f: F)
where
    F: FnOnce(&mut dyn ServerHost, &Transaction),
{
    let _ = host.transaction(|host, tx| {
        f(host, tx);
        Ok::<(), ()>(())
    });
}
