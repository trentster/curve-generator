//! Curve Generator: organic textures (raindrop ripples, ocean waves, wind-blown sand) on the
//! flat top face of a part, or on a new panel.
//!
//! How it builds, using only ordinary SolidCraft commands:
//! 1. work out the texture as a height for every point of the face;
//! 2. cut it into up to 50 slices, each fitted to a cubic B-spline that shares one knot vector;
//! 3. Surface Loft joins the slices into one smooth skin, a little larger than the face;
//! 4. Split Body cuts the part (Cut) or a slab on top of it (Raise) with the skin, keeps the
//!    right piece and removes the rest. Everything lands in one timeline folder.

pub mod edit;
pub mod fit;
pub mod patterns;
pub mod region;
pub mod smart;

use patterns::{fade, Footprint, Kind, Pattern, Settings};
use region::Region;
use serde_json::{json, Value};

/// What a build needs from the host: run one command with JSON args, get the JSON reply.
pub trait Runner {
    fn run(&mut self, command: &str, args: Value) -> Result<Value, String>;
    /// How far a long build has got (0..1), for a background job's progress bar.
    fn progress(&mut self, _fraction: f64, _step: &str) {}
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    Cut,
    Raise,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Detail {
    Draft,
    Normal,
    Fine,
}

#[derive(Clone)]
pub struct Params {
    pub pattern: Kind,
    pub size: f64,
    pub depth: f64,
    pub variation: f64, // 0..100
    pub seed: u64,
    pub drops: u32,
    pub ring_spread: f64,
    pub direction: f64,
    pub choppiness: f64, // 0..100
    pub swell: f64,      // 0..100
    pub wind_direction: f64,
    pub steepness: f64, // 0..100
    pub branching: f64, // 0..100
    pub grain_direction: f64,
    pub knots: u32,
    pub knot_size: f64,
    pub figure: f64,  // 0..100
    pub knot_spread: f64, // 0..100
    pub overlap: f64, // 0..100
    pub hammer_style: patterns::HammerStyle,
    pub blow_angle: f64,
    pub blow_direction: f64,
    pub hammer_diameter: f64,
    /// Seamless tiles: how many across X and along Y, and whether the texture repeats edge to edge.
    pub tiles_x: u32,
    pub tiles_y: u32,
    pub seamless: bool,
    /// With Tiles, Preview builds the whole panel (otherwise just one tile).
    pub preview_tiles: bool,
    /// Set by the build for a seamless texture: the tile it repeats over.
    pub period: Option<patterns::Period>,
    pub size_variation: f64, // 0..100
    pub roughness: f64,      // 0..100
    pub ridges: f64,         // 0..100
    pub terraces: u32,
    pub cell_style: patterns::CellStyle,
    pub groove: f64,
    pub border_fade: f64,
    pub mode: Mode,
    pub detail: Detail,
    pub panel_width: f64,
    pub panel_length: f64,
    pub panel_thickness: f64,
    pub target: Option<Value>,
    pub region: Option<Value>,
    pub drop_points: Vec<Value>,
}

pub fn parse_params(v: &Value) -> Params {
    // numbers may arrive as text from a dialog being typed in ("43", "43.0 mm")
    let num = |k: &str, d: f64| match v.get(k) {
        Some(Value::Number(n)) => n.as_f64().unwrap_or(d),
        Some(Value::String(t)) => {
            let t = t.trim();
            let end = t.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-' || c == '+')).unwrap_or(t.len());
            t[..end].parse().unwrap_or(d)
        }
        _ => d,
    };
    let tiles_on = v.get("tiles").and_then(Value::as_bool).unwrap_or(false);
    let st = |k: &str, d: &str| v.get(k).and_then(Value::as_str).unwrap_or(d).to_string();
    let target = v
        .get("target")
        .and_then(Value::as_array)
        .and_then(|a| a.first().cloned());
    let mut p = Params {
        pattern: match st("pattern", "raindrops").as_str() {
            "waves" => Kind::Waves,
            "sand" => Kind::Sand,
            "wood" => Kind::Wood,
            "hammered" => Kind::Hammered,
            "hills" => Kind::Hills,
            "cells" => Kind::Cells,
            _ => Kind::Raindrops,
        },
        size: num("size", 12.0),
        depth: num("depth", 1.5),
        variation: num("variation", 30.0),
        seed: num("seed", 1.0).max(0.0) as u64,
        // 0 = Auto (enough drops to cover the face); a recipe saved before Auto existed keeps its count
        drops: num("drops", 0.0).round().max(0.0) as u32,
        ring_spread: num("ring_spread", 40.0),
        direction: num("direction", 0.0),
        choppiness: num("choppiness", 30.0),
        swell: num("swell", 30.0),
        wind_direction: num("wind_direction", 0.0),
        steepness: num("steepness", 60.0),
        branching: num("branching", 30.0),
        grain_direction: num("grain_direction", 90.0),
        knots: num("knots", 2.0).round().clamp(0.0, 60.0) as u32,
        knot_size: num("knot_size", 14.0),
        figure: num("figure", 40.0),
        knot_spread: num("knot_spread", 70.0),
        overlap: num("overlap", 50.0),
        hammer_style: match st("hammer_style", "crisp").as_str() {
            "rounded" => patterns::HammerStyle::Rounded,
            "deep_wall" => patterns::HammerStyle::DeepWall,
            "faceted" => patterns::HammerStyle::Faceted,
            "cross_peen" => patterns::HammerStyle::CrossPeen,
            _ => patterns::HammerStyle::Crisp,
        },
        blow_angle: num("blow_angle", 20.0),
        blow_direction: num("blow_direction", 0.0),
        hammer_diameter: num("hammer_diameter", 16.0),
        // (Tiles across / along only count with the Tiles box ticked)
        tiles_x: if tiles_on { num("tiles_x", 1.0).round().clamp(1.0, 50.0) as u32 } else { 1 },
        tiles_y: if tiles_on { num("tiles_y", 1.0).round().clamp(1.0, 50.0) as u32 } else { 1 },
        seamless: v.get("seamless").and_then(Value::as_bool).unwrap_or(false),
        preview_tiles: v.get("preview_tiles").and_then(Value::as_bool).unwrap_or(false),
        period: None,
        size_variation: num("size_variation", 30.0),
        roughness: num("roughness", 30.0),
        ridges: num("ridges", 0.0),
        terraces: num("terraces", 0.0).round().clamp(0.0, 40.0) as u32,
        cell_style: match st("cell_style", "paving").as_str() {
            "pebbles" => patterns::CellStyle::Pebbles,
            "ridges" => patterns::CellStyle::Ridges,
            _ => patterns::CellStyle::Paving,
        },
        groove: num("groove", 3.0),
        border_fade: num("border_fade", 0.0),
        mode: if st("mode", "cut") == "raise" { Mode::Raise } else { Mode::Cut },
        detail: match st("detail", "normal").as_str() {
            "draft" => Detail::Draft,
            "fine" => Detail::Fine,
            _ => Detail::Normal,
        },
        panel_width: num("panel_width", 100.0),
        panel_length: num("panel_length", 100.0),
        panel_thickness: num("panel_thickness", 10.0),
        target,
        region: v.get("region").and_then(Value::as_array).and_then(|a| a.first().cloned()),
        drop_points: v.get("drop_points").and_then(Value::as_array).cloned().unwrap_or_default(),
    };
    // With Tiles ticked, the settings it greys out are not used.
    if tiles_on {
        p.border_fade = 0.0;
        p.region = None;
        p.drop_points.clear();
        p.seamless = false;
    }
    // Hammered is set by the hammer's diameter; the spacing between blows follows from it.
    if p.pattern == Kind::Hammered {
        p.size = p.hammer_diameter / (1.1 + 0.8 * (p.overlap / 100.0).clamp(0.0, 1.0));
    }
    p
}

/// A pattern's name as people see it.
pub fn pattern_label(k: Kind) -> &'static str {
    match k {
        Kind::Raindrops => "Raindrops",
        Kind::Waves => "Ocean waves",
        Kind::Sand => "Wind on sand",
        Kind::Wood => "Wood grain",
        Kind::Hammered => "Hammered",
        Kind::Hills => "Hills and valleys",
        Kind::Cells => "Voronoi cells",
    }
}

/// The three dialogs, one per pattern: entry name -> pattern.
pub fn entry_pattern(entry: &str) -> Option<Kind> {
    match entry {
        "raindrops" => Some(Kind::Raindrops),
        "ocean-waves" => Some(Kind::Waves),
        "wind-on-sand" => Some(Kind::Sand),
        "wood-grain" => Some(Kind::Wood),
        "hammered" => Some(Kind::Hammered),
        "hills-and-valleys" => Some(Kind::Hills),
        "voronoi-cells" => Some(Kind::Cells),
        _ => None,
    }
}

/// Defaults and limits each pattern is tuned for: (size default, size min, size max,
/// depth default, depth max, steepest depth-to-size ratio).
pub fn tuning(k: Kind) -> (f64, f64, f64, f64, f64, f64) {
    match k {
        Kind::Raindrops => (12.0, 3.0, 60.0, 1.5, 500.0, 0.4),
        Kind::Waves => (15.0, 4.0, 80.0, 1.2, 500.0, 0.35),
        Kind::Sand => (20.0, 5.0, 80.0, 1.5, 500.0, 0.35),
        Kind::Wood => (8.0, 2.0, 40.0, 0.6, 500.0, 0.25),
        Kind::Hammered => (16.0, 3.0, 100.0, 0.8, 500.0, 0.2),
        Kind::Hills => (40.0, 5.0, 400.0, 3.0, 500.0, 0.3),
        Kind::Cells => (20.0, 3.0, 200.0, 1.5, 500.0, 0.3),
    }
}

/// Settings for one pattern's dialog: its own defaults fill anything not given.
pub fn params_for_entry(k: Kind, v: &Value) -> Params {
    let (size, _, _, depth, _, _) = tuning(k);
    let mut v = v.clone();
    if let Some(o) = v.as_object_mut() {
        o.entry("size").or_insert(json!(size));
        o.entry("depth").or_insert(json!(depth));
        // the entry decides the pattern (so per-pattern settings like Hammer diameter apply)
        o.insert("pattern".into(), json!(match k {
            Kind::Raindrops => "raindrops",
            Kind::Waves => "waves",
            Kind::Sand => "sand",
            Kind::Wood => "wood",
            Kind::Hammered => "hammered",
            Kind::Hills => "hills",
            Kind::Cells => "cells",
        }));
    }
    let mut p = parse_params(&v);
    p.pattern = k;
    p
}

pub fn validate(p: &Params) -> Result<(), (String, String)> {
    let (_, smin, smax, _, dmax, _) = tuning(p.pattern);
    if p.pattern == Kind::Hammered {
        if !(p.hammer_diameter.is_finite() && p.hammer_diameter >= 3.0 && p.hammer_diameter <= 150.0) {
            return Err(("hammer_diameter".into(), "must be between 3 and 150 mm".into()));
        }
        if !(p.size_variation.is_finite() && (0.0..=100.0).contains(&p.size_variation)) {
            return Err(("size_variation".into(), "must be between 0 and 100 %".into()));
        }
    } else if !(p.size.is_finite() && p.size >= smin && p.size <= smax) {
        return Err(("size".into(), format!("must be between {smin} and {smax} mm for this pattern")));
    }
    if !(p.depth.is_finite() && p.depth >= 0.05 && p.depth <= dmax) {
        return Err(("depth".into(), format!("must be between 0.05 and {dmax} mm for this pattern")));
    }
    let bad = |f: &str, r: &str| Err((f.to_string(), r.to_string()));
    let ok = |x: f64, lo: f64, hi: f64| x.is_finite() && x >= lo && x <= hi;
    if !ok(p.size, 1.0, 500.0) {
        return bad("size", "must be between 1 and 500 mm");
    }
    if !ok(p.depth, 0.05, 50.0) {
        return bad("depth", "must be between 0.05 and 50 mm");
    }
    if !ok(p.variation, 0.0, 100.0) {
        return bad("variation", "must be between 0 and 100 %");
    }
    if !(0..=200).contains(&p.drops) {
        return bad("drops", "must be between 0 (Auto) and 200");
    }
    if !ok(p.border_fade, 0.0, 500.0) {
        return bad("border_fade", "must be between 0 and 500 mm");
    }
    if p.target.is_none() {
        if !ok(p.panel_width, 5.0, 2000.0) || !ok(p.panel_length, 5.0, 2000.0) {
            return bad("panel_width", "panel sides must be between 5 and 2000 mm");
        }
        if !ok(p.panel_thickness, 0.5, 500.0) {
            return bad("panel_thickness", "New panel thickness must be between 0.5 and 500 mm");
        }
        if p.mode == Mode::Cut && p.panel_thickness <= p.depth + 0.5 {
            return Err((
                "panel_thickness".into(),
                format!("New panel thickness ({:.1} mm) must be more than the Texture depth ({:.1} mm)", p.panel_thickness, p.depth),
            ));
        }
    }
    Ok(())
}

/// The finished surface height (world z) at a point: texture, fade and mode applied.
pub struct Surface {
    pub pat: Pattern,
    pub fp: Footprint,
    pub lo: f64,
    pub hi: f64,
    pub top: f64,
    pub depth: f64,
    pub fade: f64,
    pub mode: Mode,
    pub region: Option<Region>,
}
/// Clearance so the skin never lies exactly on the face (coincident faces upset booleans).
pub const EPS: f64 = 0.05;

impl Surface {
    pub fn t(&self, x: f64, y: f64) -> f64 {
        // clamp to the face so the oversize skin carries the edge value outward
        let xc = x.clamp(self.fp.x0, self.fp.x1);
        let yc = y.clamp(self.fp.y0, self.fp.y1);
        let r = self.pat.raw(xc, yc);
        ((r - self.lo) / (self.hi - self.lo).max(1e-12)).clamp(0.0, 1.0)
    }
    /// How much texture a point gets: 0 outside the area, easing to 1 inside the fade.
    pub fn weight(&self, x: f64, y: f64) -> f64 {
        match &self.region {
            // No fade: the skin keeps the texture everywhere and the area's own outline clips
            // it, giving crisp walls instead of a smeared step.
            Some(_) if self.fade <= 0.0 => 1.0,
            Some(rg) => {
                if !rg.inside(x, y) {
                    0.0
                } else if self.fade > 0.0 {
                    let t = (rg.edge_distance(x, y) / self.fade).clamp(0.0, 1.0);
                    t * t * (3.0 - 2.0 * t)
                } else {
                    1.0
                }
            }
            None => fade(&self.fp, self.fade, x.clamp(self.fp.x0, self.fp.x1), y.clamp(self.fp.y0, self.fp.y1)),
        }
    }
    pub fn covered(&self, x: f64, y: f64) -> bool {
        self.region.as_ref().map_or(true, |rg| rg.inside(x, y))
    }
    pub fn z(&self, x: f64, y: f64) -> f64 {
        let w = self.weight(x, y);
        let t = self.t(x, y);
        match self.mode {
            // the whole skin sits just under the face (a 0.02 mm skim), so it meets the part
            // only at its sides and never grazes the top; hollows go `depth` lower
            Mode::Cut => self.top - EPS - self.depth * (1.0 - t) * w,
            // a 0.02 mm layer over the whole face, peaks `depth` higher
            Mode::Raise => self.top + EPS + self.depth * t * w,
        }
    }
}

pub fn make_surface(p: &Params, fp: Footprint, top: f64, region: Option<Region>, drop_points: Vec<[f64; 2]>) -> Surface {
    let s = Settings {
        period: p.period,
        kind: p.pattern,
        size: p.size,
        variation: p.variation / 100.0,
        seed: p.seed,
        drops: p.drops,
        spread: p.ring_spread,
        direction_deg: if p.pattern == Kind::Wood { p.grain_direction } else { p.direction },
        chop: p.choppiness / 100.0,
        swell: p.swell / 100.0,
        wind_deg: p.wind_direction,
        steep: p.steepness / 100.0,
        branch: p.branching / 100.0,
        drop_points,
        knots: p.knots,
        knot_size: p.knot_size,
        figure: p.figure / 100.0,
        knot_spread: p.knot_spread / 100.0,
        overlap: p.overlap / 100.0,
        size_variation: p.size_variation / 100.0,
        hammer_style: p.hammer_style,
        blow_angle: p.blow_angle,
        blow_dir: p.blow_direction,
        roughness: p.roughness / 100.0,
        ridges: p.ridges / 100.0,
        terraces: p.terraces,
        cell_style: p.cell_style,
        groove: p.groove,
    };
    let pat = Pattern::new(&s, &fp);
    // normalise over the face
    let (mut lo, mut hi) = (f64::MAX, f64::MIN);
    let g = 120;
    for i in 0..=g {
        for j in 0..=g {
            let x = fp.x0 + fp.w() * i as f64 / g as f64;
            let y = fp.y0 + fp.l() * j as f64 / g as f64;
            let r = pat.raw(x, y);
            lo = lo.min(r);
            hi = hi.max(r);
        }
    }
    if hi - lo < 1e-9 {
        hi = lo + 1.0;
    }
    Surface { pat, fp, lo, hi, top, depth: p.depth, fade: p.border_fade, mode: p.mode, region }
}

/// How finely to slice: spacing as a fraction of the pattern size, along X and Y.
pub fn grid(p: &Params, w: f64, l: f64, preview: bool) -> (usize, usize) {
    let d = if preview { Detail::Draft } else { p.detail };
    let (along_x, along_y) = match d {
        Detail::Draft => (6.0, 5.0),
        Detail::Normal => (8.0, 8.0),
        Detail::Fine => (10.0, 10.0),
    };
    // Spacing follows the pattern's finest detail, and is tighter where a border fade bends it.
    let mut dx = feature(p) / along_x;
    let mut dy = feature(p) / along_y;
    if p.border_fade > 0.0 {
        dx = dx.min(p.border_fade / 3.0);
        dy = dy.min(p.border_fade / 2.0);
    }
    let nc = ((w / dx).ceil() as usize + 3).clamp(8, max_points(p));
    // (a loft takes at most 50 sections)
    let ns = ((l / dy).ceil() as usize + 1).clamp(4, MAX_SLICES);
    (nc, ns)
}

/// The size of the finest detail these settings make (the pattern size for most patterns).
pub fn feature(p: &Params) -> f64 {
    patterns::feature_size(p.pattern, p.size, p.groove, p.terraces, p.ridges / 100.0)
}

/// The most slices one loft takes, and the most points one slice may have.
pub const MAX_SLICES: usize = 50;
pub const MAX_POINTS: usize = 480;
/// The most points a repeated (tiled or seamless) slice may have: SolidCraft's trim and stitch
/// give out on longer, busier tile edges.
pub const TILE_POINTS: usize = 160;

/// The largest face (or repeat) built in one go, each way. Bigger faces are done in repeats.
pub const MAX_FACE: f64 = 300.0;

/// The most crests across (X) one repeat may hold: its trimmed edges cross every crest, and
/// SolidCraft's trim gives out on edges crossing many more.
pub const TILE_CRESTS: f64 = 20.0;
/// The most crests across (X) one whole face may hold: the split's edges along the face's front
/// and back cross every crest, and SolidCraft's split gives out on edges crossing many more.
pub const FACE_CRESTS: f64 = 24.0;

fn tiled(p: &Params) -> bool {
    p.period.is_some() || p.seamless || p.tiles_x * p.tiles_y > 1
}

/// The most points one slice may have with these settings.
pub fn max_points(p: &Params) -> usize {
    if tiled(p) { TILE_POINTS } else { MAX_POINTS }
}
/// One pass may thin the slices down to half the pattern size; any coarser and the
/// texture is lost (and SolidCraft's split starts failing).
pub const COARSEST: f64 = 2.0;

/// Whether a face of w × l mm can be built in one pass, and if not, the smallest size that can.
pub fn one_pass(p: &Params, w: f64, l: f64) -> Result<(), f64> {
    // (w and l include the skin's small margin past the face)
    let cap = MAX_FACE * 1.06 + 2.0;
    if capped(p) && (w > cap || l > cap) {
        return Err(f64::INFINITY);
    }
    let mp = max_points(p);
    let crests = if tiled(p) { TILE_CRESTS } else { FACE_CRESTS };
    let fits = |f: f64| l / (f / COARSEST) <= (MAX_SLICES - 1) as f64 && w / (f / COARSEST) <= (mp - 3) as f64 && w / f <= crests;
    let f = feature(p);
    if fits(f) {
        return Ok(());
    }
    // the size that would fit, scaling the detail with it
    let need = (COARSEST * (l / (MAX_SLICES - 1) as f64).max(w / (mp - 3) as f64)).max(w / crests);
    Err((need * p.size / f * 10.0).ceil() / 10.0)
}

/// The slices and the skin through them. One loft takes at most MAX_SLICES slices of at most
/// MAX_POINTS points; a big face is cut into nx × ny patches whose slices meet exactly (shared
/// slices between rows of patches, identical end points between columns), stitched into one skin.
/// Returns (points per slice, slices, nx, ny, skin body, worst fit error, slice sketch names).
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn make_skin<R: Runner>(
    r: &mut R,
    p: &Params,
    surf: &Surface,
    (sx0, sx1, sy0, sy1): (f64, f64, f64, f64),
    top: f64,
    k: u32,
    preview: bool,
    big: bool,
    flat: bool,
    feats: &mut Vec<u64>,
) -> Result<(usize, usize, usize, usize, String, f64, Vec<(u64, String)>), String> {
    let (w, l) = (sx1 - sx0, sy1 - sy0);
    // How many points and slices the detail asks for; one pass clamps them, a big build patches.
    let (nc_need, ns_need) = {
        let d = if preview { Detail::Draft } else { p.detail };
        let (ax, ay) = match d {
            Detail::Draft => (6.0, 5.0),
            Detail::Normal => (8.0, 8.0),
            Detail::Fine => (10.0, 10.0),
        };
        let (mut dx, mut dy) = (feature(p) / ax, feature(p) / ay);
        if p.border_fade > 0.0 {
            dx = dx.min(p.border_fade / 3.0);
            dy = dy.min(p.border_fade / 2.0);
        }
        ((w / dx).ceil() as usize + 3, (l / dy).ceil() as usize + 1)
    };
    let (nx, ny) = if big {
        (nc_need.div_ceil(MAX_POINTS - 3).max(1), (ns_need - 1).div_ceil(MAX_SLICES - 1).max(1))
    } else {
        (1, 1)
    };
    // Rows of patches overlap by OVERLAP slices past each seam and are trimmed back to it, so
    // the seam slice is inside both lofts: the patches meet on the same curve with the same slope.
    const OVERLAP: usize = 3;
    let (nx, ny) = if big { (nx, (ns_need - 1).div_ceil(MAX_SLICES - 1 - 2 * OVERLAP).max(1)) } else { (nx, ny) };
    let seamless = p.period.is_some();
    let (nc, ns_tile) = if big {
        ((nc_need.div_ceil(nx) + 3).clamp(8, MAX_POINTS), ((ns_need - 1).div_ceil(ny) + 1).clamp(4, MAX_SLICES - 2 * OVERLAP))
    } else {
        let (nc, ns) = grid(p, w, l, preview);
        (nc, if seamless { ns.min(MAX_SLICES - 2 * OVERLAP) } else { ns })
    };
    let ns = ny * (ns_tile - 1) + 1;
    // A seamless tile's loft runs OVERLAP slices past both ends and is trimmed back to them, so
    // its ends are inside the loft: copies meet on the same curve with the same slope.
    let ov = if seamless { OVERLAP } else { 0 };
    let gap0 = l / (ns - 1) as f64;
    let ys: Vec<f64> = (0..ns + 2 * ov).map(|i| sy0 + gap0 * (i as f64 - ov as f64)).collect();
    let mut worst: f64 = 0.0;
    // the sketches the slices are drawn in, (id, name), to fold away and hide once built
    let mut sketches: Vec<(u64, String)> = Vec::new();
    // each patch: its slices, the seams to trim it back to (below, above) and a point inside it
    let mut lofts: Vec<(Vec<(String, String)>, Option<f64>, Option<f64>, [f64; 2])> = Vec::new();
    let total = (nx * ns) as f64;
    for ix in 0..nx {
        let (xa, xb) = (sx0 + w * ix as f64 / nx as f64, sx0 + w * (ix + 1) as f64 / nx as f64);
        let fitter = fit::Fitter::new(xa, xb, nc);
        let knots: Vec<f64> = fitter.knots.iter().map(|&q| r3(q)).collect();
        // Fit every slice first, then make sure the loft between them can't bulge through the face.
        let mut rows: Vec<Vec<f64>> = Vec::with_capacity(ns);
        // Each slice takes the surface blurred a little across Y (over about one slice gap), so
        // detail finer than the slices thins out smoothly instead of making the loft between
        // slices ripple. Blurring keeps the average height, so volumes are unchanged.
        let gap = l / (ns - 1) as f64;
        let blur = [(-1.0, 0.135), (-0.5, 0.607), (0.0, 1.0), (0.5, 0.607), (1.0, 0.135)];
        let wsum: f64 = blur.iter().map(|b| b.1).sum();
        let zb = |x: f64, y: f64| blur.iter().map(|&(o, wt)| wt * surf.z(x, y + o * gap)).sum::<f64>() / wsum;
        for &y in &ys {
            let z: Vec<f64> = fitter.xs.iter().map(|&x| zb(x, y)).collect();
            let (mut c, e) = fitter.fit(&z);
            if nx > 1 || p.period.is_some() {
                // patches side by side (or seamless tiles) must meet exactly: pin both ends to
                // the surface itself, which is the same at both ends of a seamless tile
                let last = c.len() - 1;
                c[0] = zb(xa, y);
                c[last] = zb(xb, y);
            }
            worst = worst.max(e);
            rows.push(c);
        }
        keep_skin_off_face(&mut rows, p.mode, top);
        if seamless {
            // a seamless tile repeats: its last slice is its first (and so on past the ends), so
            // copies meet along the same curve
            let n = rows.len();
            for j in 0..=ov {
                rows[ov + ns - 1 + j] = rows[ov + j].clone();
            }
            for j in 0..ov {
                rows[ov - 1 - j] = rows[n - 1 - ov - 1 - j].clone();
            }
        }
        let mut names = Vec::with_capacity(ns);
        if flat {
            // One sketch per slice on an XZ plane: the method every texture has been tested with.
            for (i, &y) in ys.iter().enumerate() {
                let pts: Vec<[f64; 2]> = fitter.greville.iter().zip(&rows[i]).map(|(&x, &zz)| [r3(x), r3(-zz)]).collect();
                let name = if nx > 1 { format!("CG{k} slice {}-{:03}", ix + 1, i + 1) } else { format!("CG{k} slice {:02}", i + 1) };
                let res = r.run("sketch.create", json!({"plane": "XZ", "offset": r3(y), "name": name}))?;
                feats.extend(feature_id(&res));
                sketches.extend(res["sketch"].as_u64().map(|id| (id, name.clone())));
                r.run("sketch.spline.control_knots", json!({"points": pts, "degree": 3, "knots": knots}))?;
                r.run("sketch.finish", json!({}))?;
                names.push((name, "s1".to_string()));
                if big && i % 10 == 0 {
                    r.progress(0.7 * (ix * ns + i) as f64 / total, "slicing");
                }
            }
        } else {
            // The second try: all the slices in one 3D sketch. The same curves (a cubic B-spline
            // with evenly spaced knots is what a 3D control-point spline is), but SolidCraft
            // shapes and splits them a little differently, so a texture one way can't build the
            // other way often can. (Points run from +X so the split keeps the part's name.)
            let sketch_name = if nx > 1 { format!("CG{k} slices {}", ix + 1) } else { format!("CG{k} slices") };
            let res = r.run("sketch.create3d", json!({"name": sketch_name}))?;
            feats.extend(feature_id(&res));
            sketches.extend(res["sketch"].as_u64().map(|id| (id, sketch_name.clone())));
            for (i, &y) in ys.iter().enumerate() {
                let pts: Vec<[f64; 3]> = fitter.greville.iter().zip(&rows[i]).map(|(&x, &zz)| [r3(x), r3(y), r3(zz)]).rev().collect();
                let res = r.run("sketch.spline3d.control_point", json!({"points": pts}))?;
                let curve = res
                    .pointer("/curves/0")
                    .and_then(Value::as_str)
                    .map(String::from)
                    .ok_or("a slice made no curve")?;
                names.push((sketch_name.clone(), curve));
                if big && i % 10 == 0 {
                    r.progress(0.7 * (ix * ns + i) as f64 / total, "slicing");
                }
            }
            r.run("sketch.finish", json!({}))?;
        }
        if seamless {
            let mid = [r3(0.5 * (xa + xb)), r3(0.5 * (sy0 + sy1))];
            lofts.push((names.clone(), Some(ys[ov]), Some(ys[ov + ns - 1]), mid));
        }
        for iy in 0..if seamless { 0 } else { ny } {
            let (a, b) = (iy * (ns_tile - 1), (iy + 1) * (ns_tile - 1));
            let (lo, hi) = (a.saturating_sub(OVERLAP), (b + OVERLAP).min(ns - 1));
            let cut_lo = if iy > 0 { Some(ys[a]) } else { None };
            let cut_hi = if iy + 1 < ny { Some(ys[b]) } else { None };
            let mid = [r3(0.5 * (xa + xb)), r3(0.5 * (ys[a] + ys[b]))];
            lofts.push((names[lo..=hi].to_vec(), cut_lo, cut_hi, mid));
        }
    }
    let mut skins = Vec::new();
    for (n, (sections, cut_lo, cut_hi, mid)) in lofts.iter().enumerate() {
        if big {
            r.progress(0.7 + 0.15 * n as f64 / lofts.len() as f64, "shaping");
        }
        let sections: Vec<Value> = sections.iter().map(|(sk, c)| json!({"sketch": sk, "curves": [c]})).collect();
        let name = if lofts.len() > 1 { format!("CG{k} skin {}", n + 1) } else { format!("CG{k} skin") };
        let res = r.run("surface.loft", json!({"sections": sections, "name": name, "body_name": "Curve Generator skin"}))?;
        feats.extend(feature_id(&res));
        let mut patch = created(&res).first().cloned().ok_or("the skin loft made no body")?;
        let keep = [mid[0], mid[1], r3(surf.z(mid[0], mid[1]))];
        for (i, cut) in [cut_lo, cut_hi].into_iter().enumerate() {
            if let Some(y) = cut {
                let res = r.run(
                    "surface.trim",
                    json!({"body": patch, "plane": {"origin": [0, r3(*y), 0], "normal": [0, 1, 0]}, "keep": keep,
                           "name": format!("CG{k} trim {}{}", n + 1, if i == 0 { "a" } else { "b" })}),
                )?;
                feats.extend(feature_id(&res));
                if let Some(b) = created(&res).first() {
                    patch = b.clone();
                }
            }
        }
        skins.push(patch);
    }
    let skin = if skins.len() > 1 {
        r.progress(0.86, "joining patches");
        // (the skin is meant to be an open sheet: allow_open stops SolidCraft 0.60+ flagging it;
        // earlier versions ignore the option)
        let res = r.run(
            "surface.stitch",
            json!({"bodies": skins, "name": format!("CG{k} skin"), "body_name": "Curve Generator skin", "allow_open": true}),
        )?;
        feats.extend(feature_id(&res));
        created(&res).first().cloned().unwrap_or_else(|| skins[0].clone())
    } else {
        skins[0].clone()
    };
    Ok((nc, ns, nx, ny, skin, worst, sketches))
}

/// The largest face (width, length in mm) one pass can texture with these settings.
pub fn one_pass_max(p: &Params) -> (f64, f64) {
    let f = feature(p) / COARSEST;
    // (the skin overhangs the face by 3 % each side)
    let cap = if tiled(p) { TILE_CRESTS } else { FACE_CRESTS } * feature(p);
    (
        (((max_points(p) - 3) as f64 * f).min(cap) / 1.06).min(face_cap(p)),
        ((MAX_SLICES - 1) as f64 * f / 1.06).min(face_cap(p)),
    )
}

/// Whether the MAX_FACE limit applies. A face over it is done in automatic pieces, but pieces
/// can't follow a sketch shape, so a shape is limited only by the detail one go can hold
/// (slices, points and crests).
fn capped(p: &Params) -> bool {
    p.region.is_none()
}
fn face_cap(p: &Params) -> f64 {
    if capped(p) { MAX_FACE } else { f64::INFINITY }
}

/// The most ring contributions a seamless raindrop point may sum (drops × copies within reach);
/// more and the texture takes too long to work out.
pub const MAX_RING_TERMS: f64 = 250.0;

/// Whether tiles (or automatic pieces) of `tw` × `tl` mm suit the pattern: each must hold about
/// three crests, or the pattern would have to be stretched to repeat; and seamless rings must not
/// reach so far that every point sums hundreds of copies. `drops` is the number of drops per tile.
/// The message names the field to change.
pub fn tile_check(p: &Params, tw: f64, tl: f64, drops: usize) -> Result<(), String> {
    let mult = p.tiles_x * p.tiles_y > 1;
    let what = if mult { "tiles" } else { "pieces" };
    if p.region.is_some() {
        return Err(format!("region: Only inside sketch shape can't be used with {what}"));
    }
    if !p.drop_points.is_empty() {
        return Err(format!("drop_points: Picked positions can't be used with {what}"));
    }
    if p.border_fade > 0.0 {
        return Err(format!("border_fade: Fade at edges would show at every tile's edge; set it to 0 with {what}"));
    }
    if p.pattern == Kind::Raindrops {
        let most = ring_reach_max(tw, tl, drops);
        if p.ring_spread > most {
            let fewer = if p.drops > 0 { ", or fewer drops (0 = fill the tile)" } else { "" };
            return Err(format!(
                "ring_spread: A {:.0} mm ring reach is too long for {tw:.0} × {tl:.0} mm {what}. Use at most {most:.0} mm{fewer}",
                p.ring_spread
            ));
        }
        return Ok(());
    }
    let need = 3.0 * p.size;
    if tw.min(tl) >= need {
        return Ok(());
    }
    let label = smart::spacing_label(p.pattern);
    let spacing = smart::spacing_value(p);
    let most = ((tw.min(tl) / 3.0 * spacing / p.size) * 2.0).floor() / 2.0;
    let field = if mult { "tiles_x" } else { "seamless" };
    Err(format!(
        "{field}: {tw:.0} × {tl:.0} mm {what} are too small to repeat a {spacing:.1} mm {label}. Use a {label} of at most {most:.1} mm"
    ))
}

/// The longest ring reach seamless raindrops may have on `tw` × `tl` mm tiles with `drops` drops
/// each (0: filled automatically, whose spacing follows the reach, so any reach is fine).
pub fn ring_reach_max(tw: f64, tl: f64, drops: usize) -> f64 {
    if drops == 0 {
        return 300.0;
    }
    let most = (MAX_RING_TERMS * tw * tl / (drops as f64 * std::f64::consts::PI * 9.0)).sqrt();
    (most * 0.95).floor().min(300.0)
}

/// The fewest repeats across and along that fit a w × l mm face, with these settings.
pub fn repeats_for(p: &Params, w: f64, l: f64) -> (u32, u32) {
    let mut q = p.clone();
    q.seamless = true;
    let (mw, ml) = one_pass_max(&q);
    (((w / mw) - 1e-6).ceil().clamp(1.0, 50.0) as u32, ((l / ml) - 1e-6).ceil().clamp(1.0, 50.0) as u32)
}

/// The message for a face (or tile, `fp`) too fine for one go at this spacing: the spacing that
/// fits. (Faces over MAX_FACE never get here: they are done in pieces.)
pub fn too_big(p: &Params, fp: &patterns::Footprint, need: f64) -> String {
    let what = if p.tiles_x * p.tiles_y > 1 {
        format!("Each {:.0} × {:.0} mm tile is", fp.w(), fp.l())
    } else if p.region.is_some() {
        format!("A {:.0} × {:.0} mm shape is", fp.w(), fp.l())
    } else {
        format!("A {:.0} × {:.0} mm face is", fp.w(), fp.l())
    };
    // what can be made smaller: a tile is the block itself
    let thing = if p.tiles_x * p.tiles_y > 1 {
        "block"
    } else if p.region.is_some() {
        "shape"
    } else {
        "face"
    };
    let label = smart::spacing_label(p.pattern);
    let field = smart::spacing_field(p.pattern);
    if !need.is_finite() {
        return format!(
            "{field}: {what} bigger than one go can do ({MAX_FACE:.0} × {MAX_FACE:.0} mm). Model a smaller block and use Tiles"
        );
    }
    let (_, _, smax, _, _, _) = tuning(p.pattern);
    let s = if p.pattern == Kind::Hammered {
        (need * (1.1 + 0.8 * (p.overlap / 100.0).clamp(0.0, 1.0)) * 2.0).ceil() / 2.0
    } else {
        (need * 2.0).ceil() / 2.0
    };
    let fix = if p.pattern == Kind::Cells && p.size >= 1.5 * p.groove {
        // (cells this wide are sliced to their grooves' detail)
        let g = (need * feature(p) / p.size / 1.5 * 10.0).ceil() / 10.0;
        if 1.5 * g <= p.size {
            format!("Use a groove width of at least {g:.1} mm, or a smaller {thing}")
        } else {
            // (grooves that wide would fill the cells: both must grow)
            // (`need` is the cell size at this groove; the finest detail must reach need × feature / size)
            let f = need * feature(p) / p.size;
            let (c, g) = ((f * 2.0).ceil() / 2.0, (f / 1.5 * 10.0).ceil() / 10.0);
            format!("Use a {label} of at least {c:.1} mm and a groove width of at least {g:.1} mm, or a smaller {thing}")
        }
    } else if (p.pattern != Kind::Hammered && s > smax) || s > 150.0 {
        format!("Use a smaller {thing}")
    } else {
        format!("Use a {label} of at least {s:.1} mm, or a smaller {thing}")
    };
    format!("{field}: {what} too detailed for one go with a {:.1} mm {label}. {fix}", smart::spacing_value(p))
}

/// Whether a part is a plain rectangular block (its volume fills its bounding box), the only
/// shape Tiles can repeat.
pub fn is_block<R: Runner>(r: &mut R, body: &str) -> bool {
    let Ok(m) = r.run("inspect.measure", json!({"bodies": [body]})) else { return false };
    let b = m.get("bodies").and_then(|b| b.get(0));
    let vol = b.and_then(|b| b.get("volume_mm3")).and_then(Value::as_f64).unwrap_or(0.0);
    let (mn, mx) = match bbox_of(r, body) {
        Ok(x) => x,
        Err(_) => return false,
    };
    let boxv = (mx[0] - mn[0]) * (mx[1] - mn[1]) * (mx[2] - mn[2]);
    boxv > 0.0 && (vol / boxv - 1.0).abs() < 0.002
}

/// The steepest slope a texture may have: steeper than this, SolidCraft's surface tools start to fail.
pub const MAX_SLOPE_DEG: f64 = 72.0;

/// The steepest slope a pattern may have: 72° (tested to hold to ~75°, failing near 80°), but
/// 64° for Ocean waves, whose long straight crests defeat SolidCraft's cut a little sooner (~68°).
pub fn max_slope(p: &Params) -> f64 {
    if p.pattern == Kind::Waves { 64.0 } else { MAX_SLOPE_DEG }
}

/// Refuse settings whose slopes are steeper than MAX_SLOPE_DEG, and say exactly what would do:
/// a shallower depth, or the spacing this depth needs.
pub fn check_slope(p: &Params, ro: &Value) -> Result<(), String> {
    let slope = ro.get("steepest_slope_deg").and_then(Value::as_f64).unwrap_or(0.0);
    let limit = max_slope(p);
    if slope <= limit {
        return Ok(());
    }
    // slopes grow in step with depth ÷ spacing, so scale either back to the limit
    let ratio = slope.to_radians().tan() / limit.to_radians().tan();
    let depth_ok = (p.depth / ratio * 0.95 * 10.0).floor() / 10.0;
    let spacing = smart::spacing_value(p);
    // what else sets the slope, when the spacing doesn't: Voronoi grooves, wood knots, a fade
    let groove_bound = p.pattern == Kind::Cells && p.cell_style != patterns::CellStyle::Pebbles;
    let fade_bound = p.border_fade > 0.0 && 1.5 / p.border_fade >= smart::slope_factor(p) / feature(p);
    let knot_bound = !fade_bound && smart::fixed_steepness(p) >= smart::slope_factor(p) / feature(p);
    let (what, fix) = if fade_bound {
        let f = (p.border_fade * ratio / 0.95).ceil();
        (format!("a {:.0} mm fade at the edges", p.border_fade), format!("Fade at edges at least {f:.0} mm"))
    } else if knot_bound {
        let k = (p.knot_size * ratio / 0.95).ceil();
        (format!("{:.0} mm knots", p.knot_size), format!("Knot size at least {k:.0} mm"))
    } else if groove_bound {
        let g = (p.groove * ratio / 0.95 * 10.0).ceil() / 10.0;
        let kind = if p.cell_style == patterns::CellStyle::Ridges { "ridges" } else { "grooves" };
        (format!("{:.1} mm {kind}", p.groove), format!("Groove width at least {g:.1} mm"))
    } else {
        let s = (spacing * ratio / 0.95 * 2.0).ceil() / 2.0;
        (smart::features_at(p.pattern, spacing), format!("{} at least {s:.1} mm", smart::spacing_title(p.pattern)))
    };
    let steps = if p.pattern == Kind::Hills && p.terraces > 0 { ", or change Contour steps" } else { "" };
    let or = if steps.is_empty() { ", or " } else { ", " };
    Err(format!(
        "depth: Too steep: {:.1} mm deep is too much for {what}; the sides would be steeper than {:.0}°. Use at most {depth_ok:.1} mm deep{or}{fix}{steps}",
        p.depth, limit
    ))
}

/// Shape facts to check against whatever will make the part.
pub fn readout(s: &Surface) -> Value {
    // fine enough to catch the steepest spot of the pattern, however big the face
    let step = s.pat.feature() / 6.0;
    let gx = ((s.fp.w() / step).ceil() as usize).clamp(160, 600);
    let gy = ((s.fp.l() / step).ceil() as usize).clamp(160, 600);
    let (hx, hy) = (s.fp.w() / gx as f64, s.fp.l() / gy as f64);
    let mut zmin = f64::MAX;
    let mut zmax = f64::MIN;
    let mut slope: f64 = 0.0;
    let mut kmax: f64 = 0.0;
    for i in 1..gx {
        for j in 1..gy {
            let x = s.fp.x0 + hx * i as f64;
            let y = s.fp.y0 + hy * j as f64;
            if !s.covered(x, y) {
                continue;
            }
            let z = s.z(x, y);
            let (zxp, zxm) = (s.z(x + hx, y), s.z(x - hx, y));
            let (zyp, zym) = (s.z(x, y + hy), s.z(x, y - hy));
            zmin = zmin.min(z);
            zmax = zmax.max(z);
            let gx = (zxp - zxm) / (2.0 * hx);
            let gy = (zyp - zym) / (2.0 * hy);
            let gg = gx * gx + gy * gy;
            slope = slope.max(gg.sqrt().atan().to_degrees());
            let zxx = (zxp - 2.0 * z + zxm) / (hx * hx);
            let zyy = (zyp - 2.0 * z + zym) / (hy * hy);
            let zxy = (s.z(x + hx, y + hy) - s.z(x + hx, y - hy) - s.z(x - hx, y + hy) + s.z(x - hx, y - hy))
                / (4.0 * hx * hy);
            // largest upward curvature (a hollow): bigger eigenvalue of the Hessian
            let tr = 0.5 * (zxx + zyy);
            let disc = (0.25 * (zxx - zyy).powi(2) + zxy * zxy).sqrt();
            let lam = tr + disc;
            if lam > 0.0 {
                kmax = kmax.max(lam / (1.0 + gg).powf(1.5));
            }
        }
    }
    // material the texture removes (Cut) or adds (Raise), midpoint rule
    let gv = 400usize;
    let (vx, vy) = (s.fp.w() / gv as f64, s.fp.l() / gv as f64);
    let mut vol = 0.0;
    for i in 0..gv {
        for j in 0..gv {
            let (x, y) = (s.fp.x0 + vx * (i as f64 + 0.5), s.fp.y0 + vy * (j as f64 + 0.5));
            if !s.covered(x, y) {
                continue;
            }
            let z = s.z(x, y);
            vol += match s.mode {
                Mode::Cut => (s.top - z).max(0.0),
                Mode::Raise => (z - s.top).max(0.0),
            };
        }
    }
    vol *= vx * vy;
    let hollow = if kmax > 1e-9 { 1.0 / kmax } else { f64::INFINITY };
    json!({
        "smallest_hollow_radius_mm": if hollow.is_finite() { json!((hollow * 100.0).round() / 100.0) } else { Value::Null },
        "steepest_slope_deg": (slope * 10.0).round() / 10.0,
        "lowest_z_mm": (zmin * 1000.0).round() / 1000.0,
        "highest_z_mm": (zmax * 1000.0).round() / 1000.0,
        (match s.mode { Mode::Cut => "volume_removed_mm3", Mode::Raise => "volume_added_mm3" }): (vol * 100.0).round() / 100.0,
    })
}

fn r3(v: f64) -> f64 {
    (v * 1e6).round() / 1e6
}

/// A body's bounding box, or None if it can't be measured.
pub fn body_box(r: &mut impl Runner, body: &str) -> Option<([f64; 3], [f64; 3])> {
    bbox_of(r, body).ok()
}

fn bbox_of(r: &mut impl Runner, body: &str) -> Result<([f64; 3], [f64; 3]), String> {
    let m = r.run("inspect.measure", json!({"bodies": [body]}))?;
    let b = m
        .get("bodies")
        .and_then(|b| b.get(0))
        .and_then(|b| b.get("bbox"))
        .ok_or_else(|| format!("could not measure body {body}"))?;
    let rd = |k: &str| -> [f64; 3] {
        let a = b.get(k).and_then(Value::as_array).cloned().unwrap_or_default();
        [0, 1, 2].map(|i| a.get(i).and_then(Value::as_f64).unwrap_or(0.0))
    };
    Ok((rd("min"), rd("max")))
}

fn created(v: &Value) -> Vec<String> {
    v.get("created_bodies")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|s| s.as_str().map(String::from)).collect())
        .unwrap_or_default()
}

fn feature_id(v: &Value) -> Option<u64> {
    v.get("feature").and_then(Value::as_u64).or_else(|| v.get("sketch").and_then(Value::as_u64))
}

/// Highest and lowest value of a natural cubic spline through equally spaced values: how far
/// the loft can swing between two slices.
fn spline_range(v: &[f64]) -> (f64, f64) {
    let n = v.len();
    let (mut lo, mut hi) = (f64::MAX, f64::MIN);
    for &x in v {
        lo = lo.min(x);
        hi = hi.max(x);
    }
    if n < 3 {
        return (lo, hi);
    }
    // second derivatives, unit spacing (Thomas algorithm)
    let mut m = vec![0.0f64; n];
    let mut cp = vec![0.0f64; n];
    let mut dp = vec![0.0f64; n];
    for i in 1..n - 1 {
        let rhs = 6.0 * (v[i + 1] - 2.0 * v[i] + v[i - 1]);
        let den = 4.0 - cp[i - 1];
        cp[i] = 1.0 / den;
        dp[i] = (rhs - dp[i - 1]) / den;
    }
    for i in (1..n - 1).rev() {
        m[i] = dp[i] - cp[i] * m[i + 1];
    }
    for i in 0..n - 1 {
        for k in 1..8 {
            let t = k as f64 / 8.0;
            let a = 1.0 - t;
            let y = a * v[i] + t * v[i + 1] + ((a * a * a - a) * m[i] + (t * t * t - t) * m[i + 1]) / 6.0;
            lo = lo.min(y);
            hi = hi.max(y);
        }
    }
    (lo, hi)
}

/// Clamp the slices' control points so neither the slices nor the loft between them (checked
/// along every control column) cross the face: a Cut skin stays under it, a Raise skin over it.
/// A B-spline surface stays inside its control net, so this keeps the skin clear everywhere.
fn keep_skin_off_face(rows: &mut [Vec<f64>], mode: Mode, top: f64) {
    let ncol = rows.first().map_or(0, |r| r.len());
    let mut limit = match mode {
        Mode::Cut => top - EPS,
        Mode::Raise => top + EPS,
    };
    for _ in 0..8 {
        for row in rows.iter_mut() {
            for v in row.iter_mut() {
                *v = match mode {
                    Mode::Cut => v.min(limit),
                    Mode::Raise => v.max(limit),
                };
            }
        }
        let mut excess: f64 = 0.0;
        for j in 0..ncol {
            let col: Vec<f64> = rows.iter().map(|r| r[j]).collect();
            let (lo, hi) = spline_range(&col);
            excess = excess.max(match mode {
                Mode::Cut => hi - (top - EPS),
                Mode::Raise => (top + EPS) - lo,
            });
        }
        if excess <= 1e-4 {
            return;
        }
        limit += match mode {
            Mode::Cut => -1.2 * excess,
            Mode::Raise => 1.2 * excess,
        };
    }
}

/// Split `body` with the skin. SolidCraft's split occasionally refuses a near-tangent case;
/// then the skin is nudged a little further into the material (`dir` -1 down, +1 up) and the
/// split tried again. Returns the reply and how far the skin moved in total.
fn split_retry<R: Runner>(
    r: &mut R,
    body: &str,
    skin: &str,
    pick: [f64; 3],
    dir: f64,
    name: String,
    feats: &mut Vec<u64>,
) -> Result<(Value, f64), String> {
    let mut moved = 0.0;
    let mut last = String::new();
    for step in [0.0, 0.15, 0.2] {
        if step > 0.0 {
            let res = r.run("solid.move", json!({"bodies": [skin], "translate": [0, 0, dir * step]}))?;
            feats.extend(feature_id(&res));
            moved += dir * step;
        }
        let at = [pick[0], pick[1], r3(pick[2] + moved)];
        match r.run("solid.split_body", json!({"body": body, "tool": {"body": skin, "point": at}, "name": name.clone()})) {
            Ok(res) => {
                feats.extend(feature_id(&res));
                return Ok((res, moved));
            }
            Err(e) => last = e,
        }
    }
    Err(last)
}

/// Split `body` with the skin, keep the piece standing on the base, remove the rest.
/// Which of `bodies` reach down to height `z`: a query by position, nothing measured (measuring a
/// textured piece's volume can take a minute). Each body asked costs a bounds check, so callers
/// ask about as few as they can.
fn touching_level<R: Runner>(r: &mut R, bodies: &[String], z: f64) -> Result<Vec<String>, String> {
    let res = r.run(
        "inspect.measure",
        json!({"bodies": bodies, "within": {"min": [-1e6, -1e6, r3(z - 0.01)], "max": [1e6, 1e6, r3(z + 0.01)]}, "names_only": true}),
    )?;
    Ok(res
        .get("bodies")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|b| b.get("name").and_then(Value::as_str).map(String::from)).collect())
        .unwrap_or_default())
}

/// Of the pieces a split left (the first is the body split), the one reaching height `z`: asking
/// about the first alone settles a two-piece split.
fn piece_at<R: Runner>(r: &mut R, pieces: &[String], z: f64) -> Result<Option<String>, String> {
    if pieces.len() == 2 {
        let first = touching_level(r, &pieces[..1], z)?;
        return Ok(Some(if first.is_empty() { pieces[1].clone() } else { pieces[0].clone() }));
    }
    Ok(touching_level(r, pieces, z)?.first().cloned())
}

fn split_keep_base<R: Runner>(
    r: &mut R,
    body: &str,
    skin: &str,
    pick: [f64; 3],
    bottom: f64,
    tag: &str,
    dir: f64,
    shift: &mut f64,
    feats: &mut Vec<u64>,
) -> Result<String, String> {
    let (res, moved) = split_retry(r, body, skin, pick, dir, format!("CG{tag} shape"), feats)?;
    *shift += moved;
    let mut pieces = vec![body.to_string()];
    pieces.extend(created(&res));
    // the piece on the base is the one touching the bottom (asked by position: measuring a
    // textured piece's volume can take a minute)
    let keep = piece_at(r, &pieces, bottom)?;
    let drop: Vec<String> = pieces.iter().filter(|b| Some(*b) != keep.as_ref()).cloned().collect();
    if !drop.is_empty() {
        let res = r.run("solid.remove", json!({"bodies": drop, "name": format!("CG{tag} offcuts")}))?;
        feats.extend(feature_id(&res));
    }
    Ok(keep.unwrap_or_else(|| body.to_string()))
}

/// Build the texture; returns a summary of what was made.
pub fn build<R: Runner>(r: &mut R, p: &Params, preview: bool) -> Result<Value, String> {
    build_tagged(r, p, preview, None, false)
}

/// The run number a texture's features are named after: `CG<n> ...`.
pub fn free_tag<R: Runner>(r: &mut R) -> u32 {
    let names = timeline_names(r);
    let mut k = 1;
    while names.iter().any(|n| n.starts_with(&format!("CG{k} "))) {
        k += 1;
    }
    k
}

/// The timeline's features in order: (id, name).
pub fn timeline<R: Runner>(r: &mut R) -> Vec<(u64, String)> {
    r.run("document.inspect", json!({"measure": false, "sketches": false, "timeline": "summary", "bodies": false}))
        .ok()
        .and_then(|d| d.get("timeline").and_then(Value::as_array).cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(|f| Some((f.get("id")?.as_u64()?, f.get("name")?.as_str()?.to_string())))
        .collect()
}

fn timeline_names<R: Runner>(r: &mut R) -> Vec<String> {
    timeline(r).into_iter().map(|(_, n)| n).collect()
}

/// Build a texture named `CG<tag> ...`; `tag` None picks the first free number. `big` builds a
/// face too big for one loft in patches (lofts stitched into one skin): only a background job has
/// the host calls for that.
pub fn build_tagged<R: Runner>(r: &mut R, p: &Params, preview: bool, tag: Option<u32>, big: bool) -> Result<Value, String> {
    // SolidCraft's geometry fails now and then on one particular shape. Build with one slice
    // per sketch; if the geometry fails, take back everything this try made and build once more
    // with the slices in one 3D sketch, which SolidCraft shapes a little differently.
    let before: Vec<u64> = timeline(r).into_iter().map(|(id, _)| id).collect();
    match build_with(r, p, preview, tag, big, true) {
        Err(e) if geometry_failed(&e) => {
            let made: Vec<u64> = timeline(r).into_iter().map(|(id, _)| id).filter(|id| !before.contains(id)).collect();
            if !made.is_empty() && r.run("timeline.delete", json!({"features": made})).is_err() {
                return Err(e);
            }
            let mut out = build_with(r, p, preview, tag, big, false)?;
            if let Some(o) = out.as_object_mut() {
                o.insert("second_try".into(), json!(true));
            }
            Ok(out)
        }
        done => done,
    }
}

/// Whether an error is SolidCraft's geometry failing on the shape (worth a second try), not a
/// setting the user must change.
fn geometry_failed(e: &str) -> bool {
    ["solid.split_body", "surface.loft", "surface.trim", "surface.stitch", "solid.combine"]
        .iter()
        .any(|c| e.contains(&format!("command {c} failed")))
}

/// Gather a texture's slice sketches into one browser folder, "CG<k> slices", reusing the one an
/// edit emptied. Tidying only: if it can't be done, the texture is no worse.
fn slice_folder<R: Runner>(r: &mut R, k: u32, sketches: &[(u64, String)]) {
    if sketches.len() < 2 {
        return; // (one 3D sketch needs no folder)
    }
    let name = format!("CG{k} slices");
    // (a folder lists its sketches by key: the sketch's id as text)
    let keys: Vec<String> = sketches.iter().map(|(id, _)| id.to_string()).collect();
    let emptied = r
        .run("browser.find", json!({"text": name, "kinds": ["group"]}))
        .ok()
        .and_then(|f| f["found"].as_array()?.iter().find(|g| g["name"] == name.as_str())?["key"].as_str()?.parse::<u64>().ok());
    let _ = match emptied {
        Some(group) => r.run("browser.move", json!({"folder": "sketches", "items": keys, "group": group})),
        None => r.run("browser.group", json!({"folder": "sketches", "name": name, "items": keys})),
    };
}

fn build_with<R: Runner>(r: &mut R, p: &Params, preview: bool, tag: Option<u32>, big: bool, flat: bool) -> Result<Value, String> {
    validate(p).map_err(|(f, why)| format!("{f}: {why}"))?;
    let mut feats: Vec<u64> = Vec::new();
    let k = match tag {
        Some(k) => k,
        None => free_tag(r),
    };

    // 1. The face to texture: a picked top face, or a new panel.
    let (body, fp, top, bottom) = match &p.target {
        Some(t) => {
            let body = t
                .get("body")
                .and_then(Value::as_str)
                .ok_or("target: Pick a flat top face of a body")?
                .to_string();
            let (mn, mx) = bbox_of(r, &body)?;
            let pz = t.get("point").and_then(Value::as_array).and_then(|a| a.get(2)).and_then(Value::as_f64);
            if let Some(z) = pz {
                if (z - mx[2]).abs() > 0.05 {
                    return Err("target: Pick the flat face on top of the body (facing up)".into());
                }
            }
            (body, Footprint { x0: mn[0], x1: mx[0], y0: mn[1], y1: mx[1] }, mx[2], mn[2])
        }
        None => {
            let res = r.run(
                "solid.box",
                json!({"length": p.panel_width, "width": p.panel_length, "height": p.panel_thickness,
                       "center": [0, 0, p.panel_thickness / 2.0], "name": format!("CG{k} panel"), "body_name": "Textured panel"}),
            )?;
            feats.extend(feature_id(&res));
            let body = created(&res).first().cloned().unwrap_or_else(|| "Textured panel".into());
            let (mn, mx) = bbox_of(r, &body)?;
            (body, Footprint { x0: mn[0], x1: mx[0], y0: mn[1], y1: mx[1] }, mx[2], mn[2])
        }
    };
    if p.mode == Mode::Cut && top - p.depth - 0.2 <= bottom {
        return Err(format!("depth: {:.1} mm is deeper than the part, which is {:.1} mm thick", p.depth, top - bottom));
    }
    // Tiles: the block is copied Tiles across × Tiles along and joined into one bigger part; the
    // texture is built once on one tile (the face as modelled), seamless, and copied across.
    // A face over MAX_FACE (no Tiles) is done the same way in pieces that divide it.
    let (mut mtx, mut mty) = (p.tiles_x.max(1), p.tiles_y.max(1));
    // a preview with Tiles shows one tile (seamless, as it will repeat) unless asked for them all
    let one_tile = preview && mtx * mty > 1 && !p.preview_tiles;
    if one_tile {
        (mtx, mty) = (1, 1);
    }
    let mult = mtx * mty > 1;
    let (fp, tile_fp, tx, ty) = if mult {
        if fp.w() > MAX_FACE + 1e-6 || fp.l() > MAX_FACE + 1e-6 {
            return Err(format!(
                "tiles: Tiles repeat a block up to {MAX_FACE:.0} × {MAX_FACE:.0} mm; this one is {:.0} × {:.0} mm",
                fp.w(),
                fp.l()
            ));
        }
        if p.target.is_some() && !is_block(r, &body) {
            return Err("tiles: Tiles need a rectangular block".into());
        }
        let res = r.run(
            "solid.pattern.rectangular",
            json!({"bodies": [body], "dir1": [1, 0, 0], "count1": mtx, "spacing1": r3(fp.w()),
                   "dir2": [0, 1, 0], "count2": mty, "spacing2": r3(fp.l()), "join": true,
                   "name": format!("CG{k} tile copies")}),
        )?;
        feats.extend(feature_id(&res));
        let (mn, mx) = bbox_of(r, &body)?;
        let sheet = Footprint { x0: mn[0], x1: mx[0], y0: mn[1], y1: mx[1] };
        (sheet, fp.clone(), mtx, mty)
    } else if (fp.w() > MAX_FACE + 1e-6 || fp.l() > MAX_FACE + 1e-6) && p.region.is_none() {
        let (px, py) = repeats_for(p, fp.w(), fp.l());
        let tile = Footprint { x0: fp.x0, x1: fp.x0 + fp.w() / px as f64, y0: fp.y0, y1: fp.y0 + fp.l() / py as f64 };
        (fp.clone(), tile, px, py)
    } else {
        (fp.clone(), fp.clone(), 1, 1)
    };
    let tiled = p.seamless || one_tile || tx * ty > 1;
    let mut tp = p.clone();
    if tiled {
        tp.period = Some(patterns::Period { x0: tile_fp.x0, y0: tile_fp.y0, w: tile_fp.w(), l: tile_fp.l() });
    }
    let p = &tp;

    let face_pt = match p.target.as_ref().and_then(|t| t.get("point")).and_then(Value::as_array) {
        Some(a) if a.len() == 3 => [0, 1, 2].map(|i| r3(a[i].as_f64().unwrap_or(0.0))),
        _ => [r3(0.5 * (fp.x0 + fp.x1)), r3(0.5 * (fp.y0 + fp.y1)), r3(top)],
    };
    // The area (a sketch profile) and drop points, read from their sketches.
    let mut area: Option<(u64, u64, Region)> = None;
    if let Some(rsel) = &p.region {
        let sid = rsel.get("sketch").and_then(Value::as_u64).ok_or("region: Pick a closed shape in a sketch")?;
        let idx = rsel.get("index").and_then(Value::as_u64).unwrap_or(0);
        let sk = r.run("sketch.inspect", json!({"sketch": sid}))?;
        area = Some((sid, idx, region::from_inspect(&sk, idx)?));
    }
    let mut drop_points = Vec::new();
    for dp in &p.drop_points {
        let sid = dp.get("sketch").and_then(Value::as_u64).ok_or("drop_points: Pick points in a sketch")?;
        let id = dp.get("id").and_then(Value::as_str).ok_or("drop_points: Pick points in a sketch")?;
        let sk = r.run("sketch.inspect", json!({"sketch": sid}))?;
        drop_points.push(region::point_world(&sk, id).ok_or_else(|| format!("drop_points: Point {id} not found"))?);
    }
    // With an area the texture is laid out over the area, not the whole face; with tiles,
    // over one tile.
    let sheet = fp.clone();
    let fp = match &area {
        Some((_, _, rg)) => Footprint { x0: rg.x0, x1: rg.x1, y0: rg.y0, y1: rg.y1 },
        None if tiled => tile_fp,
        None => fp,
    };
    let area_ref = area.as_ref().map(|(s, i, _)| (*s, *i));
    let surf = make_surface(p, fp, top, area.map(|(_, _, rg)| rg), drop_points);
    if tiled {
        tile_check(p, surf.fp.w(), surf.fp.l(), if p.drops > 0 { surf.pat.drops.len() } else { 0 })?;
    }
    // Refuse straight away if the face is too big for this pattern size in one pass.
    {
        let m = (0.03 * surf.fp.w().max(surf.fp.l())).max(1.0);
        if !big {
            if let Err(need) = one_pass(p, surf.fp.w() + 2.0 * m, surf.fp.l() + 2.0 * m) {
                return Err(too_big(p, &surf.fp, need));
            }
        }
    }
    // Refuse before building anything if the slopes are too steep to make.
    let facts = readout(&surf);
    check_slope(p, &facts)?;
    let fp = &surf.fp;
    // 2. Slices over a skin a little larger than the face.
    // (seamless tiles: exactly one tile, whose copies then reach past the face)
    let m = if tiled { 0.0 } else { (0.03 * fp.w().max(fp.l())).max(1.0) };
    let (sx0, sx1, sy0, sy1) = (fp.x0 - m, fp.x1 + m, fp.y0 - m, fp.y1 + m);
    let (nc, ns, nx, ny, skin, worst, sketches) =
        make_skin(r, p, &surf, (sx0, sx1, sy0, sy1), top, k, preview, big, flat, &mut feats)?;
    let tag = format!("{k}");
    // Tiles: copy the tile's skin across the face and one tile beyond each edge, and stitch the
    // copies (their edges are the same curves) into one skin; then it's the whole-face build.
    let skin = if tiled {
        let (w, l) = (fp.w(), fp.l());
        let res = r.run("solid.move", json!({"bodies": [skin], "translate": [r3(-w), r3(-l), 0], "name": format!("CG{tag} tile start")}))?;
        feats.extend(feature_id(&res));
        let res = r.run(
            "solid.pattern.rectangular",
            json!({"bodies": [skin], "dir1": [1, 0, 0], "count1": tx + 2, "spacing1": r3(w),
                   "dir2": [0, 1, 0], "count2": ty + 2, "spacing2": r3(l),
                   "name": format!("CG{tag} tiles")}),
        )?;
        feats.extend(feature_id(&res));
        let mut all = vec![skin.clone()];
        all.extend(created(&res).into_iter().filter(|b| b != &skin));
        let res = r.run(
            "surface.stitch",
            json!({"bodies": all, "name": format!("CG{tag} skin join"), "body_name": "Curve Generator skin", "allow_open": true}),
        )?;
        feats.extend(feature_id(&res));
        created(&res).first().cloned().unwrap_or(skin)
    } else {
        skin
    };
    let (cx, cy) = (fp.cx(), fp.cy());
    let pick = [r3(cx), r3(cy), r3(surf.z(cx, cy))];

    // 4. Apply it.
    let mode_dir = if p.mode == Mode::Cut { -1.0 } else { 1.0 };
    let mut shift = 0.0f64;
    let result_body = match (p.mode, area_ref) {
        // Whole face: Raise first grows the face upward by its own outline, then both modes
        // split the part with the skin, keep the piece on the base and remove the offcut.
        (_, None) => {
            if p.mode == Mode::Raise {
                let res = r.run(
                    "solid.extrude",
                    json!({"face": face_pt, "face_body": body, "distance": r3(1.5 * p.depth + 1.0),
                           "operation": "join", "targets": [body], "name": format!("CG{tag} raise")}),
                )?;
                feats.extend(feature_id(&res));
            }
            split_keep_base(r, &body, &skin, pick, bottom, &tag, mode_dir, &mut shift, &mut feats)?
        }
        // Area, Raise: a block in the shape of the area (sunk 1 mm into the part so the join
        // overlaps rather than touches), shaped by the skin, then joined to the part.
        (Mode::Raise, Some((sid, idx))) => {
            let base = top - 1.0;
            let res = r.run(
                "solid.extrude",
                json!({"sketch": sid, "profiles": [idx], "from": [r3(cx), r3(cy), r3(base)],
                       "distance": r3(1.5 * p.depth + 2.0), "operation": "new",
                       "name": format!("CG{tag} raise"), "body_name": "Curve Generator raise"}),
            )?;
            feats.extend(feature_id(&res));
            let block = created(&res).first().cloned().ok_or("the area made no body")?;
            let piece = split_keep_base(r, &block, &skin, pick, base, &tag, 1.0, &mut shift, &mut feats)?;
            let res = r.run(
                "solid.combine",
                json!({"target": body, "tools": [piece], "operation": "join", "name": format!("CG{tag} join")}),
            )?;
            feats.extend(feature_id(&res));
            body.clone()
        }
        // Area, Cut: make a cutter (a slab above the skin, trimmed to the area) and cut with it,
        // so the face outside the area is never touched.
        (Mode::Cut, Some((sid, idx))) => {
            let (slab_lo, slab_hi) = (top - 1.5 * p.depth - 1.0, top + 1.0);
            let res = r.run(
                "solid.box",
                json!({"length": r3(fp.w() + m), "width": r3(fp.l() + m), "height": r3(slab_hi - slab_lo),
                       "center": [r3(cx), r3(cy), r3(0.5 * (slab_lo + slab_hi))],
                       "name": format!("CG{tag} cutter"), "body_name": "Curve Generator cutter"}),
            )?;
            feats.extend(feature_id(&res));
            let slab = created(&res).first().cloned().ok_or("the cutter made no body")?;
            let (res, moved) = split_retry(r, &slab, &skin, pick, -1.0, format!("CG{tag} cutter shape"), &mut feats)?;
            shift += moved;
            let mut pieces = vec![slab.clone()];
            pieces.extend(created(&res));
            // the cutter is the piece above the skin: the one not touching the slab's bottom
            let low = piece_at(r, &pieces, slab_lo)?;
            let cutter = pieces.iter().find(|b| Some(*b) != low.as_ref()).cloned();
            let drop: Vec<String> = pieces.iter().filter(|b| Some(*b) != cutter.as_ref()).cloned().collect();
            let cutter = cutter.ok_or("the cutter did not split")?;
            if !drop.is_empty() {
                let res = r.run("solid.remove", json!({"bodies": drop, "name": format!("CG{tag} spare")}))?;
                feats.extend(feature_id(&res));
            }
            let res = r.run(
                "solid.extrude",
                json!({"sketch": sid, "profiles": [idx], "direction": "symmetric",
                       "distance": r3(2.0 * (top - bottom + p.depth + 10.0)), "operation": "new",
                       "name": format!("CG{tag} area"), "body_name": "Curve Generator area"}),
            )?;
            feats.extend(feature_id(&res));
            let prism = created(&res).first().cloned().ok_or("the area made no body")?;
            let res = r.run(
                "solid.combine",
                json!({"target": cutter, "tools": [prism], "operation": "intersect", "name": format!("CG{tag} trim")}),
            )?;
            feats.extend(feature_id(&res));
            let res = r.run(
                "solid.combine",
                json!({"target": body, "tools": [cutter], "operation": "cut", "name": format!("CG{tag} cut")}),
            )?;
            feats.extend(feature_id(&res));
            body.clone()
        }
    };
    // 5. Tidy: hide the skin, fold everything into one timeline folder.
    let mut hide: Vec<Value> = vec![json!(skin)];
    // (hidden by name; folders take the sketch's id)
    hide.extend(sketches.iter().map(|(_, name)| json!(name)));
    r.run("browser.visibility", json!({"visible": false, "items": hide}))?;
    slice_folder(r, k, &sketches);
    if !preview && !feats.is_empty() {
        // every feature this run made is one unbroken run in the timeline
        let lo = *feats.iter().min().unwrap();
        let hi = *feats.iter().max().unwrap();
        let all: Vec<u64> = (lo..=hi).collect();
        r.run("timeline.group", json!({"features": all, "name": format!("{} {k}", pattern_label(p.pattern))}))?;
    }

    let mut out = facts;
    let o = out.as_object_mut().unwrap();
    o.insert("body".into(), json!(result_body));
    o.insert("texture".into(), json!(format!("CG{k}")));
    o.insert("face_mm".into(), json!([r3(sheet.w()), r3(sheet.l())]));
    // the face as modelled (with Tiles, one tile), which an edit rebuilds from
    let block = if mult { [r3(fp.w()), r3(fp.l())] } else { [r3(sheet.w()), r3(sheet.l())] };
    o.insert("block_mm".into(), json!(block));
    o.insert("thick_mm".into(), json!(r3(top - bottom)));
    if tiled {
        o.insert("tiles".into(), json!([tx, ty]));
        o.insert("tile_mm".into(), json!([r3(fp.w()), r3(fp.l())]));
    }
    o.insert("name".into(), json!(format!("{} {k}", pattern_label(p.pattern))));
    if shift != 0.0 {
        o.insert("skin_nudged_mm".into(), json!(r3(shift)));
    }
    o.insert("slices".into(), json!(ns));
    o.insert("control_points".into(), json!(nc));
    if nx * ny > 1 {
        o.insert("patches".into(), json!(nx * ny));
    }
    o.insert("slice_spacing_mm".into(), json!(r3((sy1 - sy0) / (ns - 1) as f64)));
    o.insert("fit_error_mm".into(), json!((worst * 1000.0).round() / 1000.0));
    let spacing = (sy1 - sy0) / (ns - 1) as f64;
    if spacing > feature(p) / 4.0 {
        o.insert(
            "note".into(),
            json!(format!(
                "slices are {:.1} mm apart for {:.1} mm detail, so it is softened across Y; use a larger {} or a smaller {}",
                spacing, feature(p), smart::spacing_label(p.pattern), if p.tiles_x * p.tiles_y > 1 { "block" } else if p.region.is_some() { "shape" } else { "face" }
            )),
        );
    }
    Ok(out)
}

#[cfg(target_arch = "wasm32")]
mod guest {
    wit_bindgen::generate!({ path: "wit", world: "panel-dialog-plugin" });

    use super::*;
    use craft::plugin::types::{Datum, FieldFailure, PluginError, Value as Cell};
    use craft::plugin::ui::{
        self, ButtonSpec, Column, Declarations, DockZone, Layout, Node, PanelSpec, SelectionMode, TableSpec, UiEvent,
        Widget,
    };
    use craft::plugin::{commands, forms, log, user_storage};

    pub const PANEL: &str = "textures";

    struct Host;
    impl Runner for Host {
        fn run(&mut self, command: &str, args: Value) -> Result<Value, String> {
            match commands::run(command, &args.to_string()) {
                Ok(s) => Ok(serde_json::from_str(&s).unwrap_or(Value::Null)),
                Err(e) => Err(format!("{command}: {}", describe_error(&e))),
            }
        }
    }

    fn describe_error(e: &PluginError) -> String {
        match e {
            PluginError::CommandFailed(f) => f.reason.clone(),
            PluginError::InvalidInput(f) | PluginError::InvalidManifest(f) => format!("{}: {}", f.field, f.reason),
            PluginError::PermissionDenied(s)
            | PluginError::LimitExceeded(s)
            | PluginError::Trap(s)
            | PluginError::Unsupported(s) => s.clone(),
            PluginError::Cancelled => "cancelled".into(),
        }
    }

    fn invalid(field: &str, reason: impl ToString) -> PluginError {
        PluginError::InvalidInput(FieldFailure { field: field.into(), reason: reason.to_string() })
    }

    /// Fill the Textures panel from the design's saved textures. `check` drops textures whose
    /// features were deleted by hand; the design.changed listener skips it to stay within its
    /// small budget (its recipes follow Undo and Redo on their own).
    fn show_textures(r: &mut Host, check: bool) -> Result<usize, PluginError> {
        let list = if check { edit::live_recipes(r) } else { edit::recipes(r) };
        let mut cells = Vec::new();
        for (row, rec) in list.iter().enumerate() {
            let cell = |key: &str, value: Cell| Datum { path: format!("/textures/{row}/{key}"), value };
            let kind = entry_pattern(&rec.entry).unwrap_or(Kind::Raindrops);
            let depth = rec.params.get("depth").and_then(Value::as_f64).unwrap_or(tuning(kind).3);
            let depth = format!("{}", (depth * 100.0).round() / 100.0);
            cells.push(cell("id", Cell::Text(rec.tag.clone())));
            cells.push(cell("name", Cell::Text(rec.name.clone())));
            cells.push(cell("detail", Cell::Text(format!("{} {depth} mm", rec.mode()))));
        }
        // (the design.changed listener may only set cells, not clear the panel; a row Undo took
        // away stays until the next refresh, and Edit on it says it's gone)
        if check {
            ui::clear_data(PANEL)?;
        }
        ui::set_data(PANEL, &cells)?;
        Ok(list.len())
    }

    /// A refusal about one setting ("depth: ...") goes next to that field in the dialog;
    /// anything else is a real failure.
    fn field_error(e: &str, v: &Value) -> PluginError {
        match e.split_once(": ") {
            Some((field, why)) if v.get(field).is_some() || ["depth", "size", "hammer_diameter", "ring_spread", "tiles_x", "tiles", "seamless", "region", "drop_points", "border_fade", "target", "panel_width", "panel_thickness"].contains(&field) => {
                invalid(field, why)
            }
            _ => PluginError::Trap(e.to_string()),
        }
    }

    fn selected_row(params: &Value) -> Result<String, PluginError> {
        params
            .get("row")
            .and_then(Value::as_str)
            .and_then(|s| s.split(',').next())
            .filter(|s| !s.is_empty())
            .map(String::from)
            .ok_or_else(|| invalid("row", "pick a texture in the list first"))
    }

    /// The dialog's own defaults for an entry (taken from plugin.json by build.rs).
    fn defaults_of(entry: &str) -> Value {
        let all: Value = serde_json::from_str(include_str!(concat!(env!("OUT_DIR"), "/defaults.json"))).unwrap_or(Value::Null);
        all.get(entry).cloned().unwrap_or(json!({}))
    }

    struct Plugin;
    impl exports::craft::plugin::entry::Guest for Plugin {
        fn execute(entry: String, params: String) -> Result<String, PluginError> {
            let v: Value = serde_json::from_str(&params).unwrap_or(json!({}));
            match entry.as_str() {
                // A double-click on a texture, or Edit: open its dialog filled with its recipe.
                "edit" => {
                    // Edit with nothing picked: fill the list and do nothing else. (A refusal from a
                    // panel button has no field to show it next to; SolidCraft reports it as a crash.)
                    let Ok(tag) = selected_row(&v) else {
                        let n = show_textures(&mut Host, true)?;
                        return Ok(json!({"opened": null, "textures": n}).to_string());
                    };
                    // (a texture deleted since the list was filled: drop it from the list, quietly)
                    let Some(rec) = edit::live_recipes(&mut Host).into_iter().find(|x| x.tag == tag) else {
                        let n = show_textures(&mut Host, true)?;
                        return Ok(json!({"opened": null, "gone": tag, "textures": n}).to_string());
                    };
                    forms::open(&rec.entry, &edit::form_values(&rec).to_string())?;
                    Ok(json!({"opened": rec.name}).to_string())
                }
                // Curve Generator ▸ Textures panel brings the panel back; the design.changed
                // listener (which carries `design`) calls it too, and may only update the rows.
                "show-textures" => {
                    let listener = v.get("design").is_some();
                    // (the panel first, so its rows land in a panel that exists)
                    if !listener {
                        ui::show_panel(PANEL, true)?;
                    }
                    let n = show_textures(&mut Host, !listener)?;
                    Ok(json!({"textures": n}).to_string())
                }
                _ => {
                    let kind = entry_pattern(&entry).ok_or_else(|| invalid("entry", format!("unknown entry {entry}")))?;
                    // (an edit's face and picks are put back from the texture's record first, so
                    // it's checked in the build; checked here, it would look like a new panel)
                    if edit::editing_tag(&v).is_none() {
                        let p = params_for_entry(kind, &v);
                        if let Err((field, reason)) = validate(&p) {
                            return Err(invalid(&field, reason));
                        }
                    }
                    let preview = Host
                        .run("plugin.preview", json!({}))
                        .ok()
                        .and_then(|v| v.get("preview").and_then(Value::as_bool))
                        .unwrap_or(false);
                    log::log(log::Level::Info, "Curve Generator: building texture");
                    // A refusal about one setting ("depth: ...") goes next to that field in the
                    // dialog; anything else is a real failure.
                    let out = edit::apply(&mut Host, &entry, &v, preview, false).map_err(|e| field_error(&e, &v))?;
                    if !preview {
                        // (the panel first, so its rows land in a panel that exists)
                        let _ = ui::show_panel(PANEL, true);
                        let _ = show_textures(&mut Host, true);
                    }
                    Ok(out.to_string())
                }
            }
        }
    }

    impl exports::craft::plugin::dialog_provider::Guest for Plugin {
        fn update_fields(entry: String, values: String) -> Result<String, PluginError> {
            let v: Value = serde_json::from_str(&values).unwrap_or(json!({}));
            let last = user_storage::get(&format!("last-{entry}"))
                .ok()
                .flatten()
                .and_then(|s| serde_json::from_str(&s).ok());
            let mut patch = edit::dialog_patch(&mut Host, &entry, &v, last, &defaults_of(&entry));
            // SolidCraft throws away a whole reply that names a field this dialog doesn't have
            let all: Value = serde_json::from_str(include_str!(concat!(env!("OUT_DIR"), "/fields.json"))).unwrap_or(Value::Null);
            if let (Some(o), Some(names)) = (patch.as_object_mut(), all.get(&entry).and_then(Value::as_array)) {
                o.retain(|k, _| names.iter().any(|n| n.as_str() == Some(k.as_str())));
            }
            Ok(patch.to_string())
        }
    }

    /// The Textures panel; the same as `runtime.ui` in plugin.json.
    pub fn declarations() -> Declarations {
        let column = |key: &str, label: &str, unit: Option<&str>| Column {
            key: key.into(),
            label: label.into(),
            unit: unit.map(Into::into),
        };
        let table = TableSpec {
            bind: "/textures".into(),
            row_id: "id".into(),
            columns: vec![column("name", "Texture", None), column("detail", "Depth", None)],
            select: SelectionMode::Single,
            on_select: None,
            on_edit: Some("edit".into()),
        };
        let nodes = vec![
            Node { widget: Widget::Group(vec![1, 2]) },
            Node {
                widget: Widget::Toolbar(vec![ButtonSpec { label: "Edit".into(), icon: None, entry: "edit".into() }]),
            },
            Node { widget: Widget::Table(table) },
        ];
        Declarations {
            ui_version: 1,
            panels: vec![PanelSpec {
                id: PANEL.into(),
                title: "Textures".into(),
                zones: vec![DockZone::Right, DockZone::Left, DockZone::Bottom],
                layout: Layout { root: 0, nodes },
            }],
            workspaces: vec![],
        }
    }

    impl exports::craft::plugin::ui_provider::Guest for Plugin {
        fn describe() -> Declarations {
            declarations()
        }
        fn on_event(_event: UiEvent) -> Result<(), PluginError> {
            Ok(())
        }
        fn on_enter(_workspace: String) -> Result<(), PluginError> {
            Ok(())
        }
        fn on_exit(_workspace: String) -> Result<(), PluginError> {
            Ok(())
        }
    }
    export!(Plugin);
}

#[cfg(test)]
mod entry_tests {
    use super::*;

    #[test]
    fn seamless_patterns_repeat_exactly() {
        let (w, l) = (97.0, 83.0);
        for (name, extra) in [
            ("raindrops", json!({})),
            ("raindrops", json!({"drops": 4, "ring_spread": 70})),
            ("waves", json!({"direction": 33})),
            ("sand", json!({"wind_direction": 120})),
            ("wood", json!({"grain_direction": 70, "knots": 3})),
            ("hammered", json!({"variation": 80})),
            ("hills", json!({"terraces": 5, "ridges": 50})),
            ("cells", json!({"cell_style": "pebbles", "variation": 90})),
        ] {
            let mut v = extra.clone();
            v["pattern"] = json!(name);
            let mut p = parse_params(&v);
            p.period = Some(patterns::Period { x0: -10.0, y0: 5.0, w, l });
            let fp = patterns::Footprint { x0: -10.0, x1: -10.0 + w, y0: 5.0, y1: 5.0 + l };
            let s = make_surface(&p, fp, 10.0, None, vec![]);
            let mut worst: f64 = 0.0;
            for i in 0..200 {
                let (x, y) = (-10.0 + 1.37 * i as f64 % w, 5.0 + 2.91 * i as f64 % l);
                let h = |x: f64, y: f64| s.pat.raw(x, y);
                let z = h(x, y);
                worst = worst.max((h(x + w, y) - z).abs()).max((h(x, y + l) - z).abs()).max((h(x - w, y - l) - z).abs());
            }
            assert!(worst < 1e-6, "{name} {extra}: off by {worst}");
        }
    }
    #[test]
    fn hammer_diameter_sets_the_dent_spacing() {
        let a = params_for_entry(Kind::Hammered, &json!({"hammer_diameter": 10}));
        let b = params_for_entry(Kind::Hammered, &json!({"hammer_diameter": 30}));
        assert!((b.size / a.size - 3.0).abs() < 1e-9, "{} {}", a.size, b.size);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params(pattern: &str) -> Params {
        parse_params(&json!({"pattern": pattern}))
    }

    #[test]
    fn surfaces_stay_in_range() {
        for pat in ["raindrops", "waves", "sand"] {
            for mode in ["cut", "raise"] {
                let mut p = params(pat);
                p.mode = if mode == "cut" { Mode::Cut } else { Mode::Raise };
                p.border_fade = 5.0;
                let s = make_surface(&p, Footprint { x0: -50.0, x1: 50.0, y0: -50.0, y1: 50.0 }, 10.0, None, vec![]);
                let ro = readout(&s);
                let lo = ro["lowest_z_mm"].as_f64().unwrap();
                let hi = ro["highest_z_mm"].as_f64().unwrap();
                match p.mode {
                    Mode::Cut => assert!(lo >= 10.0 - 1.5 - EPS - 1e-6 && hi <= 10.0 - EPS + 1e-6, "{pat} cut {lo} {hi}"),
                    Mode::Raise => assert!(lo >= 10.0 + EPS - 1e-6 && hi <= 10.0 + EPS + 1.5 + 1e-6, "{pat} raise {lo} {hi}"),
                }
            }
        }
    }

    #[test]
    fn same_seed_same_pattern_new_seed_new_pattern() {
        let fp = || Footprint { x0: -50.0, x1: 50.0, y0: -50.0, y1: 50.0 };
        let mut p = params("raindrops");
        p.variation = 80.0;
        let a = make_surface(&p, fp(), 10.0, None, vec![]).z(3.0, 7.0);
        let b = make_surface(&p, fp(), 10.0, None, vec![]).z(3.0, 7.0);
        p.seed = 2;
        let c = make_surface(&p, fp(), 10.0, None, vec![]).z(3.0, 7.0);
        assert_eq!(a, b);
        assert!((a - c).abs() > 1e-6);
    }
}
