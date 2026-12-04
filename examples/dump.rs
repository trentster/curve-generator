//! Records the commands a build would send (fake host), for debugging with solidcraft-cli.
use curve_generator::*;
use serde_json::{json, Value};
struct Rec { cmds: Vec<Value>, w: f64, l: f64, t: f64 }
impl Runner for Rec {
    fn run(&mut self, c: &str, a: Value) -> Result<Value, String> {
        match c {
            "solid.split_body" => return Err("stop".into()),
            "inspect.measure" => return Ok(json!({"bodies":[{"bbox":{"min":[-self.w/2.0,-self.l/2.0,0.0],"max":[self.w/2.0,self.l/2.0,self.t]}}]})),
            "document.inspect" | "plugin.preview" => return Ok(json!({})),
            _ => {}
        }
        self.cmds.push(json!({"command": c, "params": a}));
        let body = match c { "solid.box" => "Textured panel", "surface.loft" => "Curve Generator skin", _ => "" };
        Ok(json!({"created_bodies": if body.is_empty() { vec![] } else { vec![body] }}))
    }
}
fn main() {
    let v: Value = serde_json::from_str(&std::env::args().nth(1).unwrap()).unwrap();
    let p = parse_params(&v);
    let mut r = Rec { cmds: vec![], w: p.panel_width, l: p.panel_length, t: p.panel_thickness };
    let _ = build(&mut r, &p, false);
    println!("{}", serde_json::to_string(&r.cmds).unwrap());
}
