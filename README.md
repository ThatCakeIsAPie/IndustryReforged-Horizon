# Industry Reforged (Horizon)

An industrial automation, real-world electrical engineering, and Earth-to-Space mod for **Horizon** (Minecraft 26.3 Rust/wgpu engine, `mod_api` v0.2 — dual WASM / Native, zero mixins), designed primarily for the **Create-Horizon + Cubic Earth + MineColonies** ecosystem with clean standalone fallbacks.

See [`DESIGN.md`](DESIGN.md) for the complete Master Vision & Technical Specification.

## Workspace Layout (V1 + V2 + V3)

All simulation math lives in 10 pure-Rust, zero-engine-dependency crates under `crates/` so tests run headlessly in milliseconds:

- **`crates/ir-core`** — Shared IDs (V1–V3 items/fluids), `IrConfig` (`maintenance_enabled = false` default), `Inventory`/`FluidTank`, zero-overhead `WearState`, `MaintenanceQueue`, and grid/breaker/shock events.
- **`crates/ir-grid`** — Graph-collapsed `O(nodes + edges)` AC/DC/`60 Hz` electrical solver, LV (`240 V`) / MV (`2.4 kV`) / HV (`33 kV`) / EHV (`230 kV`) / Superconductor conductors, exact `I²R` loss, AC-only Transformers (with DC core saturation), Rectifiers, Inverters, Battery Banks, Synchroscope, inverse-time Breaker Panels, Disconnect Switches, Motor Controllers (VFDs), Lightning Arresters, persistent wire fires, and shock hazards.
- **`crates/ir-logistics`** — Powered Conveyors + Conveyor Motor, physical top end-dumping & spilling, 16-channel PLC Signal Bus + Level Sensors, Smart Filter Robot Arms, and sealed high-speed Vacuum / Pneumatic Item Pipes.
- **`crates/ir-machines`** — Standalone Coal Steam Boiler, Electric Crusher (`2×`), Ore Washer (`3×` + Clay → Alumina), Electric Furnace, Coke Oven, Blast Furnace, Electric Arc Furnace (bulk Steel + `100%` scrap recycling), Hall–Héroult DC Electrolysis Cell (zero-new-ore Aluminum), `4×` Chemical Leacher, Automated Assembler + Modules, Gas Turbine, Nuclear Fission Reactor (with SCRAM safety), and `1×1` / `3×3×3` / `5×5×5` Prefab Multiblocks.
- **`crates/ir-mining`** — Mechanical Gantry Drill Quarry (`3×3` chunk default prefab + 4-Landmark custom bounds up to `64×64`, steel gantry frame builder, spinning drill head traversal, bedrock/lava/unloaded safety stops) and compact `3×3×3` Deep Bore / Strip Drills feeding shared Conveyor Buses.
- **`crates/ir-oil`** — Deterministic subsurface oil reservoir map with Cubic Earth real-world mega-basins (`10×–20×`), Coal Liquefaction, Pumpjacks, Pressurized Oil Pipelines, 3-Stream Distillation Refinery, and 3-Tier Prospecting (Core Sampler, Radar Survey Tower, Orbital Survey Satellite).
- **`crates/ir-rail`** — HV Traction Substations, Overhead Catenary Masts, downhill regenerative braking, prebuilt out-of-the-box IR Freight Trains, and `Create-Horizon` track unification.
- **`crates/ir-world`** — Chunk-region Industrial Heat Map, configurable Pillager Raids, clearable Pillager Industrial Outposts, restorable Abandoned Mines/Quarries/Refineries, Electrified Fences, Automated Turrets, Stationary & Personal Roboports + Ghost Blueprints, MineColonies Electrician/Mechanic Bridge, and Rechargeable Electric Tools + Charging Pads.
- **`crates/ir-space`** — Multiblock Rocket Silo, Orbital Asteroid Space Dimension (`Iridium`, `Titanium`, `Helium-3`), Manned Flight + Docking Clamps, Automated Harvester Rockets + Earth Landing Pads, `500 MW` Helium-3 Fusion Reactor, and HV/EHV-immune Iridium Power Armor.
- **`crates/ir-ponder`** — 10 data-driven JSON Ponder storyboards covering V1, V2, and V3 systems (compatible with Create-Horizon's `Hold W` Ponder viewer or Industry Reforged's built-in viewer).
- **`mod/`** — Standalone Horizon `mod_api` v0.2 adapter (`horizon-mod.toml`, optional `create` feature, `#[mod_api::horizon_mod]`, `#[mod_api::horizon_part]`, live block placement/breaking, real `LevelRef` quarry excavation & `TicketController` chunkloading, Engineer's Goggles `DrawContext` HUD, procedural `16×16` art for 54 blocks & 49 items, Horizon declarations, and crafting recipes).

## Quick Verification

```bash
# Run the full headless test suite across all 10 simulation crates
cargo test --workspace

# Type-check the Horizon mod_api v0.2 adapter (standalone & with optional Create compat)
cargo check --manifest-path mod/Cargo.toml
cargo check --manifest-path mod/Cargo.toml --features create

# Build the playable WebAssembly .hmod (NOTE: `--wasm` is required so the Rust runtime is packed!)
cd mod && cargo horizon-mod build --wasm

# Regenerate procedural 16x16 art textures, custom 3D models, declarations, recipes, and Ponder JSONs
python3 tools/gen_v1_assets.py
cargo run --package ir-ponder --example export_storyboards
```
