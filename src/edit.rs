//! Edit later: every texture keeps its recipe (the dialog's values) in the design, so it can be
//! opened again, changed and rebuilt where it was in the timeline.
//!
//! The recipes live in the plugin's own design data (`storage.*`):
//! `{"textures": {"CG1": {"entry": "raindrops", "name": "Raindrops 1", "params": {...}}}}`.
//! A texture's features are the timeline features named `CG<n> ...`.

use crate::{build_tagged, entry_pattern, params_for_entry, pattern_label, timeline, Runner};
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
pub fn apply<R: Runner>(r: &mut R, entry: &str, raw: &Value, preview: bool) -> Result<Value, String> {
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
    let built = build_tagged(r, &p, preview, tag_no);
    if rolled {
        r.run("timeline.roll_to", json!({"position": "end"}))?;
    }
    let mut out = built?;
    let tag = out.get("texture").and_then(Value::as_str).unwrap_or_default().to_string();
    let n: u32 = tag.trim_start_matches("CG").parse().unwrap_or(0);
    let name = format!("{} {n}", pattern_label(kind));

    if !preview {
        let rec = json!({"entry": entry, "name": name, "params": Value::Object(values)});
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
pub fn dialog_patch<R: Runner>(r: &mut R, values: &Value, last: Option<Value>) -> Value {
    let mut patch = Map::new();
    match editing_tag(values) {
        None => {
            patch.insert("replace".into(), json!({"visible": false}));
            if let Some(Value::Object(last)) = last {
                for (k, v) in last {
                    if k != "replace" && !PICKS.contains(&k.as_str()) {
                        patch.insert(k, json!({"default": v}));
                    }
                }
            }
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
            if rec.map(|x| !x.new_panel()).unwrap_or(false) {
                for k in ["panel_width", "panel_length", "panel_thickness"] {
                    patch.insert(k.into(), json!({"visible": false}));
                }
            }
        }
    }
    Value::Object(patch)
}
