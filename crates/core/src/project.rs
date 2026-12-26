//! Mica timeline model. Media times are seconds, distances are canvas pixels or percentages.
use crate::anim;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};

pub const KINDS: &[&str] = &[
    "image", "video", "audio", "text", "captions", "shape", "chart", "number",
];
pub const MOVES: &[&str] = &[
    "none",
    "fade",
    "rise",
    "drop",
    "slideLeft",
    "slideRight",
    "grow",
    "shrink",
    "pop",
    "wipe",
    "blur",
    "typewriter",
    "words",
    "letters",
];
pub const TRANSITIONS: &[&str] = &[
    "matte",
    "fade",
    "dip",
    "wipeLeft",
    "wipeRight",
    "wipeUp",
    "pushLeft",
    "pushRight",
    "zoom",
    "iris",
    "diamond",
    "blinds",
    "diagonal",
    "pageTurn",
    "filmGate",
    "clockwork",
    "inkWash",
    "whirlpool",
    "glassTiles",
    "burnLine",
    "lightLeak",
    "tunnel",
    "concertina",
    "ripplePool",
    "shutter",
    "broadcast",
    "ribbonCut",
    "newsprint",
    "zipper",
];
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Project {
    pub mica: u32,
    #[serde(default)]
    pub name: String,
    pub width: u32,
    pub height: u32,
    #[serde(default = "rate")]
    pub fps: f64,
    #[serde(default = "background")]
    pub background: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration: Option<f64>,
    #[serde(default)]
    pub tracks: Vec<Track>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub markers: Vec<Marker>,
    #[serde(default)]
    pub credits: BTreeMap<String, Credit>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Marker {
    pub t: f64,
    pub label: String,
}
fn rate() -> f64 {
    24.0
}
fn background() -> String {
    "#101116".into()
}
fn curve() -> String {
    "inOut".into()
}

#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Track {
    pub id: String,
    pub name: String,
    pub clips: Vec<Clip>,
    pub muted: bool,
    pub hidden: bool,
    pub locked: bool,
}
#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Credit {
    pub source: String,
    pub page: String,
    pub author: String,
    pub title: String,
    pub license: String,
    pub license_url: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Len {
    Text(String),
    Px(f32),
}
impl Len {
    pub fn px(&self, extent: f32) -> f32 {
        match self {
            Self::Px(x) => *x,
            Self::Text(s) => {
                let s = s.trim();
                let n = s
                    .trim_end_matches('%')
                    .trim_end_matches("px")
                    .trim()
                    .parse::<f32>()
                    .unwrap_or(0.);
                if s.ends_with('%') {
                    extent * n * 0.01
                } else {
                    n
                }
            }
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Key {
    pub v: Len,
    pub t: f64,
    #[serde(default = "curve")]
    pub ease: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Move {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ease: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Word {
    pub w: String,
    pub t: f64,
    pub d: f64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Datum {
    pub value: f64,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Ty {
    Num(f64, f64),
    Bool,
    Len,
    Str,
    Paint,
    Words,
    Data,
    One(&'static [&'static str]),
    Move(&'static [&'static str]),
}
pub struct Field {
    pub name: &'static str,
    pub doc: &'static str,
    pub ty: Ty,
    pub on: &'static [&'static str],
    pub animates: bool,
}
impl Field {
    pub fn applies_to(&self, k: &str) -> bool {
        self.on.contains(&k)
    }
}
const VIS: &[&str] = &[
    "video", "image", "text", "captions", "shape", "chart", "number",
];
const TYPE: &[&str] = &["text", "captions", "number", "chart"];
const ART: &[&str] = &["text", "captions", "number", "chart", "shape"];
const MEDIA: &[&str] = &["image", "video"];
const SOUND: &[&str] = &["video", "audio"];
const SHAPE: &[&str] = &["shape"];
const CAP: &[&str] = &["captions"];
const NUM: &[&str] = &["number"];

// Each declaration emits both a typed field and the corresponding inspector metadata.
macro_rules! properties {
 ($($field:ident : $rust:ty, $json:literal, $spec:expr,$kinds:expr,$motion:literal,$help:literal;)*)=>{
 #[derive(Default,Clone,Debug,PartialEq,Serialize,Deserialize)]
 #[serde(default,deny_unknown_fields)]
 pub struct Clip {
  pub id:String, #[serde(rename="type")]pub kind:String, pub start:f64, pub duration:f64,
  #[serde(skip_serializing_if="BTreeMap::is_empty")]pub keys:BTreeMap<String,Vec<Key>>,
  $(#[serde(rename=$json,skip_serializing_if="Option::is_none")]pub $field:Option<$rust>,)*
 }
 pub const FIELDS:&[Field]=&[$(Field{name:$json,ty:$spec,on:$kinds,animates:$motion,doc:$help},)*];
 }}
use Ty::{Num, One};
properties! {
 name:String,"name",Ty::Str,KINDS,false,"Timeline label";
 hidden:bool,"hidden",Ty::Bool,KINDS,false,"Exclude from output";
 x:Len,"x",Ty::Len,VIS,true,"Anchor position from left";
 y:Len,"y",Ty::Len,VIS,true,"Anchor position from top";
 w:Len,"w",Ty::Len,VIS,true,"Frame or text box width";
 h:Len,"h",Ty::Len,VIS,true,"Frame height";
 anchor:String,"anchor",One(&["center","top","bottom","left","right","topLeft","bottomLeft","topRight","bottomRight"]),VIS,false,"Origin";
 scale:f32,"scale",Num(0.,50.),VIS,true,"Zoom factor";
 rotation:f32,"rotation",Num(-36000.,36000.),VIS,true,"Clockwise degrees";
 opacity:f32,"opacity",Num(0.,1.),VIS,true,"Visible fraction";
 blend:String,"blend",One(&["normal","screen","multiply","overlay","add","softLight"]),VIS,false,"Composite mode";
 blur:f32,"blur",Num(0.,200.),VIS,true,"Blur in pixels";
 shadow:String,"shadow",Ty::Str,VIS,false,"Offset X Y, softness, colour";
 radius:f32,"radius",Num(0.,4000.),VIS,true,"Corner radius";
 enter:Move,"enter",Ty::Move(MOVES),VIS,false,"Animate on";
 exit:Move,"exit",Ty::Move(MOVES),VIS,false,"Animate off";
 transition:Move,"transition",Ty::Move(TRANSITIONS),VIS,false,"Blend adjacent shots";
 matte:u16,"matte",Num(0.,767.),VIS,false,"Reveal field index";
 feather:f32,"feather",Num(0.,0.5),VIS,true,"Feather the reveal boundary";
 optics:u16,"optics",Num(0.,767.),MEDIA,false,"Colour transform or spatial lens";
 design:u16,"design",Num(0.,767.),&["text","captions"],false,"Typography score";
 ornament:u16,"ornament",Num(0.,767.),&["text","captions","shape"],false,"Illustration index";
 energy:f32,"energy",Num(0.,2.),&["text","captions"],true,"Motion amplitude";
 plate:String,"plate",Ty::Paint,&["text","captions"],false,"Graphic plate colour";
 text:String,"text",Ty::Str,&["text"],false,"Title copy";
 font:String,"font",Ty::Str,TYPE,false,"Family installed on this computer";
 size:f32,"size",Num(1.,2000.),TYPE,true,"Text size in pixels";
 weight:u16,"weight",Num(100.,900.),TYPE,false,"Font weight";
 italic:bool,"italic",Ty::Bool,TYPE,false,"Italic";
 align:String,"align",One(&["left","center","right"]),TYPE,false,"Text alignment";
 line_height:f32,"lineHeight",Num(0.5,4.),TYPE,false,"Leading multiplier";
 tracking:f32,"tracking",Num(-0.5,2.),TYPE,false,"Spacing in em";
 uppercase:bool,"uppercase",Ty::Bool,TYPE,false,"All capitals";
 highlight:String,"highlight",Ty::Paint,TYPE,false,"Accent colour";
 fill:String,"fill",Ty::Paint,ART,false,"Surface colour";
 stroke:String,"stroke",Ty::Paint,ART,false,"Outline colour";
 stroke_width:f32,"strokeWidth",Num(0.,400.),ART,true,"Outline thickness";
 background:String,"background",Ty::Paint,TYPE,false,"Text plate";
 padding:f32,"padding",Num(0.,400.),TYPE,false,"Inset";
 shape:String,"shape",One(&["rect","ellipse","line","polygon","star","path","cube","gem","pyramid","prism","torus","knot","sphere","helix","cylinder","cone","ribbon","wave","capsule","mesh","sticker","symbol","lettering"]),SHAPE,false,"Geometry";
 lettering:String,"lettering",Ty::Str,SHAPE,false,"3D title up to 48 characters";
 typeface:String,"typeface",Ty::Str,SHAPE,false,"3D font family";
 symbol:u16,"symbol",Num(0.,971.),SHAPE,false,"Phosphor silhouette";
 thickness:f32,"thickness",Num(0.01,0.6),SHAPE,true,"Extrusion as a fraction of model width";
 rim:f32,"rim",Num(0.,2.),SHAPE,true,"Edge light intensity";
 model:String,"model",Ty::Str,SHAPE,false,"Embedded Wavefront OBJ geometry";
 depth:f32,"depth",Num(0.05,3.),SHAPE,true,"Model depth";
 lens:f32,"lens",Num(2.,18.),SHAPE,true,"Camera distance";
 light:f32,"light",Num(-3600.,3600.),SHAPE,true,"Light angle";
 finish:String,"finish",One(&["satin","chrome","clay","toon","wire","neon","pearl","gold","obsidian","copper"]),SHAPE,false,"Surface shading";
 path:String,"path",Ty::Str,SHAPE,false,"Outline path";
 tilt:f32,"tilt",Num(-3600.,3600.),SHAPE,true,"Pitch in degrees";
 yaw:f32,"yaw",Num(-3600.,3600.),SHAPE,true,"Yaw in degrees";
 points:u32,"points",Num(3.,64.),SHAPE,false,"Vertices";
 draw:f32,"draw",Num(0.,1.),SHAPE,true,"Reveal";
 src:String,"src",Ty::Str,&["audio","image","video"],false,"Relative media path";
 key_color:String,"keyColor",Ty::Paint,MEDIA,false,"Color to remove";
 tolerance:f32,"tolerance",Num(0.,1.),MEDIA,true,"Key tolerance";
 softness:f32,"softness",Num(0.,1.),MEDIA,true,"Key softness";
 despill:f32,"despill",Num(0.,1.),MEDIA,true,"Reduce reflected key color";
 mask:String,"mask",One(&["off","circle","rectangle","split","stripe","diamond","heart","star"]),MEDIA,false,"Source mask";
 mask_x:f32,"maskX",Num(-1.,2.),MEDIA,true,"Horizontal mask center";
 mask_y:f32,"maskY",Num(-1.,2.),MEDIA,true,"Vertical mask center";
 mask_w:f32,"maskWidth",Num(0.001,4.),MEDIA,true,"Width as a fraction of source";
 mask_h:f32,"maskHeight",Num(0.001,4.),MEDIA,true,"Height as a fraction of source";
 mask_angle:f32,"maskAngle",Num(-3600.,3600.),MEDIA,true,"Mask angle in degrees";
 mask_soft:f32,"maskSoft",Num(0.,1.),MEDIA,true,"Mask feather";
 invert:bool,"invert",Ty::Bool,MEDIA,false,"Invert mask";
 flip_x:bool,"flipX",Ty::Bool,MEDIA,false,"Reflect horizontally";
 flip_y:bool,"flipY",Ty::Bool,MEDIA,false,"Reflect vertically";
 lut:String,"lut",Ty::Str,MEDIA,false,"Embedded RGB lookup table";
 lut_name:String,"lutName",Ty::Str,MEDIA,false,"Color profile credit";
 mix:f32,"mix",Num(0.,1.),MEDIA,true,"Color profile amount";
 fit:String,"fit",One(&["cover","contain","fill","blur"]),MEDIA,false,"Resize mode";
 focus_x:f32,"focusX",Num(0.,1.),MEDIA,true,"Subject horizontal position";
 focus_y:f32,"focusY",Num(0.,1.),MEDIA,true,"Subject vertical position";
 trim:f64,"trim",Num(0.,1e7),SOUND,false,"Source offset in seconds";
 speed:f64,"speed",Num(0.1,16.),SOUND,false,"Playback multiplier";
 r#loop:bool,"loop",Ty::Bool,SOUND,false,"Repeat source";
 effect:String,"effect",One(&["none","grain","mosaic","rgbSplit","tape","scanlines","poster","negative","mirror","bloom","highpass","tiltShift","halation","blueprint","engraving","thermal","charcoal","dotMatrix","solar","prism","streaks","redOnly","emboss","rainGlass","crossfire"]),MEDIA,false,"Finishing effect";
 strength:f32,"strength",Num(0.,1.),MEDIA,true,"Finishing effect amount";
 brightness:f32,"brightness",Num(-1.,1.),MEDIA,true,"Brightness";
 contrast:f32,"contrast",Num(-1.,1.),MEDIA,true,"Contrast";
 saturation:f32,"saturation",Num(-1.,1.),MEDIA,true,"Saturation";
 temperature:f32,"temperature",Num(-1.,1.),MEDIA,true,"Warmth";
 vignette:f32,"vignette",Num(0.,1.),MEDIA,true,"Edge darkening";
 volume:f32,"volume",Num(0.,4.),SOUND,true,"Gain multiplier";
 fade_in:f64,"fadeIn",Num(0.,600.),SOUND,false,"Fade in seconds";
 fade_out:f64,"fadeOut",Num(0.,600.),SOUND,false,"Fade out seconds";
 duck:bool,"duck",Ty::Bool,SOUND,false,"Duck under dialog";
 words:Vec<Word>,"words",Ty::Words,CAP,false,"Word, local time and duration";
 cadence:String,"cadence",One(&["default","stomp","drift","ticker","springboard","flipbook","pendulum","reel","focus","stutter","pulseLine","crawl","stair","flutter","wave","slam","breathe"]),CAP,false,"Word choreography";
 style:String,"style",Ty::Str,CAP,false,"Caption preset";
 max_words:u32,"maxWords",Num(1.,20.),CAP,false,"Words per phrase";
 chart:String,"chart",One(&["bar","line","column","donut"]),&["chart"],false,"Chart appearance";
 data:Vec<Datum>,"data",Ty::Data,&["chart"],false,"Series of labelled values";
 from:f64,"from",Num(-1e15,1e15),NUM,false,"Initial value";
 to:f64,"to",Num(-1e15,1e15),NUM,false,"Final value";
 decimals:u32,"decimals",Num(0.,8.),NUM,false,"Precision";
 prefix:String,"prefix",Ty::Str,NUM,false,"Before value";
 suffix:String,"suffix",Ty::Str,NUM,false,"After value";
}

impl Clip {
    pub fn end(&self) -> f64 {
        self.start + self.duration
    }
    pub fn has_picture(&self) -> bool {
        VIS.contains(&self.kind.as_str()) && !self.hidden.unwrap_or(false)
    }
    pub fn has_sound(&self) -> bool {
        SOUND.contains(&self.kind.as_str())
    }
    pub fn at(
        &self,
        property: &str,
        t: f64,
        fixed: Option<f32>,
        fallback: f32,
        extent: f32,
    ) -> f32 {
        let Some(ks) = self.keys.get(property).filter(|ks| !ks.is_empty()) else {
            return fixed.unwrap_or(fallback);
        };
        let n = ks.partition_point(|k| k.t <= t);
        let a = &ks[n.saturating_sub(1)];
        let x = a.v.px(extent);
        if n == 0 || n == ks.len() {
            return x;
        }
        let b = &ks[n];
        x + anim::ease(&b.ease, ((t - a.t) / (b.t - a.t)) as f32) * (b.v.px(extent) - x)
    }
}
#[derive(Serialize, Debug, Clone)]
pub struct Issue {
    pub path: String,
    pub problem: String,
    pub fix: String,
}
fn issue(path: impl Into<String>, problem: impl Into<String>) -> Issue {
    Issue {
        path: path.into(),
        problem: problem.into(),
        fix: String::new(),
    }
}
impl Project {
    pub fn length(&self) -> f64 {
        self.duration.unwrap_or_else(|| {
            self.tracks
                .iter()
                .flat_map(|tr| &tr.clips)
                .map(Clip::end)
                .fold(0., f64::max)
        })
    }
    pub fn frames(&self) -> u64 {
        (self.length() * self.fps - 1e-8).ceil() as u64
    }
    pub fn find(&self, id: &str) -> Option<(usize, usize)> {
        self.tracks
            .iter()
            .enumerate()
            .find_map(|(i, tr)| tr.clips.iter().position(|c| c.id == id).map(|j| (i, j)))
    }
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("valid timeline")
    }
    pub fn parse(raw: &str) -> Result<Self, Vec<Issue>> {
        let mut p: Self = serde_json::from_str(raw.trim_start_matches('\u{feff}'))
            .map_err(|e| vec![issue("document", e.to_string())])?;
        let mut errors = Vec::new();
        if p.markers.len() > 4096
            || p.markers
                .iter()
                .any(|m| !(0.0..=86400.).contains(&m.t) || m.label.len() > 256)
        {
            errors.push(issue(
                "markers",
                "Use up to 4096 markers with a time and a short label",
            ));
        }
        p.markers.sort_by(|a, b| a.t.total_cmp(&b.t));
        if p.mica != 1 {
            errors.push(issue("version", "Expected version 1"))
        }
        if ![p.width, p.height]
            .iter()
            .all(|n| (16..=7680).contains(n) && n % 2 == 0)
        {
            errors.push(issue("canvas", "Use even dimensions from 16 to 7680"))
        }
        if !(1.0..=120.).contains(&p.fps) {
            errors.push(issue("fps", "Use 1 to 120 fps"))
        }
        if p.duration.is_some_and(|d| !(0.001..=86400.).contains(&d)) {
            errors.push(issue("duration", "Choose a duration up to 24 hours"))
        }
        if crate::paint::parse(&p.background).is_none() {
            errors.push(issue("background", "Unknown colour"))
        }
        let mut ids = HashSet::new();
        for tr in &p.tracks {
            for id in std::iter::once(&tr.id).chain(tr.clips.iter().map(|c| &c.id)) {
                if !id.is_empty() && !ids.insert(id.clone()) {
                    errors.push(issue("id", format!("Duplicate ID {id}")))
                }
            }
        }
        let mut next = 0;
        let mut assign = |id: &mut String, kind: &str| {
            if id.is_empty() {
                loop {
                    next += 1;
                    *id = format!("{kind}{next}");
                    if ids.insert(id.clone()) {
                        break;
                    }
                }
            }
        };
        for tr in &mut p.tracks {
            assign(&mut tr.id, "track");
            for c in &mut tr.clips {
                assign(&mut c.id, &c.kind);
                let mut bad =
                    |key: &str, msg: &str| errors.push(issue(format!("{}.{}", c.id, key), msg));
                if !KINDS.contains(&c.kind.as_str()) {
                    bad("type", "Unsupported layer type")
                }
                if c.start < 0. || c.duration < 0.001 || c.end() > 86400.001 {
                    bad("duration", "Clips must fit in a day and last at least 1 ms")
                }
                let fields = serde_json::to_value(&*c).unwrap_or_default();
                if c.lettering.as_ref().is_some_and(|s| s.chars().count() > 48) {
                    bad("lettering", "3D titles are limited to 48 characters.")
                }
                if c.lut.as_ref().is_some_and(|s| {
                    s.len() != 17 * 17 * 17 * 6 || !s.bytes().all(|b| b.is_ascii_hexdigit())
                }) {
                    bad("lut", "Invalid embedded color profile.")
                }
                if c.model.as_ref().is_some_and(|s| s.len() > 2_000_000) {
                    bad("model", "Mesh data exceeds 2 MB");
                }
                let missing = match c.kind.as_str() {
                    "video" | "audio" | "image" => c.src.as_deref().is_none_or(str::is_empty),
                    "captions" => c.words.is_none(),
                    "number" => c.to.is_none(),
                    "text" => c.text.is_none(),
                    "chart" => c.data.is_none(),
                    _ => false,
                };
                if missing {
                    bad(
                        "content",
                        "A required property is missing for this clip type",
                    )
                }
                for f in FIELDS {
                    if let Some(v) = fields.get(f.name) {
                        if !f.applies_to(&c.kind) || !f.ty.accept(v) {
                            bad(f.name, &format!("Invalid {} on {} clip", f.name, c.kind))
                        }
                    }
                }
                for (name, list) in &c.keys {
                    let Some(f) = FIELDS
                        .iter()
                        .find(|f| f.name == name && f.animates && f.applies_to(&c.kind))
                    else {
                        bad(name, "Cannot keyframe this field");
                        continue;
                    };
                    if list.is_empty()
                        || list.windows(2).any(|w| w[0].t > w[1].t)
                        || list.iter().any(|k| {
                            !anim::is_ease(&k.ease) || !f.ty.accept(&serde_json::json!(k.v))
                        })
                    {
                        bad(name, "Check ordering, values and easing of keyframes")
                    }
                }
            }
        }
        if errors.is_empty() {
            Ok(p)
        } else {
            Err(errors)
        }
    }
}
impl Ty {
    fn accept(self, v: &Value) -> bool {
        match self {
            Num(lo, hi) => v.as_f64().is_some_and(|n| (lo..=hi).contains(&n)),
            One(options) => options.contains(&v.as_str().unwrap_or("")),
            Ty::Len => v
                .as_f64()
                .or_else(|| {
                    let s = v.as_str()?.trim();
                    s.strip_suffix('%')
                        .or_else(|| s.strip_suffix("px"))
                        .unwrap_or(s)
                        .parse()
                        .ok()
                })
                .is_some_and(|n| n.abs() <= 100000.),
            Ty::Paint => v.as_str().and_then(crate::paint::parse).is_some(),
            Ty::Move(options) => {
                options.contains(&v["type"].as_str().unwrap_or(""))
                    && v["duration"]
                        .as_f64()
                        .is_none_or(|x| (0.0..=60.).contains(&x))
                    && v["ease"].as_str().is_none_or(anim::is_ease)
            }
            Ty::Words => v.as_array().is_some_and(|a| {
                a.iter().all(|w| w["d"].as_f64().unwrap_or_default() >= 0.)
                    && a.windows(2)
                        .all(|w| w[0]["t"].as_f64() <= w[1]["t"].as_f64())
            }),
            Ty::Data => v.as_array().is_some_and(|d| !d.is_empty()),
            _ => true,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn timeline_round_trip() {
        let p=Project::parse(r#"{"mica":1,"width":1280,"height":720,"tracks":[{"clips":[{"type":"text","text":"Test","duration":3,"keys":{"x":[{"v":"10%","t":0},{"v":"90%","t":2}]}}]}]}"#).unwrap();
        assert_eq!(p.frames(), 72);
        assert_eq!(Project::parse(&p.to_json()).unwrap(), p);
        assert!((p.tracks[0].clips[0].at("x", 1., None, 0., 100.) - 50.).abs() < 0.001)
    }
    #[test]
    fn reject_odd_canvas() {
        assert!(Project::parse(r#"{"mica":1,"width":123,"height":480}"#).is_err())
    }
}
