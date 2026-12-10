# Changelog

## 1.0.8
- Workshop listing: the permissions now match what the plugin does (its own storage and preview; it never changes application settings). The plugin itself is unchanged from 1.0.6.

## 1.0.7
- Listed on the SolidCraft Workshop: `solidcraft-workshop.json` and the pictures in `docs/workshop/`. The plugin itself is unchanged from 1.0.6.

## 1.0.6
- Face's tooltip says that "More about this field" opens the Curve Generator help in your browser.

## 1.0.5
- Clean dialogs: lines under settings appear only when a setting won't build (⚠) or is greyed out (saying why). What each setting does is in its tooltip; hover over it. One help link, on Face.
- Fix: ticking Tiles on an untouched Wood grain dialog warned "too detailed"; the suggested spacing now allows for Tiles, so untouched settings build.

## 1.0.4
- Shorter dialogs: the "More about this field" help link now appears only on Face, Texture depth, the pattern's spacing and Tiles, instead of under every setting.

## 1.0.3
- Tiles no longer show a yellow "remains open" warning in the timeline (SolidCraft 0.60 and later; earlier versions build as before).
- Tested on SolidCraft 0.60.

## 1.0.2
- README: clearer install steps (download the zip, then File ▸ Plugins… ▸ Install plugin…). (The plugin itself is unchanged.)

## 1.0.1
- README: a demo video. Tested on SolidCraft 0.59. (The plugin itself is unchanged.)

## 1.0.0
The first full release.
- Help pages for every pattern, with pictures, in docs/help. Every setting in the dialog links to its page ("More about this field").
- Tested on SolidCraft 0.57 and 0.58.

## 0.8.13
- Fix: a texture's slice sketches now really go into its "CG1 slices" folder (0.8.12 made the folder but left it empty).

## 0.8.12
- Slices are built one sketch each again (the proven method), gathered into one browser folder per texture ("CG1 slices"). If SolidCraft's geometry ever fails, the plugin takes the attempt back and tries once more with all the slices in one 3D sketch. (0.8.10–0.8.11 used only the 3D sketch, which failed on some Voronoi textures.)
- Textures panel: Edit with nothing picked (or a texture deleted since) no longer crashes SolidCraft; the list fills when the panel opens.
- Hammered: new Cross peen style — long, narrow grooves laid across the blow direction.
- Voronoi: the automatic values now give clear cells with thin grooves between them (bigger cells, shallower grooves), instead of small bumps.
- "Too detailed" messages say "smaller block" for tiles and "smaller face" for faces (they said "smaller shape" everywhere).

## 0.8.11
- README: removed an incorrect install note.

## 0.8.10
- Tidier browser: each texture adds one sketch ("CG1 slices") instead of dozens of slice sketches.
- Fix: Wood grain with Tiles could fail at a tile edge when the grain crossed it steeply; it now builds.
- Hills: Randomness now does something. 0 gives an even field of hills, all one size and evenly spaced; 100 gives wild ground with big and small hills.
- Sketch shapes bigger than 300 mm now build in one go (pieces can't follow a shape). If a shape is too detailed, the message names the setting to change instead of suggesting Tiles.
- Tested on SolidCraft 0.57.

## 0.8.9
- Fix: Preview in an Edit dialog said "New panel thickness … must be more than the Texture depth" for any texture deeper than 10 mm; the edited texture's face is now put back before checking.
- Edit dialogs use the texture's saved block size instead of measuring the already-textured part (quicker, and Tiles no longer greys out as "not a rectangular block").

## 0.8.8
- Taller textures: sides may now be up to 72° steep (64° for Ocean waves), up from 60°; tested to hold to about 75°. At the same spacing, textures can be about twice as tall.
- No depth cap: the 25 mm limit is gone; depth is limited only by the block.
- The line under Texture depth always shows how steep the sides are: "Steepest sides: about 48° (max 72°)".
- Type a depth and the spacing follows as close as safely buildable: 35 mm mountains on a 40 mm block is one number.
- Every dialog opens fresh ("Start from my last settings" is gone); close and reopen to start over.

## 0.8.7
- Too-steep messages now use the names on screen and say what steep means: "Too steep: 10 mm deep is too much for 68 mm wide hills; the sides would be steeper than 60°. Use at most 7 mm deep, Hill width at least 96 mm, or change Contour steps."
- Hills: contour steps are counted in the steepness (they squeeze the height into steep risers), so the warning under Hill width appears straight away and the starting depth suits the steps.
- Contour steps explains itself under the field.

## 0.8.6
- Fix: on a face over 300 mm (done in pieces), the starting depth and spacing are now chosen for one piece, so untouched settings always build (Wind on sand on a 310 × 369 mm face picked dunes too wide for its pieces).

## 0.8.5
- Hammered: a Style (Rounded, Crisp, Deep wall, Faceted; Crisp by default) and angled blows: Blow angle leans each dent (deep and steep on one side, a ramp on the other) and Blow direction sets which way, varied by Randomness.
- Voronoi: Pebbles are properly domed and Paving flat-topped with straight-walled grooves, so they look different at any depth; Ridges are thin, straight-walled ridges with flat floors. Groove width is now the whole groove or ridge, and the line under it says how narrow it can go at your depth.
- Tiles: Preview shows one tile, in seconds; tick Preview all tiles to see the whole panel (it can take minutes). Run always builds the whole panel.
- Start from my last settings says when it's using them.
- Faster builds: pieces are told apart by position instead of by measuring their volume.

## 0.8.4
- Fix: on every pattern except Raindrops and Wood grain, the dialog's helper (spacing following depth, lines under fields, greying) was rejected by SolidCraft ("Plugin field update unavailable"), so a typed depth could be too steep for the old spacing.
- Typing a deep texture on Voronoi cells or Wood grain now also widens the grooves or enlarges the knots (unless you've set them), since those limit the slope too.
- An automatic value never clashes with one you typed: a spacing you type keeps the suggested depth shallow enough for it. Fade at edges is counted in the slope, and a too-steep message can suggest a wider fade.

## 0.8.3
- Tiles make the part bigger: tick Tiles and set Tiles across / along, and the block is repeated (a 200 × 200 mm block at 3 × 3 becomes 600 × 600 mm) with the texture running seamlessly across it. Blocks up to 300 × 300 mm, rectangular. A face already modelled bigger than 300 mm is done in pieces automatically.
- With Tiles ticked, the settings that can't work with it grey out (Only inside sketch shape, picked positions, Fade at edges, Edges match). Picked positions or a sketch shape grey out Tiles instead.
- Texture depth starts at half the block, Carve and Raise alike; Raise says how much it adds.
- The spacing line only appears when there's a problem; a typed spacing is no longer misread.
- Lines under the tricky fields say what they need ("Draw points in a sketch on the face first…"); Shuffle explains itself; picked positions grey out the count ("Using your 6 picked points").
- Ring reach: at most 300 mm; with tiles, the line under it shows the limit. A clash points to the setting causing it.
- Clearer messages throughout (which setting, which numbers), and no tool- or process-specific wording.
- Renamed: Only inside sketch shape, Droplet positions.

## 0.8.2
- Big faces are done in repeats: one go is limited to 300 × 300 mm, and picking a bigger face fills in Repeat across and along for you (an 800 × 600 mm sheet: 3 × 2 repeats). The spacing is never stretched to force a big face into one go.
- The suggested spacing is never closer than the pattern's own size, so Raise and shallow textures no longer get a tiny spacing.
- A repeat with Fade at edges or Only inside shape is flagged in the dialog straight away.

## 0.8.1
- Clearer dialog: settings in a logical order under Placement, Pattern, Big faces and Options, with plain names (Ring spacing, Texture depth, Randomness, Shuffle, Repeat across…). New panel settings hide when a face is picked.
- Picking a face fills in a depth of about a third of the block and a spacing to match. Type a depth and the spacing follows. Lines under the fields show the floor left and the closest spacing the depth allows.
- A depth that's too steep now names the exact spacing (or knot size, or groove width) that would work.
- Repeats (tiles): warns when a repeat is too small for the spacing, and when a face fits in one go so repeats aren't needed. Seamless raindrops can no longer run out of time with a long ring reach.
- Big faces: faces with too many crests along an edge are caught before building (SolidCraft's split and trim gave out on them), with a spacing or repeats that work.

## 0.8.0
- Tiles: set Tiles across and Tiles along to texture a face of any size. The texture is built once, seamless, and copied across the face as one smooth surface, with Preview. (Replaces 0.7's background build.)
- Seamless: a texture that meets itself exactly at its edges, for panels cut separately and laid side by side.
- The dialog shows how big a face one go can texture, and checks the face you pick straight away, suggesting tiles that fit.
- Start from my last settings: untick it for the plugin's own defaults.
- Raindrops: the centre of each drop is a smooth dome.
- Textures panel: no more empty rows; it stays hidden until your first texture.
- SolidCraft 0.55+ offers new versions of the plugin on its card.
- Needs SolidCraft 0.55 or newer.

## 0.7.0
- Big faces: a face too big to build in one go (like an 800 × 600 mm panel) is built in the background, in patches stitched into one seamless skin, with a progress bar. Preview says so instead of failing.
- A face too big for the pattern is now caught straight away, with a clear message, instead of failing after a long wait.
- Raindrops: Drops can be Auto (the new default): enough drops, evenly spread, to cover the face at your Ring spread, on any size of face. Up to 200 drops.
- Wood grain: up to 60 knots.
- Two new patterns: Hills and valleys (rolling ground, with Roughness, Ridges and contour-map Terraces) and Voronoi cells (Paving, Pebbles or Ridges, with Groove width).
- Slope check samples finely enough to catch steep spots on big faces; patterns with fine detail (grooves, terraces) get slices spaced to that detail.

## 0.6.2
- A depth that's too steep is now shown next to the Depth field, not as a plugin error.

## 0.6.1
- Fix: Hammer diameter had no effect when set from the dialog.

## 0.6.0
- Depth is now limited by how steep the texture really is (60° at most), not by a fixed fraction of Size. Most patterns can go much deeper; if a depth is too steep, the message says the most that fits.
- Hammered: set the Hammer diameter (how wide each dent is) and Size variation (a mix of big and small blows) instead of a dent spacing.

## 0.5.1
- Wood grain: knots now spread out over the face instead of bunching; a new Knot spread setting (0–100%) chooses between clustered and evenly spaced.

## 0.5.0
- Two new patterns: Wood grain (growth lines flowing round knots; set the grain direction, number and size of knots, how wavy the grain is, or place knots on sketch points) and Hammered (overlapping round dents, like hand-beaten metal).

## 0.4.10
- Edit textures later: a Textures panel lists every texture in the design; double-click one to open its dialog with the settings it was made with, change them and rebuild it in place (same face, area and drop points). The dialog warns when later features may be affected.
- The Textures panel can be reopened from "- Textures panel -" at the end of the Patterns menu.
- Each pattern's dialog opens with the settings you last used.
- Timeline folders are named after the texture (Raindrops 1, Ocean waves 2, …).
- Needs SolidCraft 0.54.1 or newer.

## 0.3.1
- The Plugins menu reads Curve Generator ▸ Patterns ▸ … instead of repeating the plugin's name.

## 0.3.0
- One dialog per pattern (Raindrops, Ocean waves, Wind on sand) under one Curve Generator ribbon button, each with its own defaults and limits.
- Depth is refused when it is too steep for the Size, with the largest value that works.
- The skin can no longer bulge through the face between slices.

## 0.2.1
- More points across each wave in Draft detail; a refused split is retried with the skin nudged slightly deeper.
- Each run gets its own number, so repeated runs in one design never clash by name.

## 0.2.0
- Area: texture only inside a closed sketch shape; Border fade follows its edge.
- Drop points: Raindrops start on picked sketch points.

## 0.1.x
- First release: three patterns, Cut and Raise, border fade, detail levels, shape readout.
