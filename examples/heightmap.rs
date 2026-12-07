//! Writes a texture's height map as a PGM picture, for a quick look: cargo run --example heightmap -- '{"pattern":"wood"}' out.pgm
use curve_generator::*;
use curve_generator::patterns::Footprint;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let v: serde_json::Value = serde_json::from_str(&a[1]).unwrap();
    let mut p = parse_params(&v);
    // TILE=1: a 50 mm seamless tile, drawn 2 × 2 to show the seams meet
    let tile = std::env::var("TILE").is_ok();
    if tile {
        p.period = Some(curve_generator::patterns::Period { x0: -50.0, y0: -50.0, w: 50.0, l: 50.0 });
    }
    // W=200: a face W mm square (default 100)
    let h: f64 = std::env::var("W").ok().and_then(|w| w.parse().ok()).unwrap_or(100.0) / 2.0;
    let fp = if tile { Footprint { x0: -50.0, x1: 0.0, y0: -50.0, y1: 0.0 } } else { Footprint { x0: -h, x1: h, y0: -h, y1: h } };
    let s = make_surface(&p, fp, 10.0, None, vec![]);
    let n = 400;
    let mut out = format!("P2\n{n} {n}\n255\n");
    for j in 0..n {
        for i in 0..n {
            let (x0, span) = if tile { (-50.0, 100.0) } else { (-h, 2.0 * h) };
            let x = x0 + span * i as f64 / (n - 1) as f64;
            let y = -x0 - span * j as f64 / (n - 1) as f64;
            let t = if tile {
                let r = s.pat.raw(x, y);
                ((r - s.lo) / (s.hi - s.lo)).clamp(0.0, 1.0)
            } else {
                let z = s.z(x, y);
                ((z - (10.0 - p.depth - 0.05)) / p.depth).clamp(0.0, 1.0)
            };
            out.push_str(&format!("{} ", (t * 255.0) as u8));
        }
        out.push('\n');
    }
    std::fs::write(&a[2], out).unwrap();
}
