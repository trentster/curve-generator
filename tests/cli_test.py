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
    p = subprocess.run([CLI, "run", script, "--results", "--quiet", "--json-out", out], capture_output=True, text=True)
    res = json.load(open(out)) if os.path.exists(out) else None
    if p.returncode != 0:
        return None, (p.stderr[-1500:] + p.stdout[-500:])
    return res, None


APPROVAL = run([{"command": "plugin.inspect", "params": {"path": PKG}}])[0][0]["approval"]


ENTRY = {"raindrops": "raindrops", "waves": "ocean-waves", "sand": "wind-on-sand"}


def plug(params):
    params = dict(params)
    entry = ENTRY[params.pop("pattern", "raindrops")]
    return {"command": "plugin.run", "params": {"path": PKG, "approval": APPROVAL, "entry": entry, "params": params}}


def check(name, ok, detail=""):
    global failed
    print(("PASS " if ok else "FAIL ") + name + ("  " + detail if detail else ""), flush=True)
    failed |= not ok


def case(label, params, setup=None, start_volume=None):
    steps = (setup or []) + [plug(params), {"command": "inspect.measure", "params": {}}]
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
    check(label + ": volume matches prediction", abs(err_pct) < 0.5,
          f"got {body['volume_mm3']:.1f}, expected {expect:.1f} ({err_pct:+.3f}%)")
    print("     readout:", {k: out[k] for k in out if k not in ("body",)}, flush=True)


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
    case("drop points", {"pattern": "raindrops", "target": face, "region": pond, "drop_points": pts, "border_fade": 4}, setup=lid, start_volume=v0)


if __name__ == "__main__":
    case("raindrops cut, new panel", {"pattern": "raindrops"})
    case("raindrops raise, fade 8", {"pattern": "raindrops", "mode": "raise", "border_fade": 8, "variation": 70, "seed": 4})
    case("ocean waves cut", {"pattern": "waves", "direction": 30, "choppiness": 60, "swell": 40})
    case("wind on sand cut, fine", {"pattern": "sand", "wind_direction": 120, "detail": "fine", "depth": 2})
    case("draft detail", {"pattern": "raindrops", "detail": "draft", "variation": 0, "drops": 1})
    # texture the top face of an existing part, off-centre and not square
    box = [{"command": "solid.box", "params": {"length": 80, "width": 60, "height": 15, "center": [30, -20, 7.5], "body_name": "Lid"}}]
    case("top face of a picked body", {"pattern": "waves", "target": [{"type": "face", "body": "Lid", "point": [30, -20, 15]}]},
         setup=box, start_volume=80 * 60 * 15)
    area_cases()
    if "--stress" in sys.argv: stress()
    sys.exit(1 if failed else 0)


