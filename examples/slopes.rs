//! Slope factor per pattern: c = tan(steepest slope) × feature / depth, over seeds and settings.
//! cargo run --release --example slopes
use curve_generator::patterns::Footprint;
use curve_generator::*;
use serde_json::json;

fn c_of(v: serde_json::Value) -> f64 {
    let p = parse_params(&v);
    let fp = Footprint { x0: 0.0, x1: 160.0, y0: 0.0, y1: 160.0 };
    let s = make_surface(&p, fp, 10.0, None, vec![]);
    let ro = readout(&s);
    let slope = ro["steepest_slope_deg"].as_f64().unwrap();
    slope.to_radians().tan() * feature(&p) / p.depth
}

fn main() {
    if std::env::var("HILLS").is_ok() {
        // tan(slope) x hill width / depth, worst over seeds, per steps and sharp peaks and randomness
        for t in [0, 2, 4, 8, 12] {
            for r in [0.0, 44.0, 100.0] {
                let row: Vec<String> = [0.0, 30.0, 60.0, 100.0]
                    .iter()
                    .map(|&var| {
                        let mut worst: f64 = 0.0;
                        for seed in 1..=4 {
                            let v = json!({"pattern": "hills", "depth": 1.0, "seed": seed, "variation": var, "size": 40, "terraces": t, "ridges": r});
                            let p = parse_params(&v);
                            let fp = Footprint { x0: 0.0, x1: 160.0, y0: 0.0, y1: 160.0 };
                            let s = make_surface(&p, fp, 10.0, None, vec![]);
                            let slope = readout(&s)["steepest_slope_deg"].as_f64().unwrap();
                            worst = worst.max(slope.to_radians().tan() * 40.0 / p.depth);
                        }
                        format!("{worst:5.1}")
                    })
                    .collect();
                println!("steps {t:2} peaks {r:3}: var 0/30/60/100 = {}", row.join(" "));
            }
        }
        return;
    }
    if std::env::var("CELLS").is_ok() {
        for style in ["paving", "pebbles", "ridges"] {
            for (size, groove) in [(20.0, 3.0), (30.0, 6.0), (30.0, 10.0), (50.0, 6.0), (50.0, 12.0), (80.0, 6.0)] {
                let mut worst: f64 = 0.0;
                for seed in 1..=4 {
                    for var in [0.0, 30.0, 60.0] {
                        let v = json!({"pattern": "cells", "depth": 1.0, "seed": seed, "variation": var, "size": size, "groove": groove, "cell_style": style});
                        worst = worst.max(c_of(v));
                    }
                }
                let f = (size as f64).min(3.0 * groove);
                println!("{style:8} size {size:4} groove {groove:3} feature {f:4}  c = {worst:.3}  tan/depth = {:.3}  g*tan/depth = {:.3}", worst / f, worst / f * groove);
            }
        }
        return;
    }
    if std::env::var("HAMMER").is_ok() {
        for style in ["rounded", "crisp", "deep_wall", "faceted", "cross_peen"] {
            for angle in [0.0, 20.0, 45.0] {
                for (ov, sv) in [(50.0, 30.0), (0.0, 30.0), (100.0, 100.0)] {
                    let mut worst: f64 = 0.0;
                    for seed in 1..=4 {
                        for var in [0.0, 30.0, 60.0] {
                            let v = json!({"pattern": "hammered", "depth": 1.0, "seed": seed, "variation": var, "hammer_diameter": 24,
                                           "hammer_style": style, "blow_angle": angle, "overlap": ov, "size_variation": sv});
                            worst = worst.max(c_of(v));
                        }
                    }
                    println!("{style:10} angle {angle:4} ov {ov:5} sv {sv:5} c = {worst:.3}");
                }
            }
        }
        return;
    }
    if std::env::var("SIZES").is_ok() {
        for pat in ["raindrops", "waves", "sand", "wood", "hammered", "hills", "cells"] {
            for size in [8.0, 16.0, 25.0, 40.0] {
                for knots in [0.0, 2.0, 6.0] {
                    if pat != "wood" && knots != 2.0 { continue; }
                    let mut worst: f64 = 0.0;
                    for seed in 1..=4 {
                        for var in [0.0, 30.0, 60.0] {
                            let v = json!({"pattern": pat, "depth": 1.0, "seed": seed, "variation": var, "size": size,
                                           "hammer_diameter": size * 1.5, "knots": knots});
                            worst = worst.max(c_of(v));
                        }
                    }
                    println!("{pat:10} size {size:5} knots {knots} c = {worst:.3}");
                }
            }
        }
        return;
    }
    let cases: Vec<(&str, &str, Vec<f64>)> = vec![
        ("raindrops", "variation", vec![0.0, 30.0, 60.0, 100.0]),
        ("waves", "choppiness", vec![0.0, 30.0, 60.0, 100.0]),
        ("sand", "steepness", vec![0.0, 30.0, 60.0, 100.0]),
        ("wood", "figure", vec![0.0, 40.0, 100.0]),
        ("wood", "knots", vec![0.0, 2.0, 6.0]),
        ("hammered", "overlap", vec![0.0, 50.0, 100.0]),
        ("hammered", "size_variation", vec![0.0, 30.0, 100.0]),
        ("hills", "ridges", vec![0.0, 50.0, 100.0]),
        ("hills", "terraces", vec![0.0, 5.0, 12.0]),
        ("cells", "groove", vec![1.0, 3.0, 6.0]),
    ];
    for (pat, key, vals) in cases {
        for val in vals {
            let mut worst: f64 = 0.0;
            for style in ["paving", "pebbles", "ridges"] {
                if pat != "cells" && style != "paving" {
                    continue;
                }
                for seed in 1..=4 {
                    for var in [0.0, 30.0, 60.0] {
                        let mut v = json!({"pattern": pat, "depth": 1.0, "seed": seed, "variation": var, "cell_style": style});
                        v[key] = json!(val);
                        worst = worst.max(c_of(v));
                    }
                }
            }
            println!("{pat:10} {key:15} {val:6} c = {worst:.3}");
        }
    }
}
