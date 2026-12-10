# If it won't build

[← Help](README.md)

The dialog checks your settings as you change them. A line starting with ⚠ under a setting means that setting won't build, and says what to change. The values the dialog starts with always build, so closing it and opening it again is a quick way back to a working start.

## Why textures have a steepness limit

The texture is built as one smooth surface and then used to cut the part. If its sides get too steep, SolidCraft's surface tools can't make the cut. So the sides of a texture may be at most 72° from flat (64° for Ocean waves).

How steep a texture is depends on two things together: how **deep** it is, and how **close together** its features are. A deep texture with features close together has steep sides; spread the features apart, or make it shallower, and the sides get gentler. If a texture would be too steep, the ⚠ line under **Texture depth** says so.

## The messages

| Message | What to do |
| --- | --- |
| Too steep: … the sides would be steeper than 72° | Use less depth, or a bigger spacing (the message gives the numbers). For Hills with Contour steps, fewer or more steps can help. |
| Too close for … mm deep | The spacing is too small for this depth: make it bigger, or use less depth. |
| … needs bigger knots, or fewer (Wood grain) | Small knots bend the grain steeply: raise Knot size or lower Knots. |
| Too narrow for … mm deep (Voronoi) | Deeper grooves must be wider: raise Groove width, or use less depth. |
| Deeper than the part (or the new panel) | Texture depth is more than the block is thick: use less depth, or a thicker panel. |
| … too detailed for one go | The face is too big for this much detail in one build: use a bigger spacing (the message says how big), or a smaller block, face or shape. |
| Tiles need a rectangular block | Tiles only repeat plain rectangular blocks. |
| Tiles repeat a block up to 300 × 300 mm | Model a smaller block and use more tiles. |
| Ring reach is too long for these tiles (Raindrops) | Use a shorter Ring reach, or fewer drops. |
| Only inside sketch shape / picked positions / Fade at edges can't be used with tiles or pieces | These don't repeat. Untick Tiles, or clear that setting. |
| Pick the flat face on top of the body | The texture goes on a flat face facing up. Pick that face. |
| That shape is gone from its sketch; pick it again | The sketch shape was changed or deleted: pick the shape again. |

## Other things you might see

- **Preview takes a while with Tiles.** It's working: a tiled preview takes several seconds, and SolidCraft doesn't show a progress sign yet.
- **Yellow warning on a "skin join" step** (with Tiles, on SolidCraft before 0.60): SolidCraft warns that a joined surface "remains open". That surface is meant to be open; the texture is fine.
- **Thin lines across the texture where tiles meet:** SolidCraft draws each tile's edge. The surface is smooth across them.
- **The preview is solid red:** SolidCraft shows cut faces in red. To see the texture's shape, turn off Preferences ▸ Graphics ▸ "Show removed material in red".
- **It still won't build:** try Quality **Draft**, a slightly bigger spacing, or a different Shuffle number. If it keeps failing, please [report it](https://github.com/trentster/curve-generator/issues) with the pattern, the block size and your settings.
