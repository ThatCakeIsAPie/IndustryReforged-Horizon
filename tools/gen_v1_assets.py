#!/usr/bin/env python3
"""Generates custom preliminary 3D block models, pixel-art 16x16 textures & icons,
Minecraft 26.3 / Horizon client item definitions (`assets/<id>/items/*.json`),
blockstates, en_us.json, Horizon 0.2 block/item/fluid declarations, crafting
recipes, loot tables, and 64x64 mod/icon.png."""

from __future__ import annotations

import json
import re
import shutil
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ir_art
import ir_models

MOD_ID = "industry_reforged"
ROOT = Path(__file__).resolve().parent.parent
MOD_DIR = ROOT / "mod"
ASSETS = MOD_DIR / "assets" / MOD_ID
DATA = MOD_DIR / "data" / MOD_ID

# Tools that should use minecraft:item/handheld in hand
HANDHELD_TOOLS = {
    "engineers_wrench",
    "multimeter",
    "core_sampler",
    "electric_drill",
    "electric_chainsaw",
}

# Vanilla templates that carry directional `facing` blockstate properties
HORIZONTAL_FACING_TEMPLATES = {"minecraft:blast_furnace", "minecraft:furnace"}
SIX_WAY_FACING_TEMPLATES = {"minecraft:observer"}


# (id, display_name, base_rgb, accent_rgb, pattern, vanilla_template, hardness)
BLOCKS = [
    ("alternator", "AC Alternator", (110, 118, 128), (210, 120, 55), "coil", "minecraft:iron_block", 4.0),
    ("coal_steam_boiler", "Coal Steam Boiler", (92, 84, 78), (235, 115, 35), "furnace", "minecraft:blast_furnace", 4.0),
    ("copper_wire_lv", "LV Copper Wire (240V)", (65, 68, 72), (215, 120, 65), "wire", "minecraft:copper_block", 1.5),
    ("mv_cable", "Insulated MV Cable (2.4kV)", (45, 48, 52), (225, 175, 45), "wire", "minecraft:copper_block", 2.0),
    ("transformer_lv_mv", "LV/MV Transformer", (95, 102, 112), (230, 155, 45), "coil", "minecraft:iron_block", 5.0),
    ("rectifier", "AC-to-DC Rectifier", (85, 96, 112), (65, 185, 225), "dc_cell", "minecraft:iron_block", 4.0),
    ("inverter", "DC-to-AC Inverter", (85, 96, 112), (235, 165, 55), "coil", "minecraft:iron_block", 4.0),
    ("battery_bank", "Industrial Battery Bank", (72, 82, 88), (65, 210, 110), "dc_cell", "minecraft:iron_block", 4.5),
    ("synchroscope", "Grid Synchroscope", (78, 86, 98), (95, 220, 200), "plate", "minecraft:iron_block", 3.5),
    ("breaker_panel", "Circuit Breaker Panel", (125, 130, 138), (55, 185, 75), "breaker", "minecraft:iron_block", 3.5),
    ("disconnect_switch", "Lockout Disconnect Switch", (118, 122, 128), (225, 55, 55), "hazard", "minecraft:iron_block", 3.5),
    ("motor_controller", "Motor Controller (VFD)", (76, 86, 102), (80, 195, 240), "breaker", "minecraft:iron_block", 4.0),
    ("lightning_arrester", "Lightning Arrester", (135, 140, 148), (110, 215, 255), "coil", "minecraft:lightning_rod", 3.0),
    ("electric_crusher", "Electric Crusher", (102, 108, 116), (185, 195, 205), "hazard", "minecraft:iron_block", 4.5),
    ("ore_washer", "Ore Washer", (92, 106, 122), (60, 155, 235), "dc_cell", "minecraft:iron_block", 4.5),
    ("electric_furnace", "Electric Furnace", (108, 112, 118), (245, 115, 35), "furnace", "minecraft:furnace", 4.5),
    ("coke_oven", "Coke Oven", (132, 82, 68), (240, 130, 40), "furnace", "minecraft:bricks", 4.0),
    ("blast_furnace", "Industrial Blast Furnace", (98, 92, 88), (250, 155, 45), "furnace", "minecraft:blast_furnace", 5.0),
    ("electric_arc_furnace", "Electric Arc Furnace", (76, 80, 88), (140, 190, 255), "furnace", "minecraft:iron_block", 6.0),
    ("hall_heroult_cell", "Hall-Heroult Electrolysis Cell", (82, 92, 106), (215, 225, 238), "dc_cell", "minecraft:iron_block", 5.5),
    ("powered_conveyor", "Powered Conveyor Belt", (62, 66, 72), (145, 152, 162), "conveyor", "minecraft:iron_block", 2.5),
    ("conveyor_motor", "Conveyor Motor", (88, 96, 108), (225, 165, 50), "coil", "minecraft:iron_block", 3.5),
    ("level_sensor", "Level Sensor", (96, 102, 110), (75, 225, 130), "plate", "minecraft:observer", 2.5),
    ("signal_wire", "PLC Signal Wire", (52, 56, 62), (75, 225, 130), "wire", "minecraft:copper_block", 1.0),
    ("filter_robot_arm", "Filter Robot Arm", (112, 118, 126), (235, 185, 45), "hazard", "minecraft:iron_block", 3.5),
    ("quarry_controller", "Gantry Quarry Controller", (84, 92, 104), (240, 190, 40), "hazard", "minecraft:iron_block", 6.0),
    ("quarry_landmark", "Quarry Landmark", (120, 126, 134), (245, 70, 70), "plate", "minecraft:redstone_torch", 1.0),
    ("gantry_frame", "Steel Gantry Frame", (72, 78, 86), (230, 180, 40), "gantry", "minecraft:iron_bars", 4.0),
    ("deep_bore_drill", "Deep Bore Strip Drill", (88, 94, 102), (245, 150, 45), "hazard", "minecraft:iron_block", 5.5),
    ("steel_casing", "Steel Machine Casing", (96, 104, 114), (138, 148, 160), "plate", "minecraft:iron_block", 5.0),
    ("reinforced_concrete", "Reinforced Concrete", (124, 126, 122), (96, 98, 95), "plate", "minecraft:gray_concrete", 8.0),
    # One-Click Prefab Industrial Multiblocks (3x3x3 and 5x5x5)
    ("industrial_crusher_3x3", "Industrial Crusher Mill (3x3x3 Prefab)", (86, 94, 106), (235, 185, 45), "hazard", "minecraft:iron_block", 6.5),
    ("industrial_arc_furnace_3x3", "Industrial Arc Furnace (3x3x3 Prefab)", (72, 78, 90), (145, 200, 255), "furnace", "minecraft:iron_block", 7.0),
    ("industrial_arc_furnace_5x5", "Mega Arc Furnace (5x5x5 Prefab)", (60, 68, 82), (120, 215, 255), "furnace", "minecraft:iron_block", 8.5),
    ("aluminum_potline_5x5", "Aluminum Electrolysis Potline (5x5x5 Prefab)", (74, 88, 104), (225, 236, 250), "dc_cell", "minecraft:iron_block", 8.5),
    # V2: HV/EHV, Oil, 4x Leaching, Assemblers, Nuclear, Rail, Defenses, Roboports
    ("hv_pylon", "HV Transmission Pylon (33kV)", (118, 124, 134), (185, 225, 255), "gantry", "minecraft:iron_bars", 4.5),
    ("ehv_pylon", "EHV Lattice Pylon (230kV)", (104, 112, 124), (245, 220, 90), "gantry", "minecraft:iron_bars", 5.5),
    ("vacuum_item_pipe", "Vacuum Pneumatic Pipe", (90, 106, 118), (150, 225, 240), "wire", "minecraft:copper_block", 2.5),
    ("pumpjack", "Oil Pumpjack", (72, 74, 78), (225, 165, 35), "hazard", "minecraft:iron_block", 5.0),
    ("oil_pipeline", "Pressurized Oil Pipeline", (54, 56, 60), (215, 145, 35), "wire", "minecraft:iron_block", 3.0),
    ("coal_liquefaction_unit", "Coal Liquefaction Unit", (74, 68, 66), (195, 120, 40), "furnace", "minecraft:iron_block", 5.0),
    ("distillation_refinery", "3-Stream Distillation Refinery", (92, 98, 108), (235, 185, 45), "dc_cell", "minecraft:iron_block", 5.5),
    ("radar_survey_tower", "Radar Survey Tower", (108, 116, 126), (80, 235, 145), "coil", "minecraft:iron_block", 4.5),
    ("chemical_leacher", "Chemical Leacher (4x)", (92, 104, 96), (175, 235, 65), "dc_cell", "minecraft:iron_block", 5.0),
    ("automated_assembler", "Automated Assembler", (82, 98, 116), (95, 210, 245), "breaker", "minecraft:iron_block", 4.5),
    ("gas_turbine", "Gas Turbine Generator", (94, 100, 110), (245, 135, 40), "coil", "minecraft:iron_block", 5.5),
    ("nuclear_reactor", "Nuclear Fission Reactor", (86, 94, 88), (110, 245, 95), "hazard", "minecraft:iron_block", 7.5),
    ("traction_substation", "Rail Traction Substation", (90, 96, 108), (245, 175, 45), "coil", "minecraft:iron_block", 5.0),
    ("catenary_mast", "Overhead Catenary Mast", (108, 114, 122), (225, 130, 55), "gantry", "minecraft:iron_bars", 3.5),
    ("ir_railroad_track", "Electrified Railroad Track", (76, 72, 68), (168, 174, 182), "conveyor", "minecraft:rail", 2.0),
    ("electrified_fence", "Electrified Perimeter Fence", (98, 104, 112), (255, 215, 55), "gantry", "minecraft:iron_bars", 4.0),
    ("automated_turret", "Automated Defense Turret", (78, 84, 92), (235, 70, 60), "hazard", "minecraft:iron_block", 5.0),
    ("roboport", "Industrial Roboport", (88, 96, 112), (90, 225, 245), "breaker", "minecraft:iron_block", 5.0),
    ("charging_pad", "Electric Tool Charging Pad", (74, 82, 92), (75, 235, 140), "plate", "minecraft:iron_block", 3.5),
    # V3: Space Age & Endgame
    ("rocket_silo", "Multiblock Rocket Silo", (102, 108, 118), (245, 95, 45), "hazard", "minecraft:iron_block", 8.0),
    ("earth_landing_pad", "Orbital Earth Landing Pad", (96, 100, 108), (245, 200, 50), "plate", "minecraft:iron_block", 6.0),
    ("fusion_reactor", "Helium-3 Fusion Reactor", (78, 86, 112), (145, 225, 255), "dc_cell", "minecraft:iron_block", 9.0),
    ("superconductor_bus", "Cryo Superconductor Bus", (68, 84, 114), (115, 245, 255), "wire", "minecraft:iron_block", 5.0),
]

# (id, display_name, primary_rgb, secondary_rgb, shape)
ITEMS = [
    ("crushed_iron", "Crushed Iron Ore", (185, 155, 135), (215, 185, 165), "dust"),
    ("crushed_copper", "Crushed Copper Ore", (215, 125, 80), (110, 175, 145), "dust"),
    ("crushed_gold", "Crushed Gold Ore", (240, 200, 55), (255, 235, 120), "dust"),
    ("purified_iron_dust", "Purified Iron Dust", (205, 195, 190), (235, 228, 224), "dust"),
    ("purified_copper_dust", "Purified Copper Dust", (228, 135, 75), (245, 170, 110), "dust"),
    ("purified_gold_dust", "Purified Gold Dust", (250, 215, 65), (255, 240, 150), "dust"),
    ("raw_clay_dust", "Raw Clay Dust", (162, 168, 182), (186, 192, 205), "dust"),
    ("alumina_powder", "Alumina Powder", (232, 236, 242), (250, 252, 255), "dust"),
    ("coal_coke", "Coal Coke", (58, 60, 66), (95, 98, 108), "ingot"),
    ("carbon_anode", "Carbon Anode", (44, 46, 52), (110, 116, 126), "ingot"),
    ("steel_ingot", "Steel Ingot", (118, 126, 138), (175, 184, 198), "ingot"),
    ("aluminum_ingot", "Aluminum Ingot", (208, 218, 228), (242, 248, 255), "ingot"),
    ("acsr_cable", "ACSR HV Cable", (195, 205, 218), (105, 112, 122), "part"),
    ("iron_scrap", "Iron Scrap", (142, 132, 124), (178, 166, 155), "part"),
    ("heavy_copper_coil", "Heavy Copper Coil", (218, 122, 62), (242, 168, 102), "part"),
    ("engineers_wrench", "Engineer's Wrench", (148, 156, 166), (235, 165, 45), "tool"),
    ("multimeter", "Electrical Multimeter", (230, 180, 35), (75, 220, 130), "tool"),
    ("engineers_goggles", "Engineer's Goggles", (185, 135, 62), (110, 220, 255), "goggles"),
    ("lubricant", "Industrial Lubricant", (215, 180, 55), (245, 220, 110), "part"),
    ("carbon_brushes", "Carbon Motor Brushes", (52, 54, 60), (218, 128, 65), "part"),
    ("steel_bearing", "Steel Bearing", (150, 158, 168), (215, 222, 232), "part"),
    # V2 items
    ("rubber", "Industrial Rubber", (58, 60, 64), (92, 96, 102), "ingot"),
    ("plastic_sheet", "Plastic Sheet", (232, 236, 240), (195, 210, 225), "ingot"),
    ("sulfur", "Refined Sulfur", (235, 215, 65), (255, 242, 130), "dust"),
    ("crystal_iron_clump", "Crystal Iron Clump", (215, 225, 235), (175, 195, 220), "dust"),
    ("crystal_copper_clump", "Crystal Copper Clump", (235, 145, 85), (115, 225, 185), "dust"),
    ("crystal_gold_clump", "Crystal Gold Clump", (255, 220, 70), (255, 248, 175), "dust"),
    ("electronic_circuit", "Electronic Circuit", (45, 135, 72), (235, 195, 60), "part"),
    ("speed_module", "Speed Module", (65, 165, 240), (190, 235, 255), "part"),
    ("efficiency_module", "Efficiency Module", (65, 205, 110), (190, 250, 210), "part"),
    ("overclock_module", "Overclock Module", (235, 75, 65), (255, 195, 95), "part"),
    ("uranium_fuel_rod", "Uranium Fuel Rod", (95, 225, 85), (175, 255, 140), "ingot"),
    ("turret_ammo", "Steel Turret Ammo", (148, 152, 158), (225, 165, 55), "part"),
    ("core_sampler", "Handheld Core Sampler", (126, 134, 142), (235, 175, 55), "tool"),
    ("electric_drill", "Rechargeable Electric Drill", (110, 120, 132), (80, 215, 245), "tool"),
    ("electric_chainsaw", "Rechargeable Electric Chainsaw", (225, 140, 45), (190, 198, 208), "tool"),
    ("electric_jetpack", "Electric Jetpack", (98, 112, 128), (95, 225, 255), "goggles"),
    ("rubber_suit", "HV Insulating Rubber Suit", (235, 195, 45), (55, 58, 64), "goggles"),
    # V3 items
    ("low_density_structure", "Low-Density Structure", (210, 218, 226), (235, 165, 65), "ingot"),
    ("rocket_control_unit", "Rocket Control Unit", (55, 125, 185), (105, 245, 195), "part"),
    ("orbital_survey_satellite", "Orbital Survey Satellite", (195, 205, 220), (65, 145, 240), "goggles"),
    ("iridium_ore", "Orbital Iridium Ore", (175, 185, 225), (235, 242, 255), "dust"),
    ("iridium_ingot", "Iridium Ingot", (195, 208, 242), (242, 248, 255), "ingot"),
    ("titanium_ore", "Orbital Titanium Ore", (155, 160, 175), (205, 212, 225), "dust"),
    ("titanium_ingot", "Titanium Ingot", (178, 186, 202), (226, 234, 248), "ingot"),
    ("helium3_canister", "Helium-3 Canister", (110, 205, 255), (215, 245, 255), "part"),
    ("superconductor_cable", "Superconductor Cable", (85, 230, 255), (205, 248, 255), "part"),
    ("iridium_power_armor", "Iridium Power Armor", (165, 185, 235), (110, 240, 255), "goggles"),
    ("personal_roboport", "Personal Roboport Backpack", (96, 112, 132), (105, 235, 250), "goggles"),
]


def write_json(path: Path, data: object) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")


def build_blockstate(bid: str, template: str) -> dict[str, object]:
    model_ref = f"{MOD_ID}:block/{bid}"
    if template in HORIZONTAL_FACING_TEMPLATES:
        return {
            "variants": {
                "facing=north": {"model": model_ref},
                "facing=east": {"model": model_ref, "y": 90},
                "facing=south": {"model": model_ref, "y": 180},
                "facing=west": {"model": model_ref, "y": 270},
            }
        }
    if template in SIX_WAY_FACING_TEMPLATES:
        return {
            "variants": {
                "facing=north": {"model": model_ref},
                "facing=east": {"model": model_ref, "y": 90},
                "facing=south": {"model": model_ref, "y": 180},
                "facing=west": {"model": model_ref, "y": 270},
                "facing=up": {"model": model_ref, "x": 270},
                "facing=down": {"model": model_ref, "x": 90},
            }
        }
    return {"variants": {"": {"model": model_ref}}}


def main() -> None:
    # Clean previously generated asset directory so zero stale files remain
    if ASSETS.exists():
        shutil.rmtree(ASSETS)

    lang: dict[str, str] = {
        f"itemGroup.{MOD_ID}": "Industry Reforged",
        f"fluid.{MOD_ID}.steam": "Industrial Steam",
    }

    # 1. Shared industrial material textures for 3D block models
    shared_textures = ir_art.build_shared_block_textures()
    for tname, pixels in shared_textures.items():
        ir_art.write_png(ASSETS / "textures" / "block" / f"{tname}.png", pixels)

    pickaxe_blocks: list[str] = []

    # 2. All 58 blocks: bespoke face texture, custom 3D model, blockstate, 26.3 item def, Horizon declaration
    for bid, name, base, accent, _pattern, template, hardness in BLOCKS:
        lang[f"block.{MOD_ID}.{bid}"] = name
        pickaxe_blocks.append(f"{MOD_ID}:{bid}")

        # Bespoke 16x16 signature block face texture
        ir_art.write_png(
            ASSETS / "textures" / "block" / f"{bid}.png",
            ir_art.build_block_face_texture(bid, base, accent),
        )

        # Custom 3D cuboid block model + occlusion flag
        block_model, occludes = ir_models.build_block_model(bid)
        write_json(ASSETS / "models" / "block" / f"{bid}.json", block_model)

        # Blockstate (directional for furnace/blast_furnace/observer templates)
        write_json(ASSETS / "blockstates" / f"{bid}.json", build_blockstate(bid, template))

        # Minecraft 26.3 / Horizon Client Item Definition (REQUIRED for inventory & Creative Tab icons!)
        write_json(
            ASSETS / "items" / f"{bid}.json",
            {
                "model": {
                    "type": "minecraft:model",
                    "model": f"{MOD_ID}:block/{bid}",
                }
            },
        )

        # Classic item model alias pointing to the 3D block model
        write_json(
            ASSETS / "models" / "item" / f"{bid}.json",
            {"parent": f"{MOD_ID}:block/{bid}"},
        )

        # Horizon 0.2 block declaration (set occludes=false for all non-full-cube 3D models)
        props: dict[str, object] = {"hardness": hardness}
        if not occludes:
            props["occludes"] = False
        write_json(
            DATA / "horizon" / "block" / f"{bid}.json",
            {
                "template": template,
                "properties": props,
            },
        )

        # Drop-self loot table
        write_json(
            DATA / "loot_table" / "blocks" / f"{bid}.json",
            {
                "type": "minecraft:block",
                "pools": [
                    {
                        "rolls": 1,
                        "entries": [{"type": "minecraft:item", "name": f"{MOD_ID}:{bid}"}],
                        "conditions": [{"condition": "minecraft:survives_explosion"}],
                    }
                ],
            },
        )

    # 3. All 49 standalone items: bespoke 16x16 pixel-art sprite, item model, 26.3 client item def
    for iid, name, _primary, _secondary, _shape in ITEMS:
        lang[f"item.{MOD_ID}.{iid}"] = name
        ir_art.write_png(
            ASSETS / "textures" / "item" / f"{iid}.png",
            ir_art.build_item_texture(iid),
        )
        parent = "minecraft:item/handheld" if iid in HANDHELD_TOOLS else "minecraft:item/generated"
        write_json(
            ASSETS / "models" / "item" / f"{iid}.json",
            {
                "parent": parent,
                "textures": {"layer0": f"{MOD_ID}:item/{iid}"},
            },
        )
        # Minecraft 26.3 / Horizon Client Item Definition (REQUIRED for inventory & Creative Tab icons!)
        write_json(
            ASSETS / "items" / f"{iid}.json",
            {
                "model": {
                    "type": "minecraft:model",
                    "model": f"{MOD_ID}:item/{iid}",
                }
            },
        )
        write_json(
            DATA / "horizon" / "item" / f"{iid}.json",
            {"template": "minecraft:iron_ingot"},
        )

    # Language file (including all 5 fluid names)
    lang[f"fluid.{MOD_ID}.crude_oil"] = "Crude Oil"
    lang[f"fluid.{MOD_ID}.refined_fuel"] = "Refined Fuel"
    lang[f"fluid.{MOD_ID}.sulfuric_acid"] = "Sulfuric Acid"
    lang[f"fluid.{MOD_ID}.rocket_fuel"] = "Refined Rocket Fuel"
    write_json(ASSETS / "lang" / "en_us.json", lang)

    # Horizon 0.2 Fluid tint declarations (tank-only fluids)
    fluid_tints = {
        "steam": 0xFFE6ECF2,
        "crude_oil": 0xFF1D1A18,
        "refined_fuel": 0xFFE8A425,
        "sulfuric_acid": 0xFFB8E635,
        "rocket_fuel": 0xFF55C4FF,
    }
    for fname, tint in fluid_tints.items():
        write_json(DATA / "horizon" / "fluid" / f"{fname}.json", {"tint": tint})

    # Horizon 0.2 Creative Tab listing every block and item in progression order
    creative_items = [f"{MOD_ID}:{bid}" for bid, *_ in BLOCKS] + [
        f"{MOD_ID}:{iid}" for iid, *_ in ITEMS
    ]
    write_json(
        DATA / "horizon" / "creative_tab" / f"{MOD_ID}.json",
        {
            "title": f"itemGroup.{MOD_ID}",
            "icon": f"{MOD_ID}:alternator",
            "items": creative_items,
        },
    )

    # Mineable pickaxe tag
    write_json(
        MOD_DIR / "data" / "minecraft" / "tags" / "block" / "mineable" / "pickaxe.json",
        {"replace": False, "values": pickaxe_blocks},
    )


    # Complete Survival Crafting Recipes (V1 + Prefabs + V2 + V3)
    recipes = {
        # --- V1 Wires, Coils, Casings & Tools ---
        "copper_wire_lv": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["CCC"],
            "key": {"C": "minecraft:copper_ingot"},
            "result": {"id": f"{MOD_ID}:copper_wire_lv", "count": 6},
        },
        "mv_cable": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["RRR", "CCC", "RRR"],
            "key": {"R": "minecraft:dried_kelp", "C": f"{MOD_ID}:copper_wire_lv"},
            "result": {"id": f"{MOD_ID}:mv_cable", "count": 6},
        },
        "mv_cable_rubber": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["RRR", "CCC", "RRR"],
            "key": {"R": f"{MOD_ID}:rubber", "C": f"{MOD_ID}:copper_wire_lv"},
            "result": {"id": f"{MOD_ID}:mv_cable", "count": 12},
        },
        "heavy_copper_coil": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["CCC", "CIC", "CCC"],
            "key": {"C": f"{MOD_ID}:copper_wire_lv", "I": "minecraft:iron_ingot"},
            "result": {"id": f"{MOD_ID}:heavy_copper_coil", "count": 2},
        },
        "steel_casing": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["SSS", "S S", "SSS"],
            "key": {"S": f"{MOD_ID}:steel_ingot"},
            "result": {"id": f"{MOD_ID}:steel_casing", "count": 1},
        },
        "reinforced_concrete": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["GSG", "SCS", "GSG"],
            "key": {
                "G": "minecraft:gravel",
                "S": f"{MOD_ID}:steel_ingot",
                "C": "minecraft:sand",
            },
            "result": {"id": f"{MOD_ID}:reinforced_concrete", "count": 8},
        },
        "carbon_anode": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["CCC", "CCC"],
            "key": {"C": f"{MOD_ID}:coal_coke"},
            "result": {"id": f"{MOD_ID}:carbon_anode", "count": 2},
        },
        "acsr_cable": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["AAA", "SSS", "AAA"],
            "key": {"A": f"{MOD_ID}:aluminum_ingot", "S": f"{MOD_ID}:steel_ingot"},
            "result": {"id": f"{MOD_ID}:acsr_cable", "count": 8},
        },
        "engineers_wrench": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["I I", " I ", " I "],
            "key": {"I": "minecraft:iron_ingot"},
            "result": {"id": f"{MOD_ID}:engineers_wrench", "count": 1},
        },
        "multimeter": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["CGC", "IRI", "CCC"],
            "key": {
                "C": "minecraft:copper_ingot",
                "G": "minecraft:glass_pane",
                "I": "minecraft:iron_ingot",
                "R": "minecraft:redstone",
            },
            "result": {"id": f"{MOD_ID}:multimeter", "count": 1},
        },
        "engineers_goggles": {
            "type": "minecraft:crafting_shaped",
            "pattern": [" S ", "GCG"],
            "key": {
                "S": "minecraft:string",
                "G": "minecraft:glass_pane",
                "C": "minecraft:copper_ingot",
            },
            "result": {"id": f"{MOD_ID}:engineers_goggles", "count": 1},
        },
        "lubricant": {
            "type": "minecraft:crafting_shapeless",
            "ingredients": ["minecraft:slime_ball", "minecraft:coal", "minecraft:glass_bottle"],
            "result": {"id": f"{MOD_ID}:lubricant", "count": 2},
        },
        "carbon_brushes": {
            "type": "minecraft:crafting_shaped",
            "pattern": [" C ", " K "],
            "key": {"C": "minecraft:copper_ingot", "K": f"{MOD_ID}:coal_coke"},
            "result": {"id": f"{MOD_ID}:carbon_brushes", "count": 4},
        },
        "steel_bearing": {
            "type": "minecraft:crafting_shaped",
            "pattern": [" S ", "SIS", " S "],
            "key": {"S": f"{MOD_ID}:steel_ingot", "I": "minecraft:iron_nugget"},
            "result": {"id": f"{MOD_ID}:steel_bearing", "count": 4},
        },
        # --- V1 Electrical Grid Devices ---
        "coal_steam_boiler": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["III", "IBI", "FFF"],
            "key": {"I": "minecraft:iron_ingot", "B": "minecraft:bucket", "F": "minecraft:furnace"},
            "result": {"id": f"{MOD_ID}:coal_steam_boiler", "count": 1},
        },
        "alternator": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["ICI", "CSC", "ICI"],
            "key": {
                "I": "minecraft:iron_ingot",
                "C": f"{MOD_ID}:heavy_copper_coil",
                "S": "minecraft:redstone_block",
            },
            "result": {"id": f"{MOD_ID}:alternator", "count": 1},
        },
        "breaker_panel": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["ILI", "CRC", "III"],
            "key": {
                "I": "minecraft:iron_ingot",
                "L": "minecraft:lever",
                "C": f"{MOD_ID}:copper_wire_lv",
                "R": "minecraft:redstone",
            },
            "result": {"id": f"{MOD_ID}:breaker_panel", "count": 1},
        },
        "disconnect_switch": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["ILI", "C C", "III"],
            "key": {
                "I": "minecraft:iron_ingot",
                "L": "minecraft:lever",
                "C": f"{MOD_ID}:copper_wire_lv",
            },
            "result": {"id": f"{MOD_ID}:disconnect_switch", "count": 1},
        },
        "transformer_lv_mv": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["CSC", "HSH", "CSC"],
            "key": {
                "C": f"{MOD_ID}:copper_wire_lv",
                "H": f"{MOD_ID}:heavy_copper_coil",
                "S": f"{MOD_ID}:steel_ingot",
            },
            "result": {"id": f"{MOD_ID}:transformer_lv_mv", "count": 1},
        },
        "rectifier": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["SGS", "CRC", "SSS"],
            "key": {
                "S": f"{MOD_ID}:steel_ingot",
                "G": "minecraft:quartz",
                "C": f"{MOD_ID}:copper_wire_lv",
                "R": "minecraft:redstone",
            },
            "result": {"id": f"{MOD_ID}:rectifier", "count": 1},
        },
        "inverter": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["SRS", "CGC", "SHS"],
            "key": {
                "S": f"{MOD_ID}:steel_ingot",
                "R": "minecraft:redstone",
                "C": f"{MOD_ID}:copper_wire_lv",
                "G": "minecraft:quartz",
                "H": f"{MOD_ID}:heavy_copper_coil",
            },
            "result": {"id": f"{MOD_ID}:inverter", "count": 1},
        },
        "battery_bank": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["SRS", "CRC", "SIS"],
            "key": {
                "S": f"{MOD_ID}:steel_ingot",
                "R": "minecraft:redstone_block",
                "C": "minecraft:copper_ingot",
                "I": "minecraft:iron_block",
            },
            "result": {"id": f"{MOD_ID}:battery_bank", "count": 1},
        },
        "synchroscope": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["SGS", "RCR", "SSS"],
            "key": {
                "S": f"{MOD_ID}:steel_ingot",
                "G": "minecraft:compass",
                "R": "minecraft:redstone",
                "C": f"{MOD_ID}:heavy_copper_coil",
            },
            "result": {"id": f"{MOD_ID}:synchroscope", "count": 1},
        },
        "motor_controller": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["SRS", "CHC", "SQS"],
            "key": {
                "S": f"{MOD_ID}:steel_ingot",
                "R": "minecraft:repeater",
                "C": f"{MOD_ID}:copper_wire_lv",
                "H": f"{MOD_ID}:heavy_copper_coil",
                "Q": "minecraft:quartz",
            },
            "result": {"id": f"{MOD_ID}:motor_controller", "count": 1},
        },
        "lightning_arrester": {
            "type": "minecraft:crafting_shaped",
            "pattern": [" L ", " C ", " S "],
            "key": {
                "L": "minecraft:lightning_rod",
                "C": "minecraft:copper_ingot",
                "S": f"{MOD_ID}:steel_ingot",
            },
            "result": {"id": f"{MOD_ID}:lightning_arrester", "count": 2},
        },
        # --- V1 Metallurgy & Processing Machines ---
        "coke_oven": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["BBB", "B B", "BFB"],
            "key": {"B": "minecraft:bricks", "F": "minecraft:furnace"},
            "result": {"id": f"{MOD_ID}:coke_oven", "count": 1},
        },
        "blast_furnace": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["III", "BFB", "III"],
            "key": {"I": "minecraft:iron_ingot", "B": "minecraft:bricks", "F": "minecraft:blast_furnace"},
            "result": {"id": f"{MOD_ID}:blast_furnace", "count": 1},
        },
        "electric_furnace": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["ICI", "IFI", "IRI"],
            "key": {
                "I": "minecraft:iron_ingot",
                "C": f"{MOD_ID}:heavy_copper_coil",
                "F": "minecraft:furnace",
                "R": "minecraft:redstone",
            },
            "result": {"id": f"{MOD_ID}:electric_furnace", "count": 1},
        },
        "electric_crusher": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["IFI", "PCP", "IRI"],
            "key": {
                "I": "minecraft:iron_ingot",
                "F": "minecraft:flint",
                "P": "minecraft:piston",
                "C": f"{MOD_ID}:heavy_copper_coil",
                "R": "minecraft:redstone",
            },
            "result": {"id": f"{MOD_ID}:electric_crusher", "count": 1},
        },
        "ore_washer": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["IBI", "SCS", "IRI"],
            "key": {
                "I": "minecraft:iron_ingot",
                "B": "minecraft:bucket",
                "S": f"{MOD_ID}:steel_ingot",
                "C": f"{MOD_ID}:heavy_copper_coil",
                "R": "minecraft:redstone",
            },
            "result": {"id": f"{MOD_ID}:ore_washer", "count": 1},
        },
        "electric_arc_furnace": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["SKS", "HCH", "SFS"],
            "key": {
                "S": f"{MOD_ID}:steel_ingot",
                "K": f"{MOD_ID}:carbon_anode",
                "H": f"{MOD_ID}:heavy_copper_coil",
                "C": f"{MOD_ID}:steel_casing",
                "F": f"{MOD_ID}:electric_furnace",
            },
            "result": {"id": f"{MOD_ID}:electric_arc_furnace", "count": 1},
        },
        "hall_heroult_cell": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["SKS", "MCR", "SSS"],
            "key": {
                "S": f"{MOD_ID}:steel_ingot",
                "K": f"{MOD_ID}:carbon_anode",
                "M": f"{MOD_ID}:mv_cable",
                "C": f"{MOD_ID}:steel_casing",
                "R": f"{MOD_ID}:rectifier",
            },
            "result": {"id": f"{MOD_ID}:hall_heroult_cell", "count": 1},
        },
        # --- V1 Logistics & Dual Mining ---
        "powered_conveyor": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["KKK", "IRI"],
            "key": {"K": "minecraft:dried_kelp", "I": "minecraft:iron_ingot", "R": "minecraft:redstone"},
            "result": {"id": f"{MOD_ID}:powered_conveyor", "count": 6},
        },
        "conveyor_motor": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["III", "HCH", "III"],
            "key": {
                "I": "minecraft:iron_ingot",
                "H": f"{MOD_ID}:heavy_copper_coil",
                "C": f"{MOD_ID}:copper_wire_lv",
            },
            "result": {"id": f"{MOD_ID}:conveyor_motor", "count": 1},
        },
        "level_sensor": {
            "type": "minecraft:crafting_shaped",
            "pattern": [" I ", "RQR", " I "],
            "key": {"I": "minecraft:iron_ingot", "R": "minecraft:redstone", "Q": "minecraft:comparator"},
            "result": {"id": f"{MOD_ID}:level_sensor", "count": 2},
        },
        "signal_wire": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["RCR"],
            "key": {"R": "minecraft:redstone", "C": f"{MOD_ID}:copper_wire_lv"},
            "result": {"id": f"{MOD_ID}:signal_wire", "count": 8},
        },
        "filter_robot_arm": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["SS ", " HS", "RCR"],
            "key": {
                "S": f"{MOD_ID}:steel_ingot",
                "H": f"{MOD_ID}:heavy_copper_coil",
                "R": "minecraft:redstone",
                "C": "minecraft:hopper",
            },
            "result": {"id": f"{MOD_ID}:filter_robot_arm", "count": 1},
        },
        "quarry_landmark": {
            "type": "minecraft:crafting_shaped",
            "pattern": [" R ", " S ", " S "],
            "key": {"R": "minecraft:redstone_torch", "S": f"{MOD_ID}:steel_ingot"},
            "result": {"id": f"{MOD_ID}:quarry_landmark", "count": 4},
        },
        "gantry_frame": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["S S", " S ", "S S"],
            "key": {"S": f"{MOD_ID}:steel_ingot"},
            "result": {"id": f"{MOD_ID}:gantry_frame", "count": 8},
        },
        "quarry_controller": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["SMS", "DCD", "SPS"],
            "key": {
                "S": f"{MOD_ID}:steel_ingot",
                "M": f"{MOD_ID}:motor_controller",
                "D": "minecraft:diamond_pickaxe",
                "C": f"{MOD_ID}:steel_casing",
                "P": f"{MOD_ID}:heavy_copper_coil",
            },
            "result": {"id": f"{MOD_ID}:quarry_controller", "count": 1},
        },
        "deep_bore_drill": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["SCS", "HCH", " I "],
            "key": {
                "S": f"{MOD_ID}:steel_ingot",
                "C": f"{MOD_ID}:steel_casing",
                "H": f"{MOD_ID}:heavy_copper_coil",
                "I": "minecraft:iron_pickaxe",
            },
            "result": {"id": f"{MOD_ID}:deep_bore_drill", "count": 1},
        },
        # --- One-Click Prefab Industrial Multiblocks (Bulk Resource Sinks!) ---
        "industrial_crusher_3x3": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["CCC", "EME", "RRR"],
            "key": {
                "C": f"{MOD_ID}:steel_casing",
                "E": f"{MOD_ID}:electric_crusher",
                "M": f"{MOD_ID}:motor_controller",
                "R": f"{MOD_ID}:reinforced_concrete",
            },
            "result": {"id": f"{MOD_ID}:industrial_crusher_3x3", "count": 1},
        },
        "industrial_arc_furnace_3x3": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["CCC", "AHA", "RRR"],
            "key": {
                "C": f"{MOD_ID}:steel_casing",
                "A": f"{MOD_ID}:electric_arc_furnace",
                "H": f"{MOD_ID}:heavy_copper_coil",
                "R": f"{MOD_ID}:reinforced_concrete",
            },
            "result": {"id": f"{MOD_ID}:industrial_arc_furnace_3x3", "count": 1},
        },
        "industrial_arc_furnace_5x5": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["CCC", "FAF", "RRR"],
            "key": {
                "C": f"{MOD_ID}:steel_casing",
                "F": f"{MOD_ID}:industrial_arc_furnace_3x3",
                "A": f"{MOD_ID}:transformer_lv_mv",
                "R": f"{MOD_ID}:reinforced_concrete",
            },
            "result": {"id": f"{MOD_ID}:industrial_arc_furnace_5x5", "count": 1},
        },
        "aluminum_potline_5x5": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["CCC", "HRH", "AAA"],
            "key": {
                "C": f"{MOD_ID}:steel_casing",
                "H": f"{MOD_ID}:hall_heroult_cell",
                "R": f"{MOD_ID}:rectifier",
                "A": f"{MOD_ID}:aluminum_ingot",
            },
            "result": {"id": f"{MOD_ID}:aluminum_potline_5x5", "count": 1},
        },
        # --- V2 Oil, HV, 4x Leaching, Rail, Defenses, Roboports, Tools ---
        "hv_pylon": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["A A", " S ", "S S"],
            "key": {"A": f"{MOD_ID}:acsr_cable", "S": f"{MOD_ID}:steel_ingot"},
            "result": {"id": f"{MOD_ID}:hv_pylon", "count": 4},
        },
        "ehv_pylon": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["AAA", "CSC", "S S"],
            "key": {
                "A": f"{MOD_ID}:acsr_cable",
                "C": f"{MOD_ID}:steel_casing",
                "S": f"{MOD_ID}:steel_ingot",
            },
            "result": {"id": f"{MOD_ID}:ehv_pylon", "count": 2},
        },
        "vacuum_item_pipe": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["SGS", "SGS"],
            "key": {"S": f"{MOD_ID}:steel_ingot", "G": "minecraft:glass"},
            "result": {"id": f"{MOD_ID}:vacuum_item_pipe", "count": 8},
        },
        "core_sampler": {
            "type": "minecraft:crafting_shaped",
            "pattern": [" S ", " S ", " I "],
            "key": {"S": f"{MOD_ID}:steel_ingot", "I": "minecraft:iron_shovel"},
            "result": {"id": f"{MOD_ID}:core_sampler", "count": 1},
        },
        "pumpjack": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["SSS", "HCH", "S S"],
            "key": {
                "S": f"{MOD_ID}:steel_ingot",
                "H": f"{MOD_ID}:heavy_copper_coil",
                "C": f"{MOD_ID}:steel_casing",
            },
            "result": {"id": f"{MOD_ID}:pumpjack", "count": 1},
        },
        "oil_pipeline": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["SSS", "   ", "SSS"],
            "key": {"S": f"{MOD_ID}:steel_ingot"},
            "result": {"id": f"{MOD_ID}:oil_pipeline", "count": 8},
        },
        "coal_liquefaction_unit": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["SSS", "BCB", "SFS"],
            "key": {
                "S": f"{MOD_ID}:steel_ingot",
                "B": f"{MOD_ID}:coal_steam_boiler",
                "C": f"{MOD_ID}:steel_casing",
                "F": f"{MOD_ID}:electric_furnace",
            },
            "result": {"id": f"{MOD_ID}:coal_liquefaction_unit", "count": 1},
        },
        "distillation_refinery": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["ASA", "SCS", "ASA"],
            "key": {
                "A": f"{MOD_ID}:aluminum_ingot",
                "S": f"{MOD_ID}:steel_ingot",
                "C": f"{MOD_ID}:steel_casing",
            },
            "result": {"id": f"{MOD_ID}:distillation_refinery", "count": 1},
        },
        "chemical_leacher": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["AGA", "WCW", "ASA"],
            "key": {
                "A": f"{MOD_ID}:aluminum_ingot",
                "G": "minecraft:glass",
                "W": f"{MOD_ID}:ore_washer",
                "C": f"{MOD_ID}:steel_casing",
                "S": f"{MOD_ID}:sulfur",
            },
            "result": {"id": f"{MOD_ID}:chemical_leacher", "count": 1},
        },
        "automated_assembler": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["AFA", "RCR", "ASA"],
            "key": {
                "A": f"{MOD_ID}:aluminum_ingot",
                "F": f"{MOD_ID}:filter_robot_arm",
                "R": f"{MOD_ID}:rectifier",
                "C": f"{MOD_ID}:steel_casing",
                "S": "minecraft:crafting_table",
            },
            "result": {"id": f"{MOD_ID}:automated_assembler", "count": 1},
        },
        "gas_turbine": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["SAS", "HCH", "SAS"],
            "key": {
                "S": f"{MOD_ID}:steel_ingot",
                "A": f"{MOD_ID}:alternator",
                "H": f"{MOD_ID}:heavy_copper_coil",
                "C": f"{MOD_ID}:steel_casing",
            },
            "result": {"id": f"{MOD_ID}:gas_turbine", "count": 1},
        },
        "nuclear_reactor": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["RRR", "SCS", "RRR"],
            "key": {
                "R": f"{MOD_ID}:reinforced_concrete",
                "S": f"{MOD_ID}:steel_casing",
                "C": f"{MOD_ID}:coal_steam_boiler",
            },
            "result": {"id": f"{MOD_ID}:nuclear_reactor", "count": 1},
        },
        "radar_survey_tower": {
            "type": "minecraft:crafting_shaped",
            "pattern": [" A ", "ACA", "SRS"],
            "key": {
                "A": f"{MOD_ID}:aluminum_ingot",
                "C": f"{MOD_ID}:electronic_circuit",
                "S": f"{MOD_ID}:steel_casing",
                "R": "minecraft:compass",
            },
            "result": {"id": f"{MOD_ID}:radar_survey_tower", "count": 1},
        },
        "traction_substation": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["ATA", "SCS", "AAA"],
            "key": {
                "A": f"{MOD_ID}:acsr_cable",
                "T": f"{MOD_ID}:transformer_lv_mv",
                "S": f"{MOD_ID}:steel_ingot",
                "C": f"{MOD_ID}:steel_casing",
            },
            "result": {"id": f"{MOD_ID}:traction_substation", "count": 1},
        },
        "catenary_mast": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["SA ", "S  ", "S  "],
            "key": {"S": f"{MOD_ID}:steel_ingot", "A": f"{MOD_ID}:acsr_cable"},
            "result": {"id": f"{MOD_ID}:catenary_mast", "count": 6},
        },
        "ir_railroad_track": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["S S", "SWS", "S S"],
            "key": {"S": f"{MOD_ID}:steel_ingot", "W": "minecraft:oak_planks"},
            "result": {"id": f"{MOD_ID}:ir_railroad_track", "count": 16},
        },
        "electrified_fence": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["SCS", "SCS"],
            "key": {"S": f"{MOD_ID}:steel_ingot", "C": f"{MOD_ID}:copper_wire_lv"},
            "result": {"id": f"{MOD_ID}:electrified_fence", "count": 8},
        },
        "automated_turret": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["SES", "DCD", "SSS"],
            "key": {
                "S": f"{MOD_ID}:steel_ingot",
                "E": f"{MOD_ID}:electronic_circuit",
                "D": "minecraft:dispenser",
                "C": f"{MOD_ID}:steel_casing",
            },
            "result": {"id": f"{MOD_ID}:automated_turret", "count": 1},
        },
        "turret_ammo": {
            "type": "minecraft:crafting_shaped",
            "pattern": [" S ", " G ", " C "],
            "key": {
                "S": f"{MOD_ID}:steel_ingot",
                "G": "minecraft:gunpowder",
                "C": "minecraft:copper_ingot",
            },
            "result": {"id": f"{MOD_ID}:turret_ammo", "count": 16},
        },
        "roboport": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["AEA", "ECE", "SSS"],
            "key": {
                "A": f"{MOD_ID}:aluminum_ingot",
                "E": f"{MOD_ID}:electronic_circuit",
                "C": f"{MOD_ID}:steel_casing",
                "S": f"{MOD_ID}:steel_ingot",
            },
            "result": {"id": f"{MOD_ID}:roboport", "count": 1},
        },
        "charging_pad": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["CCC", "SBS", "RRR"],
            "key": {
                "C": f"{MOD_ID}:copper_wire_lv",
                "S": f"{MOD_ID}:steel_ingot",
                "B": f"{MOD_ID}:battery_bank",
                "R": f"{MOD_ID}:rectifier",
            },
            "result": {"id": f"{MOD_ID}:charging_pad", "count": 1},
        },
        "electric_drill": {
            "type": "minecraft:crafting_shaped",
            "pattern": [" SS", "HBS", "C  "],
            "key": {
                "S": f"{MOD_ID}:steel_ingot",
                "H": f"{MOD_ID}:heavy_copper_coil",
                "B": f"{MOD_ID}:battery_bank",
                "C": f"{MOD_ID}:electronic_circuit",
            },
            "result": {"id": f"{MOD_ID}:electric_drill", "count": 1},
        },
        "rubber_suit": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["R R", "RRR", "RRR"],
            "key": {"R": f"{MOD_ID}:rubber"},
            "result": {"id": f"{MOD_ID}:rubber_suit", "count": 1},
        },
        # --- V3 Space Age & Endgame ---
        "rocket_silo": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["LRL", "CSC", "RRR"],
            "key": {
                "L": f"{MOD_ID}:low_density_structure",
                "R": f"{MOD_ID}:rocket_control_unit",
                "C": f"{MOD_ID}:reinforced_concrete",
                "S": f"{MOD_ID}:steel_casing",
            },
            "result": {"id": f"{MOD_ID}:rocket_silo", "count": 1},
        },
        "earth_landing_pad": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["AAA", "RRR", "SSS"],
            "key": {
                "A": f"{MOD_ID}:aluminum_ingot",
                "R": f"{MOD_ID}:reinforced_concrete",
                "S": f"{MOD_ID}:steel_ingot",
            },
            "result": {"id": f"{MOD_ID}:earth_landing_pad", "count": 1},
        },
        "superconductor_bus": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["SSS"],
            "key": {"S": f"{MOD_ID}:superconductor_cable"},
            "result": {"id": f"{MOD_ID}:superconductor_bus", "count": 4},
        },
        "fusion_reactor": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["ITI", "SHS", "ITI"],
            "key": {
                "I": f"{MOD_ID}:iridium_ingot",
                "T": f"{MOD_ID}:titanium_ingot",
                "S": f"{MOD_ID}:superconductor_cable",
                "H": f"{MOD_ID}:helium3_canister",
            },
            "result": {"id": f"{MOD_ID}:fusion_reactor", "count": 1},
        },
        "iridium_power_armor": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["I I", "ISI", "TIT"],
            "key": {
                "I": f"{MOD_ID}:iridium_ingot",
                "T": f"{MOD_ID}:titanium_ingot",
                "S": f"{MOD_ID}:superconductor_cable",
            },
            "result": {"id": f"{MOD_ID}:iridium_power_armor", "count": 1},
        },
        # --- Vanilla Furnace Smelting Fallbacks for Crushed/Purified/Crystal/Orbital Ores ---
        "smelt_crushed_iron": {
            "type": "minecraft:smelting",
            "ingredient": f"{MOD_ID}:crushed_iron",
            "result": {"id": "minecraft:iron_ingot"},
            "experience": 0.7,
            "cookingtime": 160,
        },
        "smelt_purified_iron_dust": {
            "type": "minecraft:smelting",
            "ingredient": f"{MOD_ID}:purified_iron_dust",
            "result": {"id": "minecraft:iron_ingot"},
            "experience": 0.7,
            "cookingtime": 120,
        },
        "smelt_crystal_iron_clump": {
            "type": "minecraft:smelting",
            "ingredient": f"{MOD_ID}:crystal_iron_clump",
            "result": {"id": "minecraft:iron_ingot"},
            "experience": 0.7,
            "cookingtime": 100,
        },
        "smelt_crushed_copper": {
            "type": "minecraft:smelting",
            "ingredient": f"{MOD_ID}:crushed_copper",
            "result": {"id": "minecraft:copper_ingot"},
            "experience": 0.7,
            "cookingtime": 160,
        },
        "smelt_purified_copper_dust": {
            "type": "minecraft:smelting",
            "ingredient": f"{MOD_ID}:purified_copper_dust",
            "result": {"id": "minecraft:copper_ingot"},
            "experience": 0.7,
            "cookingtime": 120,
        },
        "smelt_crushed_gold": {
            "type": "minecraft:smelting",
            "ingredient": f"{MOD_ID}:crushed_gold",
            "result": {"id": "minecraft:gold_ingot"},
            "experience": 1.0,
            "cookingtime": 160,
        },
        "smelt_purified_gold_dust": {
            "type": "minecraft:smelting",
            "ingredient": f"{MOD_ID}:purified_gold_dust",
            "result": {"id": "minecraft:gold_ingot"},
            "experience": 1.0,
            "cookingtime": 120,
        },
        "smelt_iridium_ore": {
            "type": "minecraft:blasting",
            "ingredient": f"{MOD_ID}:iridium_ore",
            "result": {"id": f"{MOD_ID}:iridium_ingot"},
            "experience": 2.0,
            "cookingtime": 100,
        },
        "smelt_titanium_ore": {
            "type": "minecraft:blasting",
            "ingredient": f"{MOD_ID}:titanium_ore",
            "result": {"id": f"{MOD_ID}:titanium_ingot"},
            "experience": 1.5,
            "cookingtime": 100,
        },
    }

    # Automated integrity verification: every industry_reforged:* ID in recipes must exist!
    known_ids = {f"{MOD_ID}:{bid}" for bid, *_ in BLOCKS} | {
        f"{MOD_ID}:{iid}" for iid, *_ in ITEMS
    }
    for rname, recipe in recipes.items():
        res_id = recipe["result"]["id"]
        if res_id.startswith(f"{MOD_ID}:"):
            assert res_id in known_ids, f"Recipe {rname} references unknown result {res_id}"
        for k, v in recipe.get("key", {}).items():
            if isinstance(v, str) and v.startswith(f"{MOD_ID}:"):
                assert v in known_ids, f"Recipe {rname} key {k} references unknown item {v}"
        for ing in recipe.get("ingredients", []):
            if isinstance(ing, str) and ing.startswith(f"{MOD_ID}:"):
                assert ing in known_ids, f"Recipe {rname} references unknown ingredient {ing}"
        write_json(DATA / "recipe" / f"{rname}.json", recipe)

    # Emit crisp 64x64 mod/icon.png (industrial gear + golden lightning bolt)
    ir_art.write_png(MOD_DIR / "icon.png", ir_art.build_mod_icon_64x64())

    verify_assets()

    print(
        f"Generated & verified {len(BLOCKS)} blocks (custom 3D models + items/*.json), "
        f"{len(ITEMS)} items (bespoke 16x16 icons + items/*.json), "
        f"{len(shared_textures)} shared material textures, {len(fluid_tints)} fluids, "
        f"1 creative tab, {len(recipes)} recipes, and 64x64 mod/icon.png under {MOD_DIR}"
    )


def verify_assets() -> None:
    """Strict self-check mirroring Horizon 26.3 client item/model/texture/path rules."""
    # 1. Verify 1:1 parity with Rust ALL_BLOCKS / ALL_ITEMS in mod/src/world/mod.rs
    world_rs = (MOD_DIR / "src" / "world" / "mod.rs").read_text(encoding="utf-8")
    m_blocks = re.search(r"pub const ALL_BLOCKS:\s*&\[&str\]\s*=\s*&\[(.*?)\];", world_rs, re.S)
    m_items = re.search(r"pub const ALL_ITEMS:\s*&\[&str\]\s*=\s*&\[(.*?)\];", world_rs, re.S)
    assert m_blocks and m_items, "Could not parse ALL_BLOCKS / ALL_ITEMS from mod/src/world/mod.rs"
    rust_blocks = re.findall(r'"([a-z0-9_]+)"', m_blocks.group(1))
    rust_items = re.findall(r'"([a-z0-9_]+)"', m_items.group(1))
    py_blocks = [b[0] for b in BLOCKS]
    py_items = [i[0] for i in ITEMS]
    assert set(rust_blocks) == set(py_blocks), f"Block mismatch: {set(rust_blocks) ^ set(py_blocks)}"
    assert set(rust_items) == set(py_items), f"Item mismatch: {set(rust_items) ^ set(py_items)}"

    def check_png(path: Path) -> None:
        assert path.exists(), f"Missing texture PNG: {path}"
        data = path.read_bytes()
        assert data.startswith(b"\x89PNG\r\n\x1a\n"), f"Invalid PNG header: {path}"

    def check_model_ref(model_ref: str) -> None:
        assert model_ref.startswith(f"{MOD_ID}:"), f"Expected {MOD_ID}: model ref, got {model_ref}"
        rel = model_ref.split(":", 1)[1]
        model_path = ASSETS / "models" / f"{rel}.json"
        assert model_path.exists(), f"Missing model JSON {model_path} for ref {model_ref}"
        doc = json.loads(model_path.read_text(encoding="utf-8"))
        textures: dict[str, str] = doc.get("textures", {})
        if rel.startswith("block/"):
            assert "particle" in textures, f"Block model {model_path} missing 'particle' texture"
        for slot, target in textures.items():
            if target.startswith("#"):
                assert target[1:] in textures, f"Unresolved texture slot ref {target} in {model_path}"
            elif target.startswith(f"{MOD_ID}:"):
                tex_rel = target.split(":", 1)[1]
                check_png(ASSETS / "textures" / f"{tex_rel}.png")
        for elem in doc.get("elements", []):
            fr, to = elem["from"], elem["to"]
            for i in range(3):
                assert -16 <= fr[i] < to[i] <= 32, f"Invalid element bounds {fr}->{to} in {model_path}"
            for face_name, face_def in elem["faces"].items():
                tref = face_def["texture"]
                assert tref.startswith("#") and tref[1:] in textures, (
                    f"Element face {face_name} uses undefined texture {tref} in {model_path}"
                )

    # 2. Every block & item MUST have assets/<mod>/items/<id>.json pointing to a valid model
    for bid in py_blocks:
        item_def_path = ASSETS / "items" / f"{bid}.json"
        assert item_def_path.exists(), f"Missing 26.3 client item def: {item_def_path}"
        item_def = json.loads(item_def_path.read_text(encoding="utf-8"))
        assert item_def["model"]["type"] == "minecraft:model"
        check_model_ref(item_def["model"]["model"])

        bs_path = ASSETS / "blockstates" / f"{bid}.json"
        bs = json.loads(bs_path.read_text(encoding="utf-8"))
        for v in bs["variants"].values():
            check_model_ref(v["model"])

    for iid in py_items:
        item_def_path = ASSETS / "items" / f"{iid}.json"
        assert item_def_path.exists(), f"Missing 26.3 client item def: {item_def_path}"
        item_def = json.loads(item_def_path.read_text(encoding="utf-8"))
        assert item_def["model"]["type"] == "minecraft:model"
        check_model_ref(item_def["model"]["model"])

    # 3. Verify every file path under mod/assets/ and mod/data/ matches Horizon's check_path rules
    part_re = re.compile(r"^[a-z0-9_.-]+$")
    for top in ("assets", "data"):
        for p in (MOD_DIR / top).rglob("*"):
            if p.is_file():
                rel = p.relative_to(MOD_DIR).as_posix()
                parts = rel.split("/")
                assert len(parts) >= 3, f"Path too shallow: {rel}"
                for part in parts:
                    assert part and not part.endswith(".") and part_re.match(part), (
                        f"Invalid Horizon content path: {rel}"
                    )

    check_png(MOD_DIR / "icon.png")


if __name__ == "__main__":
    main()

