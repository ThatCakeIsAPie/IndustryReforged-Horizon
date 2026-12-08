# Industry Reforged — Design Document & V1 Technical Spec

> **Platform:** Horizon (Minecraft 26.3 Rust/wgpu engine, `mod_api` v0.2 — dual WASM / Native build)  
> **Intended Companion Suite:** Designed primarily for [`Create-Horizon`](https://github.com/leanwrldd/Create-Horizon) (Age 1), **Cubic Earth** (1:1 real-world geography & bathymetry), and future **MineColonies** (NPC workforce & maintenance), with lightweight standalone fallbacks so the mod still runs cleanly on its own  
> **Mod ID:** `industry_reforged`  
> **Status:** Master Vision + V1 Build-Ready Specification

---

## 1. Vision & Design Pillars

**Industry Reforged** is an industrial automation and real-world electrical engineering mod inspired by **Factorio**, **IndustrialCraft 2**, and **BuildCraft**, built natively for Horizon's Rust `mod_api`.

It bridges the gap between two classic modded-Minecraft extremes:
- **More streamlined & scalable than late-game Create:** Keep Create for the charming mechanical/steam early game, then graduate into clean electrical grids, powered conveyors, quarries, refineries, electrified rail, and rockets without needing 400-block kinetic contraptions for basic smelting.
- **More physical, readable, and grounded than Mekanism:** Instead of 20 identical grey boxes linked by lossless universal cables, every machine and power line behaves like real engineering you can *see*, *hear*, and *reason about*.

### Core Design Pillars

1. **Edutainment That Feels Like Play**
   Simple enough for any Minecraft player to jump in and have fun, realistic enough that real-world electrical and industrial concepts actually click: AC vs. DC, transformers, `60 Hz` grid synchronization, circuit breakers & disconnects, wire ampacity and `I²R` line loss, voltage drop & motor controllers, lightning arresters, Hall–Héroult aluminum smelting, and PLC-style sensor control.
2. **Visual Learning via Ponder & Goggles**
   No mandatory 40-page text manuals. Every major block and failure mode ships with an animated **Ponder** scene (integrating with Create-Horizon's `Hold W` Ponder viewer when installed, with a lightweight built-in fallback) showing *"How to wire this safely"* alongside *"What happens if you skip the breaker / transformer / rectifier."* Wearing **Engineer's Goggles** (Create's or Industry Reforged's) overlays live Volts, Amps, Watts, Hz, AC/DC mode, wire temperature, and belt speed directly in-world.
3. **Zero-New-Ore World Compatibility**
   Drops cleanly onto an existing **Cubic Earth** or vanilla save with **zero new worldgen blocks**. Steel comes from Iron + Carbon; Aluminum comes from Clay / Terracotta / Red Sand via washing + DC electrolysis; Subsurface Oil uses a deterministic coordinate reservoir field (with real-world Earth mega-basins + Coal Liquefaction backup); Iridium, Titanium, and Helium-3 live in the Space Age asteroid dimension.
4. **Honest Failure Modes (No Unfair Craters)**
   Mistakes are dramatic, educational, and recoverable—not base-wiping grief. Overloaded wires glow orange, spark, and **catch fire until powered down** rather than instantly vaporizing your storage room. Tripped breakers save your factory with a satisfying *CLACK*. Feeding AC into a DC machine makes it hum, stutter, and run hot instead of silently doing nothing.
5. **WASM-First, Headless-Testable Rust Architecture**
   Pure-Rust simulation crates (`ir-grid`, `ir-logistics`, `ir-machines`, `ir-mining`, `ir-oil`) have **zero game-engine dependencies** so a CPU-only cloud agent can build, fuzz, and unit-test every circuit, failure mode, belt handoff, and quarry tick via `cargo test`, while the thin `mod_api` adapter compiles to `mod.wasm` (instant load, zero 20-minute game rebuild) or native from the exact same source.

---

## 2. The Four-Age Progression Arc

```mermaid
flowchart LR
    A1["Age 1: Mechanical & Steam<br/>Create-Horizon + Early MineColonies<br/>Waterwheels, Boilers, Manual Labor"] --> A2["Age 2: Industrial & Electrical<br/>Alternators, AC/DC Grids, Breakers,<br/>2x/3x Ore, Steel, Aluminum, Quarries"]
    A2 --> A3["Age 3: Earth-Scale Logistics<br/>HV Pylons, Oil & 4x Leaching,<br/>Electrified Rail, Early Drones, Rocket Silo"]
    A3 --> A4["Age 4: Space Age<br/>Orbital Asteroids, Docking Clamps,<br/>Iridium, Superconductors, Fusion, Power Armor"]
```

| Age | Core Theme | Key Milestone / Gate | Companion Synergy |
| :--- | :--- | :--- | :--- |
| **Age 1** | Mechanical & Steam | Build a Create Steam Engine (or standalone Coal Boiler) and bolt on your first **Alternator** | `Create-Horizon` kinetics & early `MineColonies` workers |
| **Age 2** | Industrial & Electrical | Build a synchronized `60 Hz` factory grid with Breaker Panels, Motor Controllers, `2×`/`3×` Ore Processing, **Steel**, **Aluminum** (Hall–Héroult), Powered Conveyors, and a **Gantry Drill Quarry** | `ITEMS` & `ENERGY` bridges with Create belts, funnels, depots |
| **Age 3** | Earth-Scale Logistics | Span kilometers of Earth terrain with **HV ACSR Transmission Pylons**, tap **Subsurface Oil Fields**, run **Electrified Catenary Rail**, deploy early **Stationary Roboports**, and fuel a **Multiblock Rocket Silo** | Cubic Earth continents/oil basins, Create Trains, MineColonies maintenance |
| **Age 4** | Space Age | Ride your first rocket into the **Orbital Asteroid Dimension**, dock onto asteroids to mine **Iridium / Titanium / Helium-3**, automate **Harvester Rockets**, and unlock **Fast Drones + Personal Roboport**, **Superconductors**, **Fusion**, and **Iridium Power Armor** | Horizon `runtime-levels` custom Space dimension |

---

## 3. Electrical Grid Simulation Specification

The electrical grid is the signature system of `Industry Reforged`. It must feel authentic to an electrician while remaining intuitive in survival and running in **microseconds per tick**.

### 3.1 Graph-Collapsed Solver Architecture (`ir-grid`)

**Hard rule:** *Never* tick individual wire blocks.

When a wire, junction, breaker, transformer, or machine is placed or broken, the network topology rebuilds a compressed graph:
- **Nodes:** Generators, Transformers (2-port), Rectifiers/Inverters (2-port), Breakers/Disconnects (switchable edge/node), Motor Controllers, Junctions (degree >= 3), and Machine Terminals.
- **Edges:** Each contiguous run of identical wire blocks collapses into a single edge storing `(length_blocks: u32, conductor: ConductorKind, insulation: InsulationKind, current_amps: f32, temp_c: f32, on_fire: bool)`.
- **Tick cost:** `O(nodes + edges)` per electrical island—a 5,000-block HV transmission line across a mountain range is **1 edge**.

### 3.2 AC vs. DC Power Physics

Every electrical island carries a `CurrentMode`: **`AC(freq_hz)`** or **`DC`**.

| Source / Device | Native Mode | What Happens If You Wire the Wrong Mode? |
| :--- | :--- | :--- |
| **Alternator** (Create Steam / Turbine) | **AC** (`60.0 Hz` nominal) | N/A (source) |
| **Solar Panel / Battery Bank / Capacitor** | **DC** | N/A (source / storage) |
| **Transformer** (Step-Up / Step-Down) | **AC only** | Feeding **DC** produces **0 V output**, loud 60-cycle/core-saturation hum, and rapid core overheating (teaches why Tesla/Westinghouse AC won the War of the Currents!). |
| **Resistive Loads** (Electric Furnace, Arc Furnace, Lamps) | **AC or DC** | Works on either! Early players can run a furnace straight off an Alternator before learning rectification. |
| **Inductive / Motor Loads** (Conveyor Motor, Crusher, Quarry, Pump) | **AC** (preferred) | Runs smoothly on stable `60 Hz` AC. Voltage sag or frequency droop visibly slows speed; adding a **Motor Controller (VFD)** regulates voltage/frequency swings. |
| **Electrochemical / Electronic Loads** (Aluminum Electrolysis Cell, Battery Charger, Assembler, Roboport) | **DC required** | Feeding raw **AC** causes heavy stuttering (20%–35% effective speed), buzzing audio, waste heat, and arcing particles. Installing a **Rectifier (`AC → DC`)** fixes it cleanly. |
| **Grid Tie / Long-Distance Transmission** | **AC required** | DC from Solar/Batteries must pass through an **Inverter (`DC → AC`, auto-syncing to `60.0 Hz`)** before entering a Step-Up Transformer. |

### 3.3 Voltage Tiers, Conductors, & Line Loss

Power delivered is `P = V × I` and resistive heat loss along an edge is `P_loss = I² × R_total` where `R_total = length_blocks × ohm_per_block`. Stepping voltage up `10×` cuts current by `10×` and **cuts line loss by `100×`**.

| Tier | Nominal Voltage | Typical Conductor | Max Safe Ampacity | Resistivity (`Ω/block`) | Use Case | Shock Hazard (Uninsulated / Damaged) |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **LV** | `240 V` | Copper Wire (Vanilla Copper) | `60 A` (`14.4 kW`) | `0.020 Ω` | House wiring, lighting, small factory machines | Minor zap (`1 heart`), brief stun |
| **MV** | `2,400 V` (`2.4 kV`) | Insulated Copper / Gold-Alloy + Rubber | `120 A` (`288 kW`) | `0.008 Ω` | Factory campus feeders, quarries, arc furnaces, electrolysis | **5 hearts + strong knockback + sets player on fire** |
| **HV** | `33,000 V` (`33 kV`) | **ACSR** (Steel-Core Aluminum, bare on ceramic insulators) | `250 A` (`8.25 MW`) | `0.0015 Ω` | Regional power lines across biomes & valleys | **Instant arc-flash vaporization** unless wearing Rubber Suit / Power Armor |
| **EHV** | `230,000 V` (`230 kV`) | Bundled **ACSR** on tall steel Lattice Pylons | `600 A` (`138 MW`) | `0.0004 Ω` | Continental Earth backbone (Sahara Solar → Europe, hydro dams) | Instant vaporization + `2.5`-block arc jump radius |
| **SC** | Any (`Superconductor`) | Cryo-Cooled **Iridium-Titanium** (Age 4) | `5,000 A` | `0.0000 Ω` | Endgame fusion buses, orbital mass drivers | Cryo-insulated; safe unless damaged |

> [!TIP]
> **Home & Factory Wiring Experience:** Players can drop a **Pole-Mounted Distribution Transformer** (`MV 2.4 kV → LV 240 V`) outside their house or workshop, feed it into a wall-mounted **Breaker Panel** (4–8 independent circuits with visible switches and live amp gauges), and wire separate LV circuits for lighting, kitchen/furnaces, and workshop tools.

### 3.4 Protections, Stability, & Real Failure Modes

1. **Circuit Breakers & Disconnect Switches**
   - Placed on the wall or inline on a feeder. Each breaker has a configurable trip rating (e.g., `20 A`, `40 A`, `60 A`, `120 A`).
   - **Protected overload:** If current exceeds rating for `> 10 ticks` (0.5 s inverse-time curve so brief motor startup surges don't nuisance-trip), the breaker **trips open** with an audible *CLACK*, flipping its lever red and cutting power downstream safely.
   - **Unprotected overload (skipped breaker or oversized fuse):** Wire temperature rises proportional to `(I / I_max)²`. At `120 °C` it smokes; at `220 °C` it glows orange and sparks; at `300 °C` the **wire catches on fire and stays burning** (spreading fire to adjacent flammables!) until the upstream power source is switched off or disconnected.
   - **Disconnect Switch (Lockout / Tagout):** Manual blade switch that physically opens a line so players can safely service MV/HV lines without getting shocked.
2. **Grid Frequency (`60.0 Hz`) & Multi-Generator Synchronization**
   - Every AC island tracks `frequency_hz` (nominal `60.0 Hz`).
   - When total demand exceeds generation capacity, frequency sags (`60.0 → 50.0 Hz`). Below `57.0 Hz`, unprotected motors noticeably slow down and lamps dim/flicker; below `52.0 Hz`, generators trip offline on under-frequency protection (**cascading blackout** unless you build load-shedding relays!).
   - **Synchroscope / Grid Synchronizer:** Required when tying a second AC power station onto a live grid—matches phase & `60 Hz` frequency cleanly (slamming two out-of-phase grids together with a raw switch causes a massive inrush spike that trips breakers!).
3. **Motor Controllers (VFDs / Voltage Regulators)**
   - Wired inline between a power feed and a **Conveyor Motor** or heavy AC machine.
   - **Without a Motor Controller:** Belt speed and machine RPM visibly fluctuate when grid voltage sags or surges (e.g., when an Electric Arc Furnace kicks on down the line), and high startup current can trip sensitive breakers.
   - **With a Motor Controller:** Smooths voltage/frequency fluctuations using internal capacitor buffering, offers soft-start ramp-up, and exposes a clean speed dial (`25%–150%`) + PLC enable/disable signal pin.
4. **Lightning Arresters & Surge Protection**
   - During thunderstorms, lightning preferentially strikes tall conductive **HV/MV Pylons** and exposed outdoor wires.
   - A strike injects a brief massive voltage/current transient down the connected grid edge.
   - **With Lightning Arresters** (grounded to earth/copper rod at substations and building entries): The surge shunts harmlessly to ground with a bright blue spark and thunder crack.
   - **Without Arresters:** The surge propagates into transformers, wires, and machines, blowing fuses, tripping breakers, or igniting unprotected indoor wiring!

---

## 4. Logistics, PLC Automation & Dual Mining

### 4.1 Tactile Powered Conveyors, Create Belt Upgrades & Item Pipes

Conveyors are the visual baseline of `Industry Reforged`—meant to feel like real physical factory lines, not magic teleporters:

- **Create Belts → High-Speed Powered Conveyors:** Players start with Create's mechanical belts in Age 1 and graduate to `Industry Reforged`'s **Powered Conveyors + Conveyor Motor** for higher throughput, longer continuous runs (up to `64` belt blocks per motor, power draw scaling with length + load + speed), and electrical/PLC speed control.
- **Seamless Belt-to-Belt & Create Interop:** Powered Conveyors feed cleanly into each other and directly to/from Create Belts, Funnels, Chutes, and Depots via Horizon's standard `ITEMS` capability (`ResourceHandler<ItemResource>`)—zero adapter blocks required.
- **Physical End-Dumping & Side-Port Feeding:** Placing the output end of a conveyor **directly above** a Furnace, Crusher, Basin, or Open Hopper lets items physically tip off the belt and drop into the machine's top intake. Belts also snap directly into machine side ports for tidy manifolds.
- **Belt Backpressure vs. Spilling:** If an open end-dump conveyor keeps running over a full furnace, items **spill/overflow** (or jam at a closed chute), naturally motivating **Level Sensors**.
- **Vacuum / Pneumatic Item Pipes *(Age 2/3 — "Fast & Dumb" Bulk Transport)*:** Inspired by real-world industrial pneumatic tubes (and Little Logistics / BuildCraft), enclosed vacuum pipes accelerate bulk items to **very high speed** over long distances and tight vertical/ceiling runs—paired alongside long-distance **Fluid/Oil Pipelines** (e.g., piping crude oil from a remote pumpjack field back to a central refinery).
  - **Clean Balance Rule vs. Conveyors:** Because the pipe is sealed, **Filter Robot Arms cannot pull from it** and **Level Sensors cannot inspect what's inside**—pipes are strictly *dumb point-to-point bulk expressways*, while **Conveyors** remain the smart, visible, inspectable factory floor where arms, sensors, and machines interact.

### 4.2 Level Sensors, Signal Wires & Filter Robot Arms

- **Level Sensor (Fill / Temperature / Power Probe):** Clips onto any machine, chest, tank, or breaker panel. Outputs a threshold signal (`empty`, `< 25%`, `> 80%`, `full`, `tripped`) over thin **Signal Wires** (multi-channel colored PLC wire or vanilla Redstone).
- **Classic Factory Loop:** Clip a **Level Sensor** to an Electric Furnace (`stop when >= 80% full`) → run Signal Wire to the **Motor Controller** driving the feed conveyor → belt automatically pauses when the furnace is stocked and resumes when smelted!
- **Smart Filter Robot Arms (Inserters):**
  - More expensive (requires Steel, Servos, and DC Electronic Circuits) and draws steady power, **but** offers precision automation: plucks specific filtered items off a mixed passing conveyor, feeds multi-ingredient Assemblers cleanly, and never overflows a target inventory.

### 4.3 Dual Mining System & Capex-vs-Speed Trade-Off (Included in V1)

Players choose between **fast, high-throughput parallel drilling** and **cheap, massive long-running excavation**—both with quick prefab placement *and* optional custom-sized builds:

1. **Compact `3×3×3` Deep Bore / Strip Drills *(High Speed, Higher Total Cost)***
   - Quick single-item-placed `3×3×3` industrial mining rig with a heavy spinning vertical drill head that punches straight down through stone and ore strata to bedrock.
   - Designed to be placed rapidly in dense rows or grids (`6–20+` drills side-by-side) outputting straight onto a **shared main Conveyor Bus** (or Vacuum Pipe collector).
   - **Trade-off:** Because you pack **many simultaneous drill heads** over the same patch of ground, a field of Deep Bore Drills extracts resources **far faster per minute**—at higher upfront material cost, bus wiring, and peak power draw.
2. **Massive Mechanical Gantry Drill Quarry *(Low Cost per Area, Steady Unattended Run)*** *(BuildCraft spirit, physical mechanics—no cheesy laser!)*
   - **Quick Default Prefab:** Drop a single **Quarry Controller** for an instant, performant **`3×3` chunk (`48×48` X/Z) × `1` chunk tall** overhead Steel Gantry Quarry—or use **4 Landmarks** to frame any custom rectangular footprint (up to `64×64` in V1, configurable). Uses Horizon `chunk-areas` for safe chunkloading and `fake-players` / `breaking-as-a-player` for proper tool drops & protection compatibility.
   - **Physical Construction & Operation:** Supply **MV AC** power (or heavy LV at slower speed). The rig erects its overhead **Steel Gantry Frame**, traverses an X/Z trolley with an extendable drill pipe tipped by a **spinning Create-style Mechanical Drill head**, routes harvested blocks up the gantry out the controller onto a **Conveyor Belt** (or internal buffer), and stops cleanly at bedrock/lava.
   - **Trade-off:** **Much cheaper to build** than carpeting `3×3` chunks with dozens of individual drills, and runs autonomously for a very long time—*but* with a single traversing drill head, its peak items/minute rate is lower than a dense field of parallel Deep Bore Drills.

---

## 5. Zero-New-Ore Metallurgy, Ore Processing (`2× → 3× → 4×`) & Oil

### 5.1 Tiered Ore & Aluminum Pipeline

```mermaid
flowchart TD
    ORE["Raw Iron / Copper / Gold"] --> T1["Tier 1: Electric Crusher<br/>2x Crushed Ore"]
    T1 --> SMELT1["Electric Furnace -> 2x Ingots"]
    T1 --> T2["Tier 2: Ore Washer<br/>Water + Power -> 3x Purified Dust"]
    T2 --> SMELT2["Electric Furnace -> 3x Ingots"]
    T2 --> T3["Tier 3: Chemical Leacher<br/>Sulfuric Acid -> 4x Crystal Clumps"]
    T3 --> SMELT3["Electric Furnace -> 4x Ingots"]

    CLAY["Clay / Terracotta / Red Sand"] --> C1["Electric Crusher<br/>Raw Clay Dust"]
    C1 --> W1["Ore Washer - Unlocks Aluminum!<br/>Alumina Powder"]
    W1 --> E1["Hall-Heroult Electrolysis Cell<br/>Carbon + Heavy Rectified DC"]
    E1 --> AL["Aluminum Ingots"]
    AL --> ACSR["Steel + Aluminum -> ACSR HV Cables"]
```

- **Steel Progression:**
  - *Early Age 2:* **Coke Oven** (Coal → Coal Coke) + **Blast Furnace** (Iron + Coal Coke → **Steel Ingots**).
  - *Mid Age 2:* **Electric Arc Furnace** (high-current **MV AC**, graphite electrodes) — fast bulk Steel production + melts down scrap iron/tools/armor at 100% recovery.
- **Aluminum Progression (Hall–Héroult, No New Ore!):**
  - Unlocks naturally when the player reaches **Tier 2 Ore Washing (`3×`)**: crush abundant **Clay, Terracotta, or Red Sand** → wash in the **Ore Washer** to separate silica and yield **Alumina Powder** → feed Alumina + Carbon Anodes + **heavy Rectified DC power** into an **Electrolysis Cell** → **Aluminum Ingots**!
  - Aluminum + Steel = **ACSR Overhead Transmission Cable**, unlocking long-distance HV power across Cubic Earth!
  - In Age 3, feeding Clay Dust through the **Chemical Leacher** (Bayer-style caustic wash) doubles Alumina yield.

### 5.2 Experimental Benchtop Machines → One-Click Prefab Industrial Multiblocks (Real Bulk Sinks)

Late-game Minecraft often stalls because players accumulate thousands of ingots with nothing meaningful to spend them on—while traditional modded multiblocks make scaling up tedious by forcing you to hand-place 125 blocks per machine. `Industry Reforged` gets the best of both worlds:

- **Experimental `1×1` Benchtop Tier (Tech-Tier Entry Point):** Compact miniature versions of major machines (Benchtop Electric Furnace, Small Arc Furnace, Benchtop Electrolyzer, Experimental Lab) serve as your **entry point into higher tech tiers**—letting you test recipes and make starter batches, *never* fast enough for industrial production. (Some advanced heavy processes, like full-scale Chemical Processing / Distillation / Rocket Silo, still require full industrial multiblocks.)
- **One-Click Prefab Industrial Multiblocks (`3×3×3` and `5×5×5`):**
  - Instead of hand-placing 27 or 125 casing blocks every time you want to stamp out a factory hall, you craft the heavy resource-hungry **Prefab Industrial Machine** (which still consumes the full real material cost—e.g., solid Steel Casing blocks at `9` ingots each, Reinforced Concrete, Refractory Brick, heavy Copper coils) and **place it down as a single block**!
  - Placing shows a clean ghost footprint and automatically deploys into an ultra-performant **`3×3×3` or `5×5×5` multiblock** (one shared block entity ticking the whole structure!) with standardized input/output/power ports—making it genuinely fun to build **entire rows of `5×5×5` Industrial Arc Furnaces and Potlines** cranking out tons of ingots per minute.
  - **Optional Custom-Scaled Builds:** Alongside the fast, performant prefab defaults, players who want custom-proportioned industrial halls can still construct custom-framed variants.
- **The Virtuous Loop:** Building rows of `5×5×5` machines, reinforced Steel/Concrete factory walls, pylons, rail networks, and rockets consumes *massive volumes of basic Steel, Iron, Copper, Aluminum, and Concrete*—making `2× → 3× → 4×` ore processing, parallel Deep Bore Drills, Gantry Quarries, and Oil/Coal Liquefaction feel genuinely rewarding!

### 5.3 Subsurface Oil Fields, Pipelines & 3-Tier Prospecting (Age 3 / V2)

- **Deterministic Reservoir Map (Zero New Worldgen Blocks):** Oil reserves are evaluated from world `(x, z)` coordinates (and Cubic Earth lat/lon when present) + per-chunk depletion state stored in mod world data. Works seamlessly on already-generated saves!
  - **Everywhere + Coal Liquefaction:** Small starter oil pockets exist within reasonable exploration range anywhere on Earth, AND players with abundant coal deposits can run **Coal Liquefaction** (converting bulk Coal + Steam + Power into Synthetic Crude Oil) so geography never soft-locks progression.
  - **Earth Mega-Basins (`10×–20×` richness) & Long-Distance Pipelines:** Real-world petroleum provinces (Permian Basin / Texas, Persian Gulf, North Sea offshore rigs, Caspian, Gulf of Mexico, Western Siberia, Venezuela, Alberta) reward global exploration, pressurized **Oil Pipelines**, and electrified oil trains!
- **Clean 3-Stream Distillation Refinery:** Crude Oil (via **Pumpjack**) separates into exactly **3 high-value streams** (avoiding tedious 18-byproduct petrochemical soup):
  1. **Rubber & Plastic** — MV cable insulation, circuit boards, Low-Density Structures (rockets).
  2. **Refined Fuel** — High-output Gas Turbines, Jetpacks, Rocket Fuel.
  3. **Sulfur / Sulfuric Acid** — `4×` Chemical Leaching, Lead-Acid / Industrial Batteries, Explosives.
- **3-Tier Prospecting Progression:**
  1. **Handheld Core Sampler** (Early Age 3) — Right-click the ground to sample local reservoir pressure & richness.
  2. **Powered Seismic / Radar Survey Tower** (Mid Age 3) — Consumes MV power to map a `1 km` radius heatmap of oil basins & rich mineral strata.
  3. **Orbital Survey Satellite** (Age 4 launch payload) — Unlocks a global Earth resource overlay.

---

## 6. Living World: Maintenance, MineColonies, Pillager Raids & Abandoned Sites

### 6.1 Machine Maintenance & Future MineColonies Integration Hooks

To avoid *"build it once and forget it forever"* while keeping server tick impact near zero:

- **Zero-Overhead Wear Model:** Every industrial machine stores a single `wear: u16` counter (`0..=10_000`) incremented **only when a recipe cycle completes** (never ticked while idle).
- **Graceful Degradation (No Unfair Explosions):**
  - `0–74%` wear: 100% nominal operation.
  - `75–99%` wear: Machine emits occasional maintenance sparks/squeaks, runs at `85%` speed, and registers an entry in the world's shared **`MaintenanceQueue`** (`pos`, `machine_id`, `required_part` such as *Lubricant*, *Brushes*, or *Bearing*).
  - `100%` wear: Machine pauses safely in `NeedsMaintenance` state until serviced.
- **Unified Consumer Contract (3 Ways to Service):**
  1. **Player (Age 2):** Right-click with an **Engineer's Wrench** + spare part.
  2. **MineColonies NPCs (Optional Integration):** A future MineColonies bridge lets **Mechanic** and **Electrician** colonists subscribe directly to `MaintenanceQueue` and `BreakerTripped` events (still requiring houses, food, tools, and sleep—making colonists feel genuinely vital alongside automation!).
  3. **Roboport Repair Drones (Age 3/4):** Powered **Roboports** consume the exact same `MaintenanceQueue` using parts stocked in nearby logistics chests.
- **V1 Default:** Controlled by config flag `maintenance_enabled: bool` (**defaults to `false` in V1** so players can opt in while V1 focuses on core power, conveyors, metallurgy, and quarries, with the event/queue plumbing wired from day 1).

### 6.2 Industrial Heat Map, Pillager Raids, Factory Defense & World Ruins *(V2+)*

Inspired by Factorio's pollution-driven defense loop—adapted natively to Minecraft's **Pillagers**:

- **Industrial Activity "Heat Map":** Running megawatt factories, coal boilers, blast furnaces, and quarries raises a chunk-region **Industrial Signature (Heat Map)**. Bigger, higher-output bases emit a wider signature—attracting **Pillager Raids** from nearby outposts! *(Fully configurable via `industrial_raids_enabled` / intensity multiplier for peaceful builders.)*
- **Meaningful Fortifications & Defense Sinks:** Gives players an exciting reason to invest bulk Steel, Concrete, and electricity into base protection:
  - **Reinforced Concrete & Heavy Steel Perimeter Walls** (high blast/breach resistance, real bulk resource sinks).
  - **Electrified Fences** wired directly into the LV/MV grid (with breaker protection!).
  - **Automated Defense Turrets** (fed ammo belts via conveyors or vacuum pipes, powered by the factory grid) and perimeter floodlights.
- **Map-Driven Counter-Offensives (Pillager Industrial Outposts):** Instead of endless unavoidable attacks, players scout their map / Radar Survey Tower to locate nearby **Pillager Industrial Outposts & Factories** (fortified camps housing stolen generators, crushers, and loot). Clearing an outpost permanently reduces raid pressure in that sector and rewards salvageable industrial machinery!
- **Restorable Abandoned Mines & Derelict Quarries:** Exploring the world reveals **Abandoned Mines, Ruined Quarries, and Old Refineries** marking rich mineral/oil deposits—players can clear the site, repair the broken gantry or drill, wire it up to their grid, and bring an old industrial landmark back to life.

---

## 7. Horizon `mod_api` Technical Architecture

### 7.1 Dual WASM / Native Build Strategy

`Industry Reforged` targets Horizon's versioned **`mod_api` (`api = "0.2"`)** with **zero `[[native.mixin]]` patches**. That guarantees:
- Compiles via `cargo horizon-mod build --wasm` into a portable **`industry_reforged.hmod`** containing `mod.wasm` (loads instantly without recompiling the Horizon game binary!).
- Compiles identically as a native mod if desired.
- **Designed-For-Create Companion Philosophy (Soft Fallback):** `Industry Reforged` is built *primarily* around the **Create-Horizon + Cubic Earth + MineColonies** ecosystem—that is the intended, full-featured way to play. Technically, `create` is declared as an `optional = true` dependency in `horizon-mod.toml` (gated with `if_installed!`) with lightweight standalone fallbacks (a Coal Steam Boiler, baseline IR Railroad Track, and a few simple out-of-the-box IR locomotives/cars) so the mod never crashes standalone and remains easy to test headlessly. When `Create-Horizon` is installed, Create's tracks, belts, kinetics, and custom multiblock Trains become the primary, much richer layer that `Industry Reforged` upgrades and electrifies.

### 7.2 Manifest (`horizon-mod.toml`)

```toml
id = "industry_reforged"
name = "Industry Reforged"
version = "0.1.0"
description = "Realistic AC/DC electrical grids, powered conveyors, zero-new-ore metallurgy, quarries, and Earth-to-Space industry."
api = "0.2"
side = "both"
capabilities = ["registries"]

[dependencies]
create = { version = "*", optional = true, side = "both", order = "after", reason = "Connects Create rotational power to AC Alternators and shares Ponder tutorials" }

[properties]
maintenance_api_version = 1
grid_api_version = 1
```

*(Note: `[wasm]` is auto-generated by `cargo horizon-mod build --wasm` and never hand-edited.)*

### 7.3 Horizon `mod_api` Feature Mapping

| Industry Reforged Feature | Horizon `mod_api` Primitive |
| :--- | :--- |
| Mod entrypoint & server tick | `#[mod_api::horizon_mod] impl Hooks`, `server_tick` (`ServerTickPhase::ServerTickEnd`) |
| Blocks, items & machine parts | `#[mod_api::horizon_part]`, `BlockPart`, `ItemPart`, `Registrar` |
| Machine & conveyor item flow + Create interop | Sided `ITEMS` capability (`ResourceHandler<ItemResource>`) with transactions |
| Water (Ore Washer), Steam, Crude Oil & Acid | Sided `FLUIDS` capability (`FluidStack`, `FluidIngredient`) |
| Cross-mod energy bridge & rechargeable tools | Sided `ENERGY` (`SimpleEnergyHandler`) & `ITEM_ENERGY` (bridged to/from `ir-grid` AC/DC terminals) |
| Persistent machine/grid/quarry state | Block entity `Attachments` & level-scoped saved state; owned cross-boundary types derive `mod_api::Wire` |
| Machine GUIs & Breaker Panel UI | Synced `machine-menu-data` + custom `screens` |
| Engineer's Goggles HUD & Live Volt/Amp Probe | `hud-drawing` + client/server `networking` |
| Spinning Quarry Drill, Catenary Wires, Belt Items | `model-drawing`, `entity-renderers`, `server-item-particles`, `level-sounds` |
| Quarry digging & chunkloading | `chunk-areas`, `fake-players`, `breaking-as-a-player`, `bulk-block-edits` |
| Age 4 Orbital / Asteroid Space Dimension | `runtime-levels` |

### 7.4 Recommended Multi-Crate Repository Layout

Keep all simulation math 100% pure Rust (independent of `horizon-mod-api`) so a cloud agent can run fast headless `cargo test` suites in seconds without needing Horizon's game binary or GPU:

```text
industry-reforged/
├── Cargo.toml                  # Workspace root
├── DESIGN.md                   # Copy of this design document
├── crates/
│   ├── ir-core/                # Shared IDs, Wire-friendly DTOs, config, MaintenanceQueue events
│   ├── ir-grid/                # Pure-Rust graph-collapsed AC/DC/Hz electrical solver, breakers, VFDs, lightning surges
│   ├── ir-logistics/           # Pure-Rust powered conveyor runs, end-dumping, Level Sensors, Filter Robot Arms
│   ├── ir-machines/            # Pure-Rust recipe & state machines (Crusher, Washer, Furnaces, Arc Furnace, Electrolysis)
│   ├── ir-mining/              # Pure-Rust Gantry Drill Quarry planner & Strip Drill state machine
│   └── ir-ponder/              # Data-driven Ponder storyboard definitions (serialized for Create-Horizon or built-in viewer)
└── mod/                        # Thin Horizon mod_api adapter package
    ├── horizon-mod.toml
    ├── Cargo.toml              # depends on horizon-mod-api + ir-* crates (create optional)
    ├── src/
    │   ├── lib.rs              # #[mod_api::horizon_mod] registration & tick dispatch
    │   ├── compat/create.rs    # Optional Create-Horizon shaft->Alternator & Ponder registration (if_installed!)
    │   ├── blocks/             # BlockPart & Attachment glue per machine/wire/breaker
    │   ├── client/             # Goggles HUD, wire/drill model drawing, breaker/machine screens
    │   └── world/              # Level-scoped GridManager, QuarryManager, MaintenanceQueue persistence
    ├── assets/industry_reforged/
    └── data/industry_reforged/ # Recipes, loot tables, block/item declarations
```

---

## 8. Phased Roadmap (V1 → V2 → V3)

### Version 1 — Core Industrial & Electrical Foundation *(Cloud-Agent Build Target)*

Everything needed to experience the complete Age 1 → Age 2 loop in survival, paired with Create-Horizon or standalone:

- **Generation & Grid Core (`ir-grid`)**
  - **Alternator** (accepts Create rotational power via optional bridge OR attaches to standalone **Coal Steam Boiler** → outputs LV/MV `60.0 Hz` AC)
  - **Standalone Coal Steam Boiler** (Create-free fallback power source)
  - **Copper Wire (LV `240 V`)** & **Insulated MV Cable (`2.4 kV`)** with graph-collapsed `I²R` solver
  - **Step-Up / Step-Down Transformer (`LV ↔ MV`, AC-only)**
  - **Rectifier (`AC → DC`)** & **Inverter (`DC → AC`, `60 Hz` sync)**
  - **Industrial Battery Bank (DC)** & **Synchroscope** (multi-generator `60.0 Hz` grid tie)
  - **Breaker Panel** (4-circuit wall panel with trip levers & amp readouts) & **Disconnect Switch**
  - **Motor Controller (VFD)** (smooths voltage/frequency fluctuations on belts & motors)
  - **Lightning Arrester** (grounds thunderstorm surges)
  - Full failure modes: inverse-time breaker trips, unprotected wire overheating → fire until powered down, AC-on-DC stuttering, DC-on-Transformer core saturation, MV 5-heart + knockback + fire shock hazard
- **Metallurgy & Processing (`ir-machines`)**
  - **Electric Crusher (`2×` ore + Clay/Terracotta → Clay Dust)**
  - **Ore Washer (`3×` ore + Clay Dust → Alumina Powder)**
  - **Electric Furnace** (AC or DC resistive load)
  - **Coke Oven & Early Blast Furnace** (Iron + Coke → Steel)
  - **Electric Arc Furnace** (high-current MV AC → fast Steel & scrap recycling)
  - **Hall–Héroult Electrolysis Cell** (Alumina + Carbon + heavy Rectified DC → **Aluminum Ingots**)
- **Logistics & Automation (`ir-logistics`)**
  - **Powered Conveyor Belt + Conveyor Motor** (length-scaled power draw, physical top end-dumping into machines, direct side-port feeding, Create belt/funnel/depot `ITEMS` interop)
  - **Level Sensor + Signal Wire** (auto-stop Conveyor Motors / Motor Controllers when target hits threshold)
  - **Smart Filter Robot Arm** (filtered plucking & multi-input insertion)
- **Dual Mining (`ir-mining`)**
  - **Mechanical Gantry Drill Quarry** (4 Landmarks, steel gantry frame, spinning Create-style drill head, gantry item transport to output port/belt, chunkloading via `chunk-areas`, safe player-like breaking)
  - **Strip / Vein Drill** (compact parallel-row miner feeding shared Conveyor Buses)
- **Tools, HUD, Art, Ponder & Hooks**
  - **Engineer's Wrench** (rotate, configure, service) & **Multimeter / Voltmeter** (inspect live V, A, W, Hz, AC/DC, wire temp)
  - **Engineer's Goggles HUD** overlay
  - **V1 Art Strategy:** Clean procedural / placeholder programmer art (`16×16` crisp color-coded industrial textures & simple block/part geometry) so V1 ships end-to-end immediately, followed by a dedicated custom texture & 3D model polish pass.
  - **6 Core Ponder Storyboards** (*Your First Alternator*, *AC vs DC & Rectifiers*, *Transformers & Line Loss*, *Breaker Panels vs Electrical Fires*, *Conveyors & Level Sensors*, *Setting Up a Gantry Quarry*)
  - **`MaintenanceQueue` & `BreakerTripped` API hooks** wired cleanly (`maintenance_enabled = false` by default)

### Version 2 — Earth-Scale Logistics, Multiblocks, Oil, Rail, Raids & Early Drones *(Age 3)*

- **Industrial Multiblock Tiers (`3×3×3` / `5×5×5`):** Industrial Arc Furnace, Industrial Crusher Mill, Multi-Cell Aluminum Potline, and heavy Steel/Reinforced Concrete structural blocks as high-throughput resource sinks.
- **HV (`33 kV`) & EHV (`230 kV`) ACSR Overhead Transmission Pylons** with rendered sagging catenary cables and instant arc-flash hazard (plus Rubber Insulating Suit).
- **Subsurface Oil Reservoir Map** (starter pockets everywhere + Earth mega-basins + **Coal Liquefaction**), **Pumpjack**, long-distance **Oil Pipelines**, and **3-Stream Distillation Refinery** (Rubber/Plastic, Refined Fuel, Sulfur/Acid).
- **Tier 3 Chemical Leacher (`4×` ore & `2×` Alumina)** + Gas Turbine Generator + Nuclear Fission Reactor (steam heat source).
- **Prospecting Tools:** Handheld Core Sampler & Powered Radar Survey Tower (also locates Pillager Industrial Outposts!).
- **Automated Assemblers** (multi-ingredient crafting + Speed/Efficiency/Overclock Modules).
- **Vacuum / Pneumatic Item Pipes** ("fast & dumb" enclosed high-speed bulk pipes—robot arms cannot pull from them and Level Sensors cannot inspect inside—distinct from smart visible conveyors).
- **Industrial Heat Map, Pillager Raids & Restorable Ruins:** Chunk-region industrial heat map triggering configurable Pillager Raids; Reinforced Concrete/Steel Walls, Electrified Fences, & Automated Turrets; clearable **Pillager Industrial Outposts** and restorable **Abandoned Mines / Derelict Quarries**.
- **Electrified Rail & Dual Train Integration:**
  - **Overhead Catenary Masts & Trackside Traction Substations** wired directly to the HV grid, powering high-torque electric rail with downhill regenerative braking.
  - **Prebuilt Out-of-the-Box IR Trains** (a small, intentionally limited roster: Electric Freight Locomotive, Ore Hopper Car, Fluid Tanker Car) on a simple baseline **IR Railroad Track** so players can drop a working electric train immediately with minimal setup.
  - **Create-Horizon Track & Custom Train Upgrade:** When `Create-Horizon` is installed, Create's Track system seamlessly replaces/unifies the rail layer and Catenary Masts snap directly onto Create Tracks—rewarding players who want to build fully custom multiblock Create Trains electrified by the HV grid!
- **Rechargeable Electric Tools (`ITEM_ENERGY`):** Electric Drill, Chainsaw, Jetpack, Charging Pad.
- **Early Stationary Roboports & Slow Construction/Repair Drones** (linked to nearby chests + `MaintenanceQueue`).
- **MineColonies Bridge:** Electrician & Mechanic colonists subscribe to `MaintenanceQueue` and `BreakerTripped`.

### Version 3 — Space Age & Endgame *(Age 4)*

- **Multiblock Rocket Silo** fed Low-Density Structures, Rocket Control Units, and Refined Rocket Fuel via conveyors/pipes.
- **Orbital Survey Satellite** (global Earth resource heatmap).
- **Manned Space Flight (`runtime-levels`):** Ride your rocket into the **Orbital / Asteroid Space Dimension** looking down at Earth; maneuver to floating asteroids, engage **Rocket Docking Clamps**, and hand-mine **Iridium, Titanium, and Helium-3**.
- **Automated Harvester Rockets & Earth Landing Pads** delivering asteroid ore straight onto factory conveyor buses.
- **Fast Iridium Construction & Logistics Drones + Personal Roboport Backpack** (Ghost Blueprints, Copy/Paste, Deconstruction Planner).
- **Zero-Loss Superconductors**, **Helium-3 Fusion Reactors**, and **Iridium Power Armor** (HV-immune + high-speed flight).

---

## 9. V1 Acceptance Criteria & Headless Test Matrix

Before V1 is considered ready for in-game playtesting, `cargo test --workspace` must pass **100% headlessly** covering these deterministic invariants:

1. **Graph Collapse & `I²R` Math (`ir-grid`)**
   - A 100-block LV copper run carrying `40 A` experiences exact `I²R` voltage drop and power loss; stepping up `10×` to MV (`2.4 kV`) across the same 100-block run reduces current by `10×` and resistive loss by `~100×`.
   - Topology rebuild collapses 1,000 contiguous straight wire blocks into exactly **1 graph edge**, ticking in `< 50 µs`.
2. **AC vs. DC & Transformer Physics (`ir-grid`)**
   - Feeding DC into a Transformer yields `0 V` secondary output and increases transformer core temperature every tick.
   - Feeding raw AC into an Aluminum Electrolysis Cell runs at stuttered reduced efficiency (`<= 35%`) and heats up; inserting a **Rectifier** restores `100%` nominal DC operation.
   - Battery DC through an **Inverter** synchronizes to `60.0 Hz` AC and successfully drives a Step-Up Transformer.
3. **Breakers, Thermal Fire, VFDs & Lightning (`ir-grid`)**
   - Protected circuit overloaded at `1.5×` rating trips the breaker cleanly within `10–20` ticks; wire temp remains below ignition (`< 120 °C`) and downstream power drops to `0`.
   - Unprotected circuit overloaded at `1.8×` rating heats past `300 °C`, sets `edge.on_fire = true`, and stays on fire across subsequent ticks **until** upstream power is disconnected.
   - A `15%` grid voltage sag slows an unprotected Conveyor Motor by `~15%`, whereas a Conveyor Motor behind a **Motor Controller (VFD)** holds steady `100%` belt speed using its buffer.
   - Injecting a lightning strike transient into a pylon edge with a grounded **Lightning Arrester** clamps downstream voltage safely; without one, downstream unprotected wires ignite / breakers trip.
4. **Conveyors, End-Dumping & Level Sensors (`ir-logistics`)**
   - Items advance along a powered conveyor at speed proportional to motor RPM and tip off an open end into an underlying machine inventory.
   - Without a Level Sensor, continuing to feed a full machine triggers spill events; with a Level Sensor wired to the Motor Controller (`stop >= 80%`), the belt pauses cleanly with zero spilled items.
   - Filter Robot Arm extracts only whitelisted items from a mixed belt and stops when the target slot is full.
5. **Metallurgy & Zero-New-Ore Aluminum (`ir-machines`)**
   - Raw Iron yields `2×` via Crusher, `3×` via Crusher → Ore Washer; Clay/Terracotta yields Clay Dust → Alumina Powder → Aluminum Ingots only with Carbon + Rectified DC power.
   - `wear` increments only on craft completion; when `maintenance_enabled = true`, reaching `75%` emits a `MaintenanceQueue` ticket and `100%` pauses cleanly without destroying the machine; when `false` (V1 default), wear never degrades operation.
6. **Gantry Drill Quarry & Strip Drill (`ir-mining`)**
   - 4 Landmarks validate rectangular bounds up to `64×64`, build gantry frame coordinates before digging, advance the drill head layer-by-layer, respect unloaded/bedrock/lava stop conditions, and emit harvested stacks to the output buffer.
   - Multiple Strip Drills feed smoothly onto a shared conveyor bus without dropping items.
7. **Horizon `mod_api` Compile & Package Check (`mod/`)**
   - `mod/` type-checks cleanly against Horizon's `horizon-mod-api` (both with and without the optional `create` feature enabled).

---

## 10. Copy-Paste Cloud-Agent Kickoff Prompt (V1)

Once you initialize a new `industry-reforged` repo containing this file as `DESIGN.md`, you can hand this prompt directly to a cloud coding agent:

```text
You are building Version 1 of "Industry Reforged", a Rust mod for Horizon (Minecraft 26.3, mod_api 0.2, WASM-first).
Read DESIGN.md in full before writing any code.

Architecture & Constraints:
1. Build the root Cargo workspace containing ONLY pure-Rust, zero-engine-dependency simulation crates so `cargo test --workspace` runs fast and headlessly anywhere:
   - crates/ir-core (shared IDs, config with maintenance_enabled = false default, MaintenanceQueue & BreakerTripped events)
   - crates/ir-grid (graph-collapsed O(edges) AC/DC/60Hz electrical solver, LV/MV conductors, I²R loss, Transformers, Rectifiers, Inverters, Synchroscope, Breaker Panels, Disconnects, Motor Controllers/VFDs, Lightning Arresters, thermal fire & shock hazards)
   - crates/ir-logistics (Powered Conveyors + Conveyor Motor, physical end-dumping, Level Sensors + Signal Wires, Filter Robot Arms)
   - crates/ir-machines (1x1 benchtop Electric Crusher 2x, Ore Washer 3x + Alumina, Electric Furnace, Coke Oven/Blast Furnace, Small Electric Arc Furnace, Hall-Heroult DC Electrolysis Cell, plus prefab multiblock core/footprint abstractions)
   - crates/ir-mining (Compact 3x3x3 Deep Bore / Strip Drills + Massive Mechanical Gantry Drill Quarry defaulting to 3x3 chunks x 1 chunk tall with 4-Landmark custom bounds & spinning drill head planner)
   - crates/ir-ponder (data-driven storyboards for the 6 core V1 Ponder tutorials)
2. Implement the complete headless test matrix from Section 9 of DESIGN.md across all pure-Rust crates and verify `cargo test --workspace` passes with zero warnings.
3. Build the thin Horizon mod_api adapter under `mod/` as its OWN standalone Cargo package (`[workspace]` in `mod/Cargo.toml`, matching Horizon's wasm-hello layout), depending on `../crates/ir-*` and `horizon-mod-api` (from `https://github.com/ThatCakeIsAPie/horizon-cubic.git`, branch `earth/up`, or `https://github.com/horizon-rust/horizon.git` — check whichever builds cleanly in this environment):
   - `mod/horizon-mod.toml` (`id = "industry_reforged"`, `api = "0.2"`, `side = "both"`, `capabilities = ["registries"]`, optional `create` dependency designed primarily for Create-Horizon with standalone Coal Steam Boiler fallback, zero `[[native.mixin]]` entries so it builds to `mod.wasm`)
   - `#[mod_api::horizon_mod]`, `#[mod_api::horizon_part]`, sided ITEMS/FLUIDS/ENERGY capabilities, `chunk-areas`/`fake-players` for the quarry
   - Clean procedural/placeholder 16x16 programmer art textures under `mod/assets/industry_reforged/` and JSON recipes/declarations under `mod/data/industry_reforged/`
   - Verify `cargo check --manifest-path mod/Cargo.toml` passes (with and without the optional `create` feature if available).
4. Commit in clean, logical milestones (workspace + ir-core -> ir-grid -> ir-logistics -> ir-machines -> ir-mining -> ir-ponder -> Horizon mod/ adapter), running `cargo test --workspace` after every milestone.
```
