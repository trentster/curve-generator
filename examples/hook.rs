//! Prints the dialog hook's reply for a few situations, with a stand-in for SolidCraft.
//! cargo run --release --example hook
use curve_generator::edit::dialog_patch;
use curve_generator::Runner;
use serde_json::{json, Value};

struct Fake {
    bbox: ([f64; 3], [f64; 3]),
    volume: f64,
}
impl Runner for Fake {
    fn run(&mut self, command: &str, _args: Value) -> Result<Value, String> {
        match command {
            "inspect.measure" => Ok(json!({"bodies": [{"bbox": {"min": self.bbox.0, "max": self.bbox.1}, "volume_mm3": self.volume}]})),
            "storage.get" => Ok(json!({"document": {}})),
            "document.inspect" => Ok(json!({"timeline": []})),
            _ => Ok(json!({})),
        }
    }
}

fn show(title: &str, entry: &str, fake: &mut Fake, values: Value) {
    let defaults: Value = json!({"depth": 1.5, "size": 12.0, "variation": 30, "seed": 1, "drops": 0, "ring_spread": 40,
        "border_fade": 0, "mode": "cut", "detail": "normal", "tiles": false, "tiles_x": 1, "tiles_y": 1, "seamless": false,
        "panel_width": 100, "panel_length": 100, "panel_thickness": 10, "remember": true});
    let patch = dialog_patch(fake, entry, &values, None, &defaults);
    println!("== {title}");
    for (k, v) in patch.as_object().unwrap() {
        let mut bits = vec![];
        if let Some(d) = v.get("default") { bits.push(format!("default={d}")); }
        if let Some(e) = v.get("enabled") { bits.push(format!("enabled={e}")); }
        if let Some(e) = v.get("visible") { bits.push(format!("visible={e}")); }
        if let Some(h) = v.get("hint") { bits.push(format!("line: {}", h.as_str().unwrap_or(""))); }
        println!("  {k:16} {}", bits.join(" | "));
    }
}

fn main() {
    let face = |body: &str| json!([{"type": "face", "body": body, "point": [0, 0, 20]}]);
    // BLOCK=L,W,H ENTRY=voronoi-cells: just that entry on that block, untouched
    if let (Ok(b), Ok(e)) = (std::env::var("BLOCK"), std::env::var("ENTRY")) {
        let v: Vec<f64> = b.split(',').map(|x| x.parse().unwrap()).collect();
        let mut blk = Fake { bbox: ([-v[0] / 2.0, -v[1] / 2.0, 0.0], [v[0] / 2.0, v[1] / 2.0, v[2]]), volume: v[0] * v[1] * v[2] };
        show(&b, &e, &mut blk, json!({"target": face("B")}));
        return;
    }
    let mut block = Fake { bbox: ([-100.0, -100.0, 0.0], [100.0, 100.0, 20.0]), volume: 200.0 * 200.0 * 20.0 };
    show("200x200x20 block, face picked, untouched", "raindrops", &mut block,
        json!({"target": face("B"), "depth": 1.5, "size": 12.0, "mode": "cut", "drops": 0, "ring_spread": 40}));
    show("same, Raise", "raindrops", &mut block,
        json!({"target": face("B"), "depth": 1.5, "size": 12.0, "mode": "raise", "drops": 0, "ring_spread": 40}));
    show("depth typed 14, spacing 43 (as text)", "raindrops", &mut block,
        json!({"target": face("B"), "depth": "14", "size": "43.0", "mode": "cut"}));
    show("depth typed 15, spacing typed 12", "raindrops", &mut block,
        json!({"target": face("B"), "depth": 15, "size": 12.5, "mode": "cut"}));
    show("tiles 3x3, 8 drops, reach 188", "raindrops", &mut block,
        json!({"target": face("B"), "tiles": true, "tiles_x": 3, "tiles_y": 3, "drops": 8, "ring_spread": 188}));
    show("6 droplet positions picked", "raindrops", &mut block,
        json!({"target": face("B"), "drop_points": [{"sketch": 2, "id": "p1"}, {"sketch": 2, "id": "p2"}, {"sketch": 2, "id": "p3"}, {"sketch": 2, "id": "p4"}, {"sketch": 2, "id": "p5"}, {"sketch": 2, "id": "p6"}]}));
    let mut disc = Fake { bbox: ([-100.0, -100.0, 0.0], [100.0, 100.0, 20.0]), volume: std::f64::consts::PI * 1e4 * 20.0 };
    show("disc", "raindrops", &mut disc, json!({"target": face("D")}));
    let mut sheet = Fake { bbox: ([-400.0, -300.0, 0.0], [400.0, 300.0, 18.0]), volume: 800.0 * 600.0 * 18.0 };
    show("800x600 sheet", "raindrops", &mut sheet, json!({"target": face("S")}));
    show("waves 2x2 tiles depth 7 spacing 15", "ocean-waves", &mut block,
        json!({"target": face("B"), "tiles": true, "tiles_x": 2, "tiles_y": 2, "depth": 7, "size": 15, "direction": 0, "choppiness": 30, "swell": 30, "variation": 30, "seed": 1, "mode": "cut", "detail": "normal"}));
    show("hammered, cross peen", "hammered", &mut block, json!({"target": face("B"), "hammer_style": "cross_peen"}));
    for e in ["ocean-waves", "wind-on-sand", "wood-grain", "hammered", "hills-and-valleys", "voronoi-cells"] {
        show(e, e, &mut block, json!({"target": face("B")}));
        show(&format!("{e} tiles"), e, &mut block, json!({"target": face("B"), "tiles": true, "tiles_x": 2, "tiles_y": 2}));
    }
    show("cells ridges depth 5 groove 4", "voronoi-cells", &mut block, json!({"target": face("B"), "cell_style": "ridges", "depth": 5, "groove": 4}));
    show("cells ridges depth 5 untouched groove", "voronoi-cells", &mut block, json!({"target": face("B"), "cell_style": "ridges", "depth": 5, "groove": 3}));
    show("hammered deep wall 45", "hammered", &mut block, json!({"target": face("B"), "hammer_style": "deep_wall", "blow_angle": 45}));
    show("new panel, depth 14 > thickness 10", "raindrops", &mut block, json!({"depth": 14, "panel_thickness": 10}));
}
