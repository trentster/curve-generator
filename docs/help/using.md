# Using Curve Generator

[← Help](README.md)

## Make a texture

1. Pick the flat top face of a part. (Or pick nothing: the plugin makes a new panel for you.)
2. Open **Curve Generator** on the ribbon (or **Plugins ▸ Curve Generator ▸ Patterns**) and pick a pattern.
3. Tick **Preview** to see it on the part. Change settings and the preview follows.
4. Click **OK**. The texture is cut into (or raised from) the face, and the steps are folded into one group in the timeline, such as "Raindrops 1".

The dialog always starts with values that suit the face you picked and always build. The line under **Texture depth** shows how steep the texture's sides are, for example "Steepest sides: about 48° (max 72°)". If a setting won't build, the line under it starts with ⚠ and says what to change.

## Settings every pattern shares

| Setting | What it does |
| --- | --- |
| Face | The flat top face to texture. Leave it empty to make a new panel. |
| Only inside sketch shape | Optional. Draw a closed shape in a sketch on the face, then pick it here: the texture goes only inside it. Draw the sketch before opening the pattern: starting a sketch with the dialog open loses its picks. |
| Carve or raise | **Carve** cuts the texture into the face. **Raise** builds it up from the face. |
| New panel width, length, thickness | The size of the new panel, when no face is picked. With Tiles, the size of one tile. |
| Texture depth | From the texture's highest point to its lowest. It starts at half the block's thickness, or less if the face is small for the pattern. |
| Spacing (named per pattern) | How far apart the pattern's features are: Ring spacing, Wave spacing, Dune spacing and so on. It follows the depth, so the sides stay buildable. |
| Randomness | 0 = perfect geometry. Higher = more natural and irregular. |
| Shuffle | Each number gives a different arrangement with the same settings. The same number always gives the same result. |
| Fade at edges | The texture eases to flat over this width at the face's edges. 0 = none. |
| Edges match | The texture meets itself exactly at its edges, so separate panels laid side by side join without a seam. |
| Quality | **Draft** is quick for trying ideas. **Fine** is smoothest and slowest. |

![Randomness 0, 30 and 90 on Raindrops](img/randomness.png)

## Tiles: make a bigger panel

Tick **Tiles** to repeat your block: a 200 × 200 mm block at **Tiles across** 3 and **Tiles along** 3 becomes a 600 × 600 mm panel, with the texture running seamlessly across.

- Tiles work on a plain rectangular block up to 300 × 300 mm.
- With Tiles, **Only inside sketch shape**, the position picks and **Fade at edges** are greyed out: they don't repeat.
- **Preview** shows one tile, which is quick. Tick **Preview all tiles** to see the whole panel; that can take minutes.
- You'll see thin lines where tiles meet. The surface is smooth across them; SolidCraft just draws each tile's edge.

## Big faces

A face bigger than 300 mm either way is built in a few pieces that join seamlessly; you don't need to do anything. It takes longer, and a few settings (positions, sketch shapes) can't be used across pieces. A sketch shape is always built in one go, whatever its size.

## Edit a texture later

Every texture is listed in the **Textures** panel. Pick one and click **Edit** (or double-click it): its dialog opens with the settings you used. Change them and click **OK**, and the texture is rebuilt in place. Anything you modelled after it stays as it is.

In the browser, each texture's slice sketches are in one folder, such as "CG1 slices". They're hidden and you can leave them alone.
