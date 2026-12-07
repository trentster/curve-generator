//! How deep and how far apart: the link between Texture depth and the pattern's spacing.
//!
//! A texture's slopes scale with depth ÷ feature size, so tan(steepest slope) ≈ c × depth ÷ feature,
//! with c a shape factor per pattern (measured with examples/slopes.rs, rounded up a little).
//! The dialog uses this to suggest values instantly; the build still measures the real slope.

use crate::patterns::Kind;
use crate::{feature, max_slope, tuning, Params};

/// The slope the suggested spacing aims for: well inside the limit, and good-looking.
pub const COMFORT_DEG: f64 = 45.0;

/// The field that sets a pattern's spacing.
pub fn spacing_field(k: Kind) -> &'static str {
    if k == Kind::Hammered { "hammer_diameter" } else { "size" }
}

/// That field's name as the dialog shows it, lower case for use inside sentences.
pub fn spacing_label(k: Kind) -> &'static str {
    match k {
        Kind::Raindrops => "ring spacing",
        Kind::Waves => "wave spacing",
        Kind::Sand => "dune spacing",
        Kind::Wood => "grain spacing",
        Kind::Hammered => "hammer diameter",
        Kind::Hills => "hill width",
        Kind::Cells => "cell size",
    }
}

/// That field's name exactly as the dialog shows it.
pub fn spacing_title(k: Kind) -> &'static str {
    match k {
        Kind::Raindrops => "Ring spacing",
        Kind::Waves => "Wave spacing",
        Kind::Sand => "Dune spacing",
        Kind::Wood => "Grain spacing",
        Kind::Hammered => "Hammer diameter",
        Kind::Hills => "Hill width",
        Kind::Cells => "Cell size",
    }
}

/// The texture's features at a spacing, in plain words ("68 mm wide hills").
pub fn features_at(k: Kind, spacing: f64) -> String {
    match k {
        Kind::Raindrops => format!("rings {spacing:.1} mm apart"),
        Kind::Waves => format!("waves {spacing:.1} mm apart"),
        Kind::Sand => format!("dunes {spacing:.1} mm apart"),
        Kind::Wood => format!("grain lines {spacing:.1} mm apart"),
        Kind::Hammered => format!("a {spacing:.1} mm hammer"),
        Kind::Hills => format!("{spacing:.1} mm wide hills"),
        Kind::Cells => format!("{spacing:.1} mm cells"),
    }
}

/// The spacing field's current value (Hammered: the hammer's diameter).
pub fn spacing_value(p: &Params) -> f64 {
    if p.pattern == Kind::Hammered { p.hammer_diameter } else { p.size }
}

/// The shape factor c for these settings.
pub fn slope_factor(p: &Params) -> f64 {
    let pc = |x: f64| (x / 100.0).clamp(0.0, 1.0);
    match p.pattern {
        // (drops placed by hand, or a fixed number scattered, may overlap and add up: up to twice
        // as steep where two rings meet)
        Kind::Raindrops => (2.9 + 0.5 * pc(p.variation)) * if p.drops > 0 || !p.drop_points.is_empty() { 2.0 } else { 1.0 },
        Kind::Waves => 3.7 + 1.6 * pc(p.choppiness),
        Kind::Sand => 5.6 + 2.0 * pc(p.steepness),
        Kind::Wood => 5.2,
        Kind::Hammered => {
            use crate::patterns::HammerStyle::*;
            let (base, per_deg) = match p.hammer_style {
                Rounded | Crisp => (3.0, 0.0065),
                DeepWall => (5.8, 0.009),
                Faceted => (1.8, 0.013),
                // (measured: HAMMER=1 cargo run --release --example slopes)
                CrossPeen => (7.2, 0.0075),
            };
            base * (1.0 + per_deg * p.blow_angle.clamp(0.0, 45.0))
                * (1.0 + 0.35 * (1.0 - pc(p.overlap) * 2.0).max(0.0))
                * (1.0 + 0.12 * pc(p.size_variation))
        }
        Kind::Hills => 3.25 / (1.0 + 0.35 * p.terraces as f64),
        // (Voronoi works per mm of depth, below: c only matters for slicing)
        Kind::Cells => 4.2,
    }
}

/// Hills steepness per mm of depth (measured): contour steps squeeze the height into steep
/// risers (worst at 2–4 steps), and sharp peaks steepen the crests.
fn hills_steepness(p: &Params) -> f64 {
    // [steps] × [sharp peaks 0, 44, 100 %], as tan(slope) × hill width ÷ depth
    const T: [(f64, [f64; 3]); 5] = [
        // (worst over Randomness 0-100, seeds and the earlier table: cargo run --release --example slopes, HILLS=1)
        (0.0, [4.1, 7.8, 10.1]),
        (2.0, [18.4, 22.6, 20.1]),
        (4.0, [10.5, 17.2, 17.2]),
        (8.0, [5.9, 9.5, 12.0]),
        (12.0, [4.8, 8.2, 12.2]),
    ];
    let t = (p.terraces as f64).clamp(0.0, 12.0);
    let r = (p.ridges / 100.0).clamp(0.0, 1.0);
    let along = |row: &[f64; 3]| if r <= 0.44 { row[0] + (row[1] - row[0]) * r / 0.44 } else { row[1] + (row[2] - row[1]) * (r - 0.44) / 0.56 };
    let i = T.iter().position(|(k, _)| *k >= t).unwrap_or(T.len() - 1).max(1);
    let ((t0, a), (t1, b)) = (T[i - 1], T[i]);
    // (steps change the shape in jumps: take the steeper neighbour rather than blending down)
    let c = if t <= 1.0 { along(&a) + (along(&b) - along(&a)) * t / (t1 - t0) } else { along(&a).max(along(&b)) };
    c * 1.05 / p.size.max(1.0)
}

/// Voronoi steepness per mm of depth: Paving and Ridges are set by their straight groove walls
/// (half the groove each side), Pebbles by the dome over each cell.
fn cells_steepness(p: &Params) -> f64 {
    use crate::patterns::CellStyle::*;
    match p.cell_style {
        Paving | Ridges => 2.2 / p.groove.max(0.1),
        // (Randomness mixes small cells in, whose domes are steeper)
        Pebbles => (4.8 + 8.4 * (p.variation / 100.0).clamp(0.0, 1.0)) / p.size.max(1.0),
    }
}

/// Steepness per mm of depth that no spacing changes: the bend of the grain round a knot is set
/// by the knot's size.
pub fn fixed_steepness(p: &Params) -> f64 {
    let knots = if p.pattern == Kind::Wood && (p.knots > 0 || !p.drop_points.is_empty()) {
        (6.4 + 0.1 * p.knots.min(8) as f64) / p.knot_size.max(1.0)
    } else {
        0.0
    };
    // a fade at the edges ramps the whole depth over its width (steepest mid-way: 1.5 × depth ÷ width)
    let fade = if p.border_fade > 0.0 { 1.5 / p.border_fade } else { 0.0 };
    knots.max(fade)
}

/// tan(steepest slope) per mm of depth at these settings.
fn steepness(p: &Params) -> f64 {
    if p.pattern == Kind::Cells {
        return cells_steepness(p).max(fixed_steepness(p));
    }
    if p.pattern == Kind::Hills {
        return hills_steepness(p).max(fixed_steepness(p));
    }
    (slope_factor(p) / feature(p)).max(fixed_steepness(p))
}

/// The deepest texture whose slopes stay within `deg` degrees, at these settings.
pub fn max_depth(p: &Params, deg: f64) -> f64 {
    deg.to_radians().tan() / steepness(p)
}

/// The spacing value (in the spacing field's own terms) that keeps `depth` within `deg` degrees,
/// rounded up to 0.5 mm and kept in the field's range. None when spacing alone can't get there
/// (Voronoi cells limited by their grooves, wood grain by its knots).
pub fn spacing_for(p: &Params, depth: f64, deg: f64) -> Option<f64> {
    let tan = deg.to_radians().tan();
    if p.pattern == Kind::Cells {
        use crate::patterns::CellStyle::*;
        return match p.cell_style {
            // The groove sets the slope, and the cells must stay well wider than the groove, or
            // the grooves eat the cells and leave a dot in each ("measles"): cells at least four
            // grooves wide, the groove this depth needs at this slope.
            Paving | Ridges => {
                let size = CELLS_PER_GROOVE * 2.2 * depth / tan;
                let (_, smin, smax, _, _, _) = tuning(Kind::Cells);
                Some(((size * 2.0).ceil() / 2.0).clamp(smin, smax))
            }
            Pebbles => {
                let size = (4.8 + 8.4 * (p.variation / 100.0).clamp(0.0, 1.0)) * depth / tan;
                let (_, smin, smax, _, _, _) = tuning(Kind::Cells);
                Some(((size * 2.0).ceil() / 2.0).clamp(smin, smax))
            }
        };
    }
    if p.pattern == Kind::Hills {
        let size = hills_steepness(p) * p.size * depth / tan;
        let (_, smin, smax, _, _, _) = tuning(Kind::Hills);
        return Some(((size * 2.0).ceil() / 2.0).clamp(smin, smax));
    }
    let need_feature = slope_factor(p) * depth / tan;
    // feature grows in step with size for every pattern except groove-limited cells
    let ratio = feature(p) / p.size.max(1e-6);
    let size = need_feature / ratio;
    let (_, smin, smax, _, _, _) = tuning(p.pattern);
    let value = if p.pattern == Kind::Hammered {
        size * (1.1 + 0.8 * (p.overlap / 100.0).clamp(0.0, 1.0))
    } else {
        size
    };
    let (lo, hi) = if p.pattern == Kind::Hammered { (3.0, 150.0) } else { (smin, smax) };
    Some(((value * 2.0).ceil() / 2.0).clamp(lo, hi))
}

/// The smallest spacing that keeps `depth` within the hard slope limit (for hints and errors).
pub fn min_spacing(p: &Params, depth: f64) -> Option<f64> {
    spacing_for(p, depth, max_slope(p) - 1.0)
}

/// A starting depth for a block `thickness` mm thick whose face's shorter side is `short` mm:
/// half the block, and shallow enough that at least four crests fit across the face at a
/// comfortable slope (so it looks like a texture, whatever the face).
pub fn start_depth(p: &Params, thickness: f64, short: f64) -> f64 {
    let mut d = thickness / 2.0;
    // the depth whose comfortable spacing is a quarter of the face
    let ratio = feature(p) / p.size.max(1e-6);
    // (a cross peen's long grooves read as a texture only with about six across)
    let across = if p.pattern == Kind::Hammered && p.hammer_style == crate::patterns::HammerStyle::CrossPeen { 6.0 } else { 4.0 };
    let f = short / across * ratio;
    let tan = COMFORT_DEG.to_radians().tan();
    let mut cap = (tan * f / slope_factor(p)).min(if fixed_steepness(p) > 0.0 { tan / fixed_steepness(p) } else { f64::MAX });
    if p.pattern == Kind::Hills {
        cap = tan / (hills_steepness(p) * p.size / (short / 4.0).max(1.0));
    }
    if p.pattern == Kind::Cells {
        // Voronoi: the grooves widen with depth (up to 20 mm); pebbles need cells a quarter of the face
        use crate::patterns::CellStyle::*;
        cap = match p.cell_style {
            // (about five cells across the face, each four grooves wide)
            Paving | Ridges => tan * (short / 5.0) / (CELLS_PER_GROOVE * 2.2),
            Pebbles => tan * (short / 4.0) / (4.8 + 8.4 * (p.variation / 100.0).clamp(0.0, 1.0)),
        };
    }
    d = d.min(cap).min(tuning(p.pattern).4);
    ((d * 2.0).floor() / 2.0).max(0.5)
}

/// How many groove widths a Voronoi cell is, at least, so the pattern reads as cells with
/// lines between them.
const CELLS_PER_GROOVE: f64 = 4.0;

/// The groove width Voronoi cells need for `depth` within `deg` degrees (grooves set the slope
/// of cells wider than three grooves).
pub fn groove_for(_p: &Params, depth: f64, deg: f64) -> f64 {
    ((2.2 * depth / deg.to_radians().tan()) * 2.0).ceil() / 2.0
}

/// The knot size wood grain needs for `depth` within `deg` degrees (knots bend the grain more
/// steeply the smaller they are).
pub fn knot_size_for(p: &Params, depth: f64, deg: f64) -> f64 {
    let per = (6.4 + 0.1 * p.knots.min(8) as f64) * depth / deg.to_radians().tan();
    (per.ceil()).clamp(2.0, 60.0)
}

/// About how steep the steepest sides are at these settings, in degrees (an estimate from the
/// measured shape factors; the build measures the real figure).
pub fn estimate_slope(p: &Params) -> f64 {
    (steepness(p) * p.depth).atan().to_degrees()
}
