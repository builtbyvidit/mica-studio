use super::*;
use std::collections::HashSet;

pub(super) struct Draft {
    pub name: String,
    pub description: String,
    pub ops: Vec<Value>,
}

fn arg(name: &str, kind: &str, default: Value, doc: &str) -> Value {
    json!({"name":name, "type":kind, "default":default, "doc":doc})
}

pub fn skills() -> Value {
    let mut list = Vec::new();
    let mut add = |id: &str, name: &str, about: &str, args: Vec<Value>| {
        list.push(json!({"id":id, "name":name, "about":about, "args":args}));
    };
    add(
        "portrait",
        "Vertical 9:16",
        "Reframe the canvas for shorts.",
        vec![],
    );
    add(
        "landscape",
        "Widescreen 16:9",
        "Reframe the canvas for landscape playback.",
        vec![],
    );
    add(
        "square",
        "Square 1:1",
        "Reframe the canvas for a square feed.",
        vec![],
    );
    add(
        "cinema",
        "Cinema grade",
        "Warm highlights, softer color and a light vignette.",
        vec![],
    );
    add(
        "mono",
        "Black and white",
        "Remove color and deepen contrast.",
        vec![],
    );
    add(
        "push",
        "Slow zoom",
        "Ease in across the selected shots.",
        vec![arg(
            "amount",
            "number",
            json!(12),
            "Magnification in percent, 1–100",
        )],
    );
    add(
        "punch",
        "Punch in",
        "Briefly zoom at the playhead for emphasis.",
        vec![arg(
            "amount",
            "number",
            json!(22),
            "Magnification in percent, 1–100",
        )],
    );
    add(
        "fades",
        "Fade in and out",
        "Soften picture and sound at the edges of a clip.",
        vec![arg(
            "seconds",
            "number",
            json!(0.4),
            "Seconds per fade, 0.01–30",
        )],
    );
    add(
        "mix",
        "Lower the music",
        "Set a quiet music bed with gentle fades.",
        vec![arg(
            "volume",
            "number",
            json!(18),
            "Playback volume in percent, 0–100",
        )],
    );
    add(
        "mute",
        "Mute clip",
        "Silence selected audio or video.",
        vec![],
    );
    add(
        "speed",
        "Change speed",
        "Retain the source range and update clip duration.",
        vec![arg(
            "rate",
            "number",
            json!(1.25),
            "Playback multiplier, 0.1–16",
        )],
    );
    add(
        "split",
        "Split here",
        "Cut the selected clip at the playhead.",
        vec![],
    );
    add(
        "gapless",
        "Close gaps",
        "Move clips together on the selected track.",
        vec![],
    );
    add(
        "pauses",
        "Tighten pauses",
        "Cut gaps between caption words across all tracks.",
        vec![
            arg(
                "minimum",
                "number",
                json!(0.8),
                "Shortest pause to edit, in seconds",
            ),
            arg(
                "keep",
                "number",
                json!(0.25),
                "Seconds of breathing room to keep",
            ),
        ],
    );
    add(
        "captions",
        "Restyle captions",
        "Change the look of existing timed captions.",
        vec![arg("style", "string", json!("pulse"), "Caption style ID")],
    );
    add(
        "title",
        "Add title",
        "Place an animated title at the playhead.",
        vec![
            arg("text", "string", json!("After hours"), "Title text"),
            arg("seconds", "number", json!(3), "Duration in seconds"),
        ],
    );
    add(
        "lowerThird",
        "Lower third",
        "Place a name and accent bar near the bottom left.",
        vec![
            arg("text", "string", json!("Maya Chen"), "Name or label"),
            arg("seconds", "number", json!(4), "Duration in seconds"),
        ],
    );
    Value::Array(list)
}

fn number(args: &Value, name: &str, min: f64, max: f64) -> Res<f64> {
    args[name]
        .as_f64()
        .filter(|n| (min..=max).contains(n))
        .ok_or_else(|| format!("Use {name} between {min} and {max}."))
}

fn unique(p: &Project, stem: &str) -> String {
    for n in 1.. {
        let id = format!("{stem}{n}");
        if p.find(&id).is_none() && !p.tracks.iter().any(|t| t.id == id) {
            return id;
        }
    }
    unreachable!()
}

fn music(t: &Track) -> bool {
    let name = t.name.to_ascii_lowercase();
    ["music", "soundtrack", "score", "bgm"]
        .iter()
        .any(|s| name.contains(s))
}

fn targets<'a>(p: &'a Project, selected: &[&str], t: f64, id: &str) -> Vec<&'a Clip> {
    let matching = |c: &Clip| match id {
        "mono" | "cinema" | "push" | "punch" => matches!(c.kind.as_str(), "image" | "video"),
        "speed" | "mute" => c.has_sound(),
        "mix" => c.kind == "audio",
        "captions" => c.kind == "captions",
        _ => true,
    };
    let mut all = Vec::new();
    for track in p.tracks.iter().rev() {
        if selected.is_empty() && (track.locked || track.hidden) {
            continue;
        }
        for c in track.clips.iter().rev().filter(|c| matching(c)) {
            if !selected.is_empty() {
                if selected.contains(&c.id.as_str()) {
                    all.push(c);
                }
                continue;
            }
            if c.hidden == Some(true) {
                continue;
            }
            if matches!(id, "cinema" | "mono" | "captions") || (id == "mix" && music(track)) {
                all.push(c);
            } else if id != "mix" && c.start <= t && t < c.end() {
                // Prefer the shot over decorations, subtitles and music.
                if matches!(c.kind.as_str(), "video" | "image") {
                    return vec![c];
                }
                if all.is_empty() {
                    all.push(c);
                }
            }
        }
    }
    all
}

pub(super) fn propose(
    p: &Project,
    id: &str,
    supplied: &Value,
    selected: &[&str],
    t: f64,
) -> Res<Draft> {
    let catalog = skills();
    let skill = catalog
        .as_array()
        .and_then(|s| s.iter().find(|s| s["id"] == id))
        .ok_or_else(|| format!("Unknown skill: {id}."))?;
    let name = skill["name"].as_str().unwrap_or(id).to_string();
    let mut args = json!({});
    for param in skill["args"].as_array().into_iter().flatten() {
        let key = param["name"].as_str().unwrap_or("");
        args[key] = supplied.get(key).unwrap_or(&param["default"]).clone();
    }
    if let Some(props) = supplied.as_object() {
        if let Some(invalid) = props.keys().find(|key| args.get(key.as_str()).is_none()) {
            return Err(format!("Unknown setting for {name}: {invalid}."));
        }
    }
    let mut ops = vec![];
    let explanation = match id {
        "landscape" | "portrait" | "square" => {
            let long = p.width.max(p.height);
            let edge = match id {
                "square" => p.width.min(p.height),
                _ => (long as f64 / 32.0).round().clamp(1.0, 240.0) as u32 * 2,
            };
            // Keep small projects small and preserve the aspect ratio exactly.
            let (width, height) = match id {
                "portrait" => (edge * 9, edge * 16),
                "landscape" => (edge * 16, edge * 9),
                _ => (edge, edge),
            };
            ops.push(json!({"op":"setProject","props":{"width":width,"height":height}}));
            format!("Set the canvas to {width} × {height}. Check framing before export.")
        }
        "title" | "lowerThird" => {
            let text = args["text"]
                .as_str()
                .map(str::trim)
                .filter(|s| (1..=400).contains(&s.chars().count()))
                .ok_or("Enter between 1 and 400 characters.")?;
            let duration = number(&args, "seconds", 0.1, 600.0)?;
            if p.duration.is_some_and(|d| t >= d) {
                return Err("Place the playhead inside the project.".into());
            }
            let duration = p.duration.map_or(duration, |d| duration.min(d - t));
            let track = unique(p, "titles");
            ops.push(json!({"op":"addTrack","name":if id=="title" {"Titles"} else {"Lower third"},"id":track}));
            let third = id == "lowerThird";
            let size = ((p.width.min(p.height) as f64) * if third { 0.06 } else { 0.11 })
                .clamp(2.0, 320.0);
            let entry = json!({"type":"rise","duration":duration.min(1.2)*0.3});
            let exit = json!({"type":"fade","duration":duration.min(1.2)*0.2});
            if third {
                ops.push(
                    json!({"op":"add","track":track,"clip":{"type":"shape","shape":"rect",
                    "start":t,"duration":duration,"x":"7%","y":"81%","w":(size*0.09).max(1.0),
                    "h":size*1.5,"radius":size*0.04,"fill":"#b49aff","enter":entry,"exit":exit}}),
                );
            }
            let mut title = json!({"type":"text","start":t,"duration":duration,"text":text,
                "fill":"#fcfaf7","size":size,"weight":800,"w":"84%","highlight":"#b49aff",
                "shadow":"0 3 10 #00000099","enter":entry,"exit":exit});
            if third {
                title["anchor"] = json!("left");
                title["align"] = json!("left");
                title["x"] = json!("9%");
                title["y"] = json!("81%");
            }
            ops.push(json!({"op":"add","track":track,"clip":title}));
            format!("Add “{text}” at {t:.2}s for {duration:.2}s.")
        }
        "gapless" => {
            let track = if let Some(first) = selected.first() {
                let (index, _) = p.find(first).ok_or("Select a clip.")?;
                p.tracks.get(index)
            } else {
                p.tracks.iter().find(|tr| {
                    !tr.locked
                        && tr
                            .clips
                            .iter()
                            .any(|c| matches!(c.kind.as_str(), "image" | "video"))
                })
            }
            .ok_or("Select a clip on the track to tighten.")?;
            let mut clips: Vec<_> = track.clips.iter().collect();
            clips.sort_by(|a, b| a.start.total_cmp(&b.start));
            let (mut end, mut shift) = (0.0_f64, 0.0_f64);
            for c in clips {
                shift += (c.start - end).max(0.0);
                end = end.max(c.end());
                if shift > 1e-6 {
                    ops.push(json!({"op":"move","id":c.id,"start":(c.start-shift).max(0.0)}));
                }
            }
            if ops.is_empty() {
                return Err("There are no gaps on this track.".into());
            }
            format!(
                "Close {shift:.2}s of gaps on track {}. Other tracks stay in place.",
                track.id
            )
        }
        "pauses" => tighten(p, &args, selected, &mut ops)?,
        _ => {
            let clips = targets(p, selected, t, id);
            if clips.is_empty() {
                return Err(match id {
                    "push" | "punch" | "mono" | "cinema" => "Select a photo or video clip.",
                    "mix" => "Select an audio clip or name the soundtrack track Music.",
                    "speed" | "mute" => "Select a video or audio clip.",
                    "captions" => "Select an existing caption clip or import subtitles first.",
                    _ => "Select a clip or move the playhead over a shot.",
                }
                .into());
            }
            for c in &clips {
                if id == "split" {
                    ops.push(json!({"op":"split","id":c.id,"t":t}));
                } else {
                    let props = properties(c, id, &args, t)?;
                    ops.push(json!({"op":"set","id":c.id,"props":props}));
                }
            }
            let count = clips.len();
            let details = match id {
                "captions" => format!(" ({})", args["style"].as_str().unwrap_or("")),
                "speed" => format!(" to {}×", args["rate"]),
                "mix" => format!(" to {}%", args["volume"]),
                "fades" => format!(" ({}s)", args["seconds"]),
                "push" | "punch" => format!(" ({}%)", args["amount"]),
                "split" => format!(" at {t:.2}s"),
                _ => String::new(),
            };
            format!(
                "{name}{details} on {count} clip{}.",
                if count == 1 { "" } else { "s" }
            )
        }
    };
    Ok(Draft {
        name,
        description: explanation,
        ops,
    })
}

const STYLES: &[&str] = &[
    "pulse", "film", "ink", "signal", "neon", "mono", "solo", "paper", "ice", "karaoke", "outline",
    "hush",
];

pub(super) fn caption_style(text: &str) -> Option<&'static str> {
    STYLES
        .iter()
        .copied()
        .find(|&id| text.split_whitespace().any(|s| s == id))
}

fn properties(c: &Clip, id: &str, args: &Value, t: f64) -> Res<Value> {
    let mut keys = json!(c.keys);
    let props = match id {
        "mono" => {
            for prop in ["saturation", "contrast", "temperature"] {
                keys.as_object_mut().unwrap().remove(prop);
            }
            json!({"saturation":-1,"contrast":0.16,"temperature":0,"keys":keys})
        }
        "cinema" => {
            for prop in ["saturation", "contrast", "temperature", "vignette"] {
                keys.as_object_mut().unwrap().remove(prop);
            }
            json!({"saturation":-0.14,"contrast":0.12,"temperature":0.10,"vignette":0.24,"keys":keys})
        }
        "captions" => {
            let style = args["style"]
                .as_str()
                .filter(|s| STYLES.contains(s))
                .ok_or_else(|| format!("Choose a style from {}.", STYLES.join(", ")))?;
            json!({"style":style})
        }
        "mix" | "mute" => {
            keys.as_object_mut().unwrap().remove("volume");
            if id == "mute" {
                json!({"volume":0,"keys":keys})
            } else {
                let gain = number(args, "volume", 0.0, 100.0)? / 100.0;
                json!({"volume":gain,"fadeIn":c.duration.min(1.0)*0.3,
                       "fadeOut":c.duration.min(2.0)*0.45,"keys":keys})
            }
        }
        "fades" => {
            let d = number(args, "seconds", 0.01, 30.0)?.min(c.duration / 2.0);
            let mut v = json!({});
            if c.kind != "audio" {
                v["enter"] = json!({"type":"fade","duration":d});
                v["exit"] = v["enter"].clone();
            }
            if c.has_sound() {
                v["fadeIn"] = json!(d);
                v["fadeOut"] = json!(d);
            }
            v
        }
        "speed" => {
            let rate = number(args, "rate", 0.1, 16.0)?;
            let ratio = c.speed.unwrap_or(1.0) / rate;
            for series in keys.as_object_mut().unwrap().values_mut() {
                for key in series.as_array_mut().into_iter().flatten() {
                    key["t"] = json!(key["t"].as_f64().unwrap_or_default() * ratio);
                }
            }
            json!({"speed":rate,"duration":c.duration*ratio,"keys":keys})
        }
        "push" | "punch" => {
            let base = c.scale.unwrap_or(1.0) as f64;
            let high = base * (1.0 + number(args, "amount", 1.0, 100.0)? / 100.0);
            if id == "push" {
                keys["scale"] = json!([{"t":0,"v":base},{"t":c.duration,"v":high,"ease":"inOut"}]);
            } else {
                let at = (t - c.start).clamp(0.0, c.duration * 0.9);
                let span = (c.duration - at).min(1.0);
                keys["scale"] = json!([{"t":at,"v":base},{"t":at+span*0.13,"v":high,"ease":"out"},
                    {"t":at+span*0.68,"v":high},{"t":at+span,"v":base,"ease":"inOut"}]);
            }
            json!({"keys":keys})
        }
        _ => return Err("Unknown editing skill.".into()),
    };
    Ok(props)
}

// Edit from right to left so a split never invalidates the time of the next cut.
// No speech inference is needed: measured word intervals define the gaps.
fn tighten(p: &Project, args: &Value, selected: &[&str], ops: &mut Vec<Value>) -> Res<String> {
    let min = number(args, "minimum", 0.1, 60.0)?;
    let keep = number(args, "keep", 0.0, min - 0.01)?;
    let captions: Vec<_> = p
        .tracks
        .iter()
        .filter(|tr| !tr.hidden)
        .flat_map(|tr| &tr.clips)
        .filter(|c| c.kind == "captions" && c.hidden != Some(true))
        .collect();
    let chosen = captions.iter().any(|c| selected.contains(&c.id.as_str()));
    let mut words: Vec<_> = captions
        .iter()
        .filter(|c| !chosen || selected.contains(&c.id.as_str()))
        .flat_map(|c| {
            c.words
                .iter()
                .flatten()
                .map(|w| (c.start + w.t, (c.start + w.t + w.d).min(c.end())))
        })
        .filter(|(a, b)| *a >= 0.0 && b > a && *b <= p.length() + 1e-8)
        .collect();
    words.sort_by(|a, b| a.0.total_cmp(&b.0));
    let Some(&(_, mut last)) = words.first() else {
        return Err("Import timed captions before tightening pauses.".into());
    };
    let mut gaps = Vec::new();
    for &(a, b) in &words[1..] {
        if a - last >= min {
            gaps.push((last + keep / 2.0, a - keep / 2.0));
        }
        last = last.max(b);
    }
    if gaps.is_empty() {
        return Err("No caption pauses meet this threshold.".into());
    }
    if gaps.len() > 80 {
        return Err(
            "More than 80 cuts. Increase the minimum pause or select fewer captions.".into(),
        );
    }
    let total: f64 = gaps.iter().map(|(a, b)| b - a).sum();
    let shift = |at: f64| {
        gaps.iter()
            .map(|&(a, b)| (at.min(b) - a).max(0.0))
            .sum::<f64>()
    };
    let mut names: HashSet<String> = p
        .tracks
        .iter()
        .flat_map(|tr| std::iter::once(&tr.id).chain(tr.clips.iter().map(|c| &c.id)))
        .cloned()
        .collect();
    let mut seq = 0;
    for tr in &p.tracks {
        for c in &tr.clips {
            if c.end() <= gaps[0].0 {
                continue;
            }
            if tr.locked {
                return Err(format!("Unlock {} to keep tracks in sync.", tr.id));
            }
            let mut pieces = Vec::new();
            let mut s = c.start;
            for &(a, b) in &gaps {
                if b <= s {
                    continue;
                }
                if a >= c.end() {
                    break;
                }
                if a - s >= 0.001 {
                    pieces.push((s, a));
                }
                s = b;
            }
            if c.end() - s >= 0.001 {
                pieces.push((s, c.end()));
            }
            if pieces.is_empty() {
                ops.push(json!({"op":"remove","ids":[c.id]}));
                continue;
            }
            if music(tr) && c.kind == "audio" {
                // Keep the beat continuous under cuts instead of jumping ahead.
                let start = c.start - shift(c.start);
                let length = c.end() - shift(c.end()) - start;
                ops.push(json!({"op":"set","id":c.id,"props":{"start":start,"duration":length}}));
                continue;
            }
            let mut right = c.end();
            for (i, &(a, b)) in pieces.iter().enumerate().rev() {
                let id = if i == 0 {
                    c.id.clone()
                } else {
                    let id = loop {
                        seq += 1;
                        let id = format!("jump{seq}");
                        if names.insert(id.clone()) {
                            break id;
                        }
                    };
                    ops.push(json!({"op":"split","id":c.id,"t":a,"newId":id}));
                    id
                };
                if b < right || (i == 0 && a > c.start) {
                    ops.push(json!({"op":"trim","id":id,"start":a,"end":b}));
                }
                if shift(a) > 0.0 {
                    ops.push(json!({"op":"move","id":id,"start":(a-shift(a)).max(0.0)}));
                }
                right = a;
            }
            if ops.len() > 4095 {
                return Err("Select fewer captions or increase the pause threshold.".into());
            }
        }
    }
    if let Some(d) = p.duration {
        ops.push(json!({"op":"setProject","props":{"duration":d-total}}));
    }
    Ok(format!(
        "Remove {total:.2}s across {} caption pauses on all tracks. Keep {keep:.2}s per pause.",
        gaps.len()
    ))
}
