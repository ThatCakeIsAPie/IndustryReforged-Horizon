#!/usr/bin/env python3
"""Generates clean procedural 16x16 color-coded programmer art PNGs, blockstates,
models, en_us.json, Horizon 0.2 block/item/fluid declarations, crafting recipes,
and loot tables under mod/assets/industry_reforged/ and mod/data/industry_reforged/."""

import json
import os
import struct
import zlib
from pathlib import Path

MOD_ID = "industry_reforged"
ROOT = Path(__file__).resolve().parent.parent
MOD_DIR = ROOT / "mod"
ASSETS = MOD_DIR / "assets" / MOD_ID
DATA = MOD_DIR / "data" / MOD_ID


def write_png_16x16(path: Path, pixels: list[list[tuple[int, int, int, int]]]) -> None:
    """Writes a 16x16 RGBA PNG using pure Python stdlib (no Pillow required)."""
    width, height = 16, 16
    raw = bytearray()
    for y in range(height):
        raw.append(0)  # filter type 0 (None)
        for x in range(width):
            r, g, b, a = pixels[y][x]
            raw.extend((r, g, b, a))

    def chunk(tag: bytes, data: bytes) -> bytes:
        crc = zlib.crc32(tag + data) & 0xFFFFFFFF
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", crc)

    ihdr = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    png = (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", ihdr)
        + chunk(b"IDAT", zlib.compress(bytes(raw), 9))
        + chunk(b"IEND", b"")
    )
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(png)


def make_block_texture(
    base: tuple[int, int, int],
    accent: tuple[int, int, int],
    pattern: str,
) -> list[list[tuple[int, int, int, int]]]:
    br, bg, bb = base
    ar, ag, ab = accent
    dark = (max(0, br - 35), max(0, bg - 35), max(0, bb - 35), 255)
    light = (min(255, br + 28), min(255, bg + 28), min(255, bb + 28), 255)
    base_rgba = (br, bg, bb, 255)
    accent_rgba = (ar, ag, ab, 255)

    grid = [[base_rgba for _ in range(16)] for _ in range(16)]

    # Industrial riveted bezel border
    for i in range(16):
        grid[0][i] = dark
        grid[15][i] = dark
        grid[i][0] = dark
        grid[i][15] = dark
    for i in range(1, 15):
        grid[1][i] = light
        grid[i][1] = light
    # Corner rivets
    for y, x in [(2, 2), (2, 13), (13, 2), (13, 13)]:
        grid[y][x] = dark

    if pattern == "coil":
        for y in range(4, 12, 2):
            for x in range(4, 12):
                grid[y][x] = accent_rgba
    elif pattern == "wire":
        for y in range(6, 10):
            for x in range(0, 16):
                grid[y][x] = accent_rgba
        for y in range(0, 16):
            for x in range(6, 10):
                grid[y][x] = accent_rgba
    elif pattern == "breaker":
        for x in (4, 7, 10, 12):
            for y in range(4, 12):
                grid[y][x] = accent_rgba if y < 8 else (200, 45, 45, 255)
    elif pattern == "hazard":
        for y in range(3, 13):
            for x in range(3, 13):
                if ((x + y) // 2) % 2 == 0:
                    grid[y][x] = accent_rgba
                else:
                    grid[y][x] = (35, 35, 38, 255)
    elif pattern == "furnace":
        for y in range(5, 13):
            for x in range(4, 12):
                grid[y][x] = accent_rgba if y > 8 else (45, 45, 50, 255)
    elif pattern == "conveyor":
        for y in range(2, 14):
            for x in range(2, 14):
                grid[y][x] = (48, 52, 58, 255) if y % 3 != 0 else accent_rgba
        # Chevron arrow
        for i in range(4):
            grid[6 + i][4 + i] = (230, 195, 45, 255)
            grid[6 + i][11 - i] = (230, 195, 45, 255)
    elif pattern == "gantry":
        for y in range(2, 14):
            for x in range(2, 14):
                if x == y or x + y == 15 or x in (2, 13) or y in (2, 13):
                    grid[y][x] = accent_rgba
                else:
                    grid[y][x] = (0, 0, 0, 0)
    elif pattern == "dc_cell":
        for y in range(4, 12):
            for x in range(3, 13):
                grid[y][x] = accent_rgba if (x % 3 == 0) else (65, 95, 125, 255)
    else:  # "plate"
        for y in range(5, 11):
            for x in range(5, 11):
                grid[y][x] = accent_rgba

    return grid


def make_item_texture(
    primary: tuple[int, int, int],
    secondary: tuple[int, int, int],
    shape: str,
) -> list[list[tuple[int, int, int, int]]]:
    pr, pg, pb = primary
    sr, sg, sb = secondary
    p = (pr, pg, pb, 255)
    s = (sr, sg, sb, 255)
    outline = (max(0, pr - 55), max(0, pg - 55), max(0, pb - 55), 255)
    grid = [[(0, 0, 0, 0) for _ in range(16)] for _ in range(16)]

    if shape == "ingot":
        for y in range(5, 11):
            for x in range(3, 13):
                if y in (5, 10) or x in (3, 12):
                    grid[y][x] = outline
                elif y == 6:
                    grid[y][x] = s
                else:
                    grid[y][x] = p
    elif shape == "dust":
        pts = [
            (7, 5), (8, 5),
            (6, 6), (7, 6), (8, 6), (9, 6),
            (5, 7), (6, 7), (7, 7), (8, 7), (9, 7), (10, 7),
            (4, 8), (5, 8), (6, 8), (7, 8), (8, 8), (9, 8), (10, 8), (11, 8),
            (5, 9), (6, 9), (7, 9), (8, 9), (9, 9), (10, 9),
            (6, 10), (7, 10), (8, 10), (9, 10),
        ]
        for x, y in pts:
            grid[y][x] = s if (x + y) % 3 == 0 else p
    elif shape == "tool":
        for i in range(3, 13):
            grid[15 - i][i] = p
            if i + 1 < 15:
                grid[15 - i][i + 1] = outline
        for y in range(2, 6):
            for x in range(10, 14):
                grid[y][x] = s
    elif shape == "goggles":
        for y in range(6, 11):
            for x in range(2, 7):
                grid[y][x] = s if (3 <= x <= 5 and 7 <= y <= 9) else p
            for x in range(9, 14):
                grid[y][x] = s if (10 <= x <= 12 and 7 <= y <= 9) else p
        grid[7][7] = p
        grid[7][8] = p
    else:  # "part"
        for y in range(4, 12):
            for x in range(4, 12):
                dist = (x - 7.5) ** 2 + (y - 7.5) ** 2
                if 6 <= dist <= 18:
                    grid[y][x] = p
                elif dist < 6:
                    grid[y][x] = s

    return grid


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
]


def write_json(path: Path, data: object) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")


def main() -> None:
    lang: dict[str, str] = {
        f"itemGroup.{MOD_ID}": "Industry Reforged",
        f"fluid.{MOD_ID}.steam": "Industrial Steam",
    }

    pickaxe_blocks: list[str] = []

    for bid, name, base, accent, pattern, template, hardness in BLOCKS:
        lang[f"block.{MOD_ID}.{bid}"] = name
        pickaxe_blocks.append(f"{MOD_ID}:{bid}")

        # 16x16 procedural block texture
        write_png_16x16(
            ASSETS / "textures" / "block" / f"{bid}.png",
            make_block_texture(base, accent, pattern),
        )
        # Blockstate, block model, and block-item model
        write_json(
            ASSETS / "blockstates" / f"{bid}.json",
            {"variants": {"": {"model": f"{MOD_ID}:block/{bid}"}}},
        )
        write_json(
            ASSETS / "models" / "block" / f"{bid}.json",
            {
                "parent": "minecraft:block/cube_all",
                "textures": {"all": f"{MOD_ID}:block/{bid}"},
            },
        )
        write_json(
            ASSETS / "models" / "item" / f"{bid}.json",
            {"parent": f"{MOD_ID}:block/{bid}"},
        )
        # Horizon 0.2 block declaration
        write_json(
            DATA / "horizon" / "block" / f"{bid}.json",
            {
                "template": template,
                "properties": {"hardness": hardness},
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

    for iid, name, primary, secondary, shape in ITEMS:
        lang[f"item.{MOD_ID}.{iid}"] = name
        write_png_16x16(
            ASSETS / "textures" / "item" / f"{iid}.png",
            make_item_texture(primary, secondary, shape),
        )
        write_json(
            ASSETS / "models" / "item" / f"{iid}.json",
            {
                "parent": "minecraft:item/generated",
                "textures": {"layer0": f"{MOD_ID}:item/{iid}"},
            },
        )
        write_json(
            DATA / "horizon" / "item" / f"{iid}.json",
            {"template": "minecraft:iron_ingot"},
        )

    # Language file
    write_json(ASSETS / "lang" / "en_us.json", lang)

    # Mineable pickaxe tag
    write_json(
        MOD_DIR / "data" / "minecraft" / "tags" / "block" / "mineable" / "pickaxe.json",
        {"replace": False, "values": pickaxe_blocks},
    )

    # Core V1 vanilla crafting recipes
    recipes = {
        "copper_wire_lv": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["CCC"],
            "key": {"C": "minecraft:copper_ingot"},
            "result": {"id": f"{MOD_ID}:copper_wire_lv", "count": 6},
        },
        "heavy_copper_coil": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["CCC", "CIC", "CCC"],
            "key": {
                "C": f"{MOD_ID}:copper_wire_lv",
                "I": "minecraft:iron_ingot",
            },
            "result": {"id": f"{MOD_ID}:heavy_copper_coil", "count": 2},
        },
        "steel_casing": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["SSS", "S S", "SSS"],
            "key": {"S": f"{MOD_ID}:steel_ingot"},
            "result": {"id": f"{MOD_ID}:steel_casing", "count": 1},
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
        "coal_steam_boiler": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["III", "IBI", "FFF"],
            "key": {
                "I": "minecraft:iron_ingot",
                "B": "minecraft:bucket",
                "F": "minecraft:furnace",
            },
            "result": {"id": f"{MOD_ID}:coal_steam_boiler", "count": 1},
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
        "acsr_cable": {
            "type": "minecraft:crafting_shaped",
            "pattern": ["AAA", "SSS", "AAA"],
            "key": {
                "A": f"{MOD_ID}:aluminum_ingot",
                "S": f"{MOD_ID}:steel_ingot",
            },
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
    }

    for rname, recipe in recipes.items():
        write_json(DATA / "recipe" / f"{rname}.json", recipe)

    print(
        f"Generated {len(BLOCKS)} blocks, {len(ITEMS)} items, and {len(recipes)} recipes under {MOD_DIR}"
    )


if __name__ == "__main__":
    main()
