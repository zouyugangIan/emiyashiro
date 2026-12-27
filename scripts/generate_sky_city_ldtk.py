#!/usr/bin/env python3
"""Generate the production LDtk 1.5.3 project for Windheart Sky City.

The file is deliberately generated from compact authored primitives so the long
level remains reviewable and reproducible while LDtk stays the source of truth.
"""

from __future__ import annotations

import argparse
import json
import uuid
from dataclasses import dataclass, field
from pathlib import Path

GRID = 32
BASE_WIDTH = 384
WIDTH = BASE_WIDTH * 3
HEIGHT = 48
LEVEL_UID = 1

ROOT = Path(__file__).resolve().parents[1]
OUTPUT = ROOT / "assets" / "levels" / "sky_city_of_winds.ldtk"
TILESET_UID = 400
TILESET_PATH = "../images/levels/sky_city_tiles.png"
IID_NAMESPACE = uuid.UUID("783348c8-42ce-5c64-96e5-d55497e56f2d")

# Twelve major districts form the critical path. Gaps intentionally remain
# visible at route height; `recovery_routes()` adds a lower safety pocket and
# alternating mantle shelf to each one.
MAIN_ISLANDS = [
    (0, 37, 9, 1),
    (41, 64, 10, 1),
    (68, 94, 11, 1),
    (98, 126, 9, 1),
    (130, 158, 12, 1),
    (162, 190, 11, 1),
    (194, 222, 13, 1),
    (226, 254, 10, 2),
    (258, 286, 12, 1),
    (290, 318, 11, 1),
    (322, 350, 13, 2),
    (354, 383, 10, 1),
]


def recovery_routes(islands=MAIN_ISLANDS) -> list[dict]:
    routes = []
    for index, (left_island, right_island) in enumerate(zip(islands, islands[1:])):
        _, left_right, left_top, _ = left_island
        right_left, _, right_top, _ = right_island
        gap_left = left_right + 1
        gap_right = right_left - 1
        route_top = min(left_top, right_top)
        rescue_top = route_top - 5
        shelf_top = route_top - 2

        if index % 2 == 0:
            shelf_left, shelf_right = gap_left, gap_right - 1
            shelf_anchor_x, shelf_direction = gap_right, -1
        else:
            shelf_left, shelf_right = gap_left + 1, gap_right
            shelf_anchor_x, shelf_direction = gap_left, 1

        routes.append(
            {
                "gap_left": gap_left,
                "gap_right": gap_right,
                "left_top": left_top,
                "right_top": right_top,
                "rescue_top": rescue_top,
                "shelf_top": shelf_top,
                "shelf_left": shelf_left,
                "shelf_right": shelf_right,
                "shelf_anchor_x": shelf_anchor_x,
                "shelf_direction": shelf_direction,
            }
        )
    return routes


def iid(stable_key: str) -> str:
    """Return an editor-safe IID that does not churn on regeneration."""
    return str(uuid.uuid5(IID_NAMESPACE, stable_key))


def field_def(identifier: str, uid: int, display_type: str, storage_type: str) -> dict:
    return {
        "identifier": identifier,
        "doc": None,
        "__type": display_type,
        "uid": uid,
        "type": storage_type,
        "isArray": False,
        "canBeNull": False,
        "arrayMinLength": None,
        "arrayMaxLength": None,
        "editorDisplayMode": "NameAndValue",
        "editorDisplayScale": 1,
        "editorDisplayPos": "Above",
        "editorLinkStyle": "StraightArrow",
        "editorDisplayColor": None,
        "editorAlwaysShow": False,
        "editorShowInWorld": True,
        "editorCutLongValues": True,
        "editorTextSuffix": None,
        "editorTextPrefix": None,
        "useForSmartColor": False,
        "exportToToc": False,
        "searchable": False,
        "min": None,
        "max": None,
        "regex": None,
        "acceptFileTypes": None,
        "defaultOverride": None,
        "textLanguageMode": None,
        "symmetricalRef": False,
        "autoChainRef": True,
        "allowOutOfLevelRef": True,
        "allowedRefs": "Any",
        "allowedRefsEntityUid": None,
        "allowedRefTags": [],
        "tilesetUid": None,
    }


def entity_def(
    identifier: str,
    uid: int,
    color: str,
    fields: list[dict] | None = None,
    width: int = GRID,
    height: int = GRID,
    resizable_x: bool = False,
    resizable_y: bool = False,
    max_count: int = 0,
) -> dict:
    return {
        "identifier": identifier,
        "uid": uid,
        "tags": [],
        "exportToToc": False,
        "allowOutOfBounds": False,
        "doc": None,
        "width": width,
        "height": height,
        "resizableX": resizable_x,
        "resizableY": resizable_y,
        "minWidth": None,
        "maxWidth": None,
        "minHeight": None,
        "maxHeight": None,
        "keepAspectRatio": False,
        "tileOpacity": 1,
        "fillOpacity": 0.42,
        "lineOpacity": 1,
        "hollow": False,
        "color": color,
        "renderMode": "Rectangle",
        "showName": True,
        "tilesetId": None,
        "tileRenderMode": "Cover",
        "tileRect": None,
        "uiTileRect": None,
        "nineSliceBorders": [],
        "maxCount": max_count,
        "limitScope": "PerLevel",
        "limitBehavior": "MoveLastOne",
        "pivotX": 0,
        "pivotY": 0,
        "fieldDefs": fields or [],
    }


def layer_def(identifier: str, uid: int, layer_type: str) -> dict:
    return {
        "__type": layer_type,
        "identifier": identifier,
        "type": layer_type,
        "uid": uid,
        "doc": None,
        "uiColor": None,
        "gridSize": GRID,
        "guideGridWid": 0,
        "guideGridHei": 0,
        "displayOpacity": 1,
        "inactiveOpacity": 0.55,
        "hideInList": False,
        "hideFieldsWhenInactive": layer_type == "Entities",
        "canSelectWhenInactive": True,
        "renderInWorldView": True,
        "pxOffsetX": 0,
        "pxOffsetY": 0,
        "parallaxFactorX": 0,
        "parallaxFactorY": 0,
        "parallaxScaling": True,
        "requiredTags": [],
        "excludedTags": [],
        "autoTilesKilledByOtherLayerUid": None,
        "uiFilterTags": [],
        "useAsyncRender": False,
        "intGridValues": [],
        "intGridValuesGroups": [],
        "autoRuleGroups": [],
        "autoSourceLayerDefUid": None,
        "tilesetDefUid": None,
        "tilePivotX": 0,
        "tilePivotY": 0,
        "biomeFieldUid": None,
    }


def field_instance(identifier: str, def_uid: int, display_type: str, value) -> dict:
    if value is None:
        real = []
    elif isinstance(value, bool):
        real = [{"id": "V_Bool", "params": [value]}]
    elif isinstance(value, int):
        real = [{"id": "V_Int", "params": [value]}]
    elif isinstance(value, float):
        real = [{"id": "V_Float", "params": [value]}]
    else:
        real = [{"id": "V_String", "params": [value]}]
    return {
        "__identifier": identifier,
        "__type": display_type,
        "__value": value,
        "__tile": None,
        "defUid": def_uid,
        "realEditorValues": real,
    }


ENTITY_UIDS = {
    "PlayerStart": 200,
    "Checkpoint": 201,
    "EnemySpawn": 202,
    "CombatGate": 203,
    "Goal": 204,
    "Backdrop": 205,
    "ClimbAnchor": 206,
    "TidePoint": 207,
}


def entity_instance(
    identifier: str,
    gx: int,
    gy: int,
    color: str,
    fields: list[dict] | None = None,
    width: int = GRID,
    height: int = GRID,
) -> dict:
    top_y = HEIGHT - 1 - gy
    return {
        "__identifier": identifier,
        "__grid": [gx, top_y],
        "__pivot": [0, 0],
        "__tags": [],
        "__tile": None,
        "__smartColor": color,
        "iid": iid(f"entity:{identifier}:{gx}:{gy}"),
        "width": width,
        "height": height,
        "defUid": ENTITY_UIDS[identifier],
        "px": [gx * GRID, top_y * GRID],
        "fieldInstances": fields or [],
        "__worldX": gx * GRID,
        "__worldY": top_y * GRID,
    }


def layer_instance(identifier: str, layer_type: str, def_uid: int) -> dict:
    return {
        "__identifier": identifier,
        "__type": layer_type,
        "__cWid": WIDTH,
        "__cHei": HEIGHT,
        "__gridSize": GRID,
        "__opacity": 1,
        "__pxTotalOffsetX": 0,
        "__pxTotalOffsetY": 0,
        "__tilesetDefUid": None,
        "__tilesetRelPath": None,
        "iid": iid(f"layer:{def_uid}:{identifier}"),
        "levelId": LEVEL_UID,
        "layerDefUid": def_uid,
        "pxOffsetX": 0,
        "pxOffsetY": 0,
        "visible": True,
        "optionalRules": [],
        "intGridCsv": [],
        "autoLayerTiles": [],
        "seed": 20260714 + def_uid,
        "overrideTilesetUid": None,
        "gridTiles": [],
        "entityInstances": [],
    }


@dataclass(frozen=True)
class LevelPlan:
    identifier: str
    islands: list[tuple[int, int, int, int]]  # left, right (inclusive), top, material
    balconies: list[tuple[int, int, int]]  # left, right, top
    winds: list[tuple[int, int, int]]  # left, bottom, top
    hazards: list[tuple[int, int]]
    checkpoints: list[int]
    enemies: list[tuple[int, str, int, float]]  # x, kind, arena, health
    arenas: list[tuple[int, int, int]]  # id, left, right
    enemy_floors: dict[int, int] = field(default_factory=dict)  # stacked rooms, by column
    patrols: dict[int, float] = field(default_factory=dict)
    room_sockets: dict[int, list[tuple[int, int]]] = field(default_factory=dict)


def windheart_plan() -> LevelPlan:
    return LevelPlan(
        identifier="Windheart_Sky_City",
        islands=MAIN_ISLANDS,
        balconies=[
            (8, 15, 12),
            (18, 27, 15),
            (30, 36, 18),
            (47, 55, 14),
            (58, 63, 17),
            (72, 80, 15),
            (84, 92, 18),
            (102, 110, 13),
            (114, 123, 16),
            (166, 172, 15),
            (175, 181, 18),
            (184, 189, 21),
            (198, 207, 17),
            (211, 220, 20),
            (230, 238, 14),
            (242, 251, 17),
            (299, 303, 15),
            (306, 315, 18),
            (326, 334, 17),
            (338, 347, 20),
            (360, 364, 15),
            (367, 370, 15),
            (168, 172, 24), (177, 181, 27), (186, 190, 30),
            (195, 200, 33), (204, 211, 36),
        ],
        winds=[(6, 9, 17), (164, 12, 27), (192, 14, 34), (223, 11, 19), (253, 11, 19),
               (319, 12, 22), (351, 11, 21), (356, 10, 17), (372, 10, 17)],
        hazards=[
            (52, 14), (53, 14),
            (86, 18),
            (117, 16), (118, 16),
            (215, 20), (216, 20),
            (247, 17),
            (311, 18),
            (343, 20),
        ],
        checkpoints=[5, 182, 348],
        enemies=[
            (23, "Slime", 0, 1.0), (33, "Familiar", 0, 1.0),
            (49, "Slime", 0, 1.0), (60, "Familiar", 0, 1.0),
            (74, "Slime", 0, 1.1), (88, "HeroicSpirit", 0, 0.8),
            (104, "Slime", 0, 1.1), (120, "Familiar", 0, 1.1),
            (169, "Slime", 0, 1.25), (179, "Familiar", 0, 1.2),
            (188, "HeroicSpirit", 0, 1.05), (201, "Familiar", 0, 1.25),
            (216, "Slime", 0, 1.35), (234, "Familiar", 0, 1.3),
            (248, "HeroicSpirit", 0, 1.15),
            (310, "Familiar", 0, 1.4), (315, "HeroicSpirit", 0, 1.25),
            (328, "Slime", 0, 1.5), (340, "Slime", 0, 1.45),
            (362, "Slime", 3, 2.4), (366, "HeroicSpirit", 3, 8.0),
        ],
        arenas=[(1, 130, 158), (2, 258, 286), (3, 354, 376)],
    )


# Each five-height phrase describes one new district, relative to the approach
# to the old boss. Heights use grid units; successive jumps never exceed three.
RELIEF = {
    "Dusk_Coast":        [(0,1,2,0,-1), (0,2,3,1,0), (2,4,2,0,2), (3,1,-1,1,0)],
    "Tidal_Station":     [(0,-2,0,1,0), (-1,1,-1,-2,0), (2,0,2,1,-1), (0,-2,0,2,0)],
    "Red_Canyon":        [(0,2,4,5,7), (5,3,1,-1,-3), (-1,1,3,5,7), (6,4,2,1,0)],
    "Windheart_Sky_City":[(0,2,4,2,1), (3,5,7,5,3), (1,-1,1,3,5), (4,2,0,-2,0)],
    "Moon_City":         [(0,2,0,-2,0), (2,4,6,4,2), (0,-2,-4,-2,0), (2,4,2,1,0)],
    "Inverted_Harbor":   [(0,1,2,0,-1), (0,2,4,2,0), (-2,0,2,4,2), (1,-1,1,2,0)],
}


# Each column is one encounter in travel order. B = beetle, M = moth,
# G = guard. Slots: road, return gallery, crown, optional first landing.
# A dash leaves the gallery safe while teaching the route.
FORMATIONS = {
    "Dusk_Coast":         ("B-G", "G-B", "BBG", "BMG", "GBG", "GMB"),
    "Tidal_Station":      ("M-B", "GMB", "BMB", "MBB", "BGB", "BMG"),
    "Red_Canyon":         ("G-M", "GMB", "MBG", "GMG", "BMG", "GMM"),
    "Windheart_Sky_City": ("BMGB", "GBMB", "MBG", "BMG", "GMB", "MBM"),
    "Moon_City":          ("GMB", "GMG", "GBG", "MGG", "GGM", "GMG"),
    "Inverted_Harbor":    ("GMB", "MGG", "BMG", "GMB", "MBG", "GMG"),
}


@dataclass(frozen=True)
class RoomLayout:
    """Columns relative to the entry, heights relative to the road."""
    decks: tuple[tuple[int, int, int], ...]
    slots: tuple[tuple[int, int, float], ...]  # column, standing surface, patrol width in px
    sockets: tuple[tuple[int, int], ...]
    winds: tuple[tuple[int, int, int], ...] = ()
    hazards: tuple[tuple[int, int], ...] = ()


# A missed throw at the gull can still catch the far ring. Both marks
# lead onto the second deck, with a standing-jump route at each overlap.
LAYOUTS = {
    ("Dusk_Coast", 5): RoomLayout(
        decks=((4, 14, 3), (12, 21, 5), (16, 23, 9), (9, 20, 12)),
        slots=((7, 0, 96.), (14, 3, 48.), (17, 12, 160.)),
        sockets=((15, 6), (12, 10)),
    ),
}

# Offsets from the centre. Consecutive landings overlap by at least two
# columns, so lifts, rails and chase marks are shortcuts, never requirements.
CHAPTER_ROOMS = {
    # The two vents cover opposite ends of the stacked pipe runs.
    "Tidal_Station": RoomLayout(
        decks=((-11, 5, 3), (2, 10, 6), (-6, 9, 9), (-10, -3, 12)),
        slots=((-6, 0, 128.), (6, 6, 128.), (-7, 12, 128.)),
        sockets=((8, 7), (-4, 10)),
        hazards=((-2, 3), (4, 9)),
    ),
    # Climb the cliff straight ahead, with a high perch above the exit.
    "Red_Canyon": RoomLayout(
        decks=((-10, -4, 4), (-6, 0, 7), (-2, 5, 11), (3, 10, 14)),
        slots=((-8, 0, 128.), (-3, 7, 96.), (7, 14, 128.)),
        sockets=((-4, 8), (5, 15)),
    ),
    # The central chimney bypasses a tight staircase on one side.
    "Windheart_Sky_City": RoomLayout(
        decks=((-11, -6, 4), (-8, -3, 7), (-10, -5, 11), (-7, -2, 14)),
        slots=((6, 0, 160.), (-5, 7, 96.), (-4, 14, 96.), (-9, 4, 64.)),
        sockets=((4, 6), (-3, 15)),
        winds=((-1, 0, 14),),
    ),
    # Two long rooftops joined by narrow, offset fire escapes.
    "Moon_City": RoomLayout(
        decks=((-4, 2, 3), (-10, 4, 6), (-3, 3, 9), (1, 11, 12)),
        slots=((7, 0, 160.), (-7, 6, 128.), (6, 12, 160.)),
        sockets=((-6, 7), (8, 13)),
        hazards=((-4, 6),),
    ),
    # Drop down the centre of a pair of overlapping shelves or ride
    # the far current up to the guarded end of the upper reflection.
    "Inverted_Harbor": RoomLayout(
        decks=((2, 8, 3), (-8, 7, 6), (-9, -4, 9), (-7, 8, 12)),
        slots=((-5, 0, 160.), (-1, 6, 160.), (5, 12, 128.)),
        sockets=((6, 4), (-6, 10)),
        winds=((9, 0, 12),),
        hazards=((0, 12),),
    ),
}


def chapter_room(stage: str, arena: int, span: int, count: int) -> RoomLayout:
    layout = CHAPTER_ROOMS[stage]
    # Reverse the second visit. On the last visit shift the route one
    # column toward the exit, keeping the landings inside the gate posts.
    def x(offset):
        return span // 2 + (1 if arena == 6 else 0) + (-offset if arena == 4 else offset)

    return RoomLayout(
        decks=tuple((min(x(a), x(b)), max(x(a), x(b)), h) for a, b, h in layout.decks),
        slots=tuple((x(dx), h, patrol) for dx, h, patrol in layout.slots[:count]),
        sockets=tuple((x(dx), h) for dx, h in layout.sockets),
        winds=tuple((min(x(dx), x(dx + 1)), lo, hi) for dx, lo, hi in layout.winds),
        hazards=tuple((x(dx), h) for dx, h in layout.hazards),
    )


def combat_rooms(plan: LevelPlan) -> None:
    """Keep the spiral as the default and allow individually authored routes."""
    rooms = sorted((a, b, n) for n, a, b in plan.arenas if n != 3)
    stage = plan.identifier
    for i, ((left, right, arena), pack) in enumerate(zip(rooms, FORMATIONS[stage], strict=True)):
        floor = next(y for a, b, y, _ in plan.islands if a <= left < right <= b)
        span = right - left
        if arena in (1, 4, 6) and stage in CHAPTER_ROOMS:
            layout = chapter_room(stage, arena, span, len(pack))
        else:
            layout = LAYOUTS.get((stage, arena)) or spiral(stage, i, arena, span)
        for a, b, rise in layout.decks:
            if not 0 < a < b < span:
                raise ValueError(f"deck outside {stage} arena {arena}")
            plan.balconies.append((left + a, left + b, floor + rise))
        plan.winds.extend((left + dx, floor + lo, floor + hi) for dx, lo, hi in layout.winds)
        plan.hazards.extend((left + dx, floor + dy) for dx, dy in layout.hazards)
        plan.room_sockets[arena] = [(left + dx, floor + dy) for dx, dy in layout.sockets]
        for role, (dx, rise, patrol) in zip(pack, layout.slots, strict=True):
            if role == "-":
                continue
            kind = {"B": "Slime", "M": "Familiar", "G": "HeroicSpirit"}[role]
            hp = round((0.8 if stage == "Dusk_Coast" else 1.0) + i * 0.08, 2)
            x = left + dx
            plan.patrols[x] = patrol
            plan.enemies.append((x, kind, arena, hp))
            plan.enemy_floors[x] = floor + rise


def spiral(stage: str, i: int, arena: int, span: int) -> RoomLayout:
    decks, winds, hazards = [], [], []
    mid = span // 2
    mirror = i in (1, 4) or (stage == "Inverted_Harbor" and i == 3)

    def column(dx):
        return span - dx if mirror else dx

    def deck(a, b, rise):
        lo, hi = sorted((column(a), column(b)))
        decks.append((lo, hi, rise))

    # A full jump clears one step but never two. Overlaps at the bends
    # allow standing jumps, and the outer two columns remain open shafts.
    step = 4 if stage in ("Red_Canyon", "Windheart_Sky_City") else 3
    gallery = step + 3
    crown = gallery + step + 3
    turn = 14 if stage == "Dusk_Coast" and i == 0 else 8 + i % 3
    deck(span - turn, span - 3, step)
    if stage in ("Red_Canyon", "Moon_City") or i == 5:
        deck(4, mid, gallery)
        deck(mid + 3, span - 5, gallery)
    else:
        deck(4, span - 5, gallery)
    deck(3, turn, gallery + step)
    deck(5, span - 7 + i % 3, crown)

    if stage in ("Windheart_Sky_City", "Inverted_Harbor"):
        # Beside the landing, so the lift never overwrites a solid tile.
        x = min(column(span - 2), column(span - 1))
        winds.append((x, 0, gallery))
    if stage == "Tidal_Station":
        hazards.append((column(mid - 4), gallery))
    elif stage in ("Moon_City", "Inverted_Harbor") and i >= 2:
        hazards.append((column(9), crown))

    slots = [(mid + 2, 0), (mid - 2, gallery), (span - 10, crown), (span - 6, step)]
    sockets = [(6 if arena % 2 else span - 6, 7)]
    if arena >= 4:
        sockets.append((span - 4 if arena % 2 else 4, 1))
    return RoomLayout(
        decks=tuple(decks),
        slots=tuple((column(dx), rise, 160.) for dx, rise in slots[:len(FORMATIONS[stage][i])]),
        sockets=tuple(sockets),
        winds=tuple(winds),
        hazards=tuple(hazards),
    )


def expand_route(base: LevelPlan) -> LevelPlan:
    """Preserve the opening and finale. Insert four different traversal districts."""
    cut, extra = 350, WIDTH - BASE_WIDTH
    def shift(x):
        return x + extra if x >= cut else x

    stage = base.identifier
    road, decks = [], [(shift(a), shift(b), y) for a, b, y in base.balconies]
    winds = [(shift(x), lo, hi) for x, lo, hi in base.winds]
    hazards = [(shift(x), y) for x, y in base.hazards]
    enemies = [(shift(x), kind, arena, hp) for x, kind, arena, hp in base.enemies]
    arenas = [(arena, shift(a), shift(b)) for arena, a, b in base.arenas]
    # Keep the last pre-boss lantern as an extra retry point. The other lamps
    # are spaced by twice the original mean interval, snapped to safe platforms.
    first, middle, last = base.checkpoints
    lamps = [first, middle, last, 515, 685, 855, 1025, last + extra]
    entry = next(i for i in base.islands if i[0] <= cut <= i[1])
    road.extend(i for i in base.islands if i[1] < cut)
    slime, flyer, knight = "Slime", "Familiar", "HeroicSpirit"
    # Vary the gap rhythm and the approach to each sealed bridge.
    spans = [(0, 28), (32, 62), (66, 112), (116, 147), (151, 188)]
    for district, heights in enumerate(RELIEF[stage]):
        start = cut + district * 192
        arena = 4 + district  # 3 is the persistent final-gate identifier
        arenas.append((arena, start + 34, start + 60))
        for index, ((a, b), rise) in enumerate(zip(spans, heights)):
            left, right, y = start + a, start + b, entry[2] + rise
            if index in (2, 3):
                right -= (district + index) % 3
            if index in (3, 4):
                left -= (district + index - 1) % 3
            lo = entry[0] if (district, index) == (0, 0) else left
            hi = entry[1] + extra if (district, index) == (3, 4) else right
            road.append((lo, hi, y, entry[3]))
            if index == 1:
                continue  # Filled by combat_rooms.
            variant = (index + district) % 4
            if stage in ("Windheart_Sky_City", "Inverted_Harbor") and variant != 2:
                winds.append((left + 2, y, y + 7))
                decks.append((left + 5, left + 14, y + 5))
                decks.append((left + 17, right - 3, y + 3))
            elif stage == "Tidal_Station":
                decks.append((left + 5, right - 4, y + 3))
                hazards.append((left + 11 + variant, y + 3))
            elif stage in ("Red_Canyon", "Moon_City") or variant == 2:
                decks.extend([(left + 4, left + 11, y + 3), (left + 14, right - 5, y + 6)])
                if variant % 2:
                    hazards.append((left + 17, y + 6))
            else:
                decks.append((left + 6 + variant, right - 6, y + 3))
            # Preserve a clear landing around every checkpoint.
            for dx, kind in [(8, (knight, slime, flyer, knight)[variant]),
                             (right - left - 6, (flyer, knight, slime, flyer)[variant])]:
                x = left + dx
                if all(abs(x - lamp) > (17 if kind == flyer else 5) for lamp in lamps):
                    enemies.append((x, kind, 0, 1.1 + district * 0.12))
    road.extend((a + extra, b + extra, y, material)
                for a, b, y, material in base.islands if a > cut)
    plan = LevelPlan(stage, road, decks, winds, hazards, lamps, enemies, sorted(arenas))
    combat_rooms(plan)
    plan.enemies.sort()
    return plan


def build_collision(plan: LevelPlan) -> list[list[int]]:
    cells = [[0 for _ in range(WIDTH)] for _ in range(HEIGHT)]

    def platform(left: int, right: int, top: int, depth: int = 3, material: int = 1) -> None:
        for y in range(max(0, top - depth), top):
            for x in range(max(0, left), min(WIDTH, right + 1)):
                cells[y][x] = material

    def hazard(x: int, y: int) -> None:
        if 0 <= x < WIDTH and 0 <= y < HEIGHT and cells[y][x] == 0:
            cells[y][x] = 3

    def wind_column(x: int, bottom: int, top: int) -> None:
        for y in range(bottom, top + 1):
            if 0 <= x < WIDTH and 0 <= y < HEIGHT and cells[y][x] == 0:
                cells[y][x] = 4

            if 0 <= x + 1 < WIDTH and cells[y][x + 1] == 0:
                cells[y][x + 1] = 4


    islands = plan.islands
    for left, right, top, material in islands:
        platform(left, right, top, 4 if material == 1 else 3, material)

    # Every critical-path pit has a cloud rescue floor 160 px below the route
    # and an alternating shelf. The 96 px shelf jump and explicit
    # mantle anchors create a readable fall-recovery loop instead of a death
    # funnel, while the original upper gap remains intact.
    for route in recovery_routes(islands):
        platform(route["gap_left"], route["gap_right"], route["rescue_top"], 1, 2)
        platform(route["shelf_left"], route["shelf_right"], route["shelf_top"], 1, 2)

    for left, right, top in plan.balconies:
        platform(left, right, top, 1, 2)
    for wind in plan.winds:
        wind_column(*wind)
    for point in plan.hazards:
        hazard(*point)
    return cells


def surface_y(cells: list[list[int]], x: int) -> int:
    solids = [y for y in range(HEIGHT) if cells[y][x] in (1, 2)]
    return max(solids) + 1 if solids else 10


def build_project(plan: LevelPlan) -> dict:
    sky = plan.identifier == "Windheart_Sky_City"
    islands = plan.islands
    collision = build_collision(plan)

    enemy_kind_uid = 100
    backdrop_kind_uid = 101
    checkpoint_id_uid = 300
    enemy_kind_field_uid = 301
    enemy_arena_field_uid = 302
    enemy_health_field_uid = 303
    gate_arena_field_uid = 304
    backdrop_kind_field_uid = 305
    backdrop_scale_field_uid = 306
    backdrop_depth_field_uid = 307
    enemy_patrol_field_uid = 308
    climb_direction_field_uid = 309

    gameplay = layer_instance("Gameplay", "Entities", 10)
    decor = layer_instance("Decor", "Entities", 11)
    terrain = layer_instance("TerrainTiles", "Tiles", 13)
    terrain["__tilesetDefUid"] = TILESET_UID
    terrain["__tilesetRelPath"] = TILESET_PATH
    collision_layer = layer_instance("Collision", "IntGrid", 12)

    def add_gameplay(
        identifier: str,
        x: int,
        y: int,
        fields=None,
        color="#FFFFFF",
        width: int = GRID,
        height: int = GRID,
    ) -> None:
        gameplay["entityInstances"].append(
            entity_instance(identifier, x, y, color, fields or [], width, height)
        )

    add_gameplay("PlayerStart", 4, surface_y(collision, 4), color="#4FE6FF")

    # TidePoint coordinates are the bottom of a rail or the centre of a pickup.
    # Positive rail lengths face right. Negative ones face left.
    def point(x, y, role, length=0):
        add_gameplay("TidePoint", x, y, [
            field_instance("role", 310, "String", role),
            field_instance("heightCells", 311, "Int", length),
        ], "#FFBF52" if role == "Relic" else "#57FFDD")

    def road(x):
        return next(y for a, b, y, _ in islands if a <= x <= b)

    # A warm-up outside the first gate, then a distinct traversal challenge.
    # Each relic sits above a real surface (the last is in the recovery shaft).
    relic, sockets, rails = {
        "Dusk_Coast": (106, [(12, 10), (48, 13), (158, 14), (174, 11), (208, 13)], []),
        "Tidal_Station": (77, [(22, 13), (38, 13), (86, 12), (166, 15)], []),
        "Red_Canyon": (95, [(35,15), (61,17), (96,22)], [(40,11,6), (97,15,-6), (162,14,-6)]),
        "Windheart_Sky_City": (189, [(27,16), (171,23), (180,27), (189,30)], [(17,9,6), (173,14,8), (191,18,-10)]),
        "Moon_City": (201, [(39,16), (181,13), (197,10), (228,15)], [(22,9,6), (185,9,6), (202,9,-6)]),
        "Inverted_Harbor": (60, [(22,13), (60,5), (80,14), (114,15)], [(33,9,3), (61,4,-6), (98,11,4)]),
    }[plan.identifier]
    point(relic, surface_y(collision, relic) + 1 if relic != 60 else 6, "Relic")
    for x, y in sockets:
        point(x, y, "Socket")
    for x, y, length in rails:
        point(x, y, "Rail", length)

    # Clear the gap first. A running jump from the lip must land before
    # either pickup, leaving room to jump again or walk under the balcony.
    exit_x = next(right for arena, _, right in plan.arenas if arena == 2)
    bank, end, lower, _ = next(island for island in islands if island[0] > exit_x)
    fork = bank + 11
    upper = next(y for a, b, y in plan.balconies if a < fork < b and lower < y <= lower + 4)
    if fork + 4 > end or any(abs(x - fork) < 8 for x, *_ in plan.enemies):
        raise ValueError(f"unsafe tide choice in {plan.identifier}")
    point(fork, lower + 1, "Low")
    point(fork, upper + 1, "High")
    for arena, a, b in plan.arenas:
        base = road(a)
        for x, y in plan.room_sockets.get(arena, ()):
            point(x, y, "Socket")
        if rails:
            height = 5 if arena == 3 else 8
            point(a+2, base, "Rail", height)
            point(b-2, base, "Rail", -height)
    if len({tuple(e["__grid"]) for e in gameplay["entityInstances"] if e["__identifier"] == "TidePoint"}) != sum(e["__identifier"] == "TidePoint" for e in gameplay["entityInstances"]):
        raise ValueError(f"overlapping tide points in {plan.identifier}")

    for route in recovery_routes(islands):
        for x, y, direction in [
            (route["gap_left"], route["left_top"] - 1, -1),
            (route["gap_right"], route["right_top"] - 1, 1),
            (route["shelf_anchor_x"], route["shelf_top"] - 1, route["shelf_direction"]),
        ]:
            add_gameplay(
                "ClimbAnchor",
                x,
                y,
                [field_instance("direction", climb_direction_field_uid, "Int", direction)],
                "#6FE8FF",
            )

    for checkpoint_id, x in enumerate(plan.checkpoints):
        add_gameplay(
            "Checkpoint",
            x,
            next(top for left, right, top, _ in islands if left <= x <= right),
            [field_instance("id", checkpoint_id_uid, "Int", checkpoint_id)],
            "#FFD166",
        )

    for x, kind, arena, health in plan.enemies:
        patrol_range = 160.0 if arena else {
            "Slime": 96.0,
            "Familiar": 144.0,
            "HeroicSpirit": 112.0,
        }[kind]
        # Walk the tutorial guard to the bridge lip. Runtime clamping still
        # keeps both feet on the island while the player waits across the gap.
        if plan.identifier == "Dusk_Coast" and x == 100:
            patrol_range = 384.0
        y = plan.enemy_floors.get(x, surface_y(collision, x))
        # The hive and tether sit below the catwalk, the wind seal above it.
        if not sky and arena == 3 and kind == "Slime":
            y = islands[-1][2]
        add_gameplay(
            "EnemySpawn",
            x,
            y,
            [
                field_instance("kind", enemy_kind_field_uid, "LocalEnum.EnemyKind", kind),
                field_instance("arena", enemy_arena_field_uid, "Int", arena),
                field_instance("healthMultiplier", enemy_health_field_uid, "Float", health),
                field_instance("patrolRange", enemy_patrol_field_uid, "Float", plan.patrols.get(x, patrol_range)),
            ],
            {"Slime": "#78D689", "Familiar": "#A8A0FF", "HeroicSpirit": "#E85D75"}[kind],
        )

    for arena, left, right in plan.arenas:
        # Keep the seal visible at the highest jump above the return path.
        top = max((y for a, b, y in plan.balconies if left < a <= b < right),
                  default=surface_y(collision, left))
        height = 288 if arena == 3 else (top - surface_y(collision, left) + 5) * GRID
        for x in (left, right):
            add_gameplay(
                "CombatGate",
                x,
                surface_y(collision, x),
                [field_instance("arena", gate_arena_field_uid, "Int", arena)],
                "#58E6FF",
                height=height,
            )

    add_gameplay("Goal", WIDTH - 5, surface_y(collision, WIDTH - 5), color="#8FFFFF")

    backdrop_specs = [] if not sky else [
        ("Cloud", 10, 30, 1.1, 0), ("Island", 24, 25, 0.75, 2),
        ("Tower", 36, 22, 0.62, 3), ("Cloud", 52, 35, 1.4, 0),
        ("Waterfall", 62, 17, 0.8, 4), ("Aqueduct", 78, 26, 0.7, 3),
        ("Island", 94, 32, 0.9, 1), ("Windmill", 108, 24, 0.8, 4),
        ("Cloud", 120, 38, 1.2, 0), ("Temple", 138, 25, 0.72, 3),
        ("Crystal", 151, 20, 0.75, 4), ("Tower", 166, 28, 0.72, 2),
        ("Windmill", 181, 31, 1.05, 3), ("Island", 197, 24, 0.82, 1),
        ("Waterfall", 208, 20, 1.0, 4), ("Tree", 220, 26, 0.9, 3),
        ("Cloud", 236, 36, 1.55, 0), ("Island", 250, 21, 0.68, 3),
        ("Aqueduct", 267, 28, 0.88, 2), ("Temple", 282, 24, 0.80, 3),
        ("Tower", 297, 30, 0.68, 2), ("Crystal", 310, 22, 1.0, 4),
        ("Cloud", 326, 37, 1.4, 0), ("Tree", 339, 25, 1.0, 3),
        ("Island", 352, 30, 0.88, 1), ("Waterfall", 361, 18, 1.05, 4),
        ("Temple", 371, 25, 1.12, 3), ("Crystal", 380, 20, 1.28, 4),
    ]
    for kind, x, y, scale, depth in backdrop_specs:
        decor["entityInstances"].append(
            entity_instance(
                "Backdrop",
                x,
                y,
                "#D8F3FF",
                [
                    field_instance("kind", backdrop_kind_field_uid, "LocalEnum.BackdropKind", kind),
                    field_instance("scale", backdrop_scale_field_uid, "Float", scale),
                    field_instance("depth", backdrop_depth_field_uid, "Int", depth),
                ],
            )
        )

    # LDtk stores IntGrid CSV from top row to bottom row.
    collision_layer["intGridCsv"] = [
        collision[y][x]
        for y in range(HEIGHT - 1, -1, -1)
        for x in range(WIDTH)
    ]

    # A real LDtk Tiles layer lets bevy_ecs_ldtk batch the dense terrain while
    # the IntGrid remains the authoritative gameplay/collision representation.
    for y in range(HEIGHT - 1, -1, -1):
        for x in range(WIDTH):
            value = collision[y][x]
            if value == 0:
                continue
            variant = (x * 17 + y * 29) % 4
            tile_id = {
                1: variant,
                2: 4 + variant % 2,
                3: 6,
                4: 7,
            }[value]
            terrain["gridTiles"].append(
                {
                    "px": [x * GRID, (HEIGHT - 1 - y) * GRID],
                    "src": [tile_id * GRID, 0],
                    "f": 0,
                    "t": tile_id,
                    "d": [x + (HEIGHT - 1 - y) * WIDTH],
                    "a": 1,
                }
            )

    gameplay_def = layer_def("Gameplay", 10, "Entities")
    decor_def = layer_def("Decor", 11, "Entities")
    terrain_def = layer_def("TerrainTiles", 13, "Tiles")
    terrain_def["tilesetDefUid"] = TILESET_UID
    collision_def = layer_def("Collision", 12, "IntGrid")
    collision_def["intGridValues"] = [
        {"value": 1, "identifier": "StoneSolid", "color": "#817B69", "tile": None, "groupUid": 0},
        {"value": 2, "identifier": "CloudSolid", "color": "#E8F1F5", "tile": None, "groupUid": 0},
        {"value": 3, "identifier": "ArcHazard", "color": "#E49B2F", "tile": None, "groupUid": 0},
        {"value": 4, "identifier": "WindLift", "color": "#6FE8FF", "tile": None, "groupUid": 0},
    ]

    enemy_fields = [
        field_def("kind", enemy_kind_field_uid, "LocalEnum.EnemyKind", f"F_Enum({enemy_kind_uid})"),
        field_def("arena", enemy_arena_field_uid, "Int", "F_Int"),
        field_def("healthMultiplier", enemy_health_field_uid, "Float", "F_Float"),
        field_def("patrolRange", enemy_patrol_field_uid, "Float", "F_Float"),
    ]
    gate_fields = [field_def("arena", gate_arena_field_uid, "Int", "F_Int")]
    climb_anchor_fields = [
        field_def("direction", climb_direction_field_uid, "Int", "F_Int")
    ]
    backdrop_fields = [
        field_def("kind", backdrop_kind_field_uid, "LocalEnum.BackdropKind", f"F_Enum({backdrop_kind_uid})"),
        field_def("scale", backdrop_scale_field_uid, "Float", "F_Float"),
        field_def("depth", backdrop_depth_field_uid, "Int", "F_Int"),
    ]

    key = "windheart-sky-city" if sky else plan.identifier
    project_iid = iid(f"project:{key}")
    level_iid = iid(f"level:{key}")
    return {
        "__header__": {
            "fileType": "LDtk Project JSON",
            "app": "LDtk",
            "doc": "https://ldtk.io/json",
            "schema": "https://ldtk.io/files/JSON_SCHEMA.json",
            "appAuthor": "Sebastien 'deepnight' Benard",
            "appVersion": "1.5.3",
            "url": "https://ldtk.io",
        },
        "jsonVersion": "1.5.3",
        "appBuildId": 473738,
        "nextUid": 600,
        "identifierStyle": "Capitalize",
        "iid": project_iid,
        "worldLayout": "Free",
        "worldGridWidth": WIDTH * GRID,
        "worldGridHeight": HEIGHT * GRID,
        "defaultLevelWidth": WIDTH * GRID,
        "defaultLevelHeight": HEIGHT * GRID,
        "defaultPivotX": 0,
        "defaultPivotY": 0,
        "defaultGridSize": GRID,
        "defaultEntityWidth": GRID,
        "defaultEntityHeight": GRID,
        "bgColor": "#75BDE7",
        "defaultLevelBgColor": "#75BDE7",
        "minifyJson": False,
        "externalLevels": False,
        "exportTiled": False,
        "simplifiedExport": False,
        "imageExportMode": "None",
        "exportLevelBg": True,
        "pngFilePattern": None,
        "backupOnSave": False,
        "backupLimit": 10,
        "backupRelPath": None,
        "levelNamePattern": "Level_%idx",
        "tutorialDesc": None,
        "flags": [],
        "toc": [],
        "customCommands": [],
        "dummyWorldIid": iid("world:default"),
        "worlds": [],
        "defs": {
            "layers": [gameplay_def, decor_def, terrain_def, collision_def],
            "entities": [
                entity_def("PlayerStart", 200, "#4FE6FF", max_count=1),
                entity_def("Checkpoint", 201, "#FFD166", [field_def("id", checkpoint_id_uid, "Int", "F_Int")]),
                entity_def("EnemySpawn", 202, "#E85D75", enemy_fields),
                entity_def("CombatGate", 203, "#58E6FF", gate_fields, GRID, 288, False, True),
                entity_def("Goal", 204, "#8FFFFF", max_count=1),
                entity_def("Backdrop", 205, "#D8F3FF", backdrop_fields),
                entity_def("ClimbAnchor", 206, "#6FE8FF", climb_anchor_fields),
                entity_def("TidePoint", 207, "#57FFDD", [
                    field_def("role", 310, "String", "F_String"),
                    field_def("heightCells", 311, "Int", "F_Int"),
                ]),
            ],
            "tilesets": [
                {
                    "__cWid": 8,
                    "__cHei": 1,
                    "identifier": "SkyCityTiles",
                    "uid": TILESET_UID,
                    "relPath": TILESET_PATH,
                    "embedAtlas": None,
                    "pxWid": 256,
                    "pxHei": 32,
                    "tileGridSize": GRID,
                    "spacing": 0,
                    "padding": 0,
                    "tags": [],
                    "tagsSourceEnumUid": None,
                    "enumTags": [],
                    "customData": [],
                    "savedSelections": [],
                    "cachedPixelData": None,
                }
            ],
            "enums": [
                {
                    "identifier": "EnemyKind",
                    "uid": enemy_kind_uid,
                    "values": [
                        {"id": "Slime", "tileRect": None, "color": 7919241},
                        {"id": "Familiar", "tileRect": None, "color": 11051263},
                        {"id": "HeroicSpirit", "tileRect": None, "color": 15228277},
                    ],
                    "iconTilesetUid": None,
                    "externalRelPath": None,
                    "externalFileChecksum": None,
                    "tags": [],
                },
                {
                    "identifier": "BackdropKind",
                    "uid": backdrop_kind_uid,
                    "values": [
                        {"id": name, "tileRect": None, "color": color}
                        for name, color in [
                            ("Cloud", 14218239), ("Island", 8814474), ("Tower", 10724780),
                            ("Windmill", 12034385), ("Aqueduct", 11711192), ("Tree", 4356927),
                            ("Waterfall", 6089983), ("Temple", 13748195), ("Crystal", 6619135),
                        ]
                    ],
                    "iconTilesetUid": None,
                    "externalRelPath": None,
                    "externalFileChecksum": None,
                    "tags": [],
                },
            ],
            "externalEnums": [],
            "levelFields": [],
        },
        "levels": [
            {
                "identifier": plan.identifier,
                "iid": level_iid,
                "uid": LEVEL_UID,
                "worldX": 0,
                "worldY": 0,
                "worldDepth": 0,
                "pxWid": WIDTH * GRID,
                "pxHei": HEIGHT * GRID,
                "__bgColor": "#75BDE7",
                "bgColor": None,
                "useAutoIdentifier": False,
                "bgRelPath": None,
                "bgPos": None,
                "bgPivotX": 0.5,
                "bgPivotY": 0.5,
                "__smartColor": "#A7D8ED",
                "__bgPos": None,
                "externalRelPath": None,
                "fieldInstances": [],
                "layerInstances": [gameplay, decor, terrain, collision_layer],
                "__neighbours": [],
            }
        ],
    }


def render_windheart() -> str:
    return json.dumps(build_project(expand_route(windheart_plan())), separators=(",", ":")) + "\n"


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "--check",
        action="store_true",
        help="fail when the committed LDtk project differs from deterministic output",
    )
    args = parser.parse_args()
    rendered = render_windheart()
    if args.check:
        if not OUTPUT.is_file() or OUTPUT.read_text(encoding="utf-8") != rendered:
            raise SystemExit(f"generated LDtk project is stale: {OUTPUT}")
        print(f"up to date: {OUTPUT}")
        return

    OUTPUT.parent.mkdir(parents=True, exist_ok=True)
    OUTPUT.write_text(rendered, encoding="utf-8")
    print(OUTPUT)


if __name__ == "__main__":
    main()
