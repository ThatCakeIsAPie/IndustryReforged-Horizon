# Industry Reforged (Horizon)

An industrial automation and real-world electrical engineering mod for **Horizon** (Minecraft 26.3 Rust/wgpu engine, `mod_api` v0.2 — dual WASM / Native, zero mixins), designed primarily for the **Create-Horizon + Cubic Earth + MineColonies** ecosystem with clean standalone fallbacks.

See [`DESIGN.md`](DESIGN.md) for the complete Master Vision & V1 Technical Specification.

## Workspace Layout

All simulation math lives in pure-Rust, zero-engine-dependency crates under `crates/` so tests run headlessly in milliseconds:

- **`crates/ir-core`** — Shared IDs, `IrConfig` (`maintenance_enabled = false` V1 default), `Inventory`/`FluidTank`, `WearState`, `MaintenanceQueue`, and `BreakerTrippedEvent`/`WireFireEvent`/`ShockHazard`.
- **`crates/ir-grid`** — Graph-collapsed `O(nodes + edges)` AC/DC/`60 Hz` electrical solver, LV (`240 V`) / MV (`2.4 kV`) / HV (`33 kV`) / EHV (`230 kV`) / Superconductor physics, exact `I²R` line loss, AC-only Transformers (with DC core saturation), Rectifiers, Inverters, Battery Banks, Synchroscope, inverse-time Breaker Panels, Disconnect Switches, Motor Controllers (VFDs), Lightning Arresters, persistent wire fires, and shock hazards.
- **`crates/ir-logistics`** — Powered Conveyors + Conveyor Motor, physical top end-dumping & backpressure spilling, 16-channel PLC Signal Bus + Level Sensors, and Smart Filter Robot Arms.
- **`crates/ir-machines`** — Standalone Coal Steam Boiler, Electric Crusher (`2×`), Ore Washer (`3×` + Clay → Alumina), Electric Furnace, Coke Oven, Blast Furnace, Electric Arc Furnace (bulk Steel + `100%` scrap recycling), Hall–Héroult DC Electrolysis Cell (zero-new-ore Aluminum), and one-click `3×3×3` / `5×5×5` Prefab Multiblock abstractions.
- **`crates/ir-mining`** — Mechanical Gantry Drill Quarry (`3×3` chunk default prefab + 4-Landmark custom bounds up to `64×64`, steel gantry frame builder, spinning drill head traversal, bedrock/lava/unloaded safety stops) and compact `3×3×3` Deep Bore / Strip Drills feeding shared Conveyor Buses.
- **`crates/ir-ponder`** — Data-driven JSON Ponder storyboards for all 6 core V1 tutorials (compatible with Create-Horizon's `Hold W` Ponder viewer or Industry Reforged's built-in viewer).
- **`mod/`** — Standalone Horizon `mod_api` v0.2 adapter (`horizon-mod.toml`, optional `create` feature, `#[mod_api::horizon_mod]`, `#[mod_api::horizon_part]`, procedural `16×16` programmer art textures, block/item declarations, and V1 recipes).

## Quick Verification

```bash
# Run the full headless Section 9 test suite across all simulation crates
cargo test --workspace

# Type-check the Horizon mod_api v0.2 adapter (standalone & with optional Create compat)
cargo check --manifest-path mod/Cargo.toml
cargo check --manifest-path mod/Cargo.toml --features create

# Regenerate procedural 16x16 programmer art textures, models, declarations & recipes
python3 tools/gen_v1_assets.py
```
