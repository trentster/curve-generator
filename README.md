# Curve Generator

Organic 3D textures for [SolidCraft](https://github.com/tangency-labs/solidcraft): raindrop ripples,
ocean waves and wind-blown sand, carved into or raised from a flat face. The result is real,
editable CAD (a smooth B-spline surface), so it exports cleanly to STEP for CNC and to STL or 3MF
for 3D printing.

![Raindrops, Ocean waves and Wind on sand](docs/patterns.png)

## Install

1. Download `curve-generator-<version>.zip` from the [latest release](../../releases/latest).
2. In SolidCraft: **Plugins ▸ Install plugin…** and pick the zip. It asks for no files, no network
   and no clock, only ordinary modelling commands.

You need SolidCraft 0.54 or newer.

## Use

Open **Curve Generator** on the ribbon (or **Plugins ▸ Curve Generator ▸ Patterns**) and pick a
pattern.

- **Nothing selected:** it makes a new panel (set its width, length and thickness) and textures the top.
- **A top face selected:** it textures that face of your part. Rounded corners are followed.
- **Area:** sketch a closed shape on the face first and pick it, and the texture goes only inside it.

| Setting | What it does |
|---|---|
| Size | Distance between ripples, waves or dune crests |
| Depth | Height from lowest to highest point (kept below about a third of Size) |
| Variation | 0% = perfect geometry; higher = more natural randomness |
| Seed | Same seed, same pattern; change it to re-roll |
| Border fade | Texture eases to flat over this width at the edges (or the Area's edge) |
| Mode | Cut carves the texture in; Raise builds it up |
| Detail | Draft is quick for trying ideas; Fine is smoothest |

Each pattern adds its own settings: Drops, Ring spread and Drop points for Raindrops; Direction,
Choppiness and Swell mix for Ocean waves; Wind direction, Steepness and Branching for Wind on sand.

After each build the plugin reports the smallest hollow radius, the steepest slope, the depth range
and the volume removed or added, so you can check it against your bit, nozzle or resin.

## How it works

The texture is a height for every point of the face. The plugin cuts it into up to 50 slices, fits
each to a cubic B-spline sharing one knot vector, and lets SolidCraft's Surface Loft join them into
one smooth skin. Split Body then cuts the part with the skin. Everything lands in one timeline
folder, with the slices and skin hidden. In Cut mode the face is skimmed 0.05 mm so the skin never
grazes it.

Each pattern is one height function in `src/patterns.rs`; adding a pattern means adding one function,
its dialog entry in `plugin.json` and its limits in `tuning()`.

## Build

You need Rust with the `wasm32-unknown-unknown` target and [wasm-tools](https://github.com/bytecodealliance/wasm-tools).

```sh
./build.sh                                   # dist/curve-generator/ (plugin.json, plugin.wasm, icons)
cargo test --lib                             # unit tests
SOLIDCRAFT_CLI=solidcraft-cli python3 tests/cli_test.py --stress   # end-to-end, checks every volume
```

Publishing a GitHub release tagged `v<version>` builds the plugin and attaches the zip to it.

## Licence

MIT
