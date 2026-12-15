#!/usr/bin/env python3
"""Author and verify the five campaign blockouts using the production LDtk schema."""
import argparse
import json
import os
import shutil
import struct
import subprocess
import tempfile
from pathlib import Path

from generate_sky_city_ldtk import (
    HEIGHT, ROOT, WIDTH, LevelPlan, build_project, recovery_routes,
)

ASSETS = ROOT / "assets"
# Positions use bottom-up grid coordinates. Keep the silhouette of the first
# stretch of broken bridge identical on both visits to the harbour.
BRIDGE = [(0, 27, 9, 1), (30, 58, 9, 1), (62, 90, 10, 1), (94, 125, 11, 1)]
S, F, H = "Slime", "Familiar", "HeroicSpirit"

PLANS = {
    1: LevelPlan(
        identifier="Dusk_Coast",
        islands=BRIDGE + [
            (129, 174, 10, 1), (178, 211, 12, 1), (215, 250, 11, 1),
            (254, 290, 9, 1), (294, 327, 10, 1), (331, 383, 10, 1),
        ],
        balconies=[
            (41, 50, 12), (73, 83, 13), (102, 111, 14),
            (137, 144, 13), (147, 155, 16), (161, 169, 13),
            (187, 200, 15), (221, 231, 14), (234, 244, 17),
            (265, 274, 12), (303, 314, 13), (318, 324, 16),
        ],
        winds=[], hazards=[], checkpoints=[5, 66, 182, 298, 344],
        enemies=[
            (100, H, 0, 0.7), (140, S, 1, 1.0), (154, H, 1, 0.8),
            (194, F, 0, 0.8), (226, S, 0, 1.0), (242, H, 0, 1.0),
            (263, S, 2, 1.0), (280, H, 2, 1.0), (309, F, 0, 1.0),
            (365, H, 3, 1.5),
        ],
        arenas=[(1, 132, 171), (2, 257, 287), (3, 350, 375)],
    ),
    2: LevelPlan(
        identifier="Tidal_Station",
        islands=[
            (0, 51, 9, 1), (55, 93, 8, 1), (97, 145, 10, 1),
            (149, 194, 9, 1), (198, 236, 11, 1), (240, 287, 9, 1),
            (291, 330, 11, 1), (334, 383, 10, 1),
        ],
        balconies=[
            (12, 39, 12), (60, 73, 11), (76, 87, 11), (109, 131, 13),
            (154, 168, 12), (171, 188, 12), (207, 228, 14),
            (249, 260, 12), (264, 278, 12), (298, 316, 14),
            (354, 369, 13),
        ],
        winds=[], hazards=[(70, 11), (166, 12), (219, 14), (274, 12)],
        checkpoints=[5, 101, 202, 295, 344],
        enemies=[
            (80, H, 0, 0.8), (113, F, 1, 1.0), (135, S, 1, 1.0),
            (159, S, 0, 1.0), (182, H, 0, 0.9), (224, F, 0, 1.0),
            (253, H, 2, 1.1), (269, F, 2, 1.0), (281, S, 2, 1.0),
            (310, H, 0, 1.0), (362, F, 3, 1.4), (372, H, 3, 1.1),
        ],
        arenas=[(1, 105, 141), (2, 244, 284), (3, 350, 375)],
    ),
    3: LevelPlan(
        identifier="Red_Canyon",
        islands=[
            (0, 24, 9, 1), (28, 48, 11, 1), (52, 74, 13, 1),
            (78, 99, 15, 1), (103, 138, 16, 1), (142, 166, 14, 1),
            (170, 192, 12, 1), (196, 218, 10, 1), (222, 242, 12, 1),
            (246, 281, 14, 1), (285, 306, 16, 1), (310, 334, 18, 1),
            (338, 383, 19, 1),
        ],
        balconies=[
            (12, 18, 12), (32, 38, 14), (41, 46, 17), (57, 64, 16),
            (82, 88, 18), (91, 96, 21), (113, 119, 19), (122, 129, 22),
            (146, 151, 17), (155, 161, 20), (175, 183, 15),
            (202, 208, 13), (226, 232, 15), (235, 240, 18),
            (254, 260, 17), (263, 269, 20), (272, 277, 17),
            (290, 297, 19), (315, 320, 21), (323, 329, 24),
            (355, 359, 22), (366, 370, 22),
        ],
        winds=[], hazards=[(44, 17), (125, 22), (267, 20), (326, 24)],
        checkpoints=[5, 81, 174, 289, 344],
        enemies=[
            (61, F, 0, 0.8), (94, S, 0, 1.0), (115, H, 1, 1.0),
            (128, F, 1, 1.1), (158, F, 0, 1.0), (186, H, 0, 1.0),
            (206, S, 0, 1.1), (237, F, 0, 1.1), (257, H, 2, 1.2),
            (265, F, 2, 1.1), (274, S, 2, 1.2), (294, F, 0, 1.0),
            (318, H, 0, 1.0), (368, F, 3, 2.0),
        ],
        arenas=[(1, 106, 135), (2, 249, 279), (3, 350, 375)],
    ),
    5: LevelPlan(
        identifier="Moon_City",
        islands=[
            (0, 42, 9, 1), (46, 78, 11, 1), (82, 128, 13, 1),
            (132, 163, 11, 1), (167, 208, 9, 1), (212, 240, 11, 1),
            (244, 289, 13, 1), (293, 319, 15, 1), (323, 383, 13, 1),
        ],
        balconies=[
            (11, 20, 12), (23, 39, 15), (51, 61, 14), (64, 74, 17),
            (93, 103, 16), (106, 119, 19), (137, 144, 14), (147, 159, 17),
            (172, 181, 12), (184, 201, 15), (217, 234, 14),
            (254, 262, 16), (265, 278, 19), (298, 313, 18),
            (326, 335, 16), (354, 360, 16), (365, 371, 16),
        ],
        winds=[], hazards=[(68, 17), (151, 17), (191, 15), (275, 19)],
        checkpoints=[5, 86, 171, 296, 344],
        enemies=[
            (33, F, 0, 1.1), (55, H, 0, 1.1), (71, F, 0, 1.1),
            (98, H, 1, 1.2), (113, F, 1, 1.1), (122, S, 1, 1.2),
            (140, H, 0, 1.2), (156, F, 0, 1.0), (198, F, 0, 1.1),
            (225, H, 0, 1.2), (258, H, 2, 1.2), (270, F, 2, 1.2),
            (282, H, 2, 1.1), (308, F, 0, 1.1), (330, H, 0, 1.2),
            (363, H, 3, 2.0),
        ],
        arenas=[(1, 90, 125), (2, 248, 286), (3, 350, 375)],
    ),
    6: LevelPlan(
        identifier="Inverted_Harbor",
        islands=BRIDGE + [
            (129, 170, 9, 1), (174, 201, 8, 1), (205, 238, 10, 1),
            (242, 286, 12, 1), (290, 313, 10, 1), (317, 339, 8, 1),
            (343, 383, 10, 1),
        ],
        balconies=[
            (10, 24, 12), (34, 52, 12), (67, 82, 13), (99, 118, 14),
            (138, 148, 12), (151, 162, 15), (181, 195, 11),
            (213, 221, 13), (224, 233, 16), (250, 262, 15), (265, 278, 18),
            (298, 309, 13), (323, 334, 11), (354, 363, 13), (366, 371, 13),
        ],
        winds=[(63, 10, 15), (176, 8, 14), (207, 10, 18), (292, 10, 16)],
        hazards=[(46, 12), (112, 14), (157, 15), (229, 16), (273, 18), (329, 11)],
        checkpoints=[5, 98, 179, 297, 345],
        enemies=[
            (38, H, 0, 1.1), (76, F, 0, 1.0), (107, H, 0, 1.1),
            (143, H, 1, 1.2), (154, F, 1, 1.1), (165, S, 1, 1.2),
            (190, H, 0, 1.1), (217, F, 0, 1.0), (231, H, 0, 1.1),
            (255, F, 2, 1.2), (268, H, 2, 1.2), (281, H, 2, 1.1),
            (304, F, 0, 1.1), (325, H, 0, 1.1), (358, H, 3, 1.5),
            (369, F, 3, 1.5),
        ],
        arenas=[(1, 132, 168), (2, 246, 284), (3, 350, 375)],
    ),
}


def validate(plan: LevelPlan, project: dict) -> None:
    """Check serialized cells and spawn positions against the game's one-way surfaces."""
    def require(condition, message):
        if not condition:
            raise ValueError(f"{plan.identifier}: {message}")

    layers = {layer["__identifier"]: layer for layer in project["levels"][0]["layerInstances"]}
    csv = layers["Collision"]["intGridCsv"]

    def cell(x, y):
        require(0 <= x < WIDTH and 0 <= y < HEIGHT, f"outside grid: {x}, {y}")
        return csv[(HEIGHT - 1 - y) * WIDTH + x]

    def floor(x, y):
        return cell(x, y - 1) in (1, 2) and cell(x, y) not in (1, 2, 3)

    require(plan.islands[0][0] == 0 and plan.islands[-1][1] == WIDTH - 1, "road endpoints")
    for left, right, top, _ in plan.islands:
        require(right > left and all(floor(x, top) for x in range(left, right + 1)),
                f"broken road at {left}")
    for route in recovery_routes(plan.islands):
        lo, hi = route["gap_left"], route["gap_right"]
        require(2 <= hi - lo + 1 <= 3 and abs(route["left_top"] - route["right_top"]) <= 3,
                f"jump outside budget at {lo}")
        require(all(floor(x, route["rescue_top"]) for x in range(lo, hi + 1))
                and all(floor(x, route["shelf_top"])
                        for x in range(route["shelf_left"], route["shelf_right"] + 1)),
                f"missing recovery at {lo}")
    for left, right, top in plan.balconies:
        require(any(a <= left <= right <= b and base < top for a, b, base, _ in plan.islands),
                f"no drop route at {left}")
        require(all(cell(x, top - 1) == 2 for x in range(left, right + 1)),
                f"missing balcony at {left}")
    for x, y in plan.hazards:
        require(cell(x, y) == 3 and cell(x, y - 1) == 2, f"misplaced hazard at {x}")
    for left, bottom, top in plan.winds:
        require(all(cell(x, y) == 4 for x in (left, left + 1) for y in range(bottom, top + 1)),
                f"blocked wind at {left}")

    entities = layers["Gameplay"]["entityInstances"]
    require(len({e["iid"] for e in entities}) == len(entities), "duplicate entity")
    gates, enemies, checkpoints = {}, {}, []
    starts, goals = [], []
    for entity in entities:
        kind = entity["__identifier"]
        x, row = entity["__grid"]
        y = HEIGHT - 1 - row
        fields = {f["__identifier"]: f["__value"] for f in entity["fieldInstances"]}
        if kind == "ClimbAnchor":
            require(fields["direction"] in (-1, 1) and floor(x + fields["direction"], y + 1),
                    f"unsafe mantle at {x}")
            continue
        require(floor(x, y), f"unsafe {kind} at {x}, {y}")
        if kind == "CombatGate":
            gates.setdefault(fields["arena"], []).append(x)
        elif kind == "EnemySpawn":
            enemies.setdefault(fields["arena"], []).append(x)
        elif kind == "Checkpoint":
            require(fields["id"] == len(checkpoints), f"checkpoint ID at {x}")
            checkpoints.append(x)
        elif kind == "PlayerStart":
            starts.append(x)
        elif kind == "Goal":
            goals.append(x)
    require(starts == [4] and goals == [379], "start or goal")
    require(checkpoints == sorted(set(plan.checkpoints)), "checkpoint order")
    require(set(gates) == {1, 2, 3} and set(enemies) - {0} == set(gates), "arena IDs")
    for arena, (left, right) in gates.items():
        require(all(left < x < right for x in enemies[arena]), f"enemy outside arena {arena}")
        require(not any(left <= x <= right for x in checkpoints), f"checkpoint in arena {arena}")
        require(any(a <= left < right <= b for a, b, _, _ in plan.islands),
                f"gap in arena {arena}")
    require(gates[1][1] < gates[2][0] and gates[2][1] < gates[3][0], "arena order")
    require(4 <= gates[3][0] - checkpoints[-1] <= 8 and gates[3][1] < goals[0],
            "final checkpoint or exit")


def check_vista(stem: str) -> Path:
    path = ASSETS / "images" / "levels" / f"{stem}.png"
    with path.open("rb") as stream:
        header = stream.read(24)
    if len(header) != 24 or header[:8] != b"\x89PNG\r\n\x1a\n" or header[12:16] != b"IHDR":
        raise ValueError(f"invalid PNG: {path}")
    width, height = struct.unpack(">II", header[16:])
    if height < 720 or abs(width / height - 2.5) > 0.03:
        raise ValueError(f"expected a 2.5:1 panorama, got {width}x{height}: {path}")
    return path


def preview(number: int, client: Path) -> None:
    """Use the client's existing asset paths, with isolated automatic and manual saves."""
    if not client.is_file():
        raise SystemExit(f"missing {client}, build with cargo build --bin client")
    stem = PLANS[number].identifier.lower() if number != 4 else "windheart"
    level = stem if number != 4 else "sky_city_of_winds"
    vista = check_vista(stem)
    with tempfile.TemporaryDirectory(prefix=f"emiyashiro-{stem}-") as directory:
        assets = Path(directory) / "assets"
        # Copy the selected pair under the names expected by the production client.
        for relative in ("", "images", "images/levels"):
            (assets / relative).mkdir()
            for source in (ASSETS / relative).iterdir():
                if source in (ASSETS / "images", ASSETS / "levels", ASSETS / "images/levels"):
                    continue
                if relative == "images/levels" and source.name == "windheart.png":
                    continue
                (assets / relative / source.name).symlink_to(source, target_is_directory=source.is_dir())
        (assets / "levels").mkdir()
        shutil.copyfile(ASSETS / "levels" / f"{level}.ldtk", assets / "levels/sky_city_of_winds.ldtk")
        shutil.copyfile(vista, assets / "images/levels/windheart.png")
        subprocess.run([client.resolve()], cwd=directory, check=True,
                       env={**os.environ, "EMIYASHIRO_ASSET_DIR": str(assets)})


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    options = parser.add_mutually_exclusive_group(required=True)
    options.add_argument("--write", action="store_true", help="regenerate the five LDtk files")
    options.add_argument("--check", action="store_true", help="check maps and panoramic assets")
    options.add_argument("--play", type=int, choices=range(1, 7), help="preview one level on Linux")
    parser.add_argument("--client", type=Path, default=ROOT / "target/debug/client")
    args = parser.parse_args()
    if args.play:
        preview(args.play, args.client)
        return
    if args.check:
        check_vista("windheart")
    for number, plan in PLANS.items():
        stem = plan.identifier.lower()
        path = ASSETS / "levels" / f"{stem}.ldtk"
        project = build_project(plan)
        validate(plan, project)
        data = json.dumps(project, separators=(",", ":")) + "\n"
        if args.write:
            path.write_text(data, encoding="utf-8")
        elif not path.is_file() or path.read_text(encoding="utf-8") != data:
            raise SystemExit(f"stale map: {path}")
        else:
            check_vista(stem)
        print(f"{number} {stem}: {len(plan.islands)-1} gaps, {len(plan.enemies)} spawns")


if __name__ == "__main__":
    main()
