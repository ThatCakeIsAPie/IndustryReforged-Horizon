#!/usr/bin/env python3
"""Preliminary custom 3D cuboid block model definitions for Industry Reforged.

Produces Minecraft 26.3 / Horizon cuboid JSON models (`models/block/<id>.json`)
inheriting `minecraft:block/block` so every block renders with distinct 3D
industrial silhouettes in-world, in hand, and in the Creative Tab.
"""

from __future__ import annotations

from typing import Any

MOD_ID = "industry_reforged"

DIRS = ("north", "south", "east", "west", "up", "down")


def tex(name: str) -> str:
    return f"{MOD_ID}:block/{name}"


def box(
    fr: list[float],
    to: list[float],
    default_tex: str,
    overrides: dict[str, str] | None = None,
    full_uv_faces: set[str] | None = None,
) -> dict[str, Any]:
    """Builds a valid cuboid element with optional per-face texture and full-UV overrides."""
    assert len(fr) == 3 and len(to) == 3
    for i in range(3):
        assert fr[i] < to[i], f"Degenerate box axis {i}: {fr} -> {to}"
    ov = overrides or {}
    fuv = full_uv_faces or set()
    faces: dict[str, Any] = {}
    for d in DIRS:
        slot = ov.get(d, default_tex)
        if not slot.startswith("#"):
            slot = f"#{slot}"
        face: dict[str, Any] = {"texture": slot}
        if d in fuv:
            face["uv"] = [0, 0, 16, 16]
        faces[d] = face
    return {"from": fr, "to": to, "faces": faces}


def model_doc(
    textures: dict[str, str],
    elements: list[dict[str, Any]],
    gui_scale: float | None = None,
    gui_translate: list[float] | None = None,
) -> dict[str, Any]:
    assert "particle" in textures, "Every block model must define 'particle'"
    doc: dict[str, Any] = {
        "parent": "minecraft:block/block",
        "textures": textures,
        "elements": elements,
    }
    if gui_scale is not None or gui_translate is not None:
        s = gui_scale if gui_scale is not None else 0.625
        t = gui_translate if gui_translate is not None else [0, 0, 0]
        doc["display"] = {
            "gui": {
                "rotation": [30, 225, 0],
                "translation": t,
                "scale": [s, s, s],
            }
        }
    return doc


def build_block_model(bid: str) -> tuple[dict[str, Any], bool]:
    """Returns `(model_json_dict, occludes_neighbors)` for each of the 58 blocks."""
    face = tex(bid)
    steel_dark = tex("mat_steel_dark")
    steel_mid = tex("mat_steel_mid")
    steel_light = tex("mat_steel_light")
    titanium = tex("mat_titanium")
    concrete = tex("mat_concrete")
    copper_coil = tex("mat_copper_coil")
    copper = tex("mat_copper_solid")
    hazard = tex("mat_hazard")
    insulator = tex("mat_insulator")
    insulator_gold = tex("mat_insulator_gold")
    graphite = tex("mat_graphite")
    rubber = tex("mat_rubber")
    glow_orange = tex("mat_glow_orange")
    glow_cyan = tex("mat_glow_cyan")
    glow_arc = tex("mat_glow_arc")
    glow_green = tex("mat_glow_green")
    glow_acid = tex("mat_glow_acid")
    glow_red = tex("mat_glow_red")
    glow_yellow = tex("mat_glow_yellow")
    water = tex("mat_water")
    molten_al = tex("mat_molten_al")
    brick = tex("mat_brick")
    belt_top = tex("mat_belt_top")
    rocket_white = tex("mat_rocket_white")
    rocket_orange = tex("mat_rocket_orange")
    glass_tube = tex("mat_glass_tube")
    landing_top = tex("mat_landing_top")
    vents = tex("mat_vents")
    tie = tex("mat_tie")

    # =========================================================================
    # 1. FULL STRUCTURAL CUBES (occludes = True)
    # =========================================================================
    if bid in ("steel_casing", "reinforced_concrete"):
        return (
            {
                "parent": "minecraft:block/cube_all",
                "textures": {"all": face, "particle": face},
            },
            True,
        )

    # =========================================================================
    # 2. THIN CONDUITS, WIRES, CABLES & PIPES (occludes = False)
    # =========================================================================
    if bid == "copper_wire_lv":
        return (
            model_doc(
                {"particle": face, "wire": face, "ins": insulator, "dark": steel_dark},
                [
                    # Main X wire + Z cross + central insulator collar
                    box([0, 6.5, 6.5], [16, 9.5, 9.5], "wire"),
                    box([6.5, 6.5, 0], [9.5, 9.5, 16], "wire"),
                    box([5.5, 5.5, 5.5], [10.5, 10.5, 10.5], "ins"),
                    box([6.5, 10.5, 6.5], [9.5, 11.5, 9.5], "dark"),
                ],
                gui_scale=0.85,
            ),
            False,
        )

    if bid == "mv_cable":
        return (
            model_doc(
                {"particle": face, "jacket": rubber, "band": face, "dark": steel_dark},
                [
                    box([0, 5.5, 5.5], [16, 10.5, 10.5], "jacket"),
                    box([5.5, 5.5, 0], [10.5, 10.5, 16], "jacket"),
                    box([4.5, 4.5, 4.5], [11.5, 11.5, 11.5], "band", full_uv_faces={"north", "south", "east", "west"}),
                    box([1.5, 5, 5], [3.5, 11, 11], "dark"),
                    box([12.5, 5, 5], [14.5, 11, 11], "dark"),
                ],
                gui_scale=0.80,
            ),
            False,
        )

    if bid == "signal_wire":
        return (
            model_doc(
                {"particle": face, "wire": face, "glow": glow_green, "dark": steel_dark},
                [
                    # Low-profile PLC floor/wall ribbon bus + glowing node hub
                    box([0, 0, 6.5], [16, 2.5, 9.5], "wire"),
                    box([6.5, 0, 0], [9.5, 2.5, 16], "wire"),
                    box([5, 0, 5], [11, 3.5, 11], "dark"),
                    box([6.5, 3.5, 6.5], [9.5, 4.5, 9.5], "glow"),
                ],
                gui_scale=0.85,
                gui_translate=[0, 2.5, 0],
            ),
            False,
        )

    if bid == "superconductor_bus":
        return (
            model_doc(
                {"particle": face, "core": glow_cyan, "ring": titanium, "dark": steel_dark},
                [
                    # Glowing cryogenic superconductor core with cooling containment rings
                    box([0, 5.5, 5.5], [16, 10.5, 10.5], "core"),
                    box([5.5, 5.5, 0], [10.5, 10.5, 16], "core"),
                    box([2, 4, 4], [4.5, 12, 12], "ring"),
                    box([11.5, 4, 4], [14, 12, 12], "ring"),
                    box([6, 4, 6], [10, 12, 10], "dark"),
                ],
                gui_scale=0.78,
            ),
            False,
        )

    if bid == "oil_pipeline":
        return (
            model_doc(
                {"particle": face, "pipe": steel_dark, "stripe": face, "valve": glow_orange},
                [
                    # Thick flanged industrial oil pipe + top orange valve wheel
                    box([0, 4.5, 4.5], [16, 11.5, 11.5], "pipe"),
                    box([0, 3.5, 3.5], [2, 12.5, 12.5], "stripe"),
                    box([14, 3.5, 3.5], [16, 12.5, 12.5], "stripe"),
                    box([7, 11.5, 7], [9, 13.5, 9], "pipe"),
                    box([5.5, 13.5, 5.5], [10.5, 14.8, 10.5], "valve"),
                ],
                gui_scale=0.75,
            ),
            False,
        )

    if bid == "vacuum_item_pipe":
        return (
            model_doc(
                {"particle": face, "tube": glass_tube, "collar": steel_light, "dark": steel_dark},
                [
                    # Pneumatic item tube with steel end-flanges & central coupler ring
                    box([0, 5, 5], [16, 11, 11], "tube"),
                    box([0, 4, 4], [2, 12, 12], "collar"),
                    box([14, 4, 4], [16, 12, 12], "collar"),
                    box([6.5, 4.2, 4.2], [9.5, 11.8, 11.8], "dark"),
                ],
                gui_scale=0.78,
            ),
            False,
        )

    # =========================================================================
    # 3. TALL PYLONS, MASTS, ARRESTERS, LANDMARKS & FENCES (occludes = False)
    # =========================================================================
    if bid == "hv_pylon":
        return (
            model_doc(
                {"particle": face, "steel": steel_light, "dark": steel_mid, "ins": insulator},
                [
                    # 4-leg tapered lattice tower
                    box([2, 0, 2], [4, 7, 4], "steel"),
                    box([12, 0, 2], [14, 7, 4], "steel"),
                    box([2, 0, 12], [4, 7, 14], "steel"),
                    box([12, 0, 12], [14, 7, 14], "steel"),
                    box([3, 5, 3], [13, 7, 13], "dark"),
                    # Upper mast shaft
                    box([5.5, 7, 5.5], [10.5, 16, 10.5], "steel"),
                    # Wide HV cross-arm + ceramic insulators
                    box([0, 12.5, 6.5], [16, 14.5, 9.5], "dark"),
                    box([0.5, 9.5, 7], [2.5, 12.5, 9], "ins"),
                    box([13.5, 9.5, 7], [15.5, 12.5, 9], "ins"),
                ],
            ),
            False,
        )

    if bid == "ehv_pylon":
        return (
            model_doc(
                {"particle": face, "steel": steel_mid, "dark": steel_dark, "ins": insulator_gold},
                [
                    # Heavy EHV double-circuit lattice tower
                    box([1.5, 0, 1.5], [4, 6, 4], "steel"),
                    box([12, 0, 1.5], [14.5, 6, 4], "steel"),
                    box([1.5, 0, 12], [4, 6, 14.5], "steel"),
                    box([12, 0, 12], [14.5, 6, 14.5], "steel"),
                    box([4.5, 5, 4.5], [11.5, 16, 11.5], "steel"),
                    # Lower + upper EHV cross-arms with gold insulator strings
                    box([0, 8.5, 6.5], [16, 10, 9.5], "dark"),
                    box([0, 13.5, 6.5], [16, 15, 9.5], "dark"),
                    box([0.5, 6, 7], [2.5, 8.5, 9], "ins"),
                    box([13.5, 6, 7], [15.5, 8.5, 9], "ins"),
                    box([0.5, 11, 7], [2.5, 13.5, 9], "ins"),
                    box([13.5, 11, 7], [15.5, 13.5, 9], "ins"),
                ],
            ),
            False,
        )

    if bid == "catenary_mast":
        return (
            model_doc(
                {"particle": face, "steel": steel_light, "dark": steel_dark, "wire": copper, "ins": insulator},
                [
                    # Offset vertical railside mast + cantilevered arm + copper dropper
                    box([1, 0, 5.5], [5, 2, 10.5], "dark"),
                    box([2, 2, 6.5], [4.5, 16, 9.5], "steel"),
                    box([4.5, 13, 7], [15.5, 14.5, 9], "steel"),
                    box([4.5, 10, 7.2], [11, 11.5, 8.8], "dark"),
                    box([13, 11, 7], [15, 13, 9], "ins"),
                    box([13.5, 9, 7.5], [14.5, 11, 8.5], "wire"),
                ],
            ),
            False,
        )

    if bid == "lightning_arrester":
        return (
            model_doc(
                {"particle": face, "base": steel_dark, "ins": insulator, "spire": glow_cyan, "copper": copper},
                [
                    # Pedestal + stacked ribbed porcelain discs + sharp lightning spire
                    box([4, 0, 4], [12, 3, 12], "base"),
                    box([5, 3, 5], [11, 5, 11], "ins"),
                    box([6, 5, 6], [10, 6.5, 10], "copper"),
                    box([5, 6.5, 5], [11, 8.5, 11], "ins"),
                    box([6, 8.5, 6], [10, 10, 10], "copper"),
                    box([5.5, 10, 5.5], [10.5, 11.5, 10.5], "ins"),
                    box([7, 11.5, 7], [9, 16, 9], "spire"),
                ],
            ),
            False,
        )

    if bid == "quarry_landmark":
        return (
            model_doc(
                {"particle": face, "base": steel_dark, "post": steel_light, "beacon": glow_red},
                [
                    box([4.5, 0, 4.5], [11.5, 2, 11.5], "base"),
                    box([7, 2, 7], [9, 11, 9], "post"),
                    box([5.5, 11, 5.5], [10.5, 15.5, 10.5], "beacon"),
                ],
                gui_scale=0.80,
            ),
            False,
        )

    if bid == "electrified_fence":
        return (
            model_doc(
                {"particle": face, "post": steel_mid, "base": steel_dark, "wire": glow_yellow, "ins": insulator},
                [
                    # Twin posts + 3 live yellow HV rails
                    box([1, 0, 6.5], [3.5, 16, 9.5], "post"),
                    box([12.5, 0, 6.5], [15, 16, 9.5], "post"),
                    box([0, 3.5, 7.2], [16, 5, 8.8], "wire"),
                    box([0, 8.5, 7.2], [16, 10, 8.8], "wire"),
                    box([0, 13.5, 7.2], [16, 15, 8.8], "wire"),
                    box([0.5, 0, 6], [4, 2, 10], "base"),
                    box([12, 0, 6], [15.5, 2, 10], "base"),
                ],
            ),
            False,
        )

    # =========================================================================
    # 4. LOW-PROFILE CONVEYORS, TRACKS & PADS (occludes = False)
    # =========================================================================
    if bid == "powered_conveyor":
        return (
            model_doc(
                {"particle": belt_top, "belt": belt_top, "rail": steel_mid, "roller": steel_light, "dark": steel_dark},
                [
                    # Flat belt bed + raised side guardrails + end steel rollers
                    box([1.5, 0.5, 1], [14.5, 4, 15], "dark", {"up": "belt"}, full_uv_faces={"up"}),
                    box([0, 0, 0], [1.8, 5.2, 16], "rail"),
                    box([14.2, 0, 0], [16, 5.2, 16], "rail"),
                    box([1.8, 1, 0], [14.2, 3.8, 1.5], "roller"),
                    box([1.8, 1, 14.5], [14.2, 3.8, 16], "roller"),
                ],
                gui_scale=0.72,
                gui_translate=[0, 2.5, 0],
            ),
            False,
        )

    if bid == "ir_railroad_track":
        return (
            model_doc(
                {"particle": face, "tie": tie, "rail": steel_light, "third": copper},
                [
                    # 4 cross ties + twin steel rails + central electrified third-rail
                    box([1, 0, 1], [15, 1.5, 3], "tie"),
                    box([1, 0, 5], [15, 1.5, 7], "tie"),
                    box([1, 0, 9], [15, 1.5, 11], "tie"),
                    box([1, 0, 13], [15, 1.5, 15], "tie"),
                    box([2, 1.5, 0], [4, 3.2, 16], "rail"),
                    box([12, 1.5, 0], [14, 3.2, 16], "rail"),
                    box([7.2, 1.5, 0], [8.8, 2.8, 16], "third"),
                ],
                gui_scale=0.76,
                gui_translate=[0, 3, 0],
            ),
            False,
        )

    if bid == "charging_pad":
        return (
            model_doc(
                {"particle": face, "base": steel_dark, "pad": face, "bumper": glow_green},
                [
                    # Sleek floor induction dock with glowing green top & corner bollards
                    box([0.5, 0, 0.5], [15.5, 3, 15.5], "base"),
                    box([2, 3, 2], [14, 4, 14], "pad", full_uv_faces={"up"}),
                    box([1, 3, 1], [3, 5, 3], "bumper"),
                    box([13, 3, 1], [15, 5, 3], "bumper"),
                    box([1, 3, 13], [3, 5, 15], "bumper"),
                    box([13, 3, 13], [15, 5, 15], "bumper"),
                ],
                gui_scale=0.72,
                gui_translate=[0, 2.5, 0],
            ),
            False,
        )

    if bid == "earth_landing_pad":
        return (
            model_doc(
                {"particle": landing_top, "concrete": concrete, "top": landing_top, "hazard": hazard, "lamp": glow_yellow},
                [
                    # Heavy concrete pad with recessed 'H' deck and 4 corner beacon lamps
                    box([0, 0, 0], [16, 10, 16], "concrete", {"north": "hazard", "south": "hazard", "east": "hazard", "west": "hazard"}),
                    box([1, 10, 1], [15, 12.5, 15], "concrete", {"up": "top"}, full_uv_faces={"up"}),
                    box([0.5, 10, 0.5], [2.5, 14, 2.5], "lamp"),
                    box([13.5, 10, 0.5], [15.5, 14, 2.5], "lamp"),
                    box([0.5, 10, 13.5], [2.5, 14, 15.5], "lamp"),
                    box([13.5, 10, 13.5], [15.5, 14, 15.5], "lamp"),
                ],
            ),
            False,
        )

    # =========================================================================
    # 5. WALL / CONTROL CABINETS & ELECTRICAL SWITCHGEAR (occludes = False)
    # =========================================================================
    if bid == "breaker_panel":
        return (
            model_doc(
                {"particle": face, "box": steel_light, "front": face, "on": glow_green, "trip": glow_red, "dark": steel_dark},
                [
                    box([2, 1, 5], [14, 15, 14], "box", {"north": "front"}, full_uv_faces={"north"}),
                    # Protruding breaker toggles on front face
                    box([3.5, 10, 3.8], [5.5, 12, 5], "on"),
                    box([7, 10, 3.8], [9, 12, 5], "on"),
                    box([10.5, 10, 3.8], [12.5, 12, 5], "trip"),
                    box([3.5, 5, 3.8], [5.5, 7, 5], "on"),
                    box([7, 5, 3.8], [9, 7, 5], "trip"),
                    box([10.5, 5, 3.8], [12.5, 7, 5], "on"),
                    # Top conduit stub
                    box([6.5, 15, 8], [9.5, 16, 11], "dark"),
                ],
            ),
            False,
        )

    if bid == "disconnect_switch":
        return (
            model_doc(
                {"particle": face, "box": steel_mid, "front": face, "lever": glow_red, "dark": steel_dark},
                [
                    box([2.5, 2, 5], [13.5, 14, 13], "box", {"north": "front"}, full_uv_faces={"north"}),
                    # Bold protruding red knife-switch handle on right side!
                    box([13.5, 7, 7.5], [15.2, 9, 10.5], "dark"),
                    box([14.2, 4, 5], [15.8, 12, 7.5], "lever"),
                    # Top & bottom cable glands
                    box([6.5, 14, 7.5], [9.5, 16, 10.5], "dark"),
                    box([6.5, 0, 7.5], [9.5, 2, 10.5], "dark"),
                ],
            ),
            False,
        )

    if bid == "motor_controller":
        return (
            model_doc(
                {"particle": face, "box": steel_dark, "front": face, "vents": vents, "screen": glow_cyan},
                [
                    box([2, 1, 3.5], [14, 15, 13.5], "vents", {"north": "front", "up": "box", "down": "box"}, full_uv_faces={"north"}),
                    # Protruding VFD bezel frame
                    box([3.5, 8, 2.8], [12.5, 13.5, 3.5], "screen"),
                    # Heatsink fins on sides
                    box([1, 2, 5], [2, 14, 7], "box"),
                    box([1, 2, 9], [2, 14, 11], "box"),
                    box([14, 2, 5], [15, 14, 7], "box"),
                    box([14, 2, 9], [15, 14, 11], "box"),
                ],
            ),
            False,
        )

    if bid == "synchroscope":
        return (
            model_doc(
                {"particle": face, "box": steel_mid, "front": face, "dark": steel_dark, "lamp": glow_cyan, "red": glow_red},
                [
                    # Pedestal console + large analog phase dial + top sync lamps
                    box([1, 0, 2], [15, 4, 14], "dark"),
                    box([2, 4, 3], [14, 14, 13], "box", {"north": "front"}, full_uv_faces={"north"}),
                    box([3.5, 14, 6], [6, 15.8, 9], "lamp"),
                    box([10, 14, 6], [12.5, 15.8, 9], "red"),
                ],
            ),
            False,
        )

    if bid == "level_sensor":
        return (
            model_doc(
                {"particle": face, "box": steel_mid, "front": face, "eye": glow_green, "dark": steel_dark},
                [
                    box([3, 3, 3.5], [13, 13, 13], "box", {"north": "front"}, full_uv_faces={"north"}),
                    # Protruding optical lens eye + rear conduit
                    box([5.5, 5.5, 2], [10.5, 10.5, 3.5], "eye"),
                    box([6.5, 6.5, 13], [9.5, 9.5, 15.5], "dark"),
                ],
                gui_scale=0.72,
            ),
            False,
        )

    # =========================================================================
    # 6. GENERATORS, TRANSFORMERS, CONVERTERS & BATTERIES (occludes = False)
    # =========================================================================
    if bid == "alternator":
        return (
            model_doc(
                {"particle": face, "base": steel_dark, "coil": copper_coil, "front": face, "steel": steel_light, "box": steel_mid},
                [
                    # Heavy base skid
                    box([0, 0, 0.5], [16, 3, 15.5], "base"),
                    # Horizontal cylindrical copper-wound stator body
                    box([2, 3, 1.5], [14, 13, 14.5], "coil", {"north": "front", "south": "front"}, full_uv_faces={"north", "south"}),
                    box([3.5, 13, 2], [12.5, 14, 14], "box"),
                    # Protruding front steel drive shaft
                    box([6, 6, 0], [10, 10, 1.5], "steel"),
                    # Top terminal junction box
                    box([5, 14, 5], [11, 16, 11], "base"),
                ],
            ),
            False,
        )

    if bid == "gas_turbine":
        return (
            model_doc(
                {"particle": face, "base": steel_dark, "body": steel_mid, "front": face, "exhaust": glow_orange, "vents": vents},
                [
                    # Steel support cradle
                    box([1, 0, 1], [15, 3, 15], "base"),
                    # Main turbine barrel
                    box([2, 3, 1.5], [14, 13, 13.5], "vents", {"north": "front", "up": "body"}, full_uv_faces={"north"}),
                    # Flared hot exhaust cone at rear
                    box([4, 4.5, 13.5], [12, 11.5, 16], "exhaust"),
                    # Top fuel intake manifold
                    box([6, 13, 4], [10, 15.5, 10], "base"),
                ],
            ),
            False,
        )

    if bid == "transformer_lv_mv":
        return (
            model_doc(
                {"particle": face, "tank": steel_mid, "front": face, "fins": vents, "ins": insulator, "dark": steel_dark},
                [
                    # Oil-cooled transformer tank
                    box([2.5, 0, 2.5], [13.5, 11.5, 13.5], "tank", {"north": "front", "south": "front"}, full_uv_faces={"north", "south"}),
                    # Cooling radiator fins on both sides
                    box([0.5, 1.5, 3.5], [2.5, 10.5, 6], "fins"),
                    box([0.5, 1.5, 10], [2.5, 10.5, 12.5], "fins"),
                    box([13.5, 1.5, 3.5], [15.5, 10.5, 6], "fins"),
                    box([13.5, 1.5, 10], [15.5, 10.5, 12.5], "fins"),
                    # 3 tall ceramic HV insulator bushings on top!
                    box([3.5, 11.5, 6.5], [6, 16, 9], "ins"),
                    box([7, 11.5, 6.5], [9.5, 16, 9], "ins"),
                    box([10.5, 11.5, 6.5], [13, 16, 9], "ins"),
                    box([3, 11, 3], [13, 12, 13], "dark"),
                ],
            ),
            False,
        )

    if bid == "traction_substation":
        return (
            model_doc(
                {"particle": face, "tank": steel_dark, "front": face, "hazard": hazard, "ins": insulator_gold, "coil": copper_coil},
                [
                    box([1, 0, 1], [15, 3, 15], "hazard"),
                    box([1.5, 3, 1.5], [14.5, 12, 14.5], "tank", {"north": "front", "east": "coil", "west": "coil"}, full_uv_faces={"north"}),
                    # Heavy gold rail-traction busbar bushings
                    box([2.5, 12, 5.5], [5.5, 16, 8.5], "ins"),
                    box([10.5, 12, 5.5], [13.5, 16, 8.5], "ins"),
                    box([3, 14.5, 6.5], [13, 15.8, 7.5], "coil"),
                ],
            ),
            False,
        )

    if bid == "rectifier":
        return (
            model_doc(
                {"particle": face, "body": steel_dark, "front": face, "vents": vents, "red": glow_red, "cyan": glow_cyan},
                [
                    box([1, 0, 1], [15, 14, 15], "vents", {"north": "front", "up": "body", "down": "body"}, full_uv_faces={"north"}),
                    # Top DC + (red) and - (cyan) output busbars
                    box([3, 14, 5], [6, 16, 11], "red"),
                    box([10, 14, 5], [13, 16, 11], "cyan"),
                ],
            ),
            False,
        )

    if bid == "inverter":
        return (
            model_doc(
                {"particle": face, "body": steel_dark, "front": face, "vents": vents, "coil": copper_coil, "gold": glow_yellow},
                [
                    box([1, 0, 1], [15, 14, 15], "vents", {"north": "front", "up": "body", "down": "body"}, full_uv_faces={"north"}),
                    # Top 3-phase AC amber busbars
                    box([2.5, 14, 5], [4.5, 16, 11], "gold"),
                    box([7, 14, 5], [9, 16, 11], "coil"),
                    box([11.5, 14, 5], [13.5, 16, 11], "gold"),
                ],
            ),
            False,
        )

    if bid == "battery_bank":
        return (
            model_doc(
                {"particle": face, "rack": steel_dark, "cell": steel_mid, "front": face, "cap": glow_green, "copper": copper},
                [
                    # Steel rack base + 4 vertical industrial battery cells + top copper busbar
                    box([0.5, 0, 0.5], [15.5, 2, 15.5], "rack"),
                    box([1.5, 2, 1.5], [7, 13.5, 7], "cell", {"north": "front"}, full_uv_faces={"north"}),
                    box([9, 2, 1.5], [14.5, 13.5, 7], "cell", {"north": "front"}, full_uv_faces={"north"}),
                    box([1.5, 2, 9], [7, 13.5, 14.5], "cell"),
                    box([9, 2, 9], [14.5, 13.5, 14.5], "cell"),
                    # Green charge caps + copper interconnecting bus
                    box([2.5, 13.5, 2.5], [6, 14.8, 6], "cap"),
                    box([10, 13.5, 2.5], [13.5, 14.8, 6], "cap"),
                    box([2.5, 13.5, 10], [6, 14.8, 13.5], "cap"),
                    box([10, 13.5, 10], [13.5, 14.8, 13.5], "cap"),
                    box([3.5, 14.8, 3.5], [12.5, 15.8, 12.5], "copper"),
                ],
            ),
            False,
        )

    if bid == "conveyor_motor":
        return (
            model_doc(
                {"particle": face, "base": steel_dark, "coil": copper_coil, "front": face, "gear": steel_light},
                [
                    box([1, 0, 2], [15, 2.5, 14], "base"),
                    box([2, 2.5, 3], [12, 10.5, 13], "coil", {"north": "front"}, full_uv_faces={"north"}),
                    # Right-side drive gearbox + protruding shaft
                    box([12, 2.5, 4], [15.5, 9.5, 12], "base"),
                    box([15, 5, 6.5], [16, 7.5, 9.5], "gear"),
                ],
                gui_scale=0.68,
            ),
            False,
        )

    # =========================================================================
    # 7. BOILERS, FURNACES, PROCESSING & CHEMICAL REACTORS
    # =========================================================================
    if bid == "coal_steam_boiler":
        return (
            model_doc(
                {"particle": face, "base": steel_dark, "front": face, "drum": steel_mid, "copper": copper, "glow": glow_orange},
                [
                    # Heavy cast-iron firebox base
                    box([0.5, 0, 0.5], [15.5, 9, 15.5], "base", {"north": "front"}, full_uv_faces={"north"}),
                    # Pressurized horizontal steam drum on top + brass smokestack
                    box([2, 9, 1.5], [14, 14.5, 14.5], "drum", {"north": "copper", "south": "copper"}),
                    box([6, 14.5, 9.5], [10, 16, 13.5], "base"),
                    box([6.5, 14.5, 3], [9.5, 15.8, 6], "copper"),
                ],
            ),
            False,
        )

    if bid == "coke_oven":
        return (
            model_doc(
                {"particle": face, "brick": brick, "front": face, "dark": steel_dark},
                [
                    box([0, 0, 0], [16, 14.5, 16], "brick", {"north": "front"}, full_uv_faces={"north"}),
                    # Brick & iron chimney collar on top
                    box([4.5, 14.5, 4.5], [11.5, 16, 11.5], "dark"),
                ],
            ),
            False,
        )

    if bid == "blast_furnace":
        return (
            model_doc(
                {"particle": face, "steel": steel_dark, "brick": brick, "front": face, "mid": steel_mid},
                [
                    box([0, 0, 0], [16, 13, 16], "steel", {"north": "front", "east": "brick", "west": "brick"}, full_uv_faces={"north"}),
                    # Tapered blast throat on top
                    box([2, 13, 2], [14, 16, 14], "mid"),
                ],
            ),
            False,
        )

    if bid == "electric_furnace":
        return (
            model_doc(
                {"particle": face, "steel": steel_mid, "front": face, "vents": vents, "copper": copper},
                [
                    box([0.5, 0, 0.5], [15.5, 15, 15.5], "steel", {"north": "front", "east": "vents", "west": "vents"}, full_uv_faces={"north"}),
                    # Side heavy copper power lugs + top exhaust vent
                    box([0, 5, 6], [0.5, 10, 10], "copper"),
                    box([15.5, 5, 6], [16, 10, 10], "copper"),
                    box([4, 15, 4], [12, 16, 12], "vents"),
                ],
            ),
            False,
        )

    if bid == "electric_arc_furnace":
        return (
            model_doc(
                {"particle": face, "body": steel_dark, "front": face, "arc": glow_arc, "rod": graphite, "rim": steel_mid},
                [
                    # Heavy crucible hull
                    box([0.5, 0, 0.5], [15.5, 11.5, 15.5], "body", {"north": "front", "up": "arc"}, full_uv_faces={"north"}),
                    box([1.5, 11.5, 1.5], [14.5, 12.5, 14.5], "rim"),
                    # 3 iconic vertical graphite carbon electrodes!
                    box([3.5, 12, 6.5], [5.8, 16, 9], "rod"),
                    box([7, 12, 4], [9.2, 16, 6.5], "rod"),
                    box([10.2, 12, 8.5], [12.5, 16, 11], "rod"),
                ],
            ),
            False,
        )

    if bid == "hall_heroult_cell":
        return (
            model_doc(
                {"particle": face, "pot": steel_dark, "front": face, "bath": molten_al, "bridge": steel_light, "anode": graphite},
                [
                    # Wide low electrolysis pot filled with molten alumina
                    box([0, 0, 0], [16, 9.5, 16], "pot", {"north": "front", "up": "bath"}, full_uv_faces={"north", "up"}),
                    # Overhead steel anode bridge & hanging carbon anodes
                    box([0.5, 9.5, 6.5], [2.5, 15, 9.5], "bridge"),
                    box([13.5, 9.5, 6.5], [15.5, 15, 9.5], "bridge"),
                    box([0.5, 13.5, 6], [15.5, 15.5, 10], "bridge"),
                    box([4, 9.5, 6.5], [6, 13.5, 9.5], "anode"),
                    box([7, 9.5, 6.5], [9, 13.5, 9.5], "anode"),
                    box([10, 9.5, 6.5], [12, 13.5, 9.5], "anode"),
                ],
            ),
            False,
        )

    if bid == "electric_crusher":
        return (
            model_doc(
                {"particle": face, "body": steel_mid, "front": face, "dark": steel_dark, "jaw": steel_light, "hazard": hazard},
                [
                    # Heavy crusher base
                    box([0, 0, 0], [16, 11, 16], "body", {"north": "front", "south": "hazard"}, full_uv_faces={"north"}),
                    # Open 4-wall top ore-intake hopper revealing steel crusher rollers inside!
                    box([0, 11, 0], [16, 15.5, 2], "dark"),
                    box([0, 11, 14], [16, 15.5, 16], "dark"),
                    box([0, 11, 2], [2, 15.5, 14], "dark"),
                    box([14, 11, 2], [16, 15.5, 14], "dark"),
                    # Twin toothed steel crushing drums inside hopper
                    box([3, 11, 3.5], [7, 13.8, 12.5], "jaw"),
                    box([9, 11, 3.5], [13, 13.8, 12.5], "jaw"),
                ],
            ),
            False,
        )

    if bid == "ore_washer":
        return (
            model_doc(
                {"particle": face, "body": steel_mid, "front": face, "water": water, "pipe": steel_light, "dark": steel_dark},
                [
                    # Wash basin with blue water surface
                    box([0, 0, 0], [16, 10.5, 16], "body", {"north": "front", "up": "water"}, full_uv_faces={"north", "up"}),
                    # Basin rim + overhead spray bar arch
                    box([0, 10.5, 0], [16, 12, 1.5], "dark"),
                    box([0, 10.5, 14.5], [16, 12, 16], "dark"),
                    box([0.5, 10.5, 6.5], [2.5, 15, 9.5], "pipe"),
                    box([13.5, 10.5, 6.5], [15.5, 15, 9.5], "pipe"),
                    box([0.5, 14, 7], [15.5, 15.5, 9], "pipe"),
                ],
            ),
            False,
        )

    if bid == "coal_liquefaction_unit":
        return (
            model_doc(
                {"particle": face, "base": steel_dark, "front": face, "tank": steel_mid, "hot": glow_orange, "pipe": copper},
                [
                    # Burner base
                    box([0.5, 0, 0.5], [15.5, 4.5, 15.5], "base", {"north": "hot"}),
                    # Twin vertical pressure vessels
                    box([1, 4.5, 2], [7, 15, 14], "tank", {"north": "front"}, full_uv_faces={"north"}),
                    box([9, 4.5, 2], [15, 15, 14], "tank", {"north": "front"}, full_uv_faces={"north"}),
                    # Top crossover pipe
                    box([5, 14, 6.5], [11, 16, 9.5], "pipe"),
                ],
            ),
            False,
        )

    if bid == "distillation_refinery":
        return (
            model_doc(
                {"particle": face, "base": steel_dark, "col": steel_light, "front": face, "gold": glow_yellow, "orange": glow_orange, "pipe": steel_mid},
                [
                    # Tall stepped fractionation tower with 3 distinct distillation trays
                    box([1, 0, 1], [15, 3, 15], "base"),
                    box([3, 3, 3], [13, 15.5, 13], "col", {"north": "front", "south": "front"}, full_uv_faces={"north", "south"}),
                    # 3 external fractionation ring trays
                    box([2, 5.5, 2], [14, 6.8, 14], "base"),
                    box([2, 9.5, 2], [14, 10.8, 14], "orange"),
                    box([2, 13, 2], [14, 14.2, 14], "gold"),
                    # Side condenser takeoff pipe
                    box([13, 4, 6.5], [15.5, 13.5, 9.5], "pipe"),
                ],
            ),
            False,
        )

    if bid == "chemical_leacher":
        return (
            model_doc(
                {"particle": face, "frame": steel_dark, "acid": glow_acid, "front": face, "motor": steel_light},
                [
                    # 4 corner legs + glowing lime-green sulfuric acid vat + top agitator motor
                    box([1, 0, 1], [3.5, 3, 3.5], "frame"),
                    box([12.5, 0, 1], [15, 3, 3.5], "frame"),
                    box([1, 0, 12.5], [3.5, 3, 15], "frame"),
                    box([12.5, 0, 12.5], [15, 3, 15], "frame"),
                    box([1.5, 3, 1.5], [14.5, 13.5, 14.5], "acid", {"north": "front", "south": "front"}, full_uv_faces={"north", "south"}),
                    box([1, 12.5, 1], [15, 14, 15], "frame"),
                    box([5.5, 14, 5.5], [10.5, 16, 10.5], "motor"),
                ],
            ),
            False,
        )

    if bid == "automated_assembler":
        return (
            model_doc(
                {"particle": face, "base": steel_dark, "front": face, "deck": glow_cyan, "arm": glow_yellow, "frame": steel_light},
                [
                    # Precision assembly workbench + cyan work bed + twin overhead gantry arms
                    box([0, 0, 0], [16, 10, 16], "base", {"north": "front", "up": "deck"}, full_uv_faces={"north"}),
                    box([1, 10, 1], [3, 15.5, 3], "frame"),
                    box([13, 10, 1], [15, 15.5, 3], "frame"),
                    box([1, 10, 13], [3, 15.5, 15], "frame"),
                    box([13, 10, 13], [15, 15.5, 15], "frame"),
                    box([1, 14, 6.5], [15, 15.8, 9.5], "arm"),
                    box([6.5, 11, 6.5], [9.5, 14, 9.5], "frame"),
                ],
            ),
            False,
        )

    if bid == "nuclear_reactor":
        return (
            model_doc(
                {"particle": face, "shield": concrete, "front": face, "hazard": hazard, "core": glow_green, "rod": steel_dark},
                [
                    # Heavy shielded containment cylinder + 4 top control-rod drive caps
                    box([1, 0, 1], [15, 13.5, 15], "shield", {"north": "front", "south": "front", "east": "hazard", "west": "hazard"}, full_uv_faces={"north", "south"}),
                    box([3, 13.5, 3], [6, 16, 6], "rod"),
                    box([10, 13.5, 3], [13, 16, 6], "rod"),
                    box([3, 13.5, 10], [6, 16, 13], "rod"),
                    box([10, 13.5, 10], [13, 16, 13], "rod"),
                    box([6.5, 13.5, 6.5], [9.5, 15.2, 9.5], "core"),
                ],
            ),
            False,
        )

    if bid == "fusion_reactor":
        return (
            model_doc(
                {"particle": face, "base": steel_dark, "coil": titanium, "plasma": glow_cyan, "front": face},
                [
                    # Sci-fi Tokamak torus! Heavy base + glowing cyan plasma ring + 4 toroidal coil pillars + top cap
                    box([0, 0, 0], [16, 3.5, 16], "base"),
                    box([2.5, 4, 2.5], [13.5, 12, 13.5], "plasma", {"north": "front", "south": "front"}, full_uv_faces={"north", "south"}),
                    # 4 toroidal field magnet coils wrapping the plasma ring
                    box([1, 3.5, 6], [4, 13, 10], "coil"),
                    box([12, 3.5, 6], [15, 13, 10], "coil"),
                    box([6, 3.5, 1], [10, 13, 4], "coil"),
                    box([6, 3.5, 12], [10, 13, 15], "coil"),
                    box([2, 13, 2], [14, 16, 14], "base"),
                ],
            ),
            False,
        )

    # =========================================================================
    # 8. MINING, OIL, LOGISTICS, DEFENSE, ROBOPORT & SPACE (occludes = False)
    # =========================================================================
    if bid == "gantry_frame":
        return (
            model_doc(
                {"particle": face, "beam": steel_dark, "accent": hazard},
                [
                    # True open 3D hollow truss cage (12 thin 2x2 perimeter beams!)
                    # 4 vertical corner posts
                    box([0, 0, 0], [2, 16, 2], "beam"),
                    box([14, 0, 0], [16, 16, 2], "beam"),
                    box([0, 0, 14], [2, 16, 16], "beam"),
                    box([14, 0, 14], [16, 16, 16], "beam"),
                    # Bottom 4 horizontals
                    box([2, 0, 0], [14, 2, 2], "accent"),
                    box([2, 0, 14], [14, 2, 16], "accent"),
                    box([0, 0, 2], [2, 2, 14], "accent"),
                    box([14, 0, 2], [16, 2, 14], "accent"),
                    # Top 4 horizontals
                    box([2, 14, 0], [14, 16, 2], "accent"),
                    box([2, 14, 14], [14, 16, 16], "accent"),
                    box([0, 14, 2], [2, 16, 14], "accent"),
                    box([14, 14, 2], [16, 16, 14], "accent"),
                ],
            ),
            False,
        )

    if bid == "quarry_controller":
        return (
            model_doc(
                {"particle": face, "body": steel_dark, "front": face, "hazard": hazard, "coil": copper_coil},
                [
                    box([0, 0, 0], [16, 13.5, 16], "body", {"north": "front", "east": "hazard", "west": "hazard"}, full_uv_faces={"north"}),
                    # Top gantry winch drum
                    box([2, 13.5, 5], [14, 16, 11], "coil"),
                ],
            ),
            False,
        )

    if bid == "deep_bore_drill":
        return (
            model_doc(
                {"particle": face, "motor": steel_dark, "hazard": hazard, "auger": steel_light, "tip": glow_orange},
                [
                    # Heavy overhead rotary drive head + 4 corner frame struts
                    box([1, 9, 1], [15, 16, 15], "motor", {"north": "hazard", "south": "hazard"}),
                    box([1, 0, 1], [3, 9, 3], "motor"),
                    box([13, 0, 1], [15, 9, 3], "motor"),
                    box([1, 0, 13], [3, 9, 15], "motor"),
                    box([13, 0, 13], [15, 9, 15], "motor"),
                    # Stepped tapered steel drill auger bit pointing downward!
                    box([4.5, 6, 4.5], [11.5, 9, 11.5], "auger"),
                    box([5.5, 3, 5.5], [10.5, 6, 10.5], "tip"),
                    box([6.8, 0, 6.8], [9.2, 3, 9.2], "auger"),
                ],
            ),
            False,
        )

    if bid == "pumpjack":
        return (
            model_doc(
                {"particle": face, "base": steel_dark, "beam": hazard, "post": steel_mid, "head": glow_orange},
                [
                    # Iconic nodding-donkey oil pumpjack silhouette!
                    box([1, 0, 0.5], [15, 2.5, 15.5], "base"),
                    # Central Samson A-frame support post
                    box([6, 2.5, 6.5], [10, 12, 9.5], "post"),
                    # Overhead walking beam
                    box([6.5, 11.5, 1.5], [9.5, 14, 14.5], "beam"),
                    # Curved horsehead on front + counterweight crank at rear
                    box([5.5, 8.5, 0.5], [10.5, 15, 3], "head"),
                    box([4.5, 2.5, 11.5], [11.5, 8, 15], "base"),
                    box([7, 2.5, 1.2], [9, 8.5, 2.5], "post"),
                ],
            ),
            False,
        )

    if bid == "radar_survey_tower":
        return (
            model_doc(
                {"particle": face, "base": steel_dark, "front": face, "mast": steel_light, "dish": titanium, "feed": glow_green},
                [
                    # Ground telemetry cabinet + mast + parabolic radar dish + glowing green feed horn
                    box([2, 0, 2], [14, 7, 14], "base", {"north": "front"}, full_uv_faces={"north"}),
                    box([6.5, 7, 6.5], [9.5, 11.5, 9.5], "mast"),
                    box([2, 10.5, 8.5], [14, 16, 11], "dish"),
                    box([1, 11.5, 6.5], [3, 15, 9], "dish"),
                    box([13, 11.5, 6.5], [15, 15, 9], "dish"),
                    box([7, 12.5, 4.5], [9, 14.5, 8.5], "feed"),
                ],
            ),
            False,
        )

    if bid == "filter_robot_arm":
        return (
            model_doc(
                {"particle": face, "base": steel_dark, "arm": glow_yellow, "joint": steel_mid, "claw": steel_light},
                [
                    # Heavy floor pedestal + articulated yellow robot arm + twin pincer claws
                    box([2.5, 0, 2.5], [13.5, 4, 13.5], "base"),
                    box([6, 4, 6], [10, 11, 10], "arm"),
                    box([5.5, 10, 5.5], [10.5, 13.5, 10.5], "joint"),
                    box([6.5, 11, 1.5], [9.5, 13.5, 6], "arm"),
                    # Twin pincer gripper claws reaching forward
                    box([5, 10.5, 0], [6.5, 13.5, 2.5], "claw"),
                    box([9.5, 10.5, 0], [11, 13.5, 2.5], "claw"),
                ],
            ),
            False,
        )

    if bid == "automated_turret":
        return (
            model_doc(
                {"particle": face, "base": steel_dark, "head": steel_mid, "front": face, "barrel": steel_light, "eye": glow_red},
                [
                    # Armored tripod base + swivel turret head + red sensor + twin gun barrels
                    box([2, 0, 2], [14, 5.5, 14], "base"),
                    box([3.5, 5.5, 4], [12.5, 12.5, 13], "head", {"north": "front"}, full_uv_faces={"north"}),
                    box([6.5, 12.5, 6], [9.5, 14.5, 10], "eye"),
                    # Twin protruding barrels pointing north
                    box([4.5, 8.5, 0], [6.5, 10.5, 4], "barrel"),
                    box([9.5, 8.5, 0], [11.5, 10.5, 4], "barrel"),
                ],
            ),
            False,
        )

    if bid == "roboport":
        return (
            model_doc(
                {"particle": face, "base": steel_dark, "front": face, "pad": glow_cyan, "ant": steel_light, "beacon": glow_yellow},
                [
                    # Drone hangar base + cyan landing deck + twin communication antennas
                    box([0, 0, 0], [16, 11, 16], "base", {"north": "front", "up": "pad"}, full_uv_faces={"north"}),
                    box([1, 11, 12.5], [3, 15.5, 14.5], "ant"),
                    box([13, 11, 12.5], [15, 15.5, 14.5], "ant"),
                    box([1, 15, 12.5], [3, 16, 14.5], "beacon"),
                    box([13, 15, 12.5], [15, 16, 14.5], "beacon"),
                ],
            ),
            False,
        )

    if bid == "rocket_silo":
        return (
            model_doc(
                {"particle": face, "silo": concrete, "hazard": hazard, "rocket": rocket_white, "nose": rocket_orange, "dark": steel_dark},
                [
                    # Heavy concrete launch collar with hazard rim
                    box([0, 0, 0], [16, 9, 16], "silo", {"north": "hazard", "south": "hazard", "east": "hazard", "west": "hazard"}),
                    box([1, 9, 1], [15, 10.5, 15], "dark"),
                    # Crisp white-and-orange rocket rising from the silo bay!
                    box([4.5, 9, 4.5], [11.5, 13.5, 11.5], "rocket"),
                    box([5.5, 13.5, 5.5], [10.5, 15, 10.5], "nose"),
                    box([6.8, 15, 6.8], [9.2, 16, 9.2], "nose"),
                    # 4 rocket booster fins
                    box([3, 9, 7], [4.5, 12, 9], "nose"),
                    box([11.5, 9, 7], [13, 12, 9], "nose"),
                    box([7, 9, 3], [9, 12, 4.5], "nose"),
                    box([7, 9, 11.5], [9, 12, 13], "nose"),
                ],
            ),
            False,
        )

    # =========================================================================
    # 9. ONE-CLICK PREFAB MULTIBLOCKS (3x3x3 and 5x5x5 miniature dioramas!)
    # =========================================================================
    if bid == "industrial_crusher_3x3":
        return (
            model_doc(
                {"particle": face, "base": hazard, "body": steel_mid, "front": face, "dark": steel_dark, "jaw": glow_yellow},
                [
                    box([0, 0, 0], [16, 3.5, 16], "base"),
                    box([1, 3.5, 1], [15, 12.5, 15], "body", {"north": "front", "south": "front"}, full_uv_faces={"north", "south"}),
                    # Double industrial hopper silos on top
                    box([1.5, 12.5, 2], [7.5, 16, 14], "dark", {"up": "jaw"}),
                    box([8.5, 12.5, 2], [14.5, 16, 14], "dark", {"up": "jaw"}),
                ],
            ),
            False,
        )

    if bid == "industrial_arc_furnace_3x3":
        return (
            model_doc(
                {"particle": face, "base": hazard, "body": steel_dark, "front": face, "arc": glow_arc, "rod": graphite},
                [
                    box([0, 0, 0], [16, 3, 16], "base"),
                    box([1, 3, 1], [15, 12, 15], "body", {"north": "front", "up": "arc"}, full_uv_faces={"north"}),
                    # 3 chunky graphite electrodes + busbar crown
                    box([3, 12, 6], [5.5, 16, 10], "rod"),
                    box([6.75, 12, 6], [9.25, 16, 10], "rod"),
                    box([10.5, 12, 6], [13, 16, 10], "rod"),
                ],
            ),
            False,
        )

    if bid == "industrial_arc_furnace_5x5":
        return (
            model_doc(
                {"particle": face, "base": hazard, "body": steel_dark, "front": face, "arc": glow_cyan, "tower": steel_light, "rod": graphite},
                [
                    # Tiered 5x5 mega arc furnace diorama with 4 corner towers + central plasma core!
                    box([0, 0, 0], [16, 3, 16], "base"),
                    box([1.5, 3, 1.5], [14.5, 11.5, 14.5], "body", {"north": "front", "south": "front", "up": "arc"}, full_uv_faces={"north", "south"}),
                    box([0.5, 3, 0.5], [3.5, 14.5, 3.5], "tower"),
                    box([12.5, 3, 0.5], [15.5, 14.5, 3.5], "tower"),
                    box([0.5, 3, 12.5], [3.5, 14.5, 15.5], "tower"),
                    box([12.5, 3, 12.5], [15.5, 14.5, 15.5], "tower"),
                    box([5, 11.5, 5], [11, 16, 11], "rod"),
                ],
            ),
            False,
        )

    if bid == "aluminum_potline_5x5":
        return (
            model_doc(
                {"particle": face, "base": steel_dark, "front": face, "bath": molten_al, "bus": glow_cyan, "bridge": steel_light, "anode": graphite},
                [
                    # Multi-cell 5x5 aluminum potline complex with bright silver bath + cyan DC busbars
                    box([0, 0, 0], [16, 3, 16], "base"),
                    box([0.5, 3, 0.5], [15.5, 10.5, 15.5], "base", {"north": "front", "south": "front", "up": "bath"}, full_uv_faces={"north", "south"}),
                    box([0.5, 10.5, 2], [15.5, 13.5, 5], "bridge"),
                    box([0.5, 10.5, 11], [15.5, 13.5, 14], "bridge"),
                    box([2, 13.5, 1.5], [14, 15.5, 14.5], "bus"),
                    box([6, 10.5, 6], [10, 14, 10], "anode"),
                ],
            ),
            False,
        )

    # Fallback (should never happen — every block is explicitly modeled above)
    raise KeyError(f"Missing custom 3D model definition for block '{bid}'")
