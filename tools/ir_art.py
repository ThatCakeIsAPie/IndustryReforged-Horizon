#!/usr/bin/env python3
"""Procedural pixel-art texture & icon synthesizer for Industry Reforged.

Pure Python standard library (zero external dependencies). Produces crisp 16x16
block faces, shared industrial material sheets, 49 distinct hand-crafted 16x16
item icons, and a 64x64 mod icon PNG.
"""

from __future__ import annotations

import math
import struct
import zlib
from pathlib import Path

RGBA = tuple[int, int, int, int]
RGB = tuple[int, int, int]
Grid = list[list[RGBA]]


def write_png(path: Path, pixels: Grid) -> None:
    """Writes an arbitrary WxH RGBA PNG using pure Python stdlib."""
    height = len(pixels)
    width = len(pixels[0]) if height else 0
    assert width > 0 and height > 0, f"Invalid PNG dimensions {width}x{height} for {path}"
    raw = bytearray()
    for y in range(height):
        raw.append(0)
        row = pixels[y]
        assert len(row) == width
        for r, g, b, a in row:
            raw.extend((r & 0xFF, g & 0xFF, b & 0xFF, a & 0xFF))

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


def clamp(v: int) -> int:
    return 0 if v < 0 else (255 if v > 255 else v)


def shade(c: RGB, delta: int, a: int = 255) -> RGBA:
    return (clamp(c[0] + delta), clamp(c[1] + delta), clamp(c[2] + delta), a)


def rgba(c: RGB, a: int = 255) -> RGBA:
    return (c[0], c[1], c[2], a)


def blank(w: int = 16, h: int = 16, fill: RGBA = (0, 0, 0, 0)) -> Grid:
    return [[fill for _ in range(w)] for _ in range(h)]


def rect(g: Grid, x0: int, y0: int, x1: int, y1: int, color: RGBA) -> None:
    h, w = len(g), len(g[0])
    for y in range(max(0, y0), min(h, y1)):
        for x in range(max(0, x0), min(w, x1)):
            g[y][x] = color


def border(g: Grid, x0: int, y0: int, x1: int, y1: int, color: RGBA) -> None:
    for x in range(x0, x1):
        if 0 <= y0 < len(g) and 0 <= x < len(g[0]):
            g[y0][x] = color
        if 0 <= y1 - 1 < len(g) and 0 <= x < len(g[0]):
            g[y1 - 1][x] = color
    for y in range(y0, y1):
        if 0 <= y < len(g) and 0 <= x0 < len(g[0]):
            g[y][x0] = color
        if 0 <= y < len(g) and 0 <= x1 - 1 < len(g[0]):
            g[y][x1 - 1] = color


def px(g: Grid, x: int, y: int, color: RGBA) -> None:
    if 0 <= y < len(g) and 0 <= x < len(g[0]):
        g[y][x] = color


def metal_plate(base: RGB, rivets: bool = True, noise_amp: int = 7) -> Grid:
    """Brushed industrial metal plate with beveled top-left rim & optional corner rivets."""
    g = blank(16, 16, rgba(base))
    for y in range(16):
        for x in range(16):
            # Subtle deterministic metallic grain
            h = ((x * 37 + y * 91 + (x ^ y) * 19) % (noise_amp * 2 + 1)) - noise_amp
            g[y][x] = shade(base, h)
    # Dark outer edge + bright top-left bevel
    border(g, 0, 0, 16, 16, shade(base, -42))
    for i in range(1, 15):
        g[1][i] = shade(base, 26)
        g[i][1] = shade(base, 22)
        g[14][i] = shade(base, -22)
        g[i][14] = shade(base, -20)
    if rivets:
        for rx, ry in [(2, 2), (13, 2), (2, 13), (13, 13)]:
            g[ry][rx] = shade(base, -48)
            if rx + 1 < 15:
                g[ry][rx + 1] = shade(base, 18)
    return g


def draw_hazard_band(g: Grid, y0: int, y1: int, yellow: RGB = (238, 192, 36), black: RGB = (34, 36, 40)) -> None:
    for y in range(y0, y1):
        for x in range(1, 15):
            g[y][x] = rgba(yellow if ((x + y) // 2) % 2 == 0 else black)


def draw_vents(g: Grid, x0: int, y0: int, x1: int, y1: int, base: RGB) -> None:
    for y in range(y0, y1):
        c = shade(base, -55) if (y - y0) % 2 == 0 else shade(base, 16)
        for x in range(x0, x1):
            g[y][x] = c


def draw_window(g: Grid, x0: int, y0: int, x1: int, y1: int, glow: RGB, core: RGB | None = None) -> None:
    border(g, x0 - 1, y0 - 1, x1 + 1, y1 + 1, (28, 30, 35, 255))
    core_rgb = core or (min(255, glow[0] + 60), min(255, glow[1] + 60), min(255, glow[2] + 60))
    for y in range(y0, y1):
        for x in range(x0, x1):
            edge = x in (x0, x1 - 1) or y in (y0, y1 - 1)
            g[y][x] = shade(glow, -25) if edge else rgba(core_rgb if (x + y) % 3 == 0 else glow)


def draw_copper_coils(g: Grid, x0: int, y0: int, x1: int, y1: int, copper: RGB = (218, 118, 52)) -> None:
    for y in range(y0, y1):
        for x in range(x0, x1):
            if (y - y0) % 2 == 0:
                g[y][x] = shade(copper, 24 if (x % 4 in (1, 2)) else 0)
            else:
                g[y][x] = shade(copper, -42)


# ---------------------------------------------------------------------------
# Shared material textures (reused cleanly across 3D model sub-parts)
# ---------------------------------------------------------------------------
def build_shared_block_textures() -> dict[str, Grid]:
    tex: dict[str, Grid] = {}

    # Dark riveted steel chassis
    tex["mat_steel_dark"] = metal_plate((62, 68, 76), rivets=True, noise_amp=5)
    tex["mat_steel_mid"] = metal_plate((104, 112, 124), rivets=True, noise_amp=6)
    tex["mat_steel_light"] = metal_plate((146, 154, 166), rivets=True, noise_amp=6)
    tex["mat_titanium"] = metal_plate((168, 178, 198), rivets=True, noise_amp=5)
    tex["mat_concrete"] = metal_plate((130, 132, 126), rivets=False, noise_amp=14)

    # Copper winding & bare copper
    g = blank(16, 16, (195, 102, 46, 255))
    draw_copper_coils(g, 0, 0, 16, 16, (218, 118, 54))
    border(g, 0, 0, 16, 16, (125, 62, 24, 255))
    tex["mat_copper_coil"] = g

    g = metal_plate((214, 118, 58), rivets=False, noise_amp=8)
    tex["mat_copper_solid"] = g

    # Yellow-black industrial hazard stripes
    g = blank(16, 16, (34, 36, 40, 255))
    for y in range(16):
        for x in range(16):
            g[y][x] = (238, 192, 34, 255) if ((x + y) // 3) % 2 == 0 else (34, 36, 40, 255)
    border(g, 0, 0, 16, 16, (24, 24, 28, 255))
    tex["mat_hazard"] = g

    # Ceramic / porcelain HV insulator (ribbed white-blue)
    g = blank(16, 16, (214, 226, 236, 255))
    for y in range(16):
        c = (232, 242, 250, 255) if y % 3 == 0 else ((168, 190, 206, 255) if y % 3 == 1 else (120, 146, 166, 255))
        for x in range(16):
            g[y][x] = c
    tex["mat_insulator"] = g

    # Gold / EHV insulator
    g = blank(16, 16, (238, 196, 62, 255))
    for y in range(16):
        c = (250, 224, 105, 255) if y % 3 == 0 else ((204, 152, 36, 255) if y % 3 == 1 else (142, 98, 22, 255))
        for x in range(16):
            g[y][x] = c
    tex["mat_insulator_gold"] = g

    # Graphite carbon electrode
    tex["mat_graphite"] = metal_plate((42, 44, 48), rivets=False, noise_amp=6)

    # Insulated rubber jacket (dark charcoal with subtle sheen)
    g = metal_plate((38, 40, 46), rivets=False, noise_amp=4)
    for x in range(16):
        g[4][x] = (64, 68, 76, 255)
        g[11][x] = (24, 26, 30, 255)
    tex["mat_rubber"] = g

    # Glowing energy & process materials
    for name, glow, core in [
        ("mat_glow_orange", (242, 118, 28), (255, 212, 85)),
        ("mat_glow_cyan", (52, 215, 248), (195, 250, 255)),
        ("mat_glow_arc", (95, 175, 255), (225, 245, 255)),
        ("mat_glow_green", (65, 228, 95), (185, 255, 165)),
        ("mat_glow_acid", (162, 232, 45), (222, 255, 120)),
        ("mat_glow_red", (232, 52, 48), (255, 155, 125)),
        ("mat_glow_yellow", (248, 215, 48), (255, 248, 168)),
        ("mat_water", (46, 138, 224), (118, 202, 252)),
        ("mat_molten_al", (210, 222, 236), (245, 250, 255)),
    ]:
        g = blank(16, 16, rgba(glow))
        for y in range(16):
            for x in range(16):
                d = ((x - 7.5) ** 2 + (y - 7.5) ** 2) ** 0.5
                if d < 4.5:
                    g[y][x] = rgba(core)
                elif (x + y * 2) % 4 == 0:
                    g[y][x] = shade(glow, 22)
                else:
                    g[y][x] = shade(glow, -12 if d > 6.5 else 0)
        tex[name] = g

    # Red industrial brick (Coke Oven / Blast Furnace)
    g = blank(16, 16, (148, 78, 62, 255))
    for y in range(16):
        mortar_y = (y % 4 == 0)
        offset = 0 if (y // 4) % 2 == 0 else 4
        for x in range(16):
            if mortar_y or ((x + offset) % 8 == 0):
                g[y][x] = (178, 172, 162, 255)
            else:
                h = ((x * 23 + y * 41) % 19) - 9
                g[y][x] = shade((146, 74, 58), h)
    tex["mat_brick"] = g

    # Conveyor rubber belt with yellow chevron arrow
    g = blank(16, 16, (44, 48, 54, 255))
    for y in range(16):
        for x in range(16):
            g[y][x] = (34, 38, 44, 255) if y % 4 == 0 else (52, 56, 64, 255)
    for i in range(5):
        px(g, 7 - i, 4 + i, (242, 198, 42, 255))
        px(g, 8 + i, 4 + i, (242, 198, 42, 255))
        px(g, 7 - i, 5 + i, (204, 152, 24, 255))
        px(g, 8 + i, 5 + i, (204, 152, 24, 255))
        px(g, 7 - i, 10 + i, (242, 198, 42, 255))
        px(g, 8 + i, 10 + i, (242, 198, 42, 255))
    tex["mat_belt_top"] = g

    # Rocket fuselage white & booster orange
    g = metal_plate((232, 236, 244), rivets=True, noise_amp=4)
    rect(g, 1, 7, 15, 9, (225, 78, 38, 255))
    tex["mat_rocket_white"] = g
    tex["mat_rocket_orange"] = metal_plate((228, 92, 36), rivets=True, noise_amp=5)

    # Glass / pneumatic tube wall
    g = metal_plate((118, 198, 218), rivets=False, noise_amp=4)
    for i in range(2, 14):
        px(g, i, i, (215, 248, 255, 255))
        if i + 2 < 15:
            px(g, i, i + 2, (182, 236, 248, 255))
    tex["mat_glass_tube"] = g

    # Industrial landing pad 'H' top surface
    g = metal_plate((96, 102, 110), rivets=False, noise_amp=8)
    border(g, 1, 1, 15, 15, (238, 194, 38, 255))
    rect(g, 4, 3, 6, 13, (242, 202, 46, 255))
    rect(g, 10, 3, 12, 13, (242, 202, 46, 255))
    rect(g, 6, 7, 10, 9, (242, 202, 46, 255))
    tex["mat_landing_top"] = g

    # Cooling louver vent side
    g = metal_plate((86, 94, 106), rivets=True, noise_amp=5)
    draw_vents(g, 3, 3, 13, 13, (86, 94, 106))
    tex["mat_vents"] = g

    # Wood/concrete rail tie
    tex["mat_tie"] = metal_plate((96, 72, 54), rivets=False, noise_amp=10)

    return tex


# ---------------------------------------------------------------------------
# Per-block signature front/primary 16x16 face textures (58 unique designs!)
# ---------------------------------------------------------------------------
def build_block_face_texture(bid: str, base: RGB, accent: RGB) -> Grid:
    g = metal_plate(base, rivets=True, noise_amp=6)

    if bid == "alternator":
        draw_copper_coils(g, 3, 3, 13, 13, accent)
        border(g, 2, 2, 14, 14, (45, 48, 54, 255))
        rect(g, 6, 6, 10, 10, (175, 182, 192, 255))
        rect(g, 7, 7, 9, 9, (52, 58, 66, 255))
    elif bid == "coal_steam_boiler":
        draw_vents(g, 3, 2, 13, 6, base)
        draw_window(g, 3, 7, 13, 14, (242, 112, 26), (255, 224, 92))
        for x in (5, 8, 10):
            rect(g, x, 7, x + 1, 14, (36, 36, 40, 255))
    elif bid == "copper_wire_lv":
        g = metal_plate((188, 102, 48), rivets=False, noise_amp=6)
        rect(g, 0, 5, 16, 11, (228, 134, 68, 255))
        rect(g, 0, 6, 16, 8, (248, 178, 112, 255))
    elif bid == "mv_cable":
        g = metal_plate((38, 42, 48), rivets=False, noise_amp=4)
        rect(g, 0, 6, 16, 10, (232, 182, 36, 255))
        for x in range(0, 16, 4):
            rect(g, x, 6, x + 2, 10, (32, 34, 38, 255))
    elif bid == "transformer_lv_mv":
        draw_vents(g, 2, 3, 14, 13, base)
        draw_copper_coils(g, 5, 4, 11, 12, (228, 148, 44))
        px(g, 7, 2, (245, 212, 48, 255))
        px(g, 8, 2, (245, 212, 48, 255))
    elif bid == "rectifier":
        # AC -> DC glowing cyan diode bars
        draw_window(g, 3, 3, 13, 10, (48, 198, 240), (185, 246, 255))
        rect(g, 3, 11, 7, 14, (224, 58, 52, 255))  # + red
        rect(g, 9, 11, 13, 14, (48, 125, 232, 255))  # - blue
    elif bid == "inverter":
        # DC -> AC amber sine wave screen
        rect(g, 2, 2, 14, 11, (26, 32, 38, 255))
        for x, y in [(3, 6), (4, 5), (5, 4), (6, 5), (7, 6), (8, 7), (9, 8), (10, 7), (11, 6), (12, 5)]:
            px(g, x, y, (248, 185, 48, 255))
            px(g, x, y + 1, (215, 132, 28, 255))
        draw_vents(g, 3, 12, 13, 14, base)
    elif bid == "battery_bank":
        # 4 glowing green battery charge bars
        rect(g, 2, 2, 14, 14, (32, 38, 42, 255))
        for bx in (3, 6, 9, 11):
            rect(g, bx, 4, bx + 2, 13, (56, 214, 102, 255))
            rect(g, bx, 4, bx + 2, 6, (175, 252, 195, 255))
    elif bid == "synchroscope":
        # Circular analog phase dial
        rect(g, 2, 2, 14, 14, (28, 34, 42, 255))
        for y in range(3, 13):
            for x in range(3, 13):
                d = (x - 7.5) ** 2 + (y - 7.5) ** 2
                if d <= 20:
                    g[y][x] = (212, 245, 238, 255) if d <= 14 else (65, 195, 185, 255)
        # Needle pointing up-right
        for i in range(4):
            px(g, 8 + i, 7 - i, (224, 48, 48, 255))
        px(g, 7, 8, (32, 36, 42, 255))
        px(g, 8, 8, (32, 36, 42, 255))
    elif bid == "breaker_panel":
        rect(g, 2, 2, 14, 14, (58, 64, 72, 255))
        for row_y in (4, 9):
            for bx in (3, 6, 9, 11):
                rect(g, bx, row_y, bx + 2, row_y + 3, (30, 32, 36, 255))
                px(g, bx, row_y, (58, 214, 82, 255))
                px(g, bx + 1, row_y + 2, (224, 54, 48, 255))
    elif bid == "disconnect_switch":
        draw_hazard_band(g, 2, 5)
        rect(g, 3, 6, 13, 13, (46, 50, 56, 255))
        rect(g, 6, 7, 10, 12, (226, 48, 44, 255))
        rect(g, 7, 8, 9, 10, (255, 155, 140, 255))
    elif bid == "motor_controller":
        # Digital VFD frequency screen + keypad
        draw_window(g, 3, 3, 13, 8, (42, 185, 238), (175, 242, 255))
        for kx in (4, 7, 10):
            px(g, kx, 10, (232, 236, 242, 255))
            px(g, kx, 12, (62, 212, 112, 255) if kx == 4 else (228, 68, 58, 255))
    elif bid == "lightning_arrester":
        g = metal_plate((182, 198, 212), rivets=False, noise_amp=4)
        for y in (3, 6, 9, 12):
            rect(g, 2, y, 14, y + 2, (112, 215, 252, 255))
    elif bid == "electric_crusher":
        draw_hazard_band(g, 11, 14)
        rect(g, 3, 3, 13, 10, (34, 38, 44, 255))
        # Interlocking crusher teeth
        for x in range(4, 12, 2):
            rect(g, x, 4, x + 1, 7, (195, 205, 216, 255))
            rect(g, x + 1, 7, x + 2, 10, (165, 174, 186, 255))
    elif bid == "ore_washer":
        draw_window(g, 3, 3, 13, 11, (48, 148, 236), (165, 224, 255))
        rect(g, 2, 12, 14, 14, (54, 112, 178, 255))
    elif bid == "electric_furnace":
        draw_window(g, 3, 4, 13, 12, (246, 122, 32), (255, 228, 102))
        for y in (6, 9):
            rect(g, 3, y, 13, y + 1, (168, 52, 24, 255))
        px(g, 12, 2, (65, 232, 105, 255))
    elif bid == "coke_oven":
        g = build_shared_block_textures()["mat_brick"]
        draw_window(g, 4, 5, 12, 13, (238, 116, 28), (255, 206, 78))
        border(g, 3, 4, 13, 14, (52, 48, 46, 255))
    elif bid == "blast_furnace":
        draw_window(g, 3, 6, 13, 13, (250, 146, 36), (255, 238, 135))
        rect(g, 2, 2, 14, 5, (62, 66, 72, 255))
        for x in (4, 8, 11):
            rect(g, x, 6, x + 1, 13, (56, 52, 50, 255))
    elif bid == "electric_arc_furnace":
        draw_window(g, 3, 5, 13, 12, (98, 176, 255), (235, 248, 255))
        for ex in (4, 7, 10):
            rect(g, ex, 2, ex + 2, 6, (44, 46, 52, 255))
    elif bid == "hall_heroult_cell":
        rect(g, 2, 3, 14, 7, (44, 48, 56, 255))
        draw_window(g, 3, 8, 13, 13, (206, 218, 236), (246, 250, 255))
        for x in (4, 8, 11):
            rect(g, x, 3, x + 1, 9, (34, 36, 40, 255))
    elif bid == "powered_conveyor":
        g = build_shared_block_textures()["mat_belt_top"]
    elif bid == "conveyor_motor":
        draw_copper_coils(g, 3, 4, 13, 12, (228, 162, 46))
        rect(g, 6, 6, 10, 10, (58, 64, 72, 255))
    elif bid == "level_sensor":
        # Bright green optical sensor eye
        rect(g, 3, 3, 13, 13, (36, 42, 48, 255))
        draw_window(g, 5, 5, 11, 11, (65, 232, 125), (205, 255, 215))
    elif bid == "signal_wire":
        g = metal_plate((42, 48, 54), rivets=False, noise_amp=4)
        rect(g, 0, 6, 16, 10, (68, 228, 126, 255))
        rect(g, 6, 0, 10, 16, (68, 228, 126, 255))
    elif bid == "filter_robot_arm":
        draw_hazard_band(g, 11, 14)
        rect(g, 5, 3, 11, 10, (238, 186, 42, 255))
        rect(g, 7, 5, 9, 8, (42, 46, 52, 255))
    elif bid == "quarry_controller":
        draw_hazard_band(g, 11, 14)
        rect(g, 2, 2, 14, 10, (24, 32, 38, 255))
        border(g, 4, 4, 12, 9, (242, 194, 42, 255))
        rect(g, 7, 3, 9, 10, (72, 224, 132, 255))
        rect(g, 3, 6, 13, 7, (72, 224, 132, 255))
        px(g, 7, 6, (242, 68, 56, 255))
        px(g, 8, 6, (242, 68, 56, 255))
    elif bid == "quarry_landmark":
        g = build_shared_block_textures()["mat_glow_red"]
        border(g, 0, 0, 16, 16, (128, 24, 24, 255))
    elif bid == "gantry_frame":
        g = metal_plate((68, 74, 82), rivets=False, noise_amp=5)
        draw_hazard_band(g, 0, 3)
        draw_hazard_band(g, 13, 16)
    elif bid == "deep_bore_drill":
        draw_hazard_band(g, 2, 5)
        for y in range(6, 14):
            w = max(1, (14 - y) // 2)
            rect(g, 8 - w, y, 8 + w, y + 1, (228, 146, 44, 255) if y % 2 == 0 else (188, 196, 206, 255))
    elif bid == "steel_casing":
        # Crisp bolted structural steel machine frame
        g = metal_plate((102, 112, 124), rivets=True, noise_amp=6)
        border(g, 3, 3, 13, 13, (64, 72, 82, 255))
        border(g, 4, 4, 12, 12, (144, 156, 170, 255))
        for i in range(5, 11):
            px(g, i, i, (82, 92, 104, 255))
            px(g, 15 - i, i, (82, 92, 104, 255))
    elif bid == "reinforced_concrete":
        g = metal_plate((126, 128, 124), rivets=False, noise_amp=14)
        rect(g, 0, 7, 16, 8, (88, 90, 86, 255))
        rect(g, 7, 0, 8, 16, (88, 90, 86, 255))
        for x, y in [(3, 3), (12, 3), (3, 12), (12, 12)]:
            px(g, x, y, (68, 70, 72, 255))
    elif bid == "industrial_crusher_3x3":
        draw_hazard_band(g, 12, 15)
        rect(g, 2, 2, 14, 11, (44, 48, 56, 255))
        for x in (4, 7, 10):
            rect(g, x, 3, x + 2, 10, (238, 186, 46, 255))
            rect(g, x, 6, x + 2, 8, (186, 196, 210, 255))
    elif bid == "industrial_arc_furnace_3x3":
        draw_hazard_band(g, 12, 15)
        draw_window(g, 3, 3, 13, 10, (112, 188, 255), (235, 248, 255))
        for x in (4, 7, 10):
            rect(g, x, 1, x + 2, 5, (38, 40, 46, 255))
    elif bid == "industrial_arc_furnace_5x5":
        draw_hazard_band(g, 12, 15)
        draw_window(g, 2, 2, 14, 11, (82, 208, 255), (242, 252, 255))
        for x in (3, 7, 11):
            rect(g, x, 1, x + 2, 6, (32, 36, 42, 255))
    elif bid == "aluminum_potline_5x5":
        draw_window(g, 2, 5, 14, 12, (218, 232, 248), (248, 252, 255))
        rect(g, 2, 2, 14, 4, (58, 198, 240, 255))
        for x in (3, 6, 9, 12):
            rect(g, x, 4, x + 1, 10, (38, 42, 48, 255))
    elif bid == "hv_pylon":
        g = metal_plate((138, 148, 162), rivets=False, noise_amp=5)
        rect(g, 2, 6, 14, 10, (165, 224, 255, 255))
    elif bid == "ehv_pylon":
        g = metal_plate((118, 128, 144), rivets=False, noise_amp=5)
        rect(g, 2, 6, 14, 10, (246, 212, 68, 255))
    elif bid == "vacuum_item_pipe":
        g = build_shared_block_textures()["mat_glass_tube"]
    elif bid == "pumpjack":
        draw_hazard_band(g, 11, 14)
        rect(g, 3, 3, 13, 10, (36, 38, 44, 255))
        rect(g, 5, 4, 11, 9, (228, 166, 38, 255))
    elif bid == "oil_pipeline":
        g = metal_plate((52, 56, 62), rivets=False, noise_amp=5)
        rect(g, 0, 6, 16, 10, (226, 148, 36, 255))
    elif bid == "coal_liquefaction_unit":
        draw_window(g, 3, 3, 7, 13, (214, 126, 34), (255, 206, 95))
        draw_window(g, 9, 3, 13, 13, (64, 52, 46), (138, 92, 52))
    elif bid == "distillation_refinery":
        # 3 distinct color bands: fuel gold, mid orange, crude dark
        rect(g, 3, 2, 13, 6, (242, 194, 46, 255))
        rect(g, 3, 6, 13, 10, (224, 124, 38, 255))
        rect(g, 3, 10, 13, 14, (46, 42, 40, 255))
        border(g, 2, 2, 14, 14, (58, 64, 72, 255))
    elif bid == "radar_survey_tower":
        draw_window(g, 3, 3, 13, 13, (48, 218, 128), (185, 255, 212))
        border(g, 5, 5, 11, 11, (26, 118, 64, 255))
        px(g, 8, 8, (255, 255, 255, 255))
    elif bid == "chemical_leacher":
        draw_window(g, 3, 3, 13, 13, (168, 236, 48), (226, 255, 138))
    elif bid == "automated_assembler":
        draw_window(g, 3, 3, 13, 10, (72, 205, 245), (210, 248, 255))
        rect(g, 4, 11, 12, 14, (238, 186, 46, 255))
    elif bid == "gas_turbine":
        draw_window(g, 3, 3, 13, 13, (242, 128, 34), (255, 216, 104))
        for i in range(4, 12):
            px(g, i, i, (52, 56, 62, 255))
            px(g, 15 - i, i, (52, 56, 62, 255))
    elif bid == "nuclear_reactor":
        draw_hazard_band(g, 1, 4)
        draw_window(g, 4, 5, 12, 13, (96, 242, 82), (212, 255, 195))
    elif bid == "traction_substation":
        draw_hazard_band(g, 11, 14)
        draw_copper_coils(g, 3, 3, 13, 10, (242, 174, 42))
    elif bid == "catenary_mast":
        g = metal_plate((124, 132, 144), rivets=False, noise_amp=5)
        rect(g, 5, 0, 11, 16, (224, 130, 52, 255))
    elif bid == "ir_railroad_track":
        g = build_shared_block_textures()["mat_tie"]
        rect(g, 2, 0, 5, 16, (176, 184, 194, 255))
        rect(g, 11, 0, 14, 16, (176, 184, 194, 255))
        rect(g, 7, 0, 9, 16, (226, 136, 58, 255))
    elif bid == "electrified_fence":
        g = metal_plate((102, 110, 120), rivets=False, noise_amp=4)
        for y in (3, 7, 11):
            rect(g, 0, y, 16, y + 2, (250, 218, 48, 255))
    elif bid == "automated_turret":
        draw_hazard_band(g, 11, 14)
        rect(g, 3, 3, 13, 10, (44, 48, 54, 255))
        draw_window(g, 6, 5, 10, 8, (238, 56, 48), (255, 185, 170))
    elif bid == "roboport":
        draw_window(g, 3, 3, 13, 10, (74, 218, 248), (212, 250, 255))
        rect(g, 3, 11, 13, 14, (238, 192, 42, 255))
    elif bid == "charging_pad":
        rect(g, 2, 2, 14, 14, (36, 42, 48, 255))
        draw_window(g, 4, 4, 12, 12, (62, 232, 128), (198, 255, 216))
        # Lightning bolt inside pad
        for x, y in [(8, 5), (7, 6), (7, 7), (8, 7), (9, 7), (8, 8), (7, 9), (7, 10)]:
            px(g, x, y, (255, 242, 92, 255))
    elif bid == "rocket_silo":
        draw_hazard_band(g, 2, 5)
        draw_hazard_band(g, 11, 14)
        rect(g, 4, 5, 12, 11, (228, 92, 38, 255))
        rect(g, 6, 6, 10, 10, (236, 240, 246, 255))
    elif bid == "earth_landing_pad":
        g = build_shared_block_textures()["mat_landing_top"]
    elif bid == "fusion_reactor":
        draw_window(g, 3, 3, 13, 13, (96, 212, 255), (235, 250, 255))
        border(g, 5, 5, 11, 11, (165, 125, 255, 255))
    elif bid == "superconductor_bus":
        g = metal_plate((58, 78, 112), rivets=False, noise_amp=4)
        rect(g, 0, 5, 16, 11, (98, 238, 255, 255))
        rect(g, 0, 7, 16, 9, (228, 252, 255, 255))
    else:
        draw_window(g, 4, 4, 12, 12, accent)

    return g


# ---------------------------------------------------------------------------
# Hand-crafted 16x16 pixel-art item sprite templates (49 distinct icons!)
# ---------------------------------------------------------------------------
SPRITES: dict[str, list[str]] = {
    "crushed_ore": [
        "................",
        "................",
        "......oooo......",
        "....ooSSppo.....",
        "...oSSpppppo....",
        "..oSppSSppppo...",
        "..opppppSSppo...",
        "..oppSSpppppo...",
        "..oppppSSpppo...",
        "...oppppppddo...",
        "...oSSppddddo...",
        "....oodddddo....",
        ".....oooooo.....",
        "................",
        "................",
        "................",
    ],
    "dust": [
        "................",
        "................",
        "................",
        ".......oo.......",
        ".....ooSSoo.....",
        "....oSSppppo....",
        "...oSppSSpppo...",
        "..oSppppppdddo..",
        "..opSSppppdddo..",
        ".oSppppSSpddddo.",
        ".oppppppppddddo.",
        "..oooooooooooo..",
        "................",
        "................",
        "................",
        "................",
    ],
    "crystal": [
        "................",
        ".......oo.......",
        "......oSSo......",
        "...oo.oSpo.oo...",
        "..oSSooSpooSSo..",
        "..oSpooSpooSpo..",
        "..oSppSSppSppo..",
        "...opppSSpppo...",
        "...oSppppppdo...",
        "....opppppdo....",
        "....opppdddo....",
        ".....opdddo.....",
        "......oooo......",
        "................",
        "................",
        "................",
    ],
    "orbital_ore": [
        "................",
        ".....oooooo.....",
        "...ooDDDDDSoo...",
        "..oDDSSDDDppDo..",
        "..oDDSpDDDppDo..",
        ".oDDDDDDDDDDSSo.",
        ".oDDppDDDDDDpSo.",
        ".oDDppDDDppDDDo.",
        "..oDDDDDDppDDo..",
        "..oDSSDpDDDDDo..",
        "...ooDDDDDDoo...",
        ".....oooooo.....",
        "................",
        "................",
        "................",
        "................",
    ],
    "ingot": [
        "................",
        "................",
        "................",
        "......ooooooo...",
        "....ooSSSSSSpo..",
        "...oSSSSSSppppo.",
        "..oSSpppppppddo.",
        "..oppppppppdddo.",
        "..oppppppdddddo.",
        "..opppppdddddo..",
        "...odddddddoo...",
        "....ooooooo.....",
        "................",
        "................",
        "................",
        "................",
    ],
    "coke": [
        "................",
        "................",
        ".....oooooo.....",
        "...ooSSppppo....",
        "..oSSppddpppo...",
        "..opppddSSppo...",
        "..opSSpppddpo...",
        "..oppddpppddo...",
        "...opppddppdo...",
        "...oddddppddo...",
        "....oodddddo....",
        "......ooooo.....",
        "................",
        "................",
        "................",
        "................",
    ],
    "anode": [
        "................",
        "......oooo......",
        "......oCCo......",
        "......oCCo......",
        "....oooooooo....",
        "....oSSppddo....",
        "....oSSppddo....",
        "....oSpppddo....",
        "....oSpppddo....",
        "....oSpppddo....",
        "....oSpppddo....",
        "....oSpppddo....",
        "....oSppdddo....",
        "....oooooooo....",
        "................",
        "................",
    ],
    "rubber": [
        "................",
        "................",
        "................",
        "....ooooooooo...",
        "...oSSSSSSSSpo..",
        "..oSSppppppppdo.",
        "..oSpppppppppdo.",
        "..oSpppppppppdo.",
        "..oSSppppppdddo.",
        "...odddddddddo..",
        "....ooooooooo...",
        "................",
        "................",
        "................",
        "................",
        "................",
    ],
    "plastic": [
        "................",
        "................",
        "....ooooooooo...",
        "...oSSSSSSSSSo..",
        "...oSSpppppppo..",
        "..oSSppppppppo..",
        "..oSppppSSpppo..",
        "..oSpppSSppppdo.",
        "..oSppSSppppddo.",
        "..oppppppppdddo.",
        "..opppppppddddo.",
        "...ooooooooooo..",
        "................",
        "................",
        "................",
        "................",
    ],
    "lds": [
        "................",
        "................",
        "..oooooooooooo..",
        "..oSSppCCppSSo..",
        "..oSppCCCCppSo..",
        "..opCCppppCCpo..",
        "..oCCppSSppCCo..",
        "..oCCppSSppCCo..",
        "..opCCppppCCpo..",
        "..oSppCCCCppSo..",
        "..oSSppCCppSSo..",
        "..oooooooooooo..",
        "................",
        "................",
        "................",
        "................",
    ],
    "scrap": [
        "................",
        "....ooo.........",
        "...oSSpo..ooo...",
        "....oSSpooSSpo..",
        "..oooSSpppSppo..",
        ".oSSppppppppo...",
        "..ooooddppddo...",
        "....ooSSpppddo..",
        "...oSSpddppddo..",
        "...opddoooodo...",
        "....ooo...oo....",
        "................",
        "................",
        "................",
        "................",
        "................",
    ],
    "coil": [
        "................",
        "................",
        "...oooooooooo...",
        "..oDDSSSSSSDDoo.",
        "..oDDppppppDDo..",
        "...oSSppppddo...",
        "...oSSppppddo...",
        "...oSSppppddo...",
        "...oSSppppddo...",
        "...oSSppppddo...",
        "..oDDppppppDDo..",
        "..oDDddddddDDo..",
        "...oooooooooo...",
        "................",
        "................",
        "................",
    ],
    "cable": [
        "................",
        "................",
        "....oooooooo....",
        "...oSSSSSSSSo...",
        "..oSSooDDooSSo..",
        "..oSooDDDDooSo..",
        "..oSoDppppDoSo..",
        "..oSoDppppDoSo..",
        "..oSooDDDDooSo..",
        "..oSSooDDooSSo..",
        "...oSSppppddo...",
        "....oooooooo....",
        "..........oo....",
        "...........oo...",
        "................",
        "................",
    ],
    "brushes": [
        "................",
        "....oo....oo....",
        "...oCCo..oCCo...",
        "...oCCo..oCCo...",
        "..oCCo....oCCo..",
        "..oooo....oooo..",
        ".oSSpdo..oSSpdo.",
        ".oSSpdo..oSSpdo.",
        ".oSppdo..oSppdo.",
        ".oSppdo..oSppdo.",
        ".oSpddo..oSpddo.",
        "..oooo....oooo..",
        "................",
        "................",
        "................",
        "................",
    ],
    "bearing": [
        "................",
        "................",
        ".....oooooo.....",
        "...ooSSppSSoo...",
        "..oSSooSSooSSo..",
        "..oSoSppppSoSo..",
        ".oSSoSpooSpSSSo.",
        ".oSoSp....pSoSo.",
        ".oSoSp....pSoSo.",
        ".oSSoSpooSpSSSo.",
        "..oSoSppppSoSo..",
        "..oSSooSSooSSo..",
        "...ooSSddSSoo...",
        ".....oooooo.....",
        "................",
        "................",
    ],
    "lubricant": [
        "................",
        "..........ooo...",
        ".........oSSo...",
        "........oSpo....",
        ".....oooooo.....",
        "....oDDSSDDoo...",
        "....oDDppDDo....",
        "...oSSppppddo...",
        "...oSSppppddo...",
        "...oSppSSppdo...",
        "...oSppSSppdo...",
        "...oSppppppdo...",
        "...oSpppppddo...",
        "....oooooooo....",
        "................",
        "................",
    ],
    "ammo": [
        "................",
        "................",
        "...oo..oo..oo...",
        "..oSSooSSooSSo..",
        "..oSSooSSooSSo..",
        "..oCCooCCooCCo..",
        "..oCCooCCooCCo..",
        "..oCCooCCooCCo..",
        "..oCCooCCooCCo..",
        "..oCCooCCooCCo..",
        "..oDDooDDooDDo..",
        "..oooooooooooo..",
        "................",
        "................",
        "................",
        "................",
    ],
    "fuel_rod": [
        "................",
        "......oooo......",
        ".....oDDDDoo....",
        ".....oDppDDo....",
        ".....oSSppo.....",
        ".....oSSppo.....",
        ".....oSpppo.....",
        ".....oSSppo.....",
        ".....oSpppo.....",
        ".....oSSppo.....",
        ".....oSSppo.....",
        ".....oDppDDo....",
        ".....oDDDDoo....",
        "......oooo......",
        "................",
        "................",
    ],
    "circuit": [
        "................",
        "................",
        "..oooooooooooo..",
        "..oCCppppppCCo..",
        "..opppDDDDpppo..",
        "..opCCDDDDCCpo..",
        "..opppDDDDpppo..",
        "..opCCDDDDCCpo..",
        "..opppDDDDpppo..",
        "..oppppppppppo..",
        "..oCCoCCoCCoCo..",
        "..oooooooooooo..",
        "................",
        "................",
        "................",
        "................",
    ],
    "rcu": [
        "................",
        "....oooooooo....",
        "...oDDSSSSDDoo..",
        "..oDDppppppDDo..",
        "..oDpCCCCCCpDo..",
        "..oDpCSSSSCpDo..",
        "..oDpCSSSSCpDo..",
        "..oDpCCCCCCpDo..",
        "..oDDppRRppDDo..",
        "..oDDppGGppDDo..",
        "...oGGooooGGo...",
        "....oooooooo....",
        "................",
        "................",
        "................",
        "................",
    ],
    "module_speed": [
        "................",
        "....oooooooo....",
        "...oSSppppddo...",
        "..oSSppppppddo..",
        "..oSpSSppSSpdo..",
        "..oSppSSppSSdo..",
        "..oSpppSSppSdo..",
        "..oSppSSppSSdo..",
        "..oSpSSppSSpdo..",
        "..oSSppppppddo..",
        "...oDDCCDDCCo...",
        "....oooooooo....",
        "................",
        "................",
        "................",
        "................",
    ],
    "module_eff": [
        "................",
        "....oooooooo....",
        "...oSSppppddo...",
        "..oSSppppppddo..",
        "..oSppppSSppdo..",
        "..oSpppSSSSpdo..",
        "..oSppSSpSSpdo..",
        "..oSppSSppSpdo..",
        "..oSpppSSpppdo..",
        "..oSSppppppddo..",
        "...oDDCCDDCCo...",
        "....oooooooo....",
        "................",
        "................",
        "................",
        "................",
    ],
    "module_oc": [
        "................",
        "....oooooooo....",
        "...oSSppppddo...",
        "..oSSppppppddo..",
        "..oSppppSSppdo..",
        "..oSpppSSpppdo..",
        "..oSppSSSSSpdo..",
        "..oSppppSSppdo..",
        "..oSpppSSpppdo..",
        "..oSSppppppddo..",
        "...oDDCCDDCCo...",
        "....oooooooo....",
        "................",
        "................",
        "................",
        "................",
    ],
    "canister": [
        "................",
        "......oooo......",
        ".....oDDDDoo....",
        "....ooSSSSoo....",
        "...oDDppppDDo...",
        "...oDpSSSSpDo...",
        "...oDpSppSpDo...",
        "...oDpSppSpDo...",
        "...oDpSppSpDo...",
        "...oDpSSSSpDo...",
        "...oDDppppDDo...",
        "...oDDDDDDDDo...",
        "....oooooooo....",
        "................",
        "................",
        "................",
    ],
    "satellite": [
        "................",
        "................",
        "......oooo......",
        ".oooo.oSSo.oooo.",
        "oCCCCooSSooCCCCo",
        "oCpCCoSDDSoCCpCo",
        "oCCCCoSDDSoCCCCo",
        "oCpCCoSDDSoCCpCo",
        "oCCCCooSSooCCCCo",
        ".oooo..oo..oooo.",
        "......oSSo......",
        ".....oSSSSo.....",
        "......oooo......",
        "................",
        "................",
        "................",
    ],
    "wrench": [
        "................",
        "..........oo....",
        ".........oSSo...",
        "........oSSo.oo.",
        "........oSppoSSo",
        "........oSppSSo.",
        ".......oSSpppo..",
        "......oSSppo....",
        ".....oCCppo.....",
        "....oCCpDo......",
        "...oCCpDo.......",
        "..oCCpDo........",
        "..oCpDo.........",
        "...ooo..........",
        "................",
        "................",
    ],
    "multimeter": [
        "................",
        "....oo....oo....",
        "...oRRo..oDDo...",
        "....oRo..oDo....",
        "...oooooooooo...",
        "...oSSppppddo...",
        "...oSpGGGGpdo...",
        "...oSpGGGGpdo...",
        "...oSSppppddo...",
        "...oSppDDppdo...",
        "...oSpDRRDpdo...",
        "...oSppDDppdo...",
        "...oSSppppddo...",
        "....oooooooo....",
        "................",
        "................",
    ],
    "core_sampler": [
        "................",
        "...oooooooooo...",
        "...oCCSSSSCCo...",
        "....oooSSooo....",
        "......oSSo......",
        ".....oCCSSo.....",
        "......oSSo......",
        "......oSpo......",
        ".....oSSpo......",
        "......oSpo......",
        ".....oSSpo......",
        "......oSpo......",
        ".......oo.......",
        ".......oo.......",
        "................",
        "................",
    ],
    "drill": [
        "................",
        "................",
        "............oo..",
        "..........ooSSo.",
        "....ooooooSSpo..",
        "...oSSSSSSppoo..",
        "..oSSpCCpppDo...",
        "..oSSpCCpppDo...",
        "...ooDDDDDDo....",
        "....oDDoo.......",
        "...oDDDo........",
        "...oCCDo........",
        "....ooo.........",
        "................",
        "................",
        "................",
    ],
    "chainsaw": [
        "................",
        "................",
        "................",
        ".........ooooo..",
        ".......ooSSSSSo.",
        "..oooooSSppppSSo",
        ".oCCCCoSSppppSSo",
        ".oCooCoSSppppSSo",
        ".oCCCCooSSSSSSo.",
        ".oCCCCo.oooooo..",
        "..oooo..........",
        "................",
        "................",
        "................",
        "................",
        "................",
    ],
    "goggles": [
        "................",
        "................",
        "................",
        "................",
        "..oooo....oooo..",
        ".oCCpCooooCpCCo.",
        "oDpSSpDDDDpSSpDo",
        "oDpSSppCCppSSpDo",
        "oDpSppD..DpSppDo",
        ".oCCCCo..oCCCCo.",
        "..oooo....oooo..",
        "................",
        "................",
        "................",
        "................",
        "................",
    ],
    "suit": [
        "................",
        "...ooo....ooo...",
        "..oSSpo..opSSo..",
        ".oSSppoooooppSo.",
        ".oSppDDDDDDppSo.",
        ".oSppSSppSSppSo.",
        "..ooopDDDDpooo..",
        "....opSSpppo....",
        "....opDDDDpo....",
        "....opSSpppo....",
        "....opSSpppo....",
        "....opppddpo....",
        "....oooooooo....",
        "................",
        "................",
        "................",
    ],
    "jetpack": [
        "................",
        "...ooo....ooo...",
        "..oSSpo..oSSpo..",
        "..oSppooooSppo..",
        "..oSpCCDDCCppo..",
        "..oSpCCDDCCppo..",
        "..oSpppppppppo..",
        "..oSpppooppppo..",
        "..oSpppooppppo..",
        "..oDDDo..oDDDo..",
        "..oCCCo..oCCCo..",
        "...oCo....oCo...",
        "....o......o....",
        "................",
        "................",
        "................",
    ],
    "armor": [
        "................",
        "..oooo....oooo..",
        ".oSSppo..oppSSo.",
        ".oSpppoooopppSo.",
        ".oSppSSppSSppSo.",
        ".oSppSpCCpSppSo.",
        "..ooopCCCCpooo..",
        "....opSpCSpo....",
        "....opSSpppo....",
        "....opSSpppo....",
        "....opSpppDo....",
        "....opppppDo....",
        ".....oooooo.....",
        "................",
        "................",
        "................",
    ],
    "personal_roboport": [
        "................",
        "...o........o...",
        "...o...oo...o...",
        "...o..oYYo..o...",
        "..oooooooooooo..",
        "..oSSppppppddo..",
        "..oSpCCCCCCpdo..",
        "..oSpCSSSSCpdo..",
        "..oSpCCCCCCpdo..",
        "..oSSppppppddo..",
        "..oDDppppppDDo..",
        "..oooooooooooo..",
        "................",
        "................",
        "................",
        "................",
    ],
}


# Per-item sprite selection + custom color roles:
# (sprite_key, primary_rgb, secondary_rgb, accent_rgb)
ITEM_ART_SPEC: dict[str, tuple[str, RGB, RGB, RGB]] = {
    # Crushed ores
    "crushed_iron": ("crushed_ore", (176, 146, 126), (226, 206, 192), (96, 82, 74)),
    "crushed_copper": ("crushed_ore", (212, 118, 66), (86, 198, 162), (124, 62, 34)),
    "crushed_gold": ("crushed_ore", (236, 192, 42), (255, 242, 142), (146, 108, 22)),
    # Purified dusts & powders
    "purified_iron_dust": ("dust", (204, 198, 196), (242, 240, 238), (126, 122, 122)),
    "purified_copper_dust": ("dust", (232, 134, 68), (255, 196, 132), (146, 72, 32)),
    "purified_gold_dust": ("dust", (248, 212, 56), (255, 248, 168), (164, 126, 24)),
    "raw_clay_dust": ("dust", (156, 164, 182), (198, 206, 222), (96, 102, 116)),
    "alumina_powder": ("dust", (232, 238, 246), (252, 254, 255), (168, 178, 192)),
    "sulfur": ("dust", (238, 218, 48), (255, 248, 142), (162, 142, 24)),
    # 4x Leaching crystal clumps
    "crystal_iron_clump": ("crystal", (192, 212, 232), (242, 250, 255), (104, 128, 152)),
    "crystal_copper_clump": ("crystal", (234, 142, 74), (126, 242, 206), (138, 72, 34)),
    "crystal_gold_clump": ("crystal", (250, 216, 52), (255, 252, 196), (164, 124, 22)),
    # Orbital ores
    "iridium_ore": ("orbital_ore", (158, 178, 242), (228, 242, 255), (56, 58, 72)),
    "titanium_ore": ("orbital_ore", (174, 184, 202), (232, 240, 252), (62, 64, 72)),
    # Ingots & carbon/plates
    "coal_coke": ("coke", (56, 60, 68), (112, 118, 130), (30, 32, 36)),
    "carbon_anode": ("anode", (48, 52, 58), (92, 98, 108), (222, 124, 58)),
    "steel_ingot": ("ingot", (112, 122, 136), (186, 198, 214), (62, 68, 78)),
    "aluminum_ingot": ("ingot", (206, 218, 232), (248, 252, 255), (132, 144, 158)),
    "iridium_ingot": ("ingot", (166, 188, 245), (235, 244, 255), (96, 112, 168)),
    "titanium_ingot": ("ingot", (176, 186, 204), (234, 242, 255), (102, 110, 126)),
    "rubber": ("rubber", (54, 56, 62), (96, 100, 108), (30, 32, 36)),
    "plastic_sheet": ("plastic", (222, 234, 246), (250, 254, 255), (156, 176, 196)),
    "low_density_structure": ("lds", (206, 216, 228), (245, 250, 255), (226, 148, 48)),
    "iron_scrap": ("scrap", (148, 136, 126), (194, 182, 170), (92, 82, 74)),
    # Coils, cables & mechanical components
    "heavy_copper_coil": ("coil", (218, 118, 52), (248, 176, 104), (82, 88, 98)),
    "acsr_cable": ("cable", (202, 214, 228), (242, 248, 255), (92, 98, 110)),
    "superconductor_cable": ("cable", (62, 224, 252), (222, 252, 255), (48, 92, 148)),
    "carbon_brushes": ("brushes", (52, 56, 62), (102, 108, 118), (224, 128, 58)),
    "steel_bearing": ("bearing", (142, 152, 166), (232, 240, 250), (74, 82, 92)),
    "lubricant": ("lubricant", (228, 186, 44), (255, 236, 126), (112, 122, 136)),
    "turret_ammo": ("ammo", (172, 180, 190), (228, 236, 244), (224, 168, 48)),
    "uranium_fuel_rod": ("fuel_rod", (82, 234, 68), (196, 255, 164), (76, 84, 92)),
    # Electronics, modules & space
    "electronic_circuit": ("circuit", (42, 142, 68), (82, 192, 106), (238, 196, 52)),
    "rocket_control_unit": ("rcu", (52, 118, 192), (162, 246, 212), (62, 218, 156)),
    "speed_module": ("module_speed", (52, 148, 238), (236, 248, 255), (236, 192, 48)),
    "efficiency_module": ("module_eff", (48, 196, 98), (224, 255, 232), (236, 192, 48)),
    "overclock_module": ("module_oc", (226, 62, 54), (255, 224, 82), (236, 192, 48)),
    "helium3_canister": ("canister", (78, 196, 252), (218, 248, 255), (96, 108, 124)),
    "orbital_survey_satellite": ("satellite", (188, 198, 214), (236, 244, 255), (46, 122, 228)),
    # Handheld tools
    "engineers_wrench": ("wrench", (156, 166, 178), (226, 234, 244), (236, 146, 38)),
    "multimeter": ("multimeter", (236, 186, 36), (255, 230, 108), (68, 224, 122)),
    "core_sampler": ("core_sampler", (134, 144, 156), (214, 224, 236), (236, 168, 42)),
    "electric_drill": ("drill", (136, 146, 158), (218, 228, 240), (56, 208, 246)),
    "electric_chainsaw": ("chainsaw", (166, 174, 186), (228, 236, 246), (236, 124, 34)),
    # Wearables & backpacks
    "engineers_goggles": ("goggles", (96, 212, 252), (196, 246, 255), (198, 142, 56)),
    "rubber_suit": ("suit", (236, 194, 38), (255, 232, 108), (46, 50, 56)),
    "electric_jetpack": ("jetpack", (128, 142, 160), (206, 220, 236), (62, 222, 252)),
    "iridium_power_armor": ("armor", (156, 178, 232), (224, 236, 255), (68, 234, 255)),
    "personal_roboport": ("personal_roboport", (96, 114, 136), (192, 246, 255), (62, 212, 246)),
}


def build_item_texture(iid: str) -> Grid:
    sprite_key, primary, secondary, accent = ITEM_ART_SPEC[iid]
    rows = SPRITES[sprite_key]
    assert len(rows) == 16 and all(len(r) == 16 for r in rows), f"Bad sprite {sprite_key}"

    palette: dict[str, RGBA] = {
        ".": (0, 0, 0, 0),
        "o": (26, 28, 34, 255),
        "p": rgba(primary),
        "S": rgba(secondary),
        "d": shade(primary, -42),
        "C": rgba(accent),
        "D": (58, 64, 74, 255),
        "R": (228, 52, 48, 255),
        "G": (64, 226, 118, 255),
        "Y": (246, 206, 44, 255),
    }

    g = blank(16, 16, (0, 0, 0, 0))
    for y, row in enumerate(rows):
        for x, ch in enumerate(row):
            g[y][x] = palette[ch]
    return g


def build_mod_icon_64x64() -> Grid:
    """Crisp 64x64 industrial gear + golden lightning bolt badge for mod/icon.png."""
    w, h = 64, 64
    g = blank(w, h, (34, 42, 54, 255))

    # Riveted dark steel frame
    for y in range(h):
        for x in range(w):
            grain = ((x * 29 + y * 53) % 11) - 5
            g[y][x] = shade((36, 44, 56), grain)
    border(g, 0, 0, 64, 64, (16, 20, 26, 255))
    border(g, 1, 1, 63, 63, (16, 20, 26, 255))
    border(g, 2, 2, 62, 62, (78, 92, 112, 255))
    for rx, ry in [(6, 6), (55, 6), (6, 55), (55, 55)]:
        rect(g, rx, ry, rx + 3, ry + 3, (108, 122, 142, 255))
        px(g, rx + 2, ry + 2, (22, 26, 34, 255))

    # Metallic industrial gear ring
    cx, cy = 31.5, 31.5
    for y in range(h):
        for x in range(w):
            dx, dy = x - cx, y - cy
            r = math.hypot(dx, dy)
            ang = math.atan2(dy, dx)
            tooth = math.cos(ang * 8.0) > 0.25
            outer = 24.5 if tooth else 19.5
            if 11.5 <= r <= outer:
                # Metallic shading by vertical highlight
                delta = int((cy - y) * 1.1)
                c = shade((142, 154, 172), delta)
                if r > outer - 1.5 or r < 12.8:
                    c = (24, 28, 36, 255)
                g[y][x] = c

    # Glowing amber-gold lightning bolt in center
    bolt_pts = [
        (34, 11), (22, 33), (31, 33), (27, 53), (43, 29), (33, 29), (38, 11)
    ]

    def point_in_poly(px_: float, py_: float, poly: list[tuple[int, int]]) -> bool:
        inside = False
        n = len(poly)
        for i in range(n):
            x1, y1 = poly[i]
            x2, y2 = poly[(i + 1) % n]
            if ((y1 > py_) != (y2 > py_)) and (px_ < (x2 - x1) * (py_ - y1) / (y2 - y1 + 1e-9) + x1):
                inside = not inside
        return inside

    for y in range(9, 56):
        for x in range(18, 47):
            if point_in_poly(x + 0.5, y + 0.5, bolt_pts):
                # Check if on boundary for dark outline
                edge = any(
                    not point_in_poly(x + 0.5 + ox, y + 0.5 + oy, bolt_pts)
                    for ox, oy in [(-1.3, 0), (1.3, 0), (0, -1.3), (0, 1.3)]
                )
                if edge:
                    g[y][x] = (42, 26, 12, 255)
                else:
                    g[y][x] = (255, 224, 72, 255) if y < 30 else (242, 168, 32, 255)

    return g
