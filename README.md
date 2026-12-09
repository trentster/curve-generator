# Curve Generator

Organic 3D textures for [SolidCraft](https://github.com/tangency-labs/solidcraft): raindrop ripples,
ocean waves, wind-blown sand, wood grain, hammered dents, hills and valleys, and Voronoi cells, carved into or raised from a flat face. The result is real,
editable CAD (a smooth B-spline surface), so it exports cleanly to STEP, STL or 3MF for however
you make the part.

[![Watch the demo on YouTube](https://img.youtube.com/vi/9M64gUXPflk/hqdefault.jpg)](https://youtu.be/9M64gUXPflk)

▶ **[Watch the demo](https://youtu.be/9M64gUXPflk)**

![The seven patterns, as built in SolidCraft](docs/patterns.png)

**[Help](docs/help/README.md):** how to use it, every pattern with pictures, and what to do if a texture won't build.

## Install

1. Download `curve-generator-<version>.zip` from the [latest release](../../releases/latest).
2. In SolidCraft, open **File ▸ Plugins…**, click **Install plugin…** and pick the zip.
3. Review what it asks for and approve it. It asks for no files, no network and no clock: only
   ordinary modelling commands and its own data in the design (each texture's settings).

Or, without downloading: in **File ▸ Plugins…** click **Install from URL…**, paste
`https://github.com/trentster/curve-generator` and click **Review package**.

SolidCraft offers new versions on the plugin's card in **File ▸ Plugins…** when they're released.

You need SolidCraft 0.55 or newer. Tested on 0.57, 0.58 and 0.59.

## Use

Open **Curve Generator** on the ribbon (or **Plugins ▸ Curve Generator ▸ Patterns**) and pick a
pattern.

- **Nothing selected:** it makes a new panel (set its width, length and thickness) and textures the top.
- **A top face selected:** it textures that face of your part. Rounded corners are followed.
- **Only inside sketch shape:** draw a closed shape in a sketch on the face first, then pick it, and
  the texture goes only inside it. (Draw sketches before opening the pattern: SolidCraft drops the
  dialog's picks if you start a sketch with it open.)

The dialog is grouped into **Placement**, **Pattern**, **Tiles** and **Options**. Hover over a
setting for what it does.

### Depth and spacing

**Texture depth** is from the texture's highest point to its lowest. Each pattern's **spacing**
(Ring spacing, Wave spacing, Dune spacing, Grain spacing, Hill width, Cell size, or Hammer
diameter) is the distance from one crest to the next. The two go together: the further apart the
crests, the deeper they can go, because no slope may be steeper than 72° (64° for Ocean waves):
SolidCraft's surfaces fail on steeper ones. The line under Texture depth always shows how steep your
texture's sides are against that limit.

When you pick a face, the plugin fills in a depth of half the block and a spacing to match, at
slopes of about 45°, so it looks right straight away; set the floor you need for however you'll
make the part. Type your own depth and the spacing follows it, as close as safely buildable (so a
40 mm block with a 5 mm floor is just "35" in Texture depth); type your own spacing and it stays.
Every dialog opens fresh; close and reopen it to start over.
The line under Texture depth shows the floor left (or, raised, the height added). If a spacing is
too close for the depth, the line under it says what would work.

| Setting | What it does |
|---|---|
| Carve or raise | Carve cuts the texture in; Raise builds the same texture up |
| Randomness | 0% = perfect geometry; higher = more natural |
| Shuffle | Each number is a different arrangement; the same number gives the same result |
| Fade at edges | Texture eases to flat over this width at the edges (or the shape's edge) |
| Quality | Draft is quick for trying ideas; Fine is smoothest |

Each pattern adds its own settings: Number of drops (0 = fill the face), Ring reach and Droplet
positions for Raindrops; Wave direction, Choppiness and Second swell for Ocean waves; Wind
direction, Dune steepness and Branching for Wind on sand; Grain direction, Knots, Knot size, Knot
spacing, Grain waviness and Knot positions for Wood grain; Style (Rounded, Crisp, Deep wall,
Faceted or Cross peen), Dent size mix, Dent overlap, Blow angle and Blow direction for Hammered; Small bumps,
Sharp peaks and Contour steps for Hills and valleys; Style (Paving: flat cells with straight-walled
grooves; Pebbles: cells rising to a point; Ridges: thin ridges with flat floors) and Groove width (the whole
groove or ridge) for Voronoi cells. Picked positions replace the count.

### Tiles: bigger panels

Tick **Tiles** to repeat your block: a 200 × 200 mm block at **Tiles across** 3 and **Tiles
along** 3 becomes a 600 × 600 mm panel. The texture is built once on the block, made seamless so it
meets itself exactly at its edges, and runs across the whole panel without a seam. The block can be
up to 300 × 300 mm and must be rectangular. Preview shows one tile, quickly; tick **Preview all
tiles** to see the whole panel (it can take minutes). Tiles can't be combined with a sketch shape, picked
positions or Fade at edges; those grey out.

A face you've already modelled bigger than 300 mm is done in pieces automatically (the line under
Face says so). Patterns with features that stand out (Wood grain knots, Raindrops) show the repeat;
the others hide it well.

**Edges match** on a single block makes a panel whose edges match, so several panels made
separately line up side by side.

### Edit a texture later

Every texture keeps its settings in the design. The **Textures** panel lists them: pick one and press
**Edit** (or double-click it) and its dialog opens with the settings it was made with.
Change anything and apply: the texture is rebuilt where it was in the timeline, on the same face,
area and drop points. If features come after it, the dialog warns you, since they are rebuilt on
the new texture and may need fixing. One Undo puts everything back.

Closed the panel? Choose **- Textures panel -** at the end of the **Patterns** menu.

(Scripts and agents that leave a setting out get the same values the dialog would fill in; pass
every setting for repeatable results.)

After each build the plugin reports the smallest hollow radius, the steepest slope, the depth range
and the volume removed or added, to check against however you'll make the part.

## How it works

The texture is a height for every point of the face. The plugin cuts it into up to 50 slices, fits
each to a cubic B-spline sharing one knot vector, and lets SolidCraft's Surface Loft join them into
one smooth skin. (Tiles: one seamless tile's loft runs three slices past its ends and is trimmed back, its
copies are stitched into one skin, and the face is split once.) Split Body then cuts the part with the skin. Everything lands in one timeline
folder, with the slices and skin hidden and the slice sketches in one browser folder. If
SolidCraft's geometry fails on a shape, the plugin takes that try back and builds once more with
the slices in one 3D sketch. In Cut mode the face is skimmed 0.05 mm so the skin never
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
