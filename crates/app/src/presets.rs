//! Compact, deterministic recipe catalogue. The editor and agents get identical editable values.
use super::*;
const SWATCH: [(&str, &str, &str); 8] = [
    ("Wisteria", "#bea8ff", "#201639"),
    ("Solar", "#ffe642", "#2b1e0a"),
    ("Cove", "#72ffe4", "#072927"),
    ("Flame", "#ff8052", "#300e08"),
    ("Orchid", "#ff77bc", "#340f28"),
    ("Frost", "#77c8ff", "#0a2142"),
    ("Lichen", "#b9ff66", "#112403"),
    ("Porcelain", "#fff3db", "#2c2020"),
];
const LETTERS: [(&str, &str, u16, bool, f32); 8] = [
    ("Editorial", "Georgia", 400, true, 0.0),
    ("Poster", "Impact", 700, false, 0.03),
    ("Terminal", "Consolas", 700, false, 0.025),
    ("Wide", "Arial", 700, false, 0.12),
    ("Heavy", "Arial Black", 900, false, -0.035),
    ("Book", "Cambria", 400, false, 0.02),
    ("Humanist", "Segoe UI", 600, false, 0.01),
    ("Rush", "Trebuchet MS", 700, true, 0.04),
];
const GRADES: [(&str, [f64; 5]); 12] = [
    ("Amber", [0.025, 0.12, -0.18, 0.36, 0.28]),
    ("Nordic", [0.01, 0.14, -0.17, -0.32, 0.22]),
    ("Silver", [-0.04, 0.42, -1., 0., 0.5]),
    ("Ektar", [0.02, 0.14, 0.44, 0.12, 0.13]),
    ("Matte", [0.065, -0.12, -0.21, 0.065, 0.16]),
    ("Midnight", [-0.22, 0.19, -0.33, -0.45, 0.69]),
    ("Daydream", [0.15, -0.11, 0.02, 0.16, 0.12]),
    ("Desert", [0.025, 0.16, -0.48, 0.6, 0.3]),
    ("Glacial", [0.11, 0.09, -0.36, -0.41, 0.1]),
    ("Vintage", [-0.03, 0.03, -0.42, 0.26, 0.57]),
    ("Carbon", [-0.125, 0.5, -0.74, -0.06, 0.61]),
    ("Electric", [0.045, 0.32, 0.78, -0.02, 0.23]),
];
const MOVEMENT: [&str; 8] = [
    "Clean", "Grain", "Tape", "Prism", "Scan", "Poster", "Mosaic", "Mirror",
];
const TRANS: [&str; 12] = [
    "fade",
    "wipeLeft",
    "wipeRight",
    "wipeUp",
    "pushLeft",
    "pushRight",
    "zoom",
    "dip",
    "iris",
    "diamond",
    "blinds",
    "diagonal",
];
const EASING: [&str; 8] = [
    "linear",
    "in",
    "out",
    "inOut",
    "inQuart",
    "outQuart",
    "inOutQuart",
    "inExpo",
];
const TITLES: [(&str, &str, &str, f64, f64); 12] = [
    ("Chapter", "rise", "50%", 0.077, 0.),
    ("Opener", "grow", "42%", 0.106, 0.),
    ("Byline", "slideLeft", "83%", 0.055, 0.),
    ("Credits", "fade", "65%", 0.046, 0.),
    ("Impact", "pop", "50%", 0.138, 0.),
    ("Postcard", "drop", "22%", 0.071, -4.),
    ("Tag", "wipe", "76%", 0.047, 0.),
    ("Signal", "typewriter", "51%", 0.064, 0.),
    ("Signature", "letters", "73%", 0.075, -6.),
    ("Banner", "slideRight", "18%", 0.054, 0.),
    ("Reveal", "blur", "48%", 0.09, 0.),
    ("Statement", "words", "56%", 0.071, 0.),
];

fn picks(kind: &str) -> Res<&'static Vec<Value>> {
    static ALL: OnceLock<Value> = OnceLock::new();
    ALL.get_or_init(|| serde_json::from_str(include_str!("select.json")).unwrap())[kind]
        .as_array()
        .ok_or("Unknown Select category.".into())
}
fn pick(kind: &str, n: usize, width: u32) -> Res<Value> {
    let row = picks(kind)?
        .get(n.checked_sub(1536).ok_or("Unknown Select ID.")?)
        .ok_or("Unknown Select ID.")?;
    let mut props = row[2].clone();
    for field in ["size", "strokeWidth", "padding", "radius"] {
        if let Some(px) = props[field].as_f64() {
            props[field] = json!((px * width as f64 / 1280.).clamp(
                1.,
                if field == "strokeWidth" || field == "padding" {
                    400.
                } else {
                    2000.
                }
            ))
        }
    }
    if kind == "captions" {
        for field in [
            "design",
            "ornament",
            "energy",
            "plate",
            "weight",
            "tracking",
            "italic",
            "uppercase",
            "shadow",
            "stroke",
            "strokeWidth",
            "background",
            "radius",
            "padding",
            "maxWords",
            "align",
        ] {
            if props.get(field).is_none() {
                props[field] = Value::Null
            }
        }
    }
    if kind == "transitions" {
        props["matte"] = Value::Null;
        props["feather"] = Value::Null
    }
    if kind == "effects" {
        props["optics"] = Value::Null
    }
    Ok(json!({"id":n,"name":row[0],"base":row[1],"kind":kind,"props":props}))
}
pub fn item(kind: &str, n: usize, width: u32) -> Res<Value> {
    if n >= 1536 || kind.starts_with("select-") {
        return pick(kind.strip_prefix("select-").unwrap_or(kind), n, width);
    }
    if kind == "symbols" {
        let (name, group) = symbols().get(n).ok_or("Unknown 3D symbol.")?;
        return Ok(
            json!({"id":n,"kind":kind,"name":name,"base":group,"props":{"shape":"symbol","symbol":n,"name":name,"w":width/3,"h":width/3,"fill":"#b79aff","finish":"pearl","thickness":0.105,"yaw":-23,"tilt":-12}}),
        );
    }
    if n >= 768 || kind == "stickers" {
        return signature(kind, n, width);
    }
    let a = n % 12;
    let b = (n / 12 + a * 3 + 5) % 8;
    let c = (n / 96 + a * 5 + n / 12 % 8 + 4) % 8;
    let (swatch, accent, deep) = SWATCH[b];
    let (family, font, weight, italic, tracking) = LETTERS[c];
    let mut props = json!({"font":font,"weight":weight,"italic":italic,"tracking":tracking});
    let (base, name) = match kind {
        "captions" => {
            let styles = mica_draw::styles();
            let look = &styles[a];
            let id = look["id"].as_str().unwrap();
            props["style"] = json!(id);
            props["fill"] = json!(if a == 3 || a == 7 {
                deep
            } else if a == 1 || a == 6 {
                accent
            } else {
                "#ffffff"
            });
            props["highlight"] = json!(if a == 3 || a == 7 { "#ffffff" } else { accent });
            props["background"] = json!(match a {
                3 | 7 => accent,
                2 | 5 => deep,
                _ => "transparent",
            });
            props["stroke"] = json!(deep);
            props["strokeWidth"] = json!(if matches!(a, 0 | 4 | 6 | 8 | 10) {
                width as f64 * 0.0022
            } else {
                0.
            });
            props["maxWords"] = look["maxWords"].clone();
            props["uppercase"] = look["uppercase"].clone();
            let base = look["name"].as_str().unwrap();
            (base.to_string(), format!("{base} · {swatch} {family}"))
        }
        "effects" => {
            let (base, g) = GRADES[a];
            let amount = (b + 1) as f64 / 8.;
            props = json!({"brightness":g[0]*amount,"contrast":g[1]*amount,"saturation":g[2]*amount,"temperature":g[3]*amount,"vignette":g[4]*amount,
 "effect":(["none","grain","tape","rgbSplit","scanlines","poster","mosaic","mirror"][c]),"strength":amount});
            (
                base.into(),
                format!("{base} · {} {}%", MOVEMENT[c], (amount * 100.).round()),
            )
        }
        "transitions" => {
            let base = TRANS[a];
            let ease = EASING[c];
            let d = [0.16, 0.24, 0.32, 0.45, 0.6, 0.8, 1.2, 1.8][b];
            props = json!({"transition":{"type":base,"duration":d,"ease":ease}});
            (base.into(), format!("{base} · {ease} {d}s"))
        }
        "templates" => {
            let (base, entrance, y, size, rotation) = TITLES[a];
            props["fill"] = json!(if matches!(a, 2 | 6 | 9) { deep } else { accent });
            if matches!(a, 2 | 6 | 9) {
                props["background"] = json!(accent);
                props["padding"] = json!(width / 65);
                props["radius"] = json!(if a == 6 { 100 } else { 6 });
            }
            props["size"] = json!((width as f64 * size).max(1.));
            props["rotation"] = json!(rotation);
            props["y"] = json!(y);
            props["enter"] = json!({"type":entrance,"duration":0.65});
            props["exit"] = json!({"type":"fade","duration":0.35});
            props["shadow"] = json!("0 4 12 #00000066");
            (base.into(), format!("{base} · {swatch} {family}"))
        }
        _ => return Err("Choose captions, templates, effects or transitions.".into()),
    };
    match kind {
        "effects" => props["optics"] = Value::Null,
        "captions" | "templates" => {
            for key in ["design", "ornament", "plate"] {
                props[key] = Value::Null
            }
        }
        "transitions" => {
            props["matte"] = Value::Null;
            props["feather"] = Value::Null;
        }
        _ => {}
    }
    Ok(json!({"id":n,"kind":kind,"name":name,"base":base,"props":props}))
}
pub fn page(kind: &str, offset: usize, limit: usize, width: u32) -> Res<Value> {
    if let Some(k) = kind.strip_prefix("select-") {
        let count = picks(k)?.len();
        let list = (offset.min(count)..offset.saturating_add(limit.clamp(1, 96)).min(count))
            .map(|i| pick(k, 1536 + i, width))
            .collect::<Res<Vec<_>>>()?;
        return Ok(json!({"kind":kind,"total":count,"items":list}));
    }
    if kind == "symbols" {
        let count = symbols().len();
        let list = (offset.min(count)..offset.saturating_add(limit.clamp(1, 96)).min(count))
            .map(|i| item(kind, i, width))
            .collect::<Res<Vec<_>>>()?;
        return Ok(json!({"kind":kind,"total":count,"items":list}));
    }
    let classic = kind.starts_with("classic-");
    let kind = kind.strip_prefix("classic-").unwrap_or(kind);
    let list = (offset.min(768)..offset.saturating_add(limit.clamp(1, 96)).min(768))
        .map(|n| item(kind, n + if classic { 0 } else { 768 }, width))
        .collect::<Res<Vec<Value>>>()?;
    Ok(json!({"kind":kind,"total":768,"items":list}))
}
#[test]
fn catalogue() {
    for k in ["templates", "captions", "effects", "transitions"] {
        let mut unique = std::collections::HashSet::new();
        for n in 0..1536 {
            let mut props = item(k, n, 1280).unwrap()["props"].clone();
            assert!(unique.insert(props.to_string()));
            props["duration"] = json!(3.);
            props["type"] = match k {
                "templates" => {
                    props["text"] = json!("Title");
                    json!("text")
                }
                "captions" => {
                    props["words"] = json!([{"t":0,"w":"Test","d":1}]);
                    json!("captions")
                }
                _ => {
                    props["src"] = json!("media/pic.jpg");
                    json!("image")
                }
            };
            parse(
                &json!({"mica":1,"width":1280,"height":720,"tracks":[{"clips":[props]}]})
                    .to_string(),
            )
            .unwrap();
        }
    }
}

pub fn thumbnail(kind: &str, id: usize, phase: f32) -> Res<Vec<u8>> {
    if kind == "scene" {
        let p =
            parse(r##"{"mica":1,"width":640,"height":360,"background":"#171421","tracks":[]}"##)?;
        let plan = scene(
            &p,
            &json!({"id":id,"title":"Story","subtitle":"A NEW CHAPTER","duration":3}),
        )?;
        let sample = edit::apply(&p, &plan["ops"])?;
        return mica_draw::card(&sample, phase as f64 * 2.7, 240);
    }
    let meta = item(kind, id, 600)?;
    let mut clip = meta["props"].clone();
    clip["duration"] = json!(2.0);
    clip["y"] = json!("50%");
    if kind == "templates" {
        clip["type"] = json!("text");
        clip["text"] = if id < 768 {
            meta["base"].clone()
        } else {
            json!("Story")
        };
        clip["size"] = json!(76);
    } else if kind == "captions" {
        clip["type"] = json!("captions");
        clip["size"] = json!(72);
        clip["words"] = json!([{"w":"The","t":0,"d":0.5},{"w":"edit","t":0.5,"d":1.5}]);
    } else {
        if kind == "effects" || kind == "transitions" {
            let c: mica_core::project::Clip =
                serde_json::from_value(meta["props"].clone()).map_err(err)?;
            return mica_draw::swatch(include_bytes!("../../../starter/proof.png"), &c, phase);
        }
        if kind == "symbols" || kind == "stickers" {
            if kind == "symbols" {
                clip["yaw"] = json!(-23. + (phase - 0.56) * 240.);
            }
            clip["type"] = json!("shape");
            clip["w"] = json!(228);
            clip["h"] = json!(228);
            clip["x"] = json!("50%");
        } else {
            return Err("Use a text preset.".into());
        }
    }
    let p=parse(&json!({"mica":1,"width":600,"height":320,"background":"linear(140, #46435f, #20202e)","tracks":[{"clips":[clip]}]}).to_string())?;
    // A private scene keeps browsing styles from discarding the active video decoder.
    mica_draw::card(&p, phase as f64 * 1.42, 240)
}

use std::sync::OnceLock;
type Art = Vec<(String, String)>;
fn symbols() -> &'static Art {
    static NAMES: OnceLock<Art> = OnceLock::new();
    NAMES.get_or_init(|| serde_json::from_str(include_str!("../../draw/art/symbols.json")).unwrap())
}
fn illustrations() -> &'static Art {
    static NAMES: OnceLock<Art> = OnceLock::new();
    NAMES.get_or_init(|| serde_json::from_str(include_str!("../../draw/art/artwork.json")).unwrap())
}
fn labels(fx: bool) -> &'static Vec<String> {
    static FX: OnceLock<Vec<String>> = OnceLock::new();
    static WIPE: OnceLock<Vec<String>> = OnceLock::new();
    if fx {
        FX.get_or_init(|| serde_json::from_str(include_str!("../../draw/art/optics.json")).unwrap())
    } else {
        WIPE.get_or_init(|| {
            serde_json::from_str(include_str!("../../draw/art/wipes.json")).unwrap()
        })
    }
}
const DIRECTION: [&str; 16] = [
    "Bubble",
    "Brush",
    "Ticket",
    "Highlight",
    "Badge",
    "Pop",
    "Canopy",
    "Equalizer",
    "Offset",
    "Confetti",
    "Marker",
    "Hatch",
    "Cutout",
    "Soundbar",
    "Fold",
    "Halo",
];
fn heading(kind: &str, n: usize) -> Res<(String, String)> {
    let (art, topic) = &illustrations()[n];
    match kind {
        "stickers" => Ok((art.clone(), topic.clone())),
        "templates" | "captions" => Ok((art.clone(), DIRECTION[n % 16].to_string())),
        "transitions" | "effects" => {
            let group = &labels(kind == "effects")[n];
            let serial = labels(kind == "effects")[..=n]
                .iter()
                .filter(|x| x == &group)
                .count();
            let collection = if kind == "effects" {
                if n % 2 == 0 {
                    "Color LUT"
                } else {
                    "Lens"
                }
            } else {
                group
            };
            Ok((format!("{group} {serial:02}"), collection.into()))
        }
        _ => Err("Choose captions, templates, effects, transitions or stickers.".into()),
    }
}
pub fn index(kind: &str) -> Res<Value> {
    if let Some(k) = kind.strip_prefix("select-") {
        return Ok(Value::Array(
            picks(k)?
                .iter()
                .enumerate()
                .map(|(i, row)| json!([1536 + i, row[0], row[1]]))
                .collect(),
        ));
    }
    if kind == "symbols" {
        return Ok(Value::Array(
            symbols()
                .iter()
                .enumerate()
                .map(|(i, (s, g))| json!([i, s, g]))
                .collect(),
        ));
    }
    let legacy = kind.starts_with("classic-");
    let kind = kind.strip_prefix("classic-").unwrap_or(kind);
    let mut list = Vec::with_capacity(768);
    for n in 0..768 {
        if legacy {
            let it = item(kind, n, 1280)?;
            list.push(json!([n, it["name"], it["base"]]));
        } else {
            let (name, group) = heading(kind, n)?;
            list.push(json!([n + 768, name, group]));
        }
    }
    Ok(json!(list))
}
fn signature(kind: &str, id: usize, width: u32) -> Res<Value> {
    let Some(n) = id.checked_sub(768).filter(|n| *n < 768) else {
        return Err("Use 768 to 1535 for a design, or 0 to 767 for Classic.".into());
    };
    let (base, group) = heading(kind, n)?;
    let name = format!("{base} · {group}");
    let props = match kind {
        "stickers" => {
            json!({"shape":"sticker","ornament":n,"name":base,"w":width/5,"h":width/5,"enter":{"type":"pop","duration":0.28}})
        }
        "effects" => json!({"optics":n,"effect":"none","strength":if n%2==0{0.94}else{0.77}}),
        "transitions" => {
            json!({"matte":n,"feather":0.052,"transition":{"type":"matte","duration":0.82,"ease":"linear"}})
        }
        _ => {
            let cap = kind == "captions";
            let i = n % 16;
            let font = [
                "Arial Black",
                "Georgia",
                "Consolas",
                "Trebuchet MS",
                "Arial Black",
                "Impact",
                "Cambria",
                "Arial",
                "Verdana",
                "Trebuchet MS",
                "Segoe UI",
                "Impact",
                "Consolas",
                "Arial Black",
                "Segoe UI",
                "Georgia",
            ][i];
            let palette = [
                "#ffcf65", "#cbadff", "#77eadc", "#fd9db0", "#baf467", "#f9b04c", "#91d8ff",
                "#f4fa85", "#f28cd9", "#fbdbb1", "#9fc2ff", "#40ecda", "#f6876b", "#dfdaff",
                "#ffde70", "#ffffff",
            ];
            let accent = palette[(n * 11 + n / 16) % palette.len()];
            let mut q = json!({"design":n,"energy":1.0,"font":font,"weight":if matches!(i,1|6|15){500}else{800},
                "fill":"#ffffff","highlight":accent,"background":"transparent","stroke":"#0b0b18",
                "strokeWidth":width as f32*0.0017,"tracking":if matches!(i,6|12){0.09}else{-0.014},
                "italic":matches!(i,1|3|6|15),"uppercase":matches!(i,0|2|5|7|8|11|12|13),
                "plate":(["#201837e8","#1e2332f2","#191b2dff","#41367ee6","#1d212df9","#42263cff","#0d1826ff","#15151dff","#182c32ef","#172239eb","#642240da","#282041dc","#181818f5","#171823ff","#173147ee","#141821ee"][i])});
            if n < 6 || matches!(i, 0 | 2 | 4 | 5 | 8 | 9 | 14) {
                q["ornament"] = json!(n)
            } else {
                q["ornament"] = Value::Null
            }
            if cap {
                q["style"] = json!("pulse");
                q["maxWords"] = json!([3, 5, 4, 4, 2, 1, 6, 3, 4, 3, 5, 2, 4, 3, 5, 3][i]);
            } else {
                q["y"] = json!(
                    [
                        "50%", "44%", "75%", "32%", "46%", "48%", "62%", "43%", "50%", "34%",
                        "73%", "54%", "42%", "28%", "74%", "47%"
                    ][i]
                );
                q["size"] = json!((width as f64
                    * [
                        0.065, 0.081, 0.047, 0.071, 0.055, 0.094, 0.062, 0.070, 0.06, 0.077, 0.047,
                        0.082, 0.06, 0.053, 0.051, 0.078
                    ][i])
                    .max(1.));
                q["exit"] = json!({"type":"fade","duration":0.22});
            }
            q
        }
    };
    Ok(json!({"kind":kind,"id":id,"base":base,"name":name,"group":group,"props":props}))
}

#[test]
fn proof_sheets() {
    // Use identical copy and source pixels. Exercise multiple moments, without
    // encoding names or identifiers into the rendered comparisons.
    use std::{
        collections::{hash_map::DefaultHasher, HashSet},
        hash::{Hash, Hasher},
    };
    for k in [
        "effects",
        "transitions",
        "templates",
        "captions",
        "stickers",
        "scene",
    ] {
        let mut seen = HashSet::new();
        for n in 768..1536 {
            let mut h = DefaultHasher::new();
            let phases: &[f32] = if matches!(k, "effects" | "stickers") {
                &[0.5]
            } else {
                &[0.12, 0.41, 0.72]
            };
            for &f in phases {
                let png = thumbnail(k, n, f).unwrap_or_else(|e| panic!("{k} #{n} {e}"));
                let img = tiny_skia::Pixmap::decode_png(&png).unwrap();
                // Strip the bottom 3 bits before comparison.
                img.data()
                    .iter()
                    .map(|b| b >> 3)
                    .collect::<Vec<_>>()
                    .hash(&mut h);
            }
            assert!(seen.insert(h.finish()), "duplicate rendered {k} #{n}");
        }
        eprintln!("{k}: {} distinct previews", seen.len());
    }
}

// Insert a complete, editable scene. Scene ops are identical for a graphical
// edit and an agent plan. Keep all generated IDs local to this transaction.
pub fn scene(p: &Project, request: &Value) -> Res<Value> {
    let n = request["id"]
        .as_u64()
        .filter(|n| (768..1552).contains(n))
        .ok_or("Use a template ID from 768 to 1551.")? as usize;
    let descriptor = item("templates", n, p.width)?;
    let mut heading = descriptor["props"].clone();
    let ink = heading["highlight"].clone();
    let (w, h) = (p.width as f64, p.height as f64);
    let start = request["t"].as_f64().unwrap_or(0.);
    let span = request["duration"].as_f64().unwrap_or(4.);
    if !(0.8..=120.).contains(&span) || start < 0. || start + span > 86400. {
        return Err("Choose a duration of 0.8 to 120 seconds inside the timeline.".into());
    }
    let subtitle = request["subtitle"].as_str().unwrap_or("A NEW CHAPTER");
    let copy = request["title"]
        .as_str()
        .filter(|t| !t.is_empty())
        .unwrap_or(descriptor["base"].as_str().unwrap());
    let prefix = nonce();
    let mut ops = vec![];
    let mut add = |label: &str, mut clip: Value, dt: f64| {
        let track = format!("scene-{}-{}", prefix, ops.len());
        let id = format!("piece-{track}");
        clip["start"] = json!(start + dt * span);
        clip["duration"] = json!(span * (1. - dt));
        clip["id"] = json!(id);
        clip["exit"] = json!({"type":"fade","duration":0.23});
        ops.push(json!({"op":"addTrack","id":track,"name":label}));
        ops.push(json!({"op":"add","track":track,"clip":clip}));
        id
    };
    if n >= 1536 {
        let row = &picks("templates")?[n - 1536];
        let mut obj = row[4].clone();
        obj["type"] = json!("shape");
        let s = w.min(h);
        if let Some(side) = obj
            .as_object_mut()
            .unwrap()
            .remove("side")
            .and_then(|v| v.as_f64())
        {
            obj["w"] = json!(s * side);
            obj["h"] = obj["w"].clone();
        }
        if let Some(spin) = obj
            .as_object_mut()
            .unwrap()
            .remove("spin")
            .and_then(|v| v.as_f64())
        {
            obj["keys"] = json!({"yaw":[{"t":0,"v":-26},{"t":span,"v":spin,"ease":"inOut"}]});
        }
        add(
            "Backdrop",
            json!({"type":"shape","shape":"rect","fill":row[3],"opacity":if request["overlay"]==true{0.64}else{1.},"w":"100%","h":"100%"}),
            0.,
        );
        add("Accent", obj, 0.);
        let x = heading.get("x").cloned().unwrap_or(json!("50%"));
        let y = heading["y"]
            .as_str()
            .and_then(|s| s.trim_end_matches('%').parse::<f64>().ok())
            .unwrap_or(45.);
        let width = if x == json!("50%") { 0.83 } else { 0.49 };
        let fs = heading["size"]
            .as_f64()
            .unwrap_or(60.)
            .min(w * width / (copy.chars().count().max(4) as f64 * 0.71))
            .min(h * 0.16)
            .max(1.);
        heading["type"] = json!("text");
        heading["text"] = json!(copy);
        heading["size"] = json!(fs);
        heading["w"] = json!(w * width * 1.09);
        let main = add("Headline", heading, 0.07);
        if !subtitle.is_empty() {
            add(
                "Subtitle",
                json!({"type":"text","text":subtitle,"x":x,"y":h*(y/100.+0.145),"size":(s*0.036).min(w*width/subtitle.chars().count().max(3) as f64).max(1.),"fill":row[5],"tracking":0.16,"uppercase":true,"enter":{"type":"letters","duration":0.38}}),
                0.19,
            );
        }
        if p.duration.is_some_and(|t| t < start + span) {
            ops.push(json!({"op":"setProject","props":{"duration":start+span}}))
        }
        edit::apply(p, &json!(&ops))?;
        return Ok(json!({"ops":ops,"id":main,"label":descriptor["name"]}));
    }
    let (_, topic) = &illustrations()[n - 768];
    let night = match topic.as_str() {
        "Food & Drink" => "#4d2435",
        "Animals & Nature" => "#103930",
        "Activities" => "#341e55",
        "Travel & Places" => "#1e3657",
        "Objects" => "#22303f",
        _ => "#452036",
    };
    let accent = ink.as_str().unwrap_or("#b5a1ff");
    let horizontal = w / h > 1.15;
    let side = if horizontal {
        match n % 5 {
            1 | 2 => 1.,
            3 | 4 => -1.,
            _ => 0.,
        }
    } else {
        0.
    };
    let cy = if side == 0. { 0.59 } else { 0.46 };
    let cx = 0.5 - side * 0.172;
    let title_size = (if side == 0. { 0.083 } else { 0.061 } * w).min(h * 0.135);
    let title_width = if side == 0. { 0.85 * w } else { 0.53 * w };
    let size = title_size
        .min(title_width / (copy.chars().count().max(3) as f64 * 0.69))
        .max(1.);
    let radius = if side == 0. {
        (h * 0.31).min(w * 0.55)
    } else {
        (w * 0.27).min(h * 0.58)
    };
    let x = w * (0.5 + side * 0.255);
    let y = h * if side == 0. { 0.26 } else { 0.5 };
    let alpha = if request["overlay"] == true { 0.64 } else { 1. };
    let bg = format!("linear({}, {}, #0b0e19)", (n * 137) % 360, night);
    add(
        "Backdrop",
        json!({"type":"shape","shape":"rect","w":"100%","h":"100%","name":descriptor["base"],"fill":bg,"opacity":alpha,"transition":{"type":"matte","duration":(span*0.17).min(0.7),"ease":"out"},"matte":n-768}),
        0.,
    );
    let glint = format!("{accent}88");
    let twist = if n % 2 == 0 { 33 } else { -28 };
    add(
        "Accent",
        json!({"type":"shape","name":"Orbit","x":x,"y":y,"w":radius*1.34,"h":radius*1.34,
        "shape":if n%3==0{"polygon"}else{"ellipse"},"points":n%6+3,"fill":"transparent","stroke":glint,
        "strokeWidth":(w*0.002).max(1.),"keys":{"scale":[{"t":0,"v":0.05},{"t":span*0.24,"v":1.0,"ease":"outBack"},{"t":span*0.9,"v":0.92}],
        "rotation":[{"t":0,"v":twist},{"t":span,"v":-twist}]}}),
        0.015,
    );
    add(
        "Artwork",
        json!({"type":"shape","shape":"sticker","name":descriptor["base"],"w":radius,"h":radius,
        "x":x,"ornament":n-768,"enter":{"type":"grow","duration":0.38,"ease":"outBack"},
        "keys":{"rotation":[{"t":0,"v":-twist},{"t":0.31,"v":5},{"t":span*0.9,"v":-5}],
        "y":[{"t":0,"v":y+radius*0.22},{"t":span*0.17,"v":y,"ease":"out"},{"t":span*0.6,"v":y-radius*0.067},{"t":span*0.9,"v":y}]}}),
        0.04,
    );
    heading["type"] = json!("text");
    heading["text"] = json!(copy);
    heading["size"] = json!(size);
    heading["w"] = json!(title_width);
    heading["ornament"] = Value::Null;
    heading["x"] = json!(cx * w);
    heading["y"] = json!(cy * h);
    let main = add("Headline", heading, 0.115);
    if !subtitle.is_empty() {
        add(
            "Subtitle",
            json!({"type":"text","text":subtitle,"x":cx*w,"y":cy*h+size*1.18+h*0.042,
            "w":title_width,"size":(w*0.027).min(title_width/(subtitle.chars().count().max(8) as f64*0.87)).max(1.),
            "fill":accent,"uppercase":true,"tracking":0.16,"font":"Segoe UI","weight":600,"enter":{"type":"letters","duration":(span*0.22).min(0.7)}}),
            0.21,
        );
    }
    if p.duration.is_some_and(|d| d < start + span) {
        ops.push(json!({"op":"setProject","props":{"duration":start+span}}))
    }
    edit::apply(p, &json!(&ops))?;
    Ok(json!({"ops":ops,"id":main,"label":descriptor["name"]}))
}
#[test]
fn scene_is_editable() {
    let p = parse(r#"{"mica":1,"width":720,"height":1280,"tracks":[]}"#).unwrap();
    let plan = scene(
        &p,
        &json!({"id":783,"title":"Night train","subtitle":"In transit","t":1}),
    )
    .unwrap();
    let project = edit::apply(&p, &plan["ops"]).unwrap();
    assert_eq!(project.tracks.len(), 5);
    assert_eq!(project.length(), 5.);
    assert!(mica_draw::card(&project, 2.5, 210).unwrap().len() > 300);
}

#[test]
fn select_proofs() {
    for k in [
        "captions",
        "templates",
        "scene",
        "transitions",
        "effects",
        "symbols",
    ] {
        let mut set = std::collections::HashSet::new();
        for id in if k == "symbols" { 0..972 } else { 1536..1552 } {
            let pic = thumbnail(k, id, 0.56).unwrap_or_else(|e| panic!("{k} #{id} {e}"));
            let data = tiny_skia::Pixmap::decode_png(&pic).unwrap();
            assert!(
                set.insert(
                    data.data()
                        .iter()
                        .step_by(13)
                        .map(|p| p >> 3)
                        .collect::<Vec<_>>()
                ),
                "duplicate {k} {id}"
            );
        }
        eprintln!("{} {k} distinct previews", set.len());
    }
}
#[test]
fn lettering_is_three_dimensional() {
    let mut p=parse(r#"{"mica":1,"width":640,"height":360,"tracks":[{"clips":[{"type":"shape","shape":"lettering","duration":1,"w":490,"h":490,"lettering":"OASIS","tilt":-10,"yaw":10}]}]}"#).unwrap();
    let a = mica_draw::card(&p, 0., 360).unwrap();
    p.tracks[0].clips[0].yaw = Some(75.);
    let b = mica_draw::card(&p, 0., 360).unwrap();
    assert_ne!(a, b);
}
