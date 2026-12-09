#!/usr/bin/env python3
"""Draws the help pages' pictures from the plugin's own surface maths, so they show exactly what
it builds. Run from the repo root: python3 docs/help/pictures.py  (needs cargo, numpy, Pillow)."""
import json, os, subprocess, tempfile
import numpy as np
from PIL import Image, ImageDraw, ImageFont

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "img")
FONT = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", 15)


def surface(params, width=200):
    """The texture as a height map, 0 (deepest) .. 1 (top), over a `width` mm square face."""
    pgm = os.path.join(tempfile.mkdtemp(), "h.pgm")
    subprocess.run(["cargo", "run", "-q", "--release", "--example", "heightmap", "--", json.dumps(params), pgm],
                   check=True, env=dict(os.environ, W=str(width)))
    t = open(pgm).read().split()
    w, h = int(t[1]), int(t[2])
    return np.array(t[4:], float).reshape(h, w) / 255


def shade(a, depth, width=200):
    """Lit from the top left, in light grey, as a part on a bench looks."""
    gy, gx = np.gradient(a * depth, width / a.shape[0])
    n = np.dstack([-gx, -gy, np.ones_like(a)])
    n /= np.linalg.norm(n, axis=2, keepdims=True)
    light = np.array([-0.5, 0.6, 0.62]) / np.linalg.norm([-0.5, 0.6, 0.62])
    lit = np.clip((n * light).sum(2), 0, 1)
    rgb = (0.3 + 0.7 * lit)[..., None] * np.array([196, 200, 207]) / 255
    return Image.fromarray((np.clip(rgb, 0, 1) * 255).astype(np.uint8))


def picture(name, panels, size=360):
    """One or more labelled squares side by side: panels = [(label, params), ...]."""
    gap, top = 16, 30
    out = Image.new("RGB", (len(panels) * size + (len(panels) - 1) * gap, size + top), "white")
    draw = ImageDraw.Draw(out)
    for i, (label, p) in enumerate(panels):
        img = shade(surface(dict(p)), p["depth"]).resize((size, size), Image.LANCZOS)
        x = i * (size + gap)
        out.paste(img, (x, top))
        draw.text((x, 6), label, fill="black", font=FONT)
    out.save(os.path.join(OUT, name + ".png"), optimize=True)
    print("drew", name)


# Each pattern as it starts on a 200 × 200 × 20 mm block (the dialog's automatic values).
picture("raindrops", [("Raindrops", {"pattern": "raindrops", "depth": 10, "size": 31})])
picture("ocean-waves", [("Ocean waves", {"pattern": "waves", "depth": 10, "size": 42})])
picture("wind-on-sand", [("Wind on sand", {"pattern": "sand", "depth": 7, "size": 48})])
picture("wood-grain", [("Wood grain", {"pattern": "wood", "depth": 2, "size": 10.5})])
picture("hammered", [("Hammered", {"pattern": "hammered", "depth": 10, "hammer_diameter": 53})])
picture("hills-and-valleys", [("Hills and valleys", {"pattern": "hills", "depth": 10, "size": 43.5})])
picture("voronoi-cells", [("Voronoi cells", {"pattern": "cells", "depth": 4.5, "size": 40, "groove": 9})])

# The choices that change a pattern's look the most.
hammer = {"pattern": "hammered", "depth": 4, "hammer_diameter": 40}
picture("hammered-styles", [(s.replace("_", " ").capitalize(), dict(hammer, hammer_style=s))
                            for s in ("rounded", "crisp", "deep_wall", "faceted", "cross_peen")], size=240)
cells = {"pattern": "cells", "depth": 4.5, "size": 40, "groove": 9}
picture("voronoi-styles", [(s.capitalize(), dict(cells, cell_style=s)) for s in ("paving", "pebbles", "ridges")], size=300)
hills = {"pattern": "hills", "depth": 10, "size": 43.5}
picture("hills-options", [("Randomness 0", dict(hills, variation=0)), ("Randomness 100", dict(hills, variation=100)),
                          ("Contour steps 6", dict(hills, terraces=6)), ("Sharp peaks 100", dict(hills, ridges=100))], size=240)
picture("randomness", [("Randomness 0", {"pattern": "raindrops", "depth": 10, "size": 31, "variation": 0}),
                       ("Randomness 30", {"pattern": "raindrops", "depth": 10, "size": 31, "variation": 30}),
                       ("Randomness 90", {"pattern": "raindrops", "depth": 10, "size": 31, "variation": 90})], size=300)
