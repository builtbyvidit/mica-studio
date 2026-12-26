//! Atomic timeline mutations shared by the studio, the CLI and agent tools.
use crate::project::{Project, Ty, FIELDS, KINDS, MOVES, TRANSITIONS};
use serde_json::{json, Value};
use std::collections::HashSet;

type Res<T> = Result<T, String>;

/// Generate inspector data from the same constraints that validate project files.
pub fn schema() -> Value {
    let fields: Vec<_> = FIELDS
        .iter()
        .map(|f| {
            let on: Vec<_> = KINDS.iter().copied().filter(|k| f.applies_to(k)).collect();
            let mut item = json!({"name":f.name, "on":on, "animates":f.animates, "doc":f.doc});
            let kind = match f.ty {
                Ty::Num(min, max) => {
                    item["min"] = json!(min);
                    item["max"] = json!(max);
                    "number"
                }
                Ty::One(values) | Ty::Move(values) => {
                    item["options"] = json!(values);
                    if matches!(f.ty, Ty::Move(_)) {
                        "move"
                    } else {
                        "enum"
                    }
                }
                Ty::Len => "length",
                Ty::Str => "string",
                Ty::Bool => "boolean",
                Ty::Paint => "paint",
                Ty::Words => "words",
                Ty::Data => "data",
            };
            item["type"] = json!(kind);
            item
        })
        .collect();
    json!({
        "kinds":KINDS, "fields":fields, "eases":crate::anim::EASES, "moves":MOVES,
        "transitions":TRANSITIONS, "captionStyles":[], "fonts":[],
        "operations":["add","set","move","remove","trim","split","addTrack","setTrack","moveTrack","removeTrack","setProject"]
    })
}

/// Keep changes private until every operation and the resulting document pass.
/// A batch can introduce an ID, then reference it in a subsequent operation.
pub fn apply(p: &Project, ops: &Value) -> Res<Project> {
    let ops = ops.as_array().ok_or("Provide an array of edits.")?;
    if ops.len() > 4096 {
        return Err("Split the batch into groups of at most 4096 edits.".into());
    }
    let mut doc = serde_json::to_value(p).map_err(|e| e.to_string())?;
    for (i, op) in ops.iter().enumerate() {
        edit(&mut doc, op).map_err(|e| format!("Edit {}: {e}", i + 1))?;
    }
    Project::parse(&doc.to_string()).map_err(|issues| {
        issues
            .iter()
            .take(8)
            .map(|i| {
                format!("{}: {} {}", i.path, i.problem, i.fix)
                    .trim()
                    .to_owned()
            })
            .collect::<Vec<_>>()
            .join("\n")
    })
}

fn field<'a>(v: &'a Value, key: &str) -> Res<&'a str> {
    v[key]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| format!("Provide {key}."))
}

fn seconds(v: &Value, key: &str) -> Res<f64> {
    v[key]
        .as_f64()
        .filter(|n| (0.0..=86400.0).contains(n))
        .ok_or_else(|| format!("Use seconds from 0 to 86400 for {key}."))
}

fn unlocked(track: &Value) -> Res<()> {
    if track["locked"] == true {
        Err(format!("Unlock track {} first.", track["id"]))
    } else {
        Ok(())
    }
}

fn find_track(tracks: &[Value], id: &str) -> Res<usize> {
    tracks
        .iter()
        .position(|t| t["id"] == id)
        .ok_or_else(|| format!("No track with ID {id}."))
}

fn find_clip(tracks: &[Value], id: &str) -> Res<(usize, usize)> {
    for (ti, t) in tracks.iter().enumerate() {
        if let Some(ci) = t["clips"]
            .as_array()
            .and_then(|list| list.iter().position(|c| c["id"] == id))
        {
            unlocked(t)?;
            return Ok((ti, ci));
        }
    }
    Err(format!("No clip with ID {id}."))
}

fn choose_id(tracks: &[Value], requested: &Value, stem: &str) -> Res<String> {
    let used: HashSet<_> = tracks
        .iter()
        .flat_map(|t| std::iter::once(t).chain(t["clips"].as_array().into_iter().flatten()))
        .filter_map(|v| v["id"].as_str())
        .collect();
    if !requested.is_null() && requested != "" {
        let id = requested
            .as_str()
            .filter(|id| !id.trim().is_empty())
            .ok_or("ID must be text.")?;
        if used.contains(id) {
            return Err(format!("ID {id} is already in use."));
        }
        return Ok(id.to_owned());
    }
    (1..=used.len() + 1)
        .map(|n| format!("{stem}{n}"))
        .find(|id| !used.contains(id.as_str()))
        .ok_or_else(|| "Could not allocate an ID.".to_owned())
}

fn patch(dst: &mut Value, props: &Value, allowed: impl Fn(&str) -> bool) -> Res<()> {
    let props = props.as_object().ok_or("Provide a props object.")?;
    for (key, value) in props {
        if !allowed(key) {
            return Err(format!("Cannot change {key} here."));
        }
        if value.is_null() {
            dst.as_object_mut().ok_or("Invalid object.")?.remove(key);
        } else {
            dst[key] = value.clone();
        }
    }
    Ok(())
}

fn edit(doc: &mut Value, op: &Value) -> Res<()> {
    let kind = field(op, "op")?;
    if kind == "setProject" {
        return patch(doc, &op["props"], |k| {
            matches!(
                k,
                "name"
                    | "width"
                    | "height"
                    | "fps"
                    | "duration"
                    | "background"
                    | "credits"
                    | "markers"
            )
        });
    }
    let tracks = doc["tracks"]
        .as_array_mut()
        .ok_or("Project has no track list.")?;
    match kind {
        "moveTrack" => {
            let from = find_track(tracks, field(op, "id")?)?;
            unlocked(&tracks[from])?;
            let to = op["index"]
                .as_u64()
                .filter(|&i| i < tracks.len() as u64)
                .ok_or("Choose a track position.")? as usize;
            let tr = tracks.remove(from);
            tracks.insert(to, tr);
        }
        "addTrack" => {
            let idx = if let Some(index) = op.get("index") {
                index
                    .as_u64()
                    .filter(|i| *i <= tracks.len() as u64)
                    .ok_or("Track index outside timeline.")? as usize
            } else {
                tracks.len()
            };
            let id = choose_id(tracks, &op["id"], "track")?;
            let name = op["name"].as_str().unwrap_or("Track");
            tracks.insert(idx, json!({"id":id, "name":name, "clips":[]}));
        }
        "setTrack" | "removeTrack" => {
            let ti = find_track(tracks, field(op, "id")?)?;
            if kind == "removeTrack" {
                unlocked(&tracks[ti])?;
                tracks.remove(ti);
            } else {
                patch(&mut tracks[ti], &op["props"], |k| {
                    matches!(k, "hidden" | "muted" | "locked" | "name")
                })?;
            }
        }
        "add" => {
            let ti = find_track(tracks, field(op, "track")?)?;
            unlocked(&tracks[ti])?;
            let mut clip = op["clip"].clone();
            let stem = field(&clip, "type")?;
            let id = choose_id(tracks, &clip["id"], stem)?;
            clip["id"] = json!(id);
            if clip.get("start").is_none() {
                clip["start"] = json!(0);
            }
            tracks[ti]["clips"]
                .as_array_mut()
                .ok_or("Invalid track.")?
                .push(clip);
        }
        "remove" => {
            let mut ids = HashSet::new();
            for v in op["ids"].as_array().ok_or("Provide clip IDs to remove.")? {
                let id = v.as_str().ok_or("Invalid clip ID.")?;
                find_clip(tracks, id)?;
                ids.insert(id);
            }
            let ripple = match op.get("ripple") {
                Some(v) => v.as_bool().ok_or("Use true or false for ripple.")?,
                None => false,
            };
            for track in tracks {
                let clips = track["clips"].as_array_mut().ok_or("Invalid track.")?;
                let mut spans = Vec::new();
                for clip in clips
                    .iter()
                    .filter(|c| ids.contains(c["id"].as_str().unwrap_or("")))
                {
                    let s = seconds(clip, "start")?;
                    spans.push((s, s + seconds(clip, "duration")?));
                }
                if spans.is_empty() {
                    continue;
                }
                clips.retain(|c| !ids.contains(c["id"].as_str().unwrap_or("")));
                if !ripple {
                    continue;
                }
                spans.sort_by(|a, b| a.0.total_cmp(&b.0));
                // Count an overlap only once, and ripple only the affected track.
                for clip in clips {
                    let old = seconds(clip, "start")?;
                    let (mut end, mut shift) = (0.0_f64, 0.0);
                    for &(a, b) in &spans {
                        shift += (b.min(old) - a.max(end)).max(0.0);
                        end = end.max(b);
                    }
                    clip["start"] = json!((old - shift).max(0.0));
                }
            }
        }
        "set" | "move" | "trim" | "split" => {
            let (ti, ci) = find_clip(tracks, field(op, "id")?)?;
            let clip = &mut tracks[ti]["clips"][ci];
            match kind {
                "set" => patch(clip, &op["props"], |k| !matches!(k, "type" | "id"))?,
                "move" => {
                    if op.get("start").is_some() {
                        clip["start"] = json!(seconds(op, "start")?);
                    }
                    if op.get("track").is_some() {
                        let dest = find_track(tracks, field(op, "track")?)?;
                        unlocked(&tracks[dest])?;
                        if ti != dest {
                            let clip = tracks[ti]["clips"]
                                .as_array_mut()
                                .ok_or("Invalid track.")?
                                .remove(ci);
                            tracks[dest]["clips"]
                                .as_array_mut()
                                .ok_or("Invalid track.")?
                                .push(clip);
                        }
                    }
                }
                "trim" => {
                    let start = seconds(op, "start")?;
                    let end = seconds(op, "end")?;
                    slice(clip, start, end)?;
                }
                _ => {
                    let s = seconds(clip, "start")?;
                    let e = s + seconds(clip, "duration")?;
                    let cut = seconds(op, "t")?;
                    if cut <= s || cut >= e {
                        return Err("Place the cut inside the clip.".into());
                    }
                    let mut tail = clip.clone();
                    slice(clip, s, cut)?;
                    slice(&mut tail, cut, e)?;
                    let id = choose_id(tracks, &op["newId"], field(&tail, "type")?)?;
                    tail["id"] = json!(id);
                    tracks[ti]["clips"]
                        .as_array_mut()
                        .ok_or("Invalid track.")?
                        .insert(ci + 1, tail);
                }
            }
        }
        _ => return Err(format!("Unknown operation {kind}.")),
    }
    Ok(())
}

// Retain off-screen keys so a cut between two eased keys keeps its exact trajectory.
fn slice(c: &mut Value, start: f64, end: f64) -> Res<()> {
    let old = seconds(c, "start")?;
    let dur = seconds(c, "duration")?;
    if end - start < 0.001 - 1e-9 {
        return Err("Leave at least one millisecond of the clip.".into());
    }
    let delta = start - old;
    if matches!(c["type"].as_str(), Some("audio" | "video")) {
        let trim = c["trim"].as_f64().unwrap_or(0.0) + delta * c["speed"].as_f64().unwrap_or(1.0);
        if trim < -1e-8 {
            return Err("The clip begins before its source media.".into());
        }
        c["trim"] = json!(trim.max(0.0));
    }
    if let Some(keys) = c.get_mut("keys").and_then(Value::as_object_mut) {
        for k in keys.values_mut().filter_map(|v| v.as_array_mut()).flatten() {
            let time = k["t"].as_f64().ok_or("Missing keyframe time.")?;
            k["t"] = json!(time - delta);
        }
    }
    if let Some(words) = c.get_mut("words").and_then(Value::as_array_mut) {
        words.retain_mut(|w| {
            let from = w["t"].as_f64().unwrap_or_default() - delta;
            let to = (from + w["d"].as_f64().unwrap_or_default()).min(end - start);
            let from = from.max(0.0);
            if to <= from {
                return false;
            }
            w["t"] = json!(from);
            w["d"] = json!(to - from);
            true
        });
    }
    if c["type"] == "number" && dur > 0.0 {
        let a = c["from"].as_f64().unwrap_or(0.0);
        let b = c["to"].as_f64().ok_or("Missing end value.")?;
        c["from"] = json!(a + (b - a) * delta / dur);
        c["to"] = json!(a + (b - a) * (end - old) / dur);
    }
    let obj = c.as_object_mut().ok_or("Expected a clip.")?;
    if delta > 1e-8 {
        for k in ["enter", "fadeIn", "transition"] {
            obj.remove(k);
        }
    }
    if end < old + dur - 1e-8 {
        for k in ["exit", "fadeOut"] {
            obj.remove(k);
        }
    }
    c["start"] = json!(start);
    c["duration"] = json!((end - start).max(0.001));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Project {
        Project::parse(&json!({"mica":1,"width":1280,"height":720,"tracks":[{"id":"v","clips":[
            {"type":"video","id":"a","src":"a.mp4","start":2,"duration":5,"speed":1.5,
             "trim":3,"fadeIn":0.25,"fadeOut":0.4,"keys":{"scale":[{"t":0,"v":1},{"t":5,"v":2}]}}
        ]}]}).to_string()).unwrap()
    }

    #[test]
    fn split_does_not_restart_the_source_or_animation() {
        let p = apply(
            &sample(),
            &json!([{"op":"split","id":"a","t":4,"newId":"b"}]),
        )
        .unwrap();
        let c = &p.tracks[0].clips;
        assert_eq!(c[0].duration, 2.0);
        assert_eq!(c[0].fade_out, None);
        assert_eq!(c[1].fade_in, None);
        assert_eq!(c[1].trim, Some(6.0));
        assert_eq!(c[1].keys["scale"][0].t, -2.0);
        assert_eq!(c[1].id, "b");
        assert_eq!(p.length(), 7.0);
    }

    #[test]
    fn batches_are_atomic_and_respect_track_locks() {
        let p = sample();
        assert!(apply(
            &p,
            &json!([{"op":"split","id":"a","t":4},
            {"op":"set","id":"a","props":{"opacity":2}}])
        )
        .is_err());
        assert_eq!(p.tracks[0].clips.len(), 1);
        assert!(apply(
            &p,
            &json!([{"op":"setTrack","id":"v","props":{"locked":true}},
            {"op":"remove","ids":["a"]}])
        )
        .is_err());
        assert!(apply(&p, &json!([{"op":"setProject","props":{"tracks":[]}}])).is_err());
        assert!(apply(
            &p,
            &json!([{"op":"setTrack","id":"v","props":{"clips":[]}}])
        )
        .is_err());
    }

    #[test]
    fn move_trim_and_split_subtitles() {
        let p = apply(
            &sample(),
            &json!([
                {"op":"addTrack","id":"titles","name":"Titles","index":0},
                {"op":"add","track":"v","clip":{"type":"captions","id":"sub","duration":4,
                "words":[{"t":0.5,"d":2,"w":"hi"},{"t":3,"d":1,"w":"there"}]}},
                {"op":"move","id":"sub","track":"titles","start":3},
                {"op":"trim","id":"sub","start":4,"end":7},
                {"op":"split","id":"sub","t":5}
            ]),
        )
        .unwrap();
        let c = &p.tracks[0].clips;
        assert_eq!(c[0].words.as_ref().unwrap()[0].d, 1.0);
        let w = c[1].words.as_ref().unwrap();
        assert_eq!(w[0].t, 0.0);
        assert_eq!(w[0].d, 0.5);
        assert_eq!(w[1].t, 1.0);
    }

    #[test]
    fn overlapping_deletions_do_not_double_ripple() {
        let p = apply(
            &sample(),
            &json!([
                {"op":"add","track":"v","clip":{"type":"shape","start":6,"duration":3}},
                {"op":"add","track":"v","clip":{"type":"shape","start":10,"duration":2}},
                {"op":"remove","ids":["a","shape1"],"ripple":true},
                {"op":"set","id":"shape2","props":{"fill":"gold"}},
                {"op":"set","id":"shape2","props":{"fill":null}}
            ]),
        )
        .unwrap();
        assert_eq!(p.tracks[0].clips[0].start, 3.0);
        assert_eq!(p.tracks[0].clips[0].fill, None);
        let p = apply(&p, &json!([{"op":"removeTrack","id":"v"}])).unwrap();
        assert!(p.tracks.is_empty());
    }

    #[test]
    fn schema_exposes_actual_constraints() {
        let s = schema();
        let scale = s["fields"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["name"] == "scale")
            .unwrap();
        assert_eq!(scale["max"], 50.0);
        assert_eq!(scale["animates"], true);
    }
}
