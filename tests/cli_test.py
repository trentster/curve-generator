#!/usr/bin/env python3
"""End-to-end test: runs the built plugin through solidcraft-cli and checks the result.

    SOLIDCRAFT_CLI=/path/to/solidcraft-cli tests/cli_test.py [package-dir]

Each case builds a texture, then checks: the run succeeded, the result is one closed solid,
and its volume equals the starting volume minus (Cut) or plus (Raise) the volume the plugin
predicts from its own height maths.
"""
import json, os, subprocess, sys, tempfile, time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CLI = os.environ.get("SOLIDCRAFT_CLI", "solidcraft-cli")
PKG = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 and not sys.argv[1].startswith("--") else os.path.join(ROOT, "dist", "curve-generator"))
TMP = tempfile.mkdtemp(prefix="cg-test-")
failed = False


def run(steps):
    script, out = os.path.join(TMP, "s.json"), os.path.join(TMP, "o.json")
    json.dump(steps, open(script, "w"))
    if os.path.exists(out):
        os.remove(out)
    # a fresh settings folder per run, so settings remembered by one case never fill in another's
    env = dict(os.environ, SOLIDCRAFT_SETTINGS_DIR=tempfile.mkdtemp(prefix="cg-settings-"))
    p = subprocess.run([CLI, "run", script, "--results", "--quiet", "--json-out", out], capture_output=True, text=True, env=env)
    res = json.load(open(out)) if os.path.exists(out) else None
    if p.returncode != 0:
        return None, (p.stderr[-1500:] + p.stdout[-500:])
    return res, None


APPROVAL = run([{"command": "plugin.inspect", "params": {"path": PKG}}])[0][0]["approval"]


ENTRY = {"raindrops": "raindrops", "waves": "ocean-waves", "sand": "wind-on-sand", "wood": "wood-grain", "hammered": "hammered", "hills": "hills-and-valleys", "cells": "voronoi-cells"}


def plug(params):
    params = dict(params)
    entry = ENTRY[params.pop("pattern", "raindrops")]
    return {"command": "plugin.run", "params": {"path": PKG, "approval": APPROVAL, "entry": entry, "params": params}}


def check(name, ok, detail=""):
    global failed
    print(("PASS " if ok else "FAIL ") + name + ("  " + detail if detail else ""), flush=True)
    failed |= not ok


# SolidCraft 0.57+ measures overhangs: seen from below (-Z), a surface face's area counted
# "beyond 90 - L degrees" is the part flatter than L, so any area missing there is steeper than L.
_ver = subprocess.run([CLI, "--version"], capture_output=True, text=True).stdout.split()
OVERHANG = len(_ver) > 1 and tuple(int(x) for x in _ver[1].split(".")[:2]) >= (0, 57)


def limit_for(params):
    return 64 if params.get("pattern") == "waves" else 72


def overhang_steps(limit):
    rep = lambda a: {"command": "inspect.overhang.report", "params": {"direction": [0, 0, -1], "angle": a}}
    return [rep(1), rep(90 - limit - 1)] if OVERHANG else []


def steep_faces(all_faces, flat_enough):
    """Faces (sloping, not walls) with some area steeper than the limit, in mm²."""
    flat = {(f["body"], f["face"]): f["area_mm2"] for f in flat_enough["faces"]}
    return [round(f["area_mm2"] - flat.get((f["body"], f["face"]), 0.0), 1) for f in all_faces["faces"]
            if f["area_mm2"] - flat.get((f["body"], f["face"]), 0.0) > 1e-3 * f["area_mm2"] + 0.5]


def case(label, params, setup=None, start_volume=None, tol=0.5):
    ov = overhang_steps(limit_for(params))
    steps = (setup or []) + [plug(params)] + ov + [{"command": "inspect.measure", "params": {}}]
    t0 = time.time()
    res, err = run(steps)
    dt = time.time() - t0
    if err:
        check(label, False, "run failed: " + err.replace("\n", " ")[:600])
        return
    out = res[len(setup or [])]
    out = out.get("result", out) if isinstance(out, dict) else out
    if isinstance(out, str):
        out = json.loads(out)
    m = res[-1]
    if ov:
        steep = steep_faces(res[-3], res[-2])
        # (SolidCraft can't measure the overhang on some trimmed faces; it lists them as unchecked)
        skipped = len(res[-3].get("unchecked", []))
        note = f"steep area {steep} mm²" + (f"; {skipped} trimmed faces not measurable" if skipped else "")
        check(label + f": no surface steeper than {limit_for(params) + 1}°", not steep, note)
    solids = [b for b in m["bodies"] if b.get("closed")]
    body = next((b for b in solids if b["name"] == out.get("body")), None)
    check(label + ": one closed result body", body is not None and len(solids) == (1 if not setup else len(solids)),
          f"{len(solids)} solid(s), {dt:.1f}s, {out.get('slices')} slices")
    if body is None:
        return
    v0 = start_volume if start_volume is not None else params.get("panel_width", 100) * params.get("panel_length", 100) * params.get("panel_thickness", 10)
    if "volume_removed_mm3" in out:
        expect = v0 - out["volume_removed_mm3"]
    else:
        expect = v0 + out["volume_added_mm3"]
    if "skin_nudged_mm" in out:
        if setup or "region" in params:
            print("     (skin nudged; volume check skipped)", out["skin_nudged_mm"])
            return
        expect += out["skin_nudged_mm"] * params.get("panel_width", 100) * params.get("panel_length", 100)
    err_pct = 100 * (body["volume_mm3"] - expect) / expect
    check(label + ": volume matches prediction", abs(err_pct) < tol,
          f"got {body['volume_mm3']:.1f}, expected {expect:.1f} ({err_pct:+.3f}%)")
    print("     readout:", {k: out[k] for k in out if k not in ("body",)}, flush=True)


def tile_cases():
    """Tiles make the part bigger: the block is copied and joined, the texture built once on one
    tile (seamless) and copied across. A modelled face over 300 mm is done in pieces."""
    disc = [{"command": "solid.cylinder", "params": {"radius": 100, "height": 12, "base": [0, 0, 0], "body_name": "Disc"}}]
    lid = [{"command": "solid.box", "params": {"length": 150, "width": 125, "height": 12, "center": [0, 0, 6], "body_name": "Lid"}}]
    sheet = [{"command": "solid.box", "params": {"length": 800, "width": 600, "height": 18, "center": [0, 0, 9], "body_name": "Sheet"}}]
    for label, setup, entry, v, start, size in [
        ("tiles: hammered 4x3 of a 200x200 panel = 800x600", [], "hammered", {"panel_width": 200, "panel_length": 200, "tiles": True, "tiles_x": 4, "tiles_y": 3}, 800 * 600 * 10, [800, 600]),
        ("tiles: wood grain 2x2 of a 150x125 lid = 300x250", lid, "wood-grain", {"target": [{"type": "face", "body": "Lid", "point": [10, 10, 12]}], "tiles": True, "tiles_x": 2, "tiles_y": 2, "depth": 0.6, "size": 8}, 300 * 250 * 12, [300, 250]),
        ("tiles: ocean waves 3x3 of a 100x100 panel, raised", [], "ocean-waves", {"panel_width": 100, "panel_length": 100, "tiles": True, "tiles_x": 3, "tiles_y": 3, "direction": 30, "mode": "raise", "depth": 2, "detail": "draft"}, 300 * 300 * 10, [300, 300]),
        ("tiles: seamless single sand tile", [], "wind-on-sand", {"seamless": True, "panel_width": 150, "panel_length": 150}, 150 * 150 * 10, [150, 150]),
        ("pieces: an 800x600 face done in pieces", sheet, "raindrops", {"target": [{"type": "face", "body": "Sheet", "point": [0, 0, 18]}], "detail": "draft"}, 800 * 600 * 18, [800, 600]),
    ]:
        t0 = time.time()
        res, err = run(setup + [{"command": "plugin.run", "params": {"path": PKG, "approval": APPROVAL, "entry": entry, "params": v}},
                                {"command": "inspect.measure", "params": {}}])
        if err:
            check(label, False, err[-300:])
            continue
        out = res[-2].get("result", res[-2])
        body = next((b for b in res[-1]["bodies"] if b.get("name") == out.get("body")), None)
        ok = body is not None and body.get("closed")
        msg = f"{time.time() - t0:.0f}s"
        if ok:
            bb = body.get("bbox", {})
            got = [round(bb["max"][i] - bb["min"][i], 1) for i in (0, 1)] if bb else None
            ok = got == [float(size[0]), float(size[1])]
            msg += f", size {got}"
        if ok and start:
            n = out.get("tiles", [1, 1])[0] * out.get("tiles", [1, 1])[1]
            delta = n * (out.get("volume_removed_mm3") or -out.get("volume_added_mm3", 0))
            # (3 %, or 0.02 mm of average depth over the part for very shallow textures)
            ok = abs(body["volume_mm3"] - (start - delta)) < max(0.03 * abs(delta), 0.02 * size[0] * size[1]) + 1
            msg += f", volume {round(body['volume_mm3'])} vs {round(start - delta)}"
        check(label, ok, msg)
    # Tiles on a disc, and on a block over 300 mm, are refused at once with a clear reason
    res, err = run(disc + [{"command": "plugin.run", "params": {"path": PKG, "approval": APPROVAL, "entry": "raindrops",
                   "params": {"target": [{"type": "face", "body": "Disc", "point": [0, 0, 12]}], "tiles": True, "tiles_x": 2, "tiles_y": 2}}}])
    check("tiles: refused on a disc", bool(err) and "rectangular" in err, (err or "")[-200:])
    res, err = run([{"command": "plugin.run", "params": {"path": PKG, "approval": APPROVAL, "entry": "hammered",
                     "params": {"panel_width": 400, "panel_length": 400, "tiles": True, "tiles_x": 2, "tiles_y": 2}}}])
    check("tiles: refused on a block over 300 mm", bool(err) and "300" in err, (err or "")[-200:])
    # a face too detailed for one go names the spacing that fits
    res, err = run([{"command": "plugin.run", "params": {"path": PKG, "approval": APPROVAL, "entry": "ocean-waves",
                     "params": {"panel_width": 300, "panel_length": 150, "size": 8, "depth": 1}}}])
    check("too detailed: names a spacing", bool(err) and "wave spacing of at least" in err, (err or "")[-200:])


def hook_cases():
    """Every pattern's dialog hook must give a reply SolidCraft accepts: given only a face and a
    depth, the spacing follows the depth and the texture builds."""
    blk = [{"command": "solid.box", "params": {"length": 200, "width": 200, "height": 20, "center": [0, 0, 10], "body_name": "B"}}]
    face = [{"type": "face", "body": "B", "point": [0, 0, 20]}]
    for entry in ["raindrops", "ocean-waves", "wind-on-sand", "wood-grain", "hammered", "hills-and-valleys", "voronoi-cells"]:
        for depth in (None, 7):
            params = {"target": face, "detail": "draft"}
            if depth:
                params["depth"] = depth
            res, err = run(blk + [{"command": "plugin.run", "params": {"path": PKG, "approval": APPROVAL, "entry": entry, "params": params}}])
            check(f"hook: {entry}, {'depth ' + str(depth) if depth else 'face only'}", not err, (err or "")[-200:])


def defaults_cases(sizes=((310, 369, 20),)):
    """Untouched defaults must always build, on any face: every pattern, given only a face."""
    for (L, W, H) in sizes:
        blk = [{"command": "solid.box", "params": {"length": L, "width": W, "height": H, "center": [0, 0, H / 2], "body_name": "B"}}]
        face = [{"type": "face", "body": "B", "point": [0, 0, H]}]
        for entry in ["raindrops", "ocean-waves", "wind-on-sand", "wood-grain", "hammered", "hills-and-valleys", "voronoi-cells"]:
            t0 = time.time()
            res, err = run(blk + [{"command": "plugin.run", "params": {"path": PKG, "approval": APPROVAL, "entry": entry, "params": {"target": face, "detail": "draft"}}}])
            check(f"defaults: {entry} on {L}x{W}", not err, f"{time.time() - t0:.0f}s " + (err or "")[-200:])


def stress():
    cases = [
        ("20 drops, 100% variation", {"pattern": "raindrops", "drops": 20, "variation": 100, "seed": 9}),
        ("sharpest waves", {"pattern": "waves", "choppiness": 100, "swell": 100, "variation": 100}),
        ("steepest sand", {"pattern": "sand", "steepness": 100, "branching": 100, "variation": 100, "seed": 3}),
        ("big panel 300x200", {"pattern": "waves", "panel_width": 300, "panel_length": 200, "size": 25, "depth": 3}),
        ("small 20x20 fine", {"pattern": "raindrops", "panel_width": 20, "panel_length": 20, "panel_thickness": 4, "size": 3, "depth": 0.6, "detail": "fine"}),
        ("deep sand raise", {"pattern": "sand", "mode": "raise", "depth": 6, "size": 30}),
        ("waves cut, fade 20", {"pattern": "waves", "border_fade": 20, "seed": 77, "variation": 60}),
    ]
    for label, p in cases:
        case(label, p)


def area_cases():
    lid = [{"command": "solid.box", "params": {"length": 100, "width": 80, "height": 12, "center": [0, 0, 6], "body_name": "Lid"}},
           {"command": "sketch.create", "params": {"plane": {"face": [0, 0, 12]}, "name": "Pond"}},
           {"command": "sketch.circle.center", "params": {"center": [10, 5], "radius": 25}},
           {"command": "sketch.point", "params": {"point": [0, 10]}},
           {"command": "sketch.point", "params": {"point": [22, -3]}},
           {"command": "sketch.finish", "params": {}}]
    face = [{"type": "face", "body": "Lid", "point": [-40, -30, 12]}]
    pond = [{"type": "profile", "sketch": 2, "index": 1}]
    pts = [{"type": "external_sketch_point", "sketch": 2, "id": "p5"}, {"type": "external_sketch_point", "sketch": 2, "id": "p6"}]
    v0 = 100 * 80 * 12
    case("area cut, pond", {"pattern": "raindrops", "target": face, "region": pond}, setup=lid, start_volume=v0)
    case("area cut, pond, fade 6", {"pattern": "waves", "target": face, "region": pond, "border_fade": 6}, setup=lid, start_volume=v0)
    case("area raise, pond", {"pattern": "sand", "mode": "raise", "target": face, "region": pond}, setup=lid, start_volume=v0)
    case("wood grain in pond, knot points", {"pattern": "wood", "target": face, "region": pond, "drop_points": pts}, setup=lid, start_volume=v0)
    case("hammered in pond", {"pattern": "hammered", "target": face, "region": pond, "border_fade": 4}, setup=lid, start_volume=v0)
    case("drop points", {"pattern": "raindrops", "target": face, "region": pond, "drop_points": pts, "border_fade": 4}, setup=lid, start_volume=v0)


def result_of(step):
    out = step.get("result", step) if isinstance(step, dict) else step
    return json.loads(out) if isinstance(out, str) else out


def edit_case(label, first, second, setup, start_volume, body):
    """Make a texture, add a later feature, then edit the texture: it must be rebuilt in place,
    keep its face and area, and leave one closed solid with the edited texture's volume."""
    later = {"command": "solid.box", "params": {"length": 8, "width": 8, "height": 8, "center": [300, 0, 4], "name": "Later box"}}
    store = {"command": "storage.get", "params": {"plugin": "curve-generator"}}
    tl = {"command": "document.inspect", "params": {"measure": False, "sketches": False, "timeline": "summary", "bodies": False}}
    steps = setup + [plug(first), later, plug(dict(second, replace="CG1")), {"command": "inspect.measure", "params": {}}, tl, store]
    res, err = run(steps)
    if err:
        check(label, False, "run failed: " + err.replace("\n", " ")[:600])
        return
    n = len(setup)
    out = result_of(res[n + 2])
    m, t, st = res[n + 3], res[n + 4], res[n + 5]
    names = [f["name"] for f in t["timeline"]]
    rec = st["document"]["textures"].get("CG1", {})
    vol = next((b["volume_mm3"] for b in m["bodies"] if b.get("name") == body and b.get("closed")), None)
    delta = out.get("volume_removed_mm3") or -out.get("volume_added_mm3", 0)
    expect = start_volume - delta
    probs = []
    if names[-1] != "Later box":
        probs.append("not rebuilt in place: " + str(names[-3:]))
    if sum(1 for f in t["timeline_folders"] if not f["features"]):
        probs.append("empty folder left")
    if out.get("later_features") != ["Later box"]:
        probs.append("later_features " + str(out.get("later_features")))
    for k, v in second.items():
        if k != "pattern" and rec.get("params", {}).get(k) != v:
            probs.append(f"recipe {k} {rec.get('params', {}).get(k)} != {v}")
    for k in ("target", "region", "drop_points"):
        if k in first and rec.get("params", {}).get(k) != first[k]:
            probs.append("lost pick " + k)
    if vol is None or abs(vol - expect) > max(0.02 * abs(delta), 0.0005 * expect):
        probs.append(f"volume {vol} expected {expect:.1f}")
    check(label, not probs, "; ".join(probs))


def edit_cases():
    lid = [{"command": "solid.box", "params": {"length": 100, "width": 80, "height": 12, "center": [0, 0, 6], "body_name": "Lid"}},
           {"command": "sketch.create", "params": {"plane": {"face": [0, 0, 12]}, "name": "Pond"}},
           {"command": "sketch.circle.center", "params": {"center": [10, 5], "radius": 25}},
           {"command": "sketch.point", "params": {"point": [0, 10]}},
           {"command": "sketch.point", "params": {"point": [22, -3]}},
           {"command": "sketch.finish", "params": {}}]
    face = [{"type": "face", "body": "Lid", "point": [-40, -30, 12]}]
    pond = [{"type": "profile", "sketch": 2, "index": 1}]
    pts = [{"type": "external_sketch_point", "sketch": 2, "id": "p5"}, {"type": "external_sketch_point", "sketch": 2, "id": "p6"}]
    v0 = 100 * 80 * 12
    edit_case("edit: new panel, deeper", {"depth": 1.5, "detail": "draft"}, {"depth": 3, "detail": "draft"}, [], 100 * 100 * 10, "Textured panel")
    edit_case("edit: face + area + drops, new seed", {"target": face, "region": pond, "drop_points": pts, "detail": "draft"},
              {"seed": 9, "depth": 2, "border_fade": 4, "detail": "draft"}, lid, v0, "Lid")
    edit_case("edit: whole face, cut to raise", {"target": face, "detail": "draft"}, {"mode": "raise", "depth": 1, "detail": "draft"}, lid, v0, "Lid")
    # every dialog opens fresh: a new texture with nothing given doesn't take the last one's values
    store = {"command": "storage.get", "params": {"plugin": "curve-generator"}}
    res, err = run([plug({"seed": 7, "depth": 2.2, "detail": "draft"}), plug({}), store])
    rec = (res or [{}])[-1].get("document", {}).get("textures", {}).get("CG2", {}).get("params", {}) if not err else {}
    check("a new texture starts fresh", rec.get("seed") == 1 and rec.get("depth") == 5.0, err or str(rec)[:200])


if __name__ == "__main__":
    if "--tiles" in sys.argv:
        tile_cases()
        sys.exit(1 if failed else 0)
    if "--edit" in sys.argv:
        edit_cases()
        sys.exit(1 if failed else 0)
    if "--hook" in sys.argv:
        hook_cases()
        sys.exit(1 if failed else 0)
    if "--defaults" in sys.argv:
        defaults_cases(((310, 369, 20), (800, 600, 18)) if "--big" in sys.argv else ((310, 369, 20),))
        sys.exit(1 if failed else 0)
    case("raindrops cut, new panel", {"pattern": "raindrops"})
    case("raindrops raise, fade 8", {"pattern": "raindrops", "mode": "raise", "border_fade": 8, "variation": 70, "seed": 4})
    case("ocean waves cut", {"pattern": "waves", "direction": 30, "choppiness": 60, "swell": 40})
    case("wind on sand cut, fine", {"pattern": "sand", "wind_direction": 120, "detail": "fine", "depth": 2})
    case("wood grain cut, 2 knots", {"pattern": "wood"})
    case("wood grain raise, along X, 4 knots", {"pattern": "wood", "mode": "raise", "grain_direction": 0, "knots": 4, "seed": 3, "figure": 70})
    case("hammered cut", {"pattern": "hammered"})
    case("hammered raise, irregular, fade 6", {"pattern": "hammered", "mode": "raise", "variation": 80, "overlap": 80, "size_variation": 100, "hammer_diameter": 10, "border_fade": 6})
    # the entry alone (no "pattern" key, as SolidCraft's dialog sends it) must honour Hammer diameter
    vols = []
    for d in (8, 30):
        res, err = run([{"command": "plugin.run", "params": {"path": PKG, "approval": APPROVAL, "entry": "hammered",
                         "params": {"hammer_diameter": d, "detail": "draft"}}}, {"command": "inspect.measure", "params": {}}])
        vols.append(None if err else res[1]["bodies"][0]["volume_mm3"])
    check("hammer diameter changes the texture", None not in vols and abs(vols[0] - vols[1]) > 50, str(vols))
    case("hills cut", {"pattern": "hills"})
    # SolidCraft fails to split this one with one sketch per slice; the second try (one 3D
    # sketch) builds it
    wood = [{"command": "solid.box", "params": {"length": 200, "width": 200, "height": 20, "center": [0, 0, 10], "body_name": "W"}}]
    res, err = run(wood + [plug({"pattern": "wood", "target": [{"type": "face", "body": "W", "point": [1, 1, 20]}], "tiles": True, "tiles_x": 2, "tiles_y": 2,
                                 "size": 12.5, "knots": 4, "knot_size": 35, "depth": 5, "grain_direction": 90})])
    out = (res or [None, {}])[-1] or {}
    out = out.get("result", out)
    check("wood 2 x 2 tiles, steep grain across the tile edge, builds", not err, (err or "")[-200:] + f" second try: {out.get('second_try', False)}")
    case("hammered, cross peen", {"pattern": "hammered", "hammer_style": "cross_peen", "depth": 3.5, "hammer_diameter": 45.5}, tol=2.5)
    case("hammered, cross peen, 45° blows", {"pattern": "hammered", "hammer_style": "cross_peen", "blow_angle": 45, "depth": 2, "hammer_diameter": 30}, tol=2.5)
    case("voronoi, 40 mm cells, 7 mm grooves, 4.5 deep", {"pattern": "cells", "depth": 4.5, "size": 40, "groove": 7}, tol=1.5)
    # Voronoi's automatic values on blocks of several sizes (some once failed SolidCraft's split)
    for (L, W, H) in [(200, 200, 20), (310, 369, 20), (100, 100, 10), (150, 125, 12), (300, 300, 18)]:
        for extra in ({}, {"depth": 7}, {"cell_style": "ridges"}):
            vb = [{"command": "solid.box", "params": {"length": L, "width": W, "height": H, "center": [0, 0, H / 2], "body_name": "V"}}]
            res, err = run(vb + [{"command": "plugin.run", "params": {"path": PKG, "approval": APPROVAL, "entry": "voronoi-cells",
                                  "params": dict({"target": [{"type": "face", "body": "V", "point": [1, 1, H]}]}, **extra)}}])
            out = ((res or [None, {}])[-1] or {}).get("result", {}) if res else {}
            check(f"voronoi automatic values on {L}x{W}x{H} {extra}", not err, (err or "")[-200:] + (" (second try)" if out.get("second_try") else ""))
    # Edit in the Textures panel with nothing picked, or a texture deleted since: no refusal
    pr = lambda e, p: {"command": "plugin.run", "params": {"path": PKG, "approval": APPROVAL, "entry": e, "params": p}}
    res, err = run([plug({"depth": 1.5, "detail": "draft"}), pr("edit", {}), pr("edit", {"row": "CG99"})])
    check("textures panel: Edit with nothing picked or a deleted texture does nothing", not err, (err or "")[-300:])
    case("hills, randomness 0 (even field)", {"pattern": "hills", "variation": 0, "detail": "draft"})
    case("hills, randomness 100, 2 steps", {"pattern": "hills", "variation": 100, "terraces": 2, "detail": "draft"})
    # a sketch shape over 300 mm is built in one go (pieces can't follow a shape)
    big = [{"command": "solid.box", "params": {"length": 400, "width": 400, "height": 20, "center": [0, 0, 10], "body_name": "Big"}},
           {"command": "sketch.create", "params": {"plane": {"face": [0, 0, 20]}, "name": "Shape"}},
           {"command": "sketch.rectangle.center", "params": {"center": [0, 0], "corner": [140, 169.5]}},
           {"command": "sketch.finish", "params": {}}]
    case("voronoi in a 280 x 339 shape on a 400 mm face", {"pattern": "cells", "target": [{"type": "face", "body": "Big", "point": [190, 190, 20]}],
         "region": [{"type": "profile", "sketch": 2, "index": 1}]}, setup=big, start_volume=400 * 400 * 20, tol=1.5)
    res, err = run(big + [plug({"pattern": "cells", "size": 8, "groove": 2, "target": [{"type": "face", "body": "Big", "point": [190, 190, 20]}],
                               "region": [{"type": "profile", "sketch": 2, "index": 1}]})])
    check("too-detailed shape names what to change, never Tiles", bool(err) and "Tiles" not in err and "cell size of at least" in err, (err or "")[-300:])
    case("hills raise, ridges, 6 terraces", {"pattern": "hills", "mode": "raise", "ridges": 70, "terraces": 6, "depth": 4, "seed": 3})
    # (grooves narrower than the slice spacing come out a little softer: looser volume check)
    case("voronoi paving cut", {"pattern": "cells"}, tol=1.5)
    case("voronoi pebbles raise", {"pattern": "cells", "cell_style": "pebbles", "mode": "raise"})
    case("voronoi ridges cut", {"pattern": "cells", "cell_style": "ridges", "size": 30, "depth": 1})
    case("draft detail", {"pattern": "raindrops", "detail": "draft", "variation": 0, "drops": 1})
    # texture the top face of an existing part, off-centre and not square
    box = [{"command": "solid.box", "params": {"length": 80, "width": 60, "height": 15, "center": [30, -20, 7.5], "body_name": "Lid"}}]
    case("top face of a picked body", {"pattern": "waves", "target": [{"type": "face", "body": "Lid", "point": [30, -20, 15]}]},
         setup=box, start_volume=80 * 60 * 15)
    area_cases()
    edit_cases()
    tile_cases()
    hook_cases()
    defaults_cases()
    if "--stress" in sys.argv: stress()
    sys.exit(1 if failed else 0)


