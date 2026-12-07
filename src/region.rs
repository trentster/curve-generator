//! A sketch profile used as the texture's area: its curves turned into world-space segments,
//! so the plugin can tell inside from outside and how far a point is from the edge.

use serde_json::Value;
use std::f64::consts::PI;

pub struct Region {
    pub segs: Vec<[f64; 4]>, // x0, y0, x1, y1 in world mm
    pub exact: bool,         // false when a curve was approximated from its fit points
    pub x0: f64,
    pub x1: f64,
    pub y0: f64,
    pub y1: f64,
}

impl Region {
    /// Even-odd rule over every segment (outer loop and holes alike), no chaining needed.
    pub fn inside(&self, x: f64, y: f64) -> bool {
        let mut c = false;
        for s in &self.segs {
            let (ax, ay, bx, by) = (s[0], s[1], s[2], s[3]);
            if (ay > y) != (by > y) {
                let xi = ax + (y - ay) * (bx - ax) / (by - ay);
                if x < xi {
                    c = !c;
                }
            }
        }
        c
    }
    pub fn edge_distance(&self, x: f64, y: f64) -> f64 {
        let mut d = f64::MAX;
        for s in &self.segs {
            let (ax, ay, bx, by) = (s[0], s[1], s[2], s[3]);
            let (dx, dy) = (bx - ax, by - ay);
            let l2 = dx * dx + dy * dy;
            let t = if l2 > 0.0 { (((x - ax) * dx + (y - ay) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
            let (px, py) = (ax + t * dx - x, ay + t * dy - y);
            d = d.min((px * px + py * py).sqrt());
        }
        d
    }
}

fn pt(v: &Value) -> Option<[f64; 2]> {
    let a = v.as_array()?;
    Some([a.first()?.as_f64()?, a.get(1)?.as_f64()?])
}

/// Build the region from a `sketch.inspect` reply and a profile index.
/// The sketch must lie flat (parallel to XY); its curves are mapped to world X and Y.
pub fn from_inspect(sk: &Value, index: u64) -> Result<Region, String> {
    let plane = sk.get("world_plane").or_else(|| sk.get("plane")).ok_or("region: The sketch has no plane")?;
    let v3 = |k: &str| -> Option<[f64; 3]> {
        let a = plane.get(k)?.as_array()?;
        Some([a.first()?.as_f64()?, a.get(1)?.as_f64()?, a.get(2)?.as_f64()?])
    };
    let (o, xd, yd) = (
        v3("origin").ok_or("region: The sketch's plane can't be read")?,
        v3("x_dir").ok_or("region: The sketch's plane can't be read")?,
        v3("y_dir").ok_or("region: The sketch's plane can't be read")?,
    );
    if xd[2].abs() > 1e-6 || yd[2].abs() > 1e-6 {
        return Err("region: Draw the shape's sketch on the top face or a flat XY plane".into());
    }
    let w = |p: [f64; 2]| -> [f64; 2] { [o[0] + p[0] * xd[0] + p[1] * yd[0], o[1] + p[0] * xd[1] + p[1] * yd[1]] };

    let prof = sk
        .get("profiles")
        .and_then(Value::as_array)
        .and_then(|a| a.iter().find(|p| p.get("index").and_then(Value::as_u64) == Some(index)))
        .ok_or("region: That shape is gone from its sketch; pick it again")?;
    let mut ids: Vec<String> = prof
        .get("curves")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|s| s.as_str().map(String::from)).collect())
        .unwrap_or_default();
    if let Some(holes) = prof.get("holes").and_then(Value::as_array) {
        for h in holes {
            if let Some(a) = h.as_array() {
                ids.extend(a.iter().filter_map(|s| s.as_str().map(String::from)));
            }
        }
    }
    let curves = sk.get("curves").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut segs = Vec::new();
    let mut exact = true;
    let poly = |pts: Vec<[f64; 2]>, segs: &mut Vec<[f64; 4]>| {
        for p in pts.windows(2) {
            let (a, b) = (w(p[0]), w(p[1]));
            segs.push([a[0], a[1], b[0], b[1]]);
        }
    };
    for id in &ids {
        let c = curves
            .iter()
            .find(|c| c.get("id").and_then(Value::as_str) == Some(id.as_str()))
            .ok_or_else(|| format!("region: Curve {id} not found"))?;
        match c.get("type").and_then(Value::as_str).unwrap_or("") {
            "line" => {
                let (a, b) = (pt(&c["start_at"]).ok_or("region: A line in the sketch can't be read")?, pt(&c["end_at"]).ok_or("region: A line in the sketch can't be read")?);
                poly(vec![a, b], &mut segs);
            }
            "circle" => {
                let cc = pt(&c["center_at"]).ok_or("region: A circle in the sketch can't be read")?;
                let r = c["radius"].as_f64().ok_or("region: A circle in the sketch can't be read")?;
                let n = 120;
                poly((0..=n).map(|k| {
                    let a = 2.0 * PI * k as f64 / n as f64;
                    [cc[0] + r * a.cos(), cc[1] + r * a.sin()]
                }).collect(), &mut segs);
            }
            "arc" => {
                let cc = pt(&c["center_at"]).ok_or("region: A arc in the sketch can't be read")?;
                let r = c["radius"].as_f64().ok_or("region: A arc in the sketch can't be read")?;
                let (s, e) = (pt(&c["start_at"]).ok_or("region: A arc in the sketch can't be read")?, pt(&c["end_at"]).ok_or("region: A arc in the sketch can't be read")?);
                let a0 = (s[1] - cc[1]).atan2(s[0] - cc[0]);
                let mut a1 = (e[1] - cc[1]).atan2(e[0] - cc[0]);
                while a1 <= a0 {
                    a1 += 2.0 * PI;
                }
                let n = ((a1 - a0) / (2.0 * PI) * 120.0).ceil().max(4.0) as usize;
                let mut pts: Vec<[f64; 2]> = (0..=n).map(|k| {
                    let a = a0 + (a1 - a0) * k as f64 / n as f64;
                    [cc[0] + r * a.cos(), cc[1] + r * a.sin()]
                }).collect();
                pts[0] = s;
                *pts.last_mut().unwrap() = e;
                poly(pts, &mut segs);
            }
            _ => {
                // splines and others: through their stored points, close enough to steer the
                // fade; the cut itself always follows the true curve
                exact = false;
                let pts: Vec<[f64; 2]> = c
                    .get("points_at")
                    .and_then(Value::as_array)
                    .map(|a| a.iter().filter_map(pt).collect())
                    .unwrap_or_default();
                if pts.len() < 2 {
                    return Err(format!("region: Curve {id} is a kind this version can't read"));
                }
                poly(pts, &mut segs);
            }
        }
    }
    if segs.len() < 2 {
        return Err("region: The picked shape has no outline".into());
    }
    let (mut x0, mut x1, mut y0, mut y1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    for s in &segs {
        x0 = x0.min(s[0]).min(s[2]);
        x1 = x1.max(s[0]).max(s[2]);
        y0 = y0.min(s[1]).min(s[3]);
        y1 = y1.max(s[1]).max(s[3]);
    }
    Ok(Region { segs, exact, x0, x1, y0, y1 })
}

/// World X, Y of a sketch point picked in the dialog.
pub fn point_world(sk: &Value, id: &str) -> Option<[f64; 2]> {
    let p = sk.get("points")?.as_array()?.iter().find(|p| p.get("id").and_then(Value::as_str) == Some(id))?;
    let wv = p.get("world")?.as_array()?;
    Some([wv.first()?.as_f64()?, wv.get(1)?.as_f64()?])
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn circle_with_offset_plane() {
        let sk = json!({"world_plane": {"origin": [100.0, 0.0, 12.0], "x_dir": [1.0, 0.0, 0.0], "y_dir": [0.0, 1.0, 0.0]},
            "curves": [{"id": "c1", "type": "circle", "center_at": [10.0, 5.0], "radius": 20.0}],
            "profiles": [{"index": 1, "curves": ["c1"], "holes": []}]});
        let r = from_inspect(&sk, 1).unwrap();
        assert!(r.inside(110.0, 5.0));
        assert!(!r.inside(131.0, 5.0));
        assert!((r.edge_distance(110.0, 5.0) - 20.0).abs() < 0.05);
        assert!((r.x0 - 90.0).abs() < 1e-6 && (r.x1 - 130.0).abs() < 1e-6);
    }
}
