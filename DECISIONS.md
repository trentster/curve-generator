# Decisions (agreed with Mark — check before any work)

Read this file itself, not a summary of it, before changing the plugin.

## Who it's for
- Not just CNC in wood: granite, 3D printing, resin printing, anything. Never assume a process or
  mention tools (bits, ball-nose, nozzles) in the dialog, messages or docs.
- Defaults must look attractive the moment you click. The user then sets the floor for their own
  process.

## Big faces
- Tiles are THE method for big parts: Tiles across / along MULTIPLY the modelled block (200 × 200
  at 3 × 3 = 600 × 600). Never stretch a single build (e.g. by widening the spacing) to make a big
  face fit in one go. An existing face over 300 mm is done in pieces automatically.
- One go is capped at 300 × 300 mm.
- Above the cap (an existing big face) the plugin does it in pieces itself and says so under Face.
- The limit is shown up front, with an instant face check. Never make the user wait for an error.

## Dialog
- 1.0.5 (Mark): a clean dialog. Lines under fields only for problems (⚠) and why a field is greyed;
  how to use a setting is its tooltip (schema description). No live steepness/floor readout. One help
  link (x-solidcraft-help) per dialog, on Face, to the help index.
- Per-pattern spacing names (Ring spacing, Wave spacing, Dune spacing, Grain spacing, Hill width,
  Cell size, Hammer diameter) and the full plain-name set (Texture depth, Randomness, Shuffle,
  Tiles / Tiles across / Tiles along, Edges match, Fade at edges, Quality, Carve or raise, ...).
- Declared field order with headings: Placement, Pattern, Tiles, Options.
- New panel fields hide when a face is picked.
- Live lines under fields only where they carry live information (spacing, depth floor, face fit,
  repeats); other explanations are tooltips.

## Depth and spacing
- Automatic values must always produce a working build: untouched defaults never show a red error.
- Every dialog opens fresh (no remembered settings); closing and reopening is the reset.
- Steepness limit 72° (64° Ocean waves), from the method review: the skin holds to ~75°, fails near
  80°. No depth cap beyond the block. A live steepness readout under Texture depth. A typed depth
  gets the narrowest safely buildable spacing (limit − 7°); untouched defaults keep 45°.
- Depth starts at half the block's thickness (no fixed cap); small faces go shallower so about
  four crests fit across. Same depth in Carve and Raise.
- Spacing follows depth at about 45°, never closer than the pattern's own size, and wide enough
  for a piece up to the one-go limit (300 mm) to fit. It is never widened to squeeze a face bigger
  than 300 mm into one go: that face is done in pieces.
- The user's typed values always win. "Start from my last settings" keeps style choices only.
- A too-steep error names the exact fix (spacing, knot size or groove width).

## Tiles
- A "Tiles" checkbox; counts show under it. Incompatible settings grey out; sketch picks win.
- Warn when a tile is too small for the spacing (under ~3 crests).
- Seamless raindrops: ring reach limited (line under it) so the work per point can't run away.

## Versions
- 0.8.x while testing; 1.0 is the final, working first release. Bump the version on every build.
- Workshop (from 1.0.7): `solidcraft-workshop.json` lists the plugin. Each release, its `version` and
  package asset name change with Cargo.toml and plugin.json (the release workflow refuses a mismatch).
  The Workshop reads files at the tag and picks up new non-prerelease releases about every 30 minutes.
  Pictures: cards crop to 4:3, so the cover is 2400×1800; docs/workshop/ holds it and the gallery.
- 1.0.3 (10 Dec 2026): surface.stitch allow_open (SolidCraft 0.60 fixed upstream report 4; older
  versions ignore the option). Full suite 133/133 on 0.60, where the overhang check now measures
  trimmed faces too (upstream report 14 fixed). 0.60 also accepts 50+ curves in surface.boundary
  (report 12), but a 50-slice texture test failed its fit ("a curve that turns very sharply"): trial
  the boundary method properly in 1.1 before using it.
- 1.0.0 released 9 Dec 2026 (full suite 133/133 and fuzz 30/30 on SolidCraft 0.58). From here: fixes only, as 1.0.x; new features as 1.1.

## Working with Mark
- When a method keeps hitting limits, stop and question the method itself (test alternatives with
  evidence) before patching around it. The 60° limit cost days; the method review fixed it in hours.
- Testing: each fix runs only the tests covering what changed (2–5 min); the full suite only once,
  right before handing over a build to publish (ask first for small fixes).
- While he is reporting test results, don't change anything until he says go.
- Concise replies. Lead decisions with reasoning; say plainly what he is agreeing to.

## Fixes from Mark's testing (built in 0.8.3 unless marked otherwise)
1. "Only inside shape" → "Only inside sketch shape", with a line underneath: "Draw a closed shape
   in a sketch on the face first, then pick it." (Mark couldn't tell it needs a sketch.)
2. Raindrops "Drop positions" → "Droplet positions" (Mark's name), with a line underneath: "Pick
   points in a sketch on the face where droplets land." Wood's "Knot positions" gets the same
   sketch line.
3. Start depth: half the block (was a third), no 10 mm cap; keep the four-crests-across rule.
4. Raise uses the same depth and spacing as Carve; the line under depth says "Adds X mm on top".
5. Process-neutral wording: remove bit / ball-nose / tool mentions from hints, messages, README and
   code comments that users see; explain the 60° limit as SolidCraft's surface limit.
6. Fix the false "too close" spacing warning (typed numbers likely arrive as text and are misread).
7. The spacing line only appears when there's a problem; silent when fine. Depth floor line stays.
8. Help: one-sentence how-to lines under the tricky fields (Only inside sketch shape, Droplet /
   Knot positions, Repeat across/along, Edges match) in the next build.
9. Built for 1.0 (1.0.3: links kept only on Face, Texture depth, the spacing and Tiles; one under
   every field doubled the dialog's height and cluttered it) — "More about this field" links
   (x-solidcraft-help) to short
   GitHub help pages in docs/help/: an index, Using Curve Generator, one page per pattern, and If it
   won't build. Pictures are drawn from the plugin's own surface maths (docs/help/pictures.py), so
   they show what it builds and can be redrawn any time; no screenshots needed. No GIFs; no manual.
10. New-panel error names the field and numbers ("New panel thickness (10 mm) must be more than
    the depth"), not "must be at least 0.5 mm more than the depth".
11. Help lines recommend: draw the sketch first, then open the pattern (SolidCraft drops picks if
    you start a sketch with the dialog open).
12. Picked Droplet positions grey out Number of drops, with a line "Using your N picked points"
    (Wood: Knot positions grey out Knots).
13. Shuffle gets a line: "Each number is a different arrangement; the same number gives the same
    result." (Randomness sets how much; Shuffle picks which.)
14. (replaced by 21)
15. (replaced by 21)
16. Messages: when the face fits in one go, say so first ("This face fits in one go: set Repeat to
    1 × 1") rather than "fewer repeats".
17. Messages start with a capital letter; avoid states that make Preview repeat the field warning.
18. With repeats, Number of drops line: "8 in each repeat, 32 in all".
19. Ring reach: hard maximum 300 mm in the schema; when repeating, a line "Up to X mm with these
    repeats", ⚠ when over. Never change the user's value.
20. A clash points both ways: under the field just changed ("⚠ Clashes with Ring reach, see
    below") and under the field causing it. General rule for any cross-field problem.
21. A "Repeat" checkbox. Ticked: Repeat across / along appear (x-solidcraft-visible-when), and
    Only inside sketch shape, Droplet/Knot positions and Fade at edges grey out with "Not available
    with repeats"; Edges match shows ticked and greyed ("Repeats always match"). Ticked
    automatically on faces over 300 mm ("This face is done in repeats"). Sketch picks always win:
    with Droplet/Knot positions or a sketch shape picked, Repeat greys out ("Not with droplet
    positions"); on a face over 300 mm say positions/shapes can't be used there. Ring reach and
    Number of drops stay usable with their lines (19, 18).
22. (dropped: replaced by 24)
23. Investigated: SolidCraft 0.55 has no command to merge faces, so the drawn seam lines between
    tiles stay for now (geometry is smooth across them). Moved to upstream reports.
24. TILES MAKE THE PART BIGGER (Mark's original idea): Tiles across / along multiply the block —
    a 200 × 200 block at 3 × 3 becomes 600 × 600. Built as: copy the plain block N × M and join
    it, then the seamless texture with each tile exactly the original face. The 300 mm cap applies
    to the modelled tile. Rectangular blocks only (else the tile fields grey out: "Tiles need a
    rectangular block"). An existing face over 300 mm is done in pieces automatically behind the
    scenes (line under Face says so); users only ever see Tiles as "make it bigger". Fix 21's
    checkbox becomes "Tiles", with Tiles across / along under it.
25. (dropped: Mark doesn't want a one-tile preview; previews show the full panel)
26. (built in 0.8.5, partly: pieces found by position, ~25% faster; SolidCraft's own cut remains the main cost) time each step of a tiled build (copy, join, cut) and speed up the slowest:
    Ocean waves 2 × 2 at 15 mm takes ~3 min even at Draft.
28. (built in 0.8.5) "Preview all tiles" checkbox in the Tiles section, shown only when Tiles is
    ticked, off by default. Off: Preview shows one tile (seconds). On: Preview shows the full panel,
    line "⚠ Previewing all tiles can take several minutes." Run always builds the full panel.
29. (built in 0.8.5) under "Start from my last settings", when ticked AND saved settings exist:
    "Using your last <Pattern> settings. Untick for the defaults." No line when nothing is saved.
30. (built in 0.8.5) Hammered upgrade: a Style dropdown — Rounded (today's soft dents), Crisp
    (smooth dishes, sharp ridges where they meet), Deep wall (flat-ish recess, steep angular wall up
    to the 60° limit, sharp rim), Faceted (flat facets, sharp edges). Plus Blow angle (0–45°,
    default ~20°: lopsided dents, deep/steep on the leading side, shallow ramp behind, slightly
    oval) and Blow direction (varies per blow with Randomness; at 0 all lean the same way).
    Applies to every style. Test how sharp ridges can go before the surface ripples; cap there.
31. (built in 0.8.5) Voronoi: Pebbles clearly domed and Paving flat-topped with crisp groove walls
    (distinct at any depth); Ridges style with straight walls up to the 60° limit meeting in a thin
    rounded top (thinner ridges at the same depth); a line under Groove width: "At D mm deep,
    ridges can be as narrow as W mm" (W ≈ 1.15 × depth).
32. (built in 0.8.6) on a face over 300 mm, work out the pieces first, then choose the start depth
    and spacing for one piece (at least 3–4 crests per piece). Defaults must never show a red error
    (seen: Wind on sand on 310 × 369 picked 68.5 mm dunes for 155 × 185 pieces).
33. (built in 0.8.7) Hills: correct the steepness estimate with Contour steps (steps squeeze the
    height into steep risers), so the ⚠ under Hill width appears as soon as it's too narrow.
34. (built in 0.8.7) the too-steep message for Hills also suggests changing Contour steps.
35. (built in 0.8.7) Contour steps helper: "0 = smooth hills. Otherwise, how many flat steps from
    lowest to highest, like a contour map: more steps are thinner."
36. (built in 0.8.7) too-steep wording on every pattern uses only on-screen names and explains
    steepness: "Too steep: 10 mm deep is too much for 68 mm wide hills — their sides would be
    steeper than 60°. Use at most 6.8 mm deep, hills at least 100 mm wide, or change Contour steps."
37. (built in 0.8.8) remove "Start from my last settings": every dialog opens fresh with defaults
    that suit the block and always build; closing and reopening is the reset. Drops fix 29's line.
    (Plugin dialogs can't reset typed fields themselves: SolidCraft never lets the hook overwrite
    an edited field.)
38. NOT BUILT YET — Wood grain with Tiles 2 × 2 (12.5 mm grain, 4 knots of 35 mm, 5 mm deep, ~64°)
    fails in SolidCraft's trim at a tile edge. Reproduce; likely a lower steepness limit with Tiles
    (~60°) or fewer crests per tile edge.
39. Built in 0.8.10 — Hills: Randomness does nothing. Make it mean something: 0 = orderly, even
    bumps of one size, evenly spaced; 100 = wild natural terrain with big and small hills.
    (The biggest layer blends from an even field of hills to noise whose hills vary in size; the
    steepness table was measured again over Randomness 0–100.)
40. Built in 0.8.10 — sketch shapes over 300 mm (pieces can't follow a shape) hit a dead end whose
    message wrongly suggests Tiles. For sketch shapes, drop the 300 mm cap and use the real detail
    limits (slices, points, crests); if too detailed, name what to change, never Tiles.
41. Built in 0.8.10, changed in 0.8.12 — (Mark's suggestion) a texture adds dozens of slice
    sketches to the browser. 0.8.10 put them all in one 3D sketch, but SolidCraft then failed to
    split some ordinary Voronoi textures (20 mm cells, 4.5 mm grooves on 100 × 100 × 10) that the
    one-sketch-per-slice method builds. Each method fails on shapes the other builds (one 3D
    sketch fixed fix 38). So from 0.8.12: one sketch per slice, gathered in a browser folder
    "CG<k> slices" (an edit reuses it); on a geometry failure (split, loft, trim, stitch,
    combine) the plugin deletes what the try made and builds once more with one 3D sketch. The
    result says second_try when that happened. Agreed with Mark; feature freeze after 0.8.12.
    0.8.13: folders list sketches by key (the sketch's id), not by name; 0.8.12 passed names, so
    the folder stayed empty. The slices keep (id, name): id for the folder, name for hiding.
    Checked by reading the saved design's browser_groups, not just that a folder exists.
42. Built in 0.8.10 — (SolidCraft 0.57) Tests check each built texture's real steepest slope with SolidCraft's overhang
    measurement, not only our own sums. (0.8.11: removed a README note about a Mac App
    Store version — there is none; it came from an unreleased string in SolidCraft's source.)
43. Built in 0.8.12 — Textures panel: the first time it opens (after the first texture) the list is
    empty, and Edit with nothing picked sends a field error the panel can't show, so SolidCraft
    crashes with a bug report. Fill the list when the panel opens; grey Edit until a texture is
    picked, and do nothing if it's clicked anyway. (Built: the panel is shown before it's filled;
    Edit with no pick, or on a deleted texture, refreshes the list and returns quietly. A panel
    button can't be greyed: the panel's buttons have no enabled state.)
44. NOT BUILT YET — Wood grain 2 × 2 tiles showed a wandering line with thin loops along crests
    (looks like a seam). Likely the curve overshoots the block's old top by ~0.02 mm, leaving
    slivers of the flat top face. Confirm by measuring, then lower the texture ~0.05 mm so no
    crest reaches the old top. (Checked: wrong guess. The skin is held 0.05 mm under the top and
    the rebuilt 2 × 2 top is exactly 4 faces, no slivers. Needs a look at Mark's model.)
45. Built in 0.8.12 — Hammered: add a Cross peen style (long, narrow dents along the blow
    direction). Measure its steepness like Hills so automatic values still always build.
    Waffle face was considered and left out: its grid is too fine for the slices to show.
    (Built: grooves 0.64 × 2.7 of the hammer radius, turned at most 25° by Randomness so they stay
    roughly parallel; steepness measured, c = 7.2; about six grooves across the face by default.)
46. Built in 0.8.12 — Voronoi defaults look like "measles" (22 mm cells with deep, wide grooves leave
    small round bumps). Defaults should keep grooves about a fifth of the cell size: bigger cells
    and a shallower automatic depth for Voronoi. Show Mark before/after on 200 × 200 × 20.
    (Built: cells at least four grooves wide, about five cells across the face; 200 × 200 × 20 now
    gives 40 mm cells, 9 mm grooves, 4.5 mm deep; grooves are at least three slice gaps wide.)

## Upstream reports (submitted by Mark on 9 Dec 2026 as 5 bug reports and 10 feature requests on tangency-labs/solidcraft; text in the "Curve Generator — reports for SolidCraft" doc)
- A plugin dialog stays open when entering sketch mode, and its picks (Face) are dropped.
- Plugin dialogs have no slider control (only shader/background plugins get sliders) — maybe.
- Plugins can't mark a field red / show an error marker beside a field's name (only a muted line).
- No way to merge faces: tiled textures show drawn lines at tile joins although the surface is smooth.
- Plugin dialogs open in the centre of the app; let them open to the side (or remember where the user moved them).
- Plugins need a way to show progress while a preview is generating (previews show no busy indicator and don't appear in the operations panel).
- Give plugin entry dialogs the **Restore defaults** button that importer dialogs already have (a plugin can't reset fields the user typed).
- surface.boundary through 3D sketch curves is now 10–35× faster (0.57) but takes at most 32 curves
  one way; raise it to at least 50 so textures can use it.
- Previews (0.57): faces a feature cuts are now drawn solid red, so a carved texture previews as
  one opaque red sheet and its shape can't be seen. Let plugin previews (or large cut faces) skip
  the solid red, or go back to see-through. (Workaround: Graphics ▸ Show removed material in red, off.)
- surface.stitch: warns "remains open" whenever the result is a sheet, so every tiled texture shows a
  yellow warning (Tiles stitch the tile copies into one sheet that cuts the block; it is meant to be
  open). Let the caller say an open sheet is expected, or don't warn for sheets.
- Panels: a refusal (invalid input) from a panel button's entry has no field to show it by and
  SolidCraft reports it as a crash with a bug report. Show it as a message instead. Also: let a
  toolbar button be greyed (enabled state), e.g. Edit until a row is picked.
- inspect.overhang.report can't measure trimmed faces (it lists them as unchecked).
- solid.split_body is ~4× slower in 0.58 than 0.57 when the tool is a larger stitched sheet
  (Tiles, and faces over 300 mm done in pieces): a 100 × 100 × 10 block, Raindrops, Tiles 2 × 2
  one-tile preview: split 2.0 s on 0.57 (smlib_split_body_by_sheet 1.6 s) vs 8.6 s on 0.58 (8.2 s
  self time in kernel split_body); whole_curves: false doesn't help (8.8 s). Whole preview 8 s ->
  15 s; Wood on 310 × 369 (pieces) 130 s -> 256 s. Single faces unchanged.
- solid.split_body: let the caller choose which piece keeps the original body name (a textured part comes back as "Body1 (2)"; body.rename isn't part of the timeline, so renaming it back breaks later edits).

### Next batch (collect; Mark submits them all together at the end)
- Clicking a plugin's ribbon button (or menu item) while its dialog is open opens a second copy of
  the dialog. Built-in tools close their dialog instead (Extrude clicked twice closes it). Found on
  0.60 with Raindrops.
- In a plugin dialog tall enough to scroll, the scroll bar is drawn over the checkboxes on the right
  (e.g. Tiles, Preview all tiles, Edges match), covering them. Found on 0.60.
- A tall plugin dialog extends over the app's title bar instead of staying inside the app window
  (screenshot 10 Dec, Raindrops on 0.60).
- Let a plugin set the text of its field help link (x-solidcraft-help shows "More about this field",
  which doesn't say it opens a web page). E.g. "x-solidcraft-help-label": "Help pages (opens in browser)".
