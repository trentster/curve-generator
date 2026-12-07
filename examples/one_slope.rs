//! Steepest slope for one set of settings on a w × l face: cargo run --example one_slope -- '{json}' w l
use curve_generator::patterns::Footprint;
use curve_generator::*;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let v: serde_json::Value = serde_json::from_str(&a[1]).unwrap();
    let (w, l): (f64, f64) = (a[2].parse().unwrap(), a[3].parse().unwrap());
    let p = parse_params(&v);
    let s = make_surface(&p, Footprint { x0: -w / 2.0, x1: w / 2.0, y0: -l / 2.0, y1: l / 2.0 }, 20.0, None, vec![]);
    println!("{}", readout(&s));
}
