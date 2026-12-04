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

use patterns::{fade, Footprint, Kind, Pattern, Settings};
use region::Region;
use serde_json::{json, Value};

/// What a build needs from the host: run one command with JSON args, get the JSON reply.
pub trait Runner {
    fn run(&mut self, command: &str, args: Value) -> Result<Value, String>;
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
    let num = |k: &str, d: f64| v.get(k).and_then(Value::as_f64).unwrap_or(d);
    let st = |k: &str, d: &str| v.get(k).and_then(Value::as_str).unwrap_or(d).to_string();
    let target = v
        .get("target")
        .and_then(Value::as_array)
        .and_then(|a| a.first().cloned());
    Params {
        pattern: match st("pattern", "raindrops").as_str() {
            "waves" => Kind::Waves,
            "sand" => Kind::Sand,
            _ => Kind::Raindrops,
        },
        size: num("size", 12.0),
        depth: num("depth", 1.5),
        variation: num("variation", 30.0),
        seed: num("seed", 1.0).max(0.0) as u64,
        drops: num("drops", 5.0).round().max(1.0) as u32,
        ring_spread: num("ring_spread", 40.0),
        direction: num("direction", 0.0),
        choppiness: num("choppiness", 30.0),
        swell: num("swell", 30.0),
        wind_direction: num("wind_direction", 0.0),
        steepness: num("steepness", 60.0),
        branching: num("branching", 30.0),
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
    }
}

/// A pattern's name as people see it.
pub fn pattern_label(k: Kind) -> &'static str {
    match k {
        Kind::Raindrops => "Raindrops",
        Kind::Waves => "Ocean waves",
        Kind::Sand => "Wind on sand",
    }
}

/// The three dialogs, one per pattern: entry name -> pattern.
pub fn entry_pattern(entry: &str) -> Option<Kind> {
    match entry {
        "raindrops" => Some(Kind::Raindrops),
        "ocean-waves" => Some(Kind::Waves),
        "wind-on-sand" => Some(Kind::Sand),
        _ => None,
    }
}

/// Defaults and limits each pattern is tuned for: (size default, size min, size max,
/// depth default, depth max, steepest depth-to-size ratio).
pub fn tuning(k: Kind) -> (f64, f64, f64, f64, f64, f64) {
    match k {
        Kind::Raindrops => (12.0, 3.0, 60.0, 1.5, 6.0, 0.4),
        Kind::Waves => (15.0, 4.0, 80.0, 1.2, 6.0, 0.35),
        Kind::Sand => (20.0, 5.0, 80.0, 1.5, 6.0, 0.35),
    }
}

/// Settings for one pattern's dialog: its own defaults fill anything not given.
pub fn params_for_entry(k: Kind, v: &Value) -> Params {
    let (size, _, _, depth, _, _) = tuning(k);
    let mut v = v.clone();
    if let Some(o) = v.as_object_mut() {
        o.entry("size").or_insert(json!(size));
        o.entry("depth").or_insert(json!(depth));
    }
    let mut p = parse_params(&v);
    p.pattern = k;
    p
}

pub fn validate(p: &Params) -> Result<(), (String, String)> {
    let (_, smin, smax, _, dmax, ratio) = tuning(p.pattern);
    if !(p.size.is_finite() && p.size >= smin && p.size <= smax) {
        return Err(("size".into(), format!("must be between {smin} and {smax} mm for this pattern")));
    }
    if !(p.depth.is_finite() && p.depth >= 0.05 && p.depth <= dmax) {
        return Err(("depth".into(), format!("must be between 0.05 and {dmax} mm for this pattern")));
    }
    if p.depth > ratio * p.size + 1e-9 {
        return Err((
            "depth".into(),
            format!(
                "{:.2} mm is too steep for a {:.1} mm size; use at most {:.2} mm, or a larger size",
                p.depth,
                p.size,
                ratio * p.size
            ),
        ));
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
    if !(1..=20).contains(&p.drops) {
        return bad("drops", "must be between 1 and 20");
    }
    if !ok(p.border_fade, 0.0, 500.0) {
        return bad("border_fade", "must be between 0 and 500 mm");
    }
    if p.target.is_none() {
        if !ok(p.panel_width, 5.0, 2000.0) || !ok(p.panel_length, 5.0, 2000.0) {
            return bad("panel_width", "panel sides must be between 5 and 2000 mm");
        }
        if !ok(p.panel_thickness, 0.5, 500.0) || p.panel_thickness <= p.depth + 0.5 {
            return bad("panel_thickness", "must be at least 0.5 mm more than the depth");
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
        kind: p.pattern,
        size: p.size,
        variation: p.variation / 100.0,
        seed: p.seed,
        drops: p.drops,
        spread: p.ring_spread,
        direction_deg: p.direction,
        chop: p.choppiness / 100.0,
        swell: p.swell / 100.0,
        wind_deg: p.wind_direction,
        steep: p.steepness / 100.0,
        branch: p.branching / 100.0,
        drop_points,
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
    // Spacing follows the pattern size, and is tighter where a border fade bends the surface.
    let mut dx = p.size / along_x;
    let mut dy = p.size / along_y;
    if p.border_fade > 0.0 {
        dx = dx.min(p.border_fade / 3.0);
        dy = dy.min(p.border_fade / 2.0);
    }
    let nc = ((w / dx).ceil() as usize + 3).clamp(8, 400);
    let ns = ((l / dy).ceil() as usize + 1).clamp(4, 50);
    (nc, ns)
}

/// Shape facts a maker checks against their own tool or printer.
pub fn readout(s: &Surface) -> Value {
    let g = 160usize;
    let (hx, hy) = (s.fp.w() / g as f64, s.fp.l() / g as f64);
    let mut zmin = f64::MAX;
    let mut zmax = f64::MIN;
    let mut slope: f64 = 0.0;
    let mut kmax: f64 = 0.0;
    for i in 1..g {
        for j in 1..g {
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
    let mut keep = None;
    let mut drop = Vec::new();
    for b in &pieces {
        let (mn, _) = bbox_of(r, b)?;
        if (mn[2] - bottom).abs() < 1e-3 && keep.is_none() {
            keep = Some(b.clone());
        } else {
            drop.push(b.clone());
        }
    }
    if !drop.is_empty() {
        let res = r.run("solid.remove", json!({"bodies": drop, "name": format!("CG{tag} offcuts")}))?;
        feats.extend(feature_id(&res));
    }
    Ok(keep.unwrap_or_else(|| body.to_string()))
}

/// Build the texture; returns a summary of what was made.
pub fn build<R: Runner>(r: &mut R, p: &Params, preview: bool) -> Result<Value, String> {
    build_tagged(r, p, preview, None)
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

/// Build a texture named `CG<tag> ...`; `tag` None picks the first free number.
pub fn build_tagged<R: Runner>(r: &mut R, p: &Params, preview: bool, tag: Option<u32>) -> Result<Value, String> {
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
                .ok_or("target: pick a flat top face of a body")?
                .to_string();
            let (mn, mx) = bbox_of(r, &body)?;
            let pz = t.get("point").and_then(Value::as_array).and_then(|a| a.get(2)).and_then(Value::as_f64);
            if let Some(z) = pz {
                if (z - mx[2]).abs() > 0.05 {
                    return Err("target: this version textures the flat face on top of a body (facing up); pick that face".into());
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
        return Err("depth: deeper than the part is thick".into());
    }

    let face_pt = match p.target.as_ref().and_then(|t| t.get("point")).and_then(Value::as_array) {
        Some(a) if a.len() == 3 => [0, 1, 2].map(|i| r3(a[i].as_f64().unwrap_or(0.0))),
        _ => [r3(0.5 * (fp.x0 + fp.x1)), r3(0.5 * (fp.y0 + fp.y1)), r3(top)],
    };
    // The area (a sketch profile) and drop points, read from their sketches.
    let mut area: Option<(u64, u64, Region)> = None;
    if let Some(rsel) = &p.region {
        let sid = rsel.get("sketch").and_then(Value::as_u64).ok_or("area: pick a closed shape in a sketch")?;
        let idx = rsel.get("index").and_then(Value::as_u64).unwrap_or(0);
        let sk = r.run("sketch.inspect", json!({"sketch": sid}))?;
        area = Some((sid, idx, region::from_inspect(&sk, idx)?));
    }
    let mut drop_points = Vec::new();
    for dp in &p.drop_points {
        let sid = dp.get("sketch").and_then(Value::as_u64).ok_or("drop points: pick points in a sketch")?;
        let id = dp.get("id").and_then(Value::as_str).ok_or("drop points: pick points in a sketch")?;
        let sk = r.run("sketch.inspect", json!({"sketch": sid}))?;
        drop_points.push(region::point_world(&sk, id).ok_or_else(|| format!("drop points: point {id} not found"))?);
    }
    // With an area the texture is laid out over the area, not the whole face.
    let fp = match &area {
        Some((_, _, rg)) => Footprint { x0: rg.x0, x1: rg.x1, y0: rg.y0, y1: rg.y1 },
        None => fp,
    };
    let area_ref = area.as_ref().map(|(s, i, _)| (*s, *i));
    let surf = make_surface(p, fp, top, area.map(|(_, _, rg)| rg), drop_points);
    let fp = &surf.fp;
    // 2. Slices over a skin a little larger than the face.
    let m = (0.03 * fp.w().max(fp.l())).max(1.0);
    let (sx0, sx1, sy0, sy1) = (fp.x0 - m, fp.x1 + m, fp.y0 - m, fp.y1 + m);
    let (nc, ns) = grid(p, sx1 - sx0, sy1 - sy0, preview);
    let fitter = fit::Fitter::new(sx0, sx1, nc);
    let knots: Vec<f64> = fitter.knots.iter().map(|&k| r3(k)).collect();
    let mut worst: f64 = 0.0;
    let mut slice_names = Vec::new();
    let tag = format!("{k}");
    // Fit every slice first, then make sure the loft between them can't bulge through the face.
    let ys: Vec<f64> = (0..ns).map(|i| sy0 + (sy1 - sy0) * i as f64 / (ns - 1) as f64).collect();
    let mut rows: Vec<Vec<f64>> = Vec::with_capacity(ns);
    for &y in &ys {
        let z: Vec<f64> = fitter.xs.iter().map(|&x| surf.z(x, y)).collect();
        let (c, e) = fitter.fit(&z);
        worst = worst.max(e);
        rows.push(c);
    }
    keep_skin_off_face(&mut rows, p.mode, top);
    for (i, &y) in ys.iter().enumerate() {
        let c = &rows[i];
        let pts: Vec<[f64; 2]> = fitter.greville.iter().zip(c).map(|(&x, &zz)| [r3(x), r3(-zz)]).collect();
        let name = format!("CG{tag} slice {:02}", i + 1);
        let res = r.run("sketch.create", json!({"plane": "XZ", "offset": r3(y), "name": name}))?;
        feats.extend(feature_id(&res));
        r.run("sketch.spline.control_knots", json!({"points": pts, "degree": 3, "knots": knots}))?;
        r.run("sketch.finish", json!({}))?;
        slice_names.push(name);
    }
    // 3. The skin.
    let sections: Vec<Value> = slice_names.iter().map(|n| json!({"sketch": n, "curves": ["s1"]})).collect();
    let res = r.run(
        "surface.loft",
        json!({"sections": sections, "name": format!("CG{tag} skin"), "body_name": "Curve Generator skin"}),
    )?;
    feats.extend(feature_id(&res));
    let skin = created(&res).first().cloned().ok_or("the skin loft made no body")?;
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
            let mut cutter = None;
            let mut drop = Vec::new();
            for b in &pieces {
                let (mn, _) = bbox_of(r, b)?;
                if mn[2] > slab_lo + 1e-3 && cutter.is_none() {
                    cutter = Some(b.clone());
                } else {
                    drop.push(b.clone());
                }
            }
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
    hide.extend(slice_names.iter().map(|n| json!(n)));
    r.run("browser.visibility", json!({"visible": false, "items": hide}))?;
    if !preview && !feats.is_empty() {
        // every feature this run made is one unbroken run in the timeline
        let lo = *feats.iter().min().unwrap();
        let hi = *feats.iter().max().unwrap();
        let all: Vec<u64> = (lo..=hi).collect();
        r.run("timeline.group", json!({"features": all, "name": format!("{} {k}", pattern_label(p.pattern))}))?;
    }

    let mut out = readout(&surf);
    let o = out.as_object_mut().unwrap();
    o.insert("body".into(), json!(result_body));
    o.insert("texture".into(), json!(format!("CG{k}")));
    o.insert("name".into(), json!(format!("{} {k}", pattern_label(p.pattern))));
    if shift != 0.0 {
        o.insert("skin_nudged_mm".into(), json!(r3(shift)));
    }
    o.insert("slices".into(), json!(ns));
    o.insert("control_points".into(), json!(nc));
    o.insert("slice_spacing_mm".into(), json!(r3((sy1 - sy0) / (ns - 1) as f64)));
    o.insert("fit_error_mm".into(), json!((worst * 1000.0).round() / 1000.0));
    let spacing = (sy1 - sy0) / (ns - 1) as f64;
    if spacing > p.size / 4.0 {
        o.insert(
            "note".into(),
            json!(format!(
                "slices are {:.1} mm apart for a {:.1} mm pattern, so it is softened across Y; use a larger size or a smaller face",
                spacing, p.size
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
        if check {
            ui::clear_data(PANEL)?;
        } else {
            // The design.changed listener may only set cells, not clear the panel: blank the rows
            // after the last texture instead, in case Undo took one away.
            for row in list.len()..list.len() + 16 {
                for key in ["id", "name", "detail"] {
                    cells.push(Datum { path: format!("/textures/{row}/{key}"), value: Cell::None });
                }
            }
        }
        ui::set_data(PANEL, &cells)?;
        Ok(list.len())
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

    struct Plugin;
    impl exports::craft::plugin::entry::Guest for Plugin {
        fn execute(entry: String, params: String) -> Result<String, PluginError> {
            let v: Value = serde_json::from_str(&params).unwrap_or(json!({}));
            match entry.as_str() {
                // A double-click on a texture, or Edit: open its dialog filled with its recipe.
                "edit" => {
                    let tag = selected_row(&v)?;
                    let rec = edit::live_recipes(&mut Host)
                        .into_iter()
                        .find(|x| x.tag == tag)
                        .ok_or_else(|| invalid("row", "that texture is no longer in the timeline; press Refresh"))?;
                    forms::open(&rec.entry, &edit::form_values(&rec).to_string())?;
                    Ok(json!({"opened": rec.name}).to_string())
                }
                // Curve Generator ▸ Textures panel brings the panel back; the design.changed
                // listener (which carries `design`) calls it too, and may only update the rows.
                "show-textures" => {
                    let listener = v.get("design").is_some();
                    let n = show_textures(&mut Host, !listener)?;
                    if !listener {
                        ui::show_panel(PANEL, true)?;
                    }
                    Ok(json!({"textures": n}).to_string())
                }
                _ => {
                    let kind = entry_pattern(&entry).ok_or_else(|| invalid("entry", format!("unknown entry {entry}")))?;
                    let p = params_for_entry(kind, &v);
                    if let Err((field, reason)) = validate(&p) {
                        return Err(invalid(&field, reason));
                    }
                    let preview = Host
                        .run("plugin.preview", json!({}))
                        .ok()
                        .and_then(|v| v.get("preview").and_then(Value::as_bool))
                        .unwrap_or(false);
                    log::log(log::Level::Info, "Curve Generator: building texture");
                    let out = edit::apply(&mut Host, &entry, &v, preview).map_err(PluginError::Trap)?;
                    if !preview {
                        // Remember these settings for the next new texture from this dialog.
                        let _ = user_storage::set(&format!("last-{entry}"), &edit::remembered(&v).to_string());
                        if show_textures(&mut Host, true).is_ok() {
                            let _ = ui::show_panel(PANEL, true);
                        }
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
            Ok(edit::dialog_patch(&mut Host, &v, last).to_string())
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
