//! Edit later: every texture keeps its recipe (the dialog's values) in the design, so it can be
//! opened again, changed and rebuilt where it was in the timeline.
//!
//! The recipes live in the plugin's own design data (`storage.*`):
//! `{"textures": {"CG1": {"entry": "raindrops", "name": "Raindrops 1", "params": {...}}}}`.
//! A texture's features are the timeline features named `CG<n> ...`.

use crate::patterns::Kind;
use crate::{build_tagged, entry_pattern, one_pass, params_for_entry, pattern_label, smart, timeline, too_big, Params, Runner};
use serde_json::{json, Map, Value};

/// Dialog fields that pick geometry. Editing keeps the texture's own picks.
pub const PICKS: [&str; 3] = ["target", "region", "drop_points"];

/// One saved texture.
#[derive(Clone, Debug)]
pub struct Recipe {
    pub tag: String,
    pub entry: String,
    pub name: String,
    pub params: Value,
    /// The face it was made on (width, length in mm), to know an edit's size before rebuilding.
    pub face: Option<[f64; 2]>,
    /// The block's thickness under that face (mm).
    pub thick: Option<f64>,
}

impl Recipe {
    pub fn number(&self) -> u32 {
        self.tag.trim_start_matches("CG").parse().unwrap_or(0)
    }
    /// "Cut" or "Raise".
    pub fn mode(&self) -> &'static str {
        if self.params.get("mode").and_then(Value::as_str) == Some("raise") {
            "Raise"
        } else {
            "Cut"
        }
    }
    /// Whether it made its own panel rather than texturing a picked face.
    pub fn new_panel(&self) -> bool {
        !has_pick(&self.params, "target")
    }
}

fn has_pick(v: &Value, key: &str) -> bool {
    v.get(key).and_then(Value::as_array).map(|a| !a.is_empty()).unwrap_or(false)
}

/// Every saved texture, oldest first.
pub fn recipes<R: Runner>(r: &mut R) -> Vec<Recipe> {
    let doc = r.run("storage.get", json!({})).unwrap_or(Value::Null);
    let mut out: Vec<Recipe> = doc
        .pointer("/document/textures")
        .and_then(Value::as_object)
        .map(|m| {
            m.iter()
                .filter_map(|(tag, rec)| {
                    Some(Recipe {
                        tag: tag.clone(),
                        entry: rec.get("entry")?.as_str()?.to_string(),
                        name: rec.get("name").and_then(Value::as_str).unwrap_or(tag).to_string(),
                        params: rec.get("params").cloned().unwrap_or(json!({})),
                        face: rec.get("face").and_then(Value::as_array).and_then(|a| {
                            Some([a.first()?.as_f64()?, a.get(1)?.as_f64()?])
                        }),
                        thick: rec.get("thick").and_then(Value::as_f64),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort_by_key(Recipe::number);
    out
}

pub fn recipe<R: Runner>(r: &mut R, tag: &str) -> Option<Recipe> {
    recipes(r).into_iter().find(|x| x.tag == tag)
}

/// The texture's features: (position in the timeline, id).
pub fn features_of(tl: &[(u64, String)], tag: &str) -> Vec<(usize, u64)> {
    let prefix = format!("{tag} ");
    tl.iter().enumerate().filter(|(_, (_, n))| n.starts_with(&prefix)).map(|(i, (id, _))| (i, *id)).collect()
}

/// Saved textures whose features are still in the timeline (deleting a texture's folder by hand
/// takes it off the list; Undo brings it back).
pub fn live_recipes<R: Runner>(r: &mut R) -> Vec<Recipe> {
    let tl = timeline(r);
    recipes(r).into_iter().filter(|x| !features_of(&tl, &x.tag).is_empty()).collect()
}

/// The names of the features that come after a texture in the timeline.
pub fn later_features(tl: &[(u64, String)], tag: &str) -> Vec<String> {
    let mine = features_of(tl, tag);
    let Some(&(last, _)) = mine.last() else { return vec![] };
    tl[last + 1..].iter().map(|(_, n)| n.clone()).collect()
}

/// A pattern dialog's values with the editing key taken out.
pub fn editing_tag(v: &Value) -> Option<String> {
    v.get("replace").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(String::from)
}

/// Run a pattern dialog: a new texture, or (with `replace`) rebuild a saved one in its place.
pub fn apply<R: Runner>(r: &mut R, entry: &str, raw: &Value, preview: bool, big: bool) -> Result<Value, String> {
    let kind = entry_pattern(entry).ok_or_else(|| format!("unknown entry {entry}"))?;
    let mut values = raw.as_object().cloned().unwrap_or_default();
    values.remove("replace");
    let editing = editing_tag(raw);

    let (tag_no, position) = match &editing {
        None => (None, None),
        Some(tag) => {
            let rec = recipe(r, tag).ok_or_else(|| {
                format!("replace: no saved texture {tag} in this design (it may have been made by an older version)")
            })?;
            // Keep the texture's own face, area and drop points.
            for k in PICKS {
                let given = values.get(k).and_then(Value::as_array).map(|a| !a.is_empty()).unwrap_or(false);
                if !given {
                    match rec.params.get(k) {
                        Some(v) => values.insert(k.to_string(), v.clone()),
                        None => values.remove(k),
                    };
                }
            }
            // A face too big for one pass goes to the background build: say so before touching the
            // old texture (this run must change nothing then).
            if !big {
                if let Some([w, l]) = rec.face {
                    let p = params_for_entry(kind, &Value::Object(values.clone()));
                    let m = (0.03 * w.max(l)).max(1.0);
                    let over = w > crate::MAX_FACE + 1e-6 || l > crate::MAX_FACE + 1e-6;
                    if let (false, Err(need)) = (over, one_pass(&p, w + 2.0 * m, l + 2.0 * m)) {
                        let fp = crate::patterns::Footprint { x0: 0.0, x1: w, y0: 0.0, y1: l };
                        return Err(too_big(&p, &fp, need));
                    }
                }
            }
            // Take the old texture out, and build the new one where it was.
            let tl = timeline(r);
            let mine = features_of(&tl, tag);
            let position = mine.first().map(|&(i, _)| i);
            if !mine.is_empty() {
                let ids: Vec<u64> = mine.iter().map(|&(_, id)| id).collect();
                // ...with the timeline folder that holds them, so no empty folder is left behind
                let folders: Vec<u64> = r
                    .run("document.inspect", json!({"measure": false, "sketches": false, "timeline": "summary", "bodies": false}))
                    .ok()
                    .and_then(|d| d.get("timeline_folders").and_then(Value::as_array).cloned())
                    .unwrap_or_default()
                    .iter()
                    .filter(|f| {
                        f.get("features")
                            .and_then(Value::as_array)
                            .map(|a| !a.is_empty() && a.iter().all(|x| x.as_u64().map(|x| ids.contains(&x)).unwrap_or(false)))
                            .unwrap_or(false)
                    })
                    .filter_map(|f| f.get("id").and_then(Value::as_u64))
                    .collect();
                r.run("timeline.delete", json!({"features": ids, "groups": folders}))?;
            }
            (Some(rec.number()), position)
        }
    };

    let params = Value::Object(values.clone());
    let p = params_for_entry(kind, &params);
    let rolled = match position {
        Some(pos) if pos < timeline(r).len() => {
            r.run("timeline.roll_to", json!({"position": pos}))?;
            true
        }
        _ => false,
    };
    let built = build_tagged(r, &p, preview, tag_no, big);
    if rolled {
        r.run("timeline.roll_to", json!({"position": "end"}))?;
    }
    let mut out = built?;
    let tag = out.get("texture").and_then(Value::as_str).unwrap_or_default().to_string();
    let n: u32 = tag.trim_start_matches("CG").parse().unwrap_or(0);
    let name = format!("{} {n}", pattern_label(kind));

    if !preview {
        let rec = json!({"entry": entry, "name": name, "params": Value::Object(values), "face": out.get("block_mm"), "thick": out.get("thick_mm")});
        r.run("storage.patch", json!({"patch": {"textures": {tag.clone(): rec}}}))?;
    }
    if let Some(o) = out.as_object_mut() {
        if editing.is_some() {
            o.insert("replaced".into(), json!(true));
            let tl = timeline(r);
            let later = later_features(&tl, &tag);
            if !later.is_empty() {
                o.insert("later_features".into(), json!(later));
            }
        }
    }
    Ok(out)
}

/// The values to open a saved texture's dialog with: its recipe, without its picks (the form
/// would check them against the textured model, where the original face is gone), and with
/// `replace` naming it.
pub fn form_values(rec: &Recipe) -> Value {
    let mut v: Map<String, Value> = rec.params.as_object().cloned().unwrap_or_default();
    for k in PICKS {
        v.remove(k);
    }
    // Hammered from 0.5 was set by dent spacing ("size"); it's now set by the hammer's diameter.
    if rec.entry == "hammered" && !v.contains_key("hammer_diameter") {
        if let Some(size) = v.remove("size").and_then(|x| x.as_f64()) {
            let ov = v.get("overlap").and_then(Value::as_f64).unwrap_or(50.0) / 100.0;
            v.insert("hammer_diameter".into(), json!((size * (1.1 + 0.8 * ov) * 10.0).round() / 10.0));
        }
    } else if rec.entry == "hammered" {
        v.remove("size");
    }
    v.insert("replace".into(), json!(rec.tag));
    Value::Object(v)
}

/// The scalar settings worth remembering for the next new texture.
pub fn remembered(values: &Value) -> Value {
    let mut v: Map<String, Value> = values.as_object().cloned().unwrap_or_default();
    for k in PICKS {
        v.remove(k);
    }
    v.remove("replace");
    v.retain(|_, x| x.is_number() || x.is_string() || x.is_boolean());
    Value::Object(v)
}

/// The dialog hook's reply: remembered defaults for a new texture; for an edit, hide the picks
/// and say what will happen.
pub fn dialog_patch<R: Runner>(r: &mut R, entry: &str, values: &Value, last: Option<Value>, defaults: &Value) -> Value {
    let mut patch = Map::new();
    let kind = entry_pattern(entry);
    let spacing = kind.map(smart::spacing_field).unwrap_or("size");
    let (start, from) = match editing_tag(values) {
        None => {
            patch.insert("replace".into(), json!({"visible": false}));
            // Every dialog opens fresh: the plugin's own defaults (closing and reopening resets).
            let _ = last;
            let start = defaults.as_object().cloned().unwrap_or_default();
            for (k, v) in &start {
                // ("size" was Hammered's setting before it took the hammer's diameter)
                let stale = entry == "hammered" && k == "size";
                let known = defaults.get(k).is_some();
                // depth, spacing and Tiles follow the block, not the last texture
                let follows_block = k == "depth" || k == spacing || k == "tiles";
                if known && k != "replace" && !stale && !follows_block && !PICKS.contains(&k.as_str()) {
                    patch.insert(k.clone(), json!({"default": v}));
                }
            }
            if has_pick(values, "target") {
                for k in ["panel_width", "panel_length", "panel_thickness"] {
                    patch.insert(k.into(), json!({"visible": false}));
                }
            }
            (Some(start), values.clone())
        }
        Some(tag) => {
            for k in PICKS {
                patch.insert(k.into(), json!({"visible": false}));
            }
            let rec = recipe(r, &tag);
            let name = rec.as_ref().map(|x| x.name.clone()).unwrap_or(tag.clone());
            let tl = timeline(r);
            let later = later_features(&tl, &tag);
            let mut hint = format!("Rebuilds {name} where it is, on the same face and area.");
            if !later.is_empty() {
                let shown: Vec<&str> = later.iter().take(3).map(String::as_str).collect();
                let more = if later.len() > 3 { format!(" and {} more", later.len() - 3) } else { String::new() };
                hint.push_str(&format!(
                    " Warning: {} later feature{} ({}{more}) will be rebuilt on the new texture and may fail.",
                    later.len(),
                    if later.len() == 1 { "" } else { "s" },
                    shown.join(", ")
                ));
            }
            patch.insert("replace".into(), json!({"enabled": false, "hint": hint}));
            if rec.as_ref().map(|x| !x.new_panel()).unwrap_or(false) {
                for k in ["panel_width", "panel_length", "panel_thickness"] {
                    patch.insert(k.into(), json!({"visible": false}));
                }
            }
            // (the texture's own picks, which the dialog no longer shows)
            let mut from = values.clone();
            if let (Some(o), Some(rp)) = (from.as_object_mut(), rec.as_ref().map(|x| x.params.clone())) {
                for k in PICKS {
                    if let Some(v) = rp.get(k) {
                        o.insert(k.into(), v.clone());
                    }
                }
            }
            (None, from)
        }
    };
    if let Some(kind) = kind {
        let p = current(kind, &from, start.as_ref());
        // (editing: the texture's own record gives the block, since measuring a textured part is
        // slow and it's no longer a plain box)
        let edit_block = editing_tag(values).and_then(|t| recipe(r, &t)).and_then(|rec| {
            let [w, l] = rec.face?;
            let picked = !rec.new_panel();
            Some(Block { w, l, thick: rec.thick.unwrap_or(if picked { f64::INFINITY } else { p.panel_thickness }), picked, body: None })
        });
        if let Some(b) = edit_block.or_else(|| block(r, &from, &p)) {
            let mut lines = Lines(Map::new());
            let (depth, spacing, groove, knot_size) = depth_and_spacing(kind, values, &p, &b, start.is_some(), &mut patch, &mut lines);
            // the rest is judged with the depth, spacing, grooves and knots in effect
            let mut p = p;
            p.depth = depth;
            p.groove = groove;
            p.knot_size = knot_size;
            if kind == Kind::Hammered {
                p.hammer_diameter = spacing;
                p.size = spacing / (1.1 + 0.8 * (p.overlap / 100.0).clamp(0.0, 1.0));
            } else {
                p.size = spacing;
            }
            tiles_and_face(r, kind, &from, &p, &b, &mut patch, &mut lines);
            fixed_lines(kind, &p, &mut patch, &mut lines);
            for (k, hint) in lines.0 {
                let h = merge(patch.get(&k), json!({"hint": hint}));
                patch.insert(k, h);
            }
        }
    }
    Value::Object(patch)
}

/// The lines under fields, one per field (the first one set wins: problems are set first).
struct Lines(Map<String, Value>);
impl Lines {
    /// A warning (⚠) replaces an ordinary line; otherwise the first line set stays.
    fn set(&mut self, field: &str, text: impl Into<String>) {
        let text = text.into();
        let warn = |t: &str| t.starts_with('⚠');
        match self.0.get(field).and_then(Value::as_str) {
            None => {
                self.0.insert(field.into(), json!(text));
            }
            Some(old) if !warn(old) && warn(&text) => {
                self.0.insert(field.into(), json!(text));
            }
            _ => {}
        }
    }
}

/// The dialog's values over the settings it starts from, as Params.
fn current(kind: Kind, values: &Value, start: Option<&Map<String, Value>>) -> Params {
    let mut merged = start.cloned().unwrap_or_default();
    if let Some(o) = values.as_object() {
        for (k, v) in o {
            merged.insert(k.clone(), v.clone());
        }
    }
    params_for_entry(kind, &Value::Object(merged))
}

/// The block being textured.
struct Block {
    /// the face as modelled (one tile, with Tiles)
    w: f64,
    l: f64,
    thick: f64,
    picked: bool,
    body: Option<String>,
}

fn block<R: Runner>(r: &mut R, values: &Value, p: &Params) -> Option<Block> {
    match values.get("target").and_then(Value::as_array).and_then(|a| a.first()) {
        Some(t) => {
            let body = t.get("body").and_then(Value::as_str)?;
            let (mn, mx) = crate::body_box(r, body)?;
            Some(Block { w: mx[0] - mn[0], l: mx[1] - mn[1], thick: mx[2] - mn[2], picked: true, body: Some(body.to_string()) })
        }
        None => Some(Block { w: p.panel_width, l: p.panel_length, thick: p.panel_thickness, picked: false, body: None }),
    }
}

/// A number in the dialog's values (typed numbers may come as text).
fn num(values: &Value, key: &str) -> Option<f64> {
    match values.get(key)? {
        Value::Number(n) => n.as_f64(),
        Value::String(t) => {
            let t = t.trim();
            let end = t.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-' || c == '+')).unwrap_or(t.len());
            t[..end].parse().ok()
        }
        _ => None,
    }
}

fn spacing_range(kind: Kind) -> (f64, f64) {
    let (_, smin, smax, _, _, _) = crate::tuning(kind);
    if kind == Kind::Hammered { (3.0, 150.0) } else { (smin, smax) }
}

/// Texture depth starts at half the block, Carve or Raise alike; the spacing follows the depth at
/// a comfortable slope. A value the user typed is never replaced (the host keeps edited fields),
/// so these only fill untouched fields. The spacing line appears only when there's a problem.
fn depth_and_spacing(kind: Kind, values: &Value, p: &Params, b: &Block, new: bool, patch: &mut Map<String, Value>, lines: &mut Lines) -> (f64, f64, f64, f64) {
    let field = smart::spacing_field(kind);
    let label = smart::spacing_label(kind);
    // a face over the one-go limit is done in pieces: the texture is chosen for one piece
    // (pieces can't follow a sketch shape: a shape is built in one go whatever the face's size)
    let shape = has_pick(values, "region");
    let over = |v: f64| !shape && v > crate::MAX_FACE + 1e-6;
    let (pw, pl) = (
        if over(b.w) { b.w / (b.w / crate::MAX_FACE).ceil() } else { b.w },
        if over(b.l) { b.l / (b.l / crate::MAX_FACE).ceil() } else { b.l },
    );
    let mut suggested = smart::start_depth(p, b.thick, pw.min(pl));
    // a spacing the user typed caps the suggested depth, so the two never clash
    {
        let field = smart::spacing_field(kind);
        let schema_spacing = if kind == Kind::Hammered { 16.0 } else { crate::tuning(kind).0 };
        if let Some(v) = num(values, field).filter(|v| new && (v - schema_spacing).abs() > 1e-9) {
            let mut q = p.clone();
            if kind == Kind::Hammered {
                q.hammer_diameter = v;
                q.size = v / (1.1 + 0.8 * (q.overlap / 100.0).clamp(0.0, 1.0));
            } else {
                q.size = v;
            }
            // (only when the typed spacing is closer than what the suggested depth would want)
            let wants = smart::spacing_for(&q, suggested, smart::COMFORT_DEG).unwrap_or(v);
            if v + 1e-9 < wants {
                let most = smart::max_depth(&q, smart::COMFORT_DEG);
                suggested = ((most * 2.0).floor() / 2.0).clamp(0.5, suggested);
            }
        }
    }
    // The host passes untouched fields with their schema default, so a value equal to that
    // default, or to the one suggested here, is taken as untouched.
    let schema_depth = crate::tuning(kind).3;
    let depth = match num(values, "depth") {
        Some(d) if new && ((d - schema_depth).abs() < 1e-9 || (d - suggested).abs() < 1e-9) => suggested,
        Some(d) => d,
        None if new => suggested,
        None => p.depth,
    };
    // A depth the user asked for gets the narrowest spacing that's safely buildable (a little
    // under the limit); the suggested start depth keeps gentle, good-looking 45° sides.
    let asked = (depth - suggested).abs() > 1e-9;
    let aim = if asked { crate::max_slope(p) - 7.0 } else { smart::COMFORT_DEG };
    if new {
        patch.insert("depth".into(), json!({"default": suggested}));
    }
    let mut at = p.clone();
    at.depth = depth;
    // what else limits the slope follows the depth too, unless typed: Voronoi's groove width,
    // wood's knot size
    if kind == Kind::Cells {
        // grooves wide enough for the face (or a piece of it) to be sliced in one go: the
        // finest detail is one and a half grooves
        let cap = if shape { f64::INFINITY } else { crate::MAX_FACE };
        let (pw, pl) = (b.w.min(cap), b.l.min(cap));
        // (sharp-walled grooves need three slice gaps, not two: at two, SolidCraft can't split
        // along them; a 7 mm groove on a 200 mm face failed, 9 mm built)
        let fit = 1.06 * (3.0 * (pl / (crate::MAX_SLICES - 1) as f64).max(pw / (crate::MAX_POINTS - 3) as f64)).max(pw / crate::FACE_CRESTS) / 1.5;
        // (crisp walls are the point of grooves and ridges: aim close to the limit)
        let slope = if at.cell_style == crate::patterns::CellStyle::Pebbles { 3.0 } else { smart::groove_for(&at, depth, aim.max(55.0)) };
        let g = ((slope.max(fit).max(3.0) * 2.0).ceil() / 2.0).min(20.0);
        let typed = num(values, "groove").filter(|v| !new || ((v - 3.0).abs() > 1e-9 && (v - g).abs() > 1e-9));
        if new {
            patch.insert("groove".into(), json!({"default": g}));
        }
        at.groove = typed.unwrap_or(g);
    }
    if kind == Kind::Cells && at.cell_style != crate::patterns::CellStyle::Pebbles {
        let narrowest = smart::groove_for(&at, depth, crate::max_slope(&at) - 1.0);
        let what = if at.cell_style == crate::patterns::CellStyle::Ridges { "ridges" } else { "grooves" };
        if at.groove + 1e-9 < narrowest {
            lines.set("groove", format!("⚠ Too narrow for {depth:.1} mm deep: {what} can be as narrow as {narrowest:.1} mm."));
        } else {
            lines.set("groove", format!("At {depth:.1} mm deep, {what} can be as narrow as {narrowest:.1} mm."));
        }
    }
    if new && kind == Kind::Wood && (p.knots > 0 || !p.drop_points.is_empty()) {
        let k = smart::knot_size_for(&at, depth, smart::COMFORT_DEG).max(14.0);
        let typed = num(values, "knot_size").filter(|v| (v - 14.0).abs() > 1e-9 && (v - k).abs() > 1e-9);
        patch.insert("knot_size".into(), json!({"default": k}));
        at.knot_size = typed.unwrap_or(k);
    }
    let to_size = |v: f64| if kind == Kind::Hammered { v / (1.1 + 0.8 * (at.overlap / 100.0).clamp(0.0, 1.0)) } else { v };
    let from_size = |v: f64| if kind == Kind::Hammered { v * (1.1 + 0.8 * (at.overlap / 100.0).clamp(0.0, 1.0)) } else { v };
    let (lo, hi) = spacing_range(kind);
    // the spacing this depth wants: a comfortable slope, never closer than the pattern's own
    // size, and wide enough that the face (or one tile, or a piece of a big face) fits in one go
    let mut want = smart::spacing_for(&at, depth, aim).unwrap_or(smart::spacing_value(&at));
    want = want.max(if kind == Kind::Hammered { 16.0 } else { crate::tuning(kind).0 });
    let mut q = at.clone();
    q.tiles_x = 1;
    q.tiles_y = 1;
    q.seamless = false;
    let pm = (0.03 * pw.max(pl)).max(1.0);
    q.size = to_size(want);
    q.hammer_diameter = want;
    if let Err(need) = one_pass(&q, pw + 2.0 * pm, pl + 2.0 * pm) {
        if need.is_finite() {
            want = want.max((from_size(need) * 2.0).ceil() / 2.0);
        }
    }
    // and never so wide that a piece holds fewer than three crests
    if over(b.w) || over(b.l) {
        let most = from_size(pw.min(pl) / 3.0);
        want = want.min((most * 2.0).floor() / 2.0);
    }
    let want = want.clamp(lo, hi);
    if new {
        patch.insert(field.into(), json!({"default": want}));
    }
    // the spacing in effect: the user's, or (untouched) the one suggested
    let schema_spacing = if kind == Kind::Hammered { 16.0 } else { crate::tuning(kind).0 };
    let spacing = match num(values, field) {
        Some(v) if new && ((v - schema_spacing).abs() < 1e-9 || (v - want).abs() < 1e-9) => want,
        Some(v) => v,
        None if new => want,
        None => smart::spacing_value(p),
    };
    // the steepness readout, always under Texture depth
    let mut now_p = at.clone();
    now_p.size = to_size(spacing);
    now_p.hammer_diameter = spacing;
    let est = smart::estimate_slope(&now_p);
    let limit = crate::max_slope(&now_p);
    let steep = format!(" Steepest sides: about {:.0}° (max {limit:.0}°).", est.min(89.0));
    if est > limit + 0.5 {
        lines.set("depth", format!("⚠ Too steep: sides about {:.0}° (max {limit:.0}°). Less depth, or see below.", est.min(89.0)));
    }
    // Lines. Depth: what it leaves (Carve) or adds (Raise).
    if p.mode == crate::Mode::Cut {
        let floor = b.thick - depth;
        if !b.thick.is_finite() {
            lines.set("depth", format!("Steepest sides:{}", steep.trim_start_matches(" Steepest sides:")));
        } else if floor < 0.5 {
            let what = if b.picked { "block" } else { "new panel" };
            lines.set("depth", format!("⚠ Deeper than the {what}, which is {:.1} mm thick.", b.thick));
            if !b.picked {
                lines.set("panel_thickness", "⚠ Thinner than the Texture depth, see above.");
            }
        } else {
            lines.set("depth", format!("Block {:.1} mm thick: {depth:.1} mm deep leaves a {floor:.1} mm floor.{steep}", b.thick));
        }
    } else {
        lines.set("depth", format!("Adds {depth:.1} mm on top of the face.{steep}"));
    }
    // Spacing: only when there's a problem.
    let mut ok = at.clone();
    ok.size = to_size(spacing);
    ok.hammer_diameter = spacing;
    match smart::min_spacing(&ok, depth) {
        Some(min) if spacing + 1e-9 < min => {
            lines.set(field, format!("⚠ Too close for {depth:.1} mm deep: use at least {min:.1} mm, or less depth."));
            lines.set("depth", format!("⚠ Too deep for a {spacing:.1} mm {label}, see below."));
        }
        // (Voronoi grooves and ridges have their own line, under Groove width)
        None if kind == Kind::Wood && smart::max_depth(&ok, crate::max_slope(&ok) - 1.0) < depth => {
            lines.set(field, format!("⚠ {depth:.1} mm deep needs bigger knots, or fewer."));
        }
        _ => {}
    }
    (depth, spacing, at.groove, at.knot_size)
}

/// Tiles, automatic pieces and the line under Face; and what Tiles can't be used with.
fn tiles_and_face<R: Runner>(r: &mut R, kind: Kind, from: &Value, p: &Params, b: &Block, patch: &mut Map<String, Value>, lines: &mut Lines) {
    let at = if b.picked { "target" } else { "panel_width" };
    // (a sketch shape is built in one go: pieces can't follow it)
    let over = !has_pick(from, "region") && (b.w > crate::MAX_FACE + 1e-6 || b.l > crate::MAX_FACE + 1e-6);
    let picks = if has_pick(from, "drop_points") {
        Some(if kind == Kind::Wood { "Not with knot positions." } else { "Not with droplet positions." })
    } else if has_pick(from, "region") {
        Some("Not with a sketch shape.")
    } else {
        None
    };
    let rectangular = match &b.body {
        Some(body) => crate::is_block(r, body),
        None => true,
    };
    // Tiles: greyed when it can't be used (sketch picks win)
    let tiles_off = picks.or(if over {
        Some("Tiles repeat a block up to 300 × 300 mm; this face is done in pieces anyway.")
    } else if !rectangular {
        Some("Tiles need a rectangular block.")
    } else {
        None
    });
    let on = p.tiles_x * p.tiles_y > 1 || from.get("tiles").and_then(Value::as_bool).unwrap_or(false);
    match tiles_off {
        Some(why) => {
            patch.insert("tiles".into(), json!({"enabled": false}));
            lines.set("tiles", why);
        }
        None => lines.set("tiles", "Repeats this block to make a bigger panel."),
    }
    if on && tiles_off.is_none() && from.get("preview_tiles").and_then(Value::as_bool).unwrap_or(false) {
        lines.set("preview_tiles", "⚠ Previewing all tiles can take several minutes.");
    }
    if on && tiles_off.is_none() {
        lines.set("seamless", "Tiles always match.");
    } else {
        lines.set("seamless", "For separate panels laid side by side.");
    }
    // the tile (or piece) the texture is built on
    let mult = on && tiles_off.is_none() && p.tiles_x * p.tiles_y > 1;
    let (tw, tl, tx, ty) = if mult {
        (b.w, b.l, p.tiles_x, p.tiles_y)
    } else if over {
        let (px, py) = crate::repeats_for(p, b.w, b.l);
        (b.w / px as f64, b.l / py as f64, px, py)
    } else {
        (b.w, b.l, 1, 1)
    };
    let tiled = mult || over || p.seamless;
    let n_drops = p.drops as usize;
    if kind == Kind::Raindrops && tiled && n_drops > 0 {
        let most = crate::ring_reach_max(tw, tl, n_drops);
        let what = if mult { "tiles" } else { "pieces" };
        if p.ring_spread > most {
            lines.set("ring_spread", format!("⚠ Up to {most:.0} mm with these {what}."));
            if mult {
                lines.set("tiles", "⚠ Clashes with Ring reach, see above.");
            }
        } else {
            lines.set("ring_spread", format!("Up to {most:.0} mm with these {what}."));
        }
        if mult {
            lines.set("drops", format!("{n_drops} in each tile, {} in all.", n_drops * (tx * ty) as usize));
        }
    }
    if tiled {
        let mut q = p.clone();
        q.tiles_x = if mult { tx } else { 1 };
        q.tiles_y = if mult { ty } else { 1 };
        // (the greyed settings aren't used with Tiles; with pieces they still count)
        if mult {
            q.region = None;
            q.drop_points.clear();
            q.border_fade = 0.0;
        }
        if let Err(msg) = crate::tile_check(&q, tw, tl, n_drops) {
            if let Some((field, why)) = msg.split_once(": ") {
                lines.set(field, format!("⚠ {why}."));
                if mult && field != "tiles_x" {
                    lines.set("tiles", "⚠ Clashes with a setting below, see the ⚠ there.");
                }
            }
        }
    }
    // the line under Face (or New panel width)
    let mut q = p.clone();
    q.tiles_x = tx;
    q.tiles_y = ty;
    let m = (0.03 * tw.max(tl)).max(1.0);
    let line = match crate::one_pass(&q, tw + 2.0 * m, tl + 2.0 * m) {
        Err(need) if !(over && need.is_infinite()) => {
            let fp = crate::patterns::Footprint { x0: 0.0, x1: tw, y0: 0.0, y1: tl };
            let msg = too_big(&q, &fp, need);
            let msg = msg.split_once(": ").map(|(_, m)| m.to_string()).unwrap_or(msg);
            format!("⚠ {msg}.")
        }
        _ if mult => format!(
            "Panel {:.0} × {:.0} mm: {tx} × {ty} tiles of {:.0} × {:.0} mm.",
            b.w * tx as f64,
            b.l * ty as f64,
            b.w,
            b.l
        ),
        _ if over => format!("Face {:.0} × {:.0} mm: done in {tx} × {ty} pieces.", b.w, b.l),
        _ => format!("Face {:.0} × {:.0} mm: fits in one go.", b.w, b.l),
    };
    if b.picked || line.starts_with('⚠') || mult || over {
        lines.set(at, line);
    }
}

/// How-to lines that are always there (they explain what a field needs).
fn fixed_lines(kind: Kind, p: &Params, patch: &mut Map<String, Value>, lines: &mut Lines) {
    lines.set("region", "Draw a closed shape in a sketch on the face first, then pick it here.");
    lines.set("drop_points", "Draw points in a sketch on the face first, then pick them here.");
    lines.set("seed", "Each number is a different arrangement; the same number gives the same result.");
    if kind == Kind::Hills {
        lines.set("terraces", "0 = smooth hills. Otherwise, how many flat steps from lowest to highest, like a contour map: more steps are thinner.");
    }
    // picked positions replace the count
    let n = p.drop_points.len();
    if n > 0 {
        let field = if kind == Kind::Wood { "knots" } else { "drops" };
        patch.insert(field.into(), merge(patch.get(field), json!({"enabled": false})));
        lines.set(field, format!("Using your {n} picked point{}.", if n == 1 { "" } else { "s" }));
    }
}

fn merge(old: Option<&Value>, add: Value) -> Value {
    let mut o = old.and_then(Value::as_object).cloned().unwrap_or_default();
    if let Some(a) = add.as_object() {
        for (k, v) in a {
            o.insert(k.clone(), v.clone());
        }
    }
    Value::Object(o)
}
