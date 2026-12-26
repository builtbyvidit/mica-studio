use super::*;
use cosmic_text::{
    Attrs, Buffer, Command, Family, FontSystem, Metrics, Shaping, Style, SwashCache, Weight,
};
use serde::Serialize;
use std::collections::HashMap;
use tiny_skia::{FilterQuality, LineJoin, PixmapPaint, Stroke};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Look {
    id: &'static str,
    name: &'static str,
    about: &'static str,
    font: &'static str,
    weight: u16,
    italic: bool,
    uppercase: bool,
    fill: &'static str,
    highlight: &'static str,
    background: &'static str,
    max_words: u32,
}
const LOOKS: &[Look] = &[
    Look {
        id: "pulse",
        name: "Pulse",
        about: "Lime accents with a beat on every word",
        font: "Arial Black",
        weight: 900,
        italic: false,
        uppercase: true,
        fill: "#ffffff",
        highlight: "#c7ff46",
        background: "transparent",
        max_words: 4,
    },
    Look {
        id: "film",
        name: "Film",
        about: "Warm serif subtitles",
        font: "Georgia",
        weight: 400,
        italic: true,
        uppercase: false,
        fill: "#fff4dd",
        highlight: "#fff4dd",
        background: "transparent",
        max_words: 7,
    },
    Look {
        id: "ink",
        name: "Ink",
        about: "A charcoal pill with white type",
        font: "Segoe UI",
        weight: 700,
        italic: false,
        uppercase: false,
        fill: "#ffffff",
        highlight: "#ffffff",
        background: "#0e101ee8",
        max_words: 5,
    },
    Look {
        id: "signal",
        name: "Signal",
        about: "Yellow strip with tight black capitals",
        font: "Impact",
        weight: 700,
        italic: false,
        uppercase: true,
        fill: "#101010",
        highlight: "#101010",
        background: "#ffda37",
        max_words: 4,
    },
    Look {
        id: "neon",
        name: "Neon",
        about: "Italic punch with electric pink accents",
        font: "Segoe UI",
        weight: 900,
        italic: true,
        uppercase: true,
        fill: "#ffffff",
        highlight: "#ff4aa9",
        background: "transparent",
        max_words: 3,
    },
    Look {
        id: "mono",
        name: "Mono",
        about: "Typed cyan phrases on midnight",
        font: "Consolas",
        weight: 700,
        italic: false,
        uppercase: false,
        fill: "#78ffe2",
        highlight: "#cbffff",
        background: "#092133de",
        max_words: 5,
    },
    Look {
        id: "solo",
        name: "Solo",
        about: "A bold single word at a time",
        font: "Impact",
        weight: 700,
        italic: false,
        uppercase: true,
        fill: "#ffffff",
        highlight: "#ffffff",
        background: "transparent",
        max_words: 1,
    },
    Look {
        id: "paper",
        name: "Paper",
        about: "Serif type on an ivory slip",
        font: "Georgia",
        weight: 700,
        italic: false,
        uppercase: false,
        fill: "#2d263c",
        highlight: "#cd4729",
        background: "#fff5df",
        max_words: 4,
    },
    Look {
        id: "ice",
        name: "Ice",
        about: "Cyan highlight with a deep navy outline",
        font: "Arial Black",
        weight: 900,
        italic: false,
        uppercase: true,
        fill: "#ffffff",
        highlight: "#55e7ff",
        background: "transparent",
        max_words: 4,
    },
    Look {
        id: "karaoke",
        name: "Karaoke",
        about: "Progressive gold with each syllable",
        font: "Arial",
        weight: 700,
        italic: false,
        uppercase: false,
        fill: "#ffffff",
        highlight: "#ffd437",
        background: "transparent",
        max_words: 6,
    },
    Look {
        id: "outline",
        name: "Outline",
        about: "High contrast white with a black edge",
        font: "Arial Black",
        weight: 900,
        italic: false,
        uppercase: true,
        fill: "#ffffff",
        highlight: "#ffffff",
        background: "transparent",
        max_words: 4,
    },
    Look {
        id: "hush",
        name: "Hush",
        about: "Quiet mixed case with a subtle shadow",
        font: "Segoe UI",
        weight: 500,
        italic: false,
        uppercase: false,
        fill: "#ffffff",
        highlight: "#ffffff",
        background: "transparent",
        max_words: 7,
    },
];
pub fn styles() -> serde_json::Value {
    serde_json::json!(LOOKS)
}

pub fn families() -> Vec<String> {
    let Ok(set) = fonts().lock() else {
        return vec![];
    };
    let mut names = std::collections::BTreeSet::new();
    for face in set.fonts.db().faces() {
        if let Some((name, _)) = face.families.first() {
            names.insert(name.to_owned());
        }
    }
    names.into_iter().collect()
}

struct TypeSet {
    fonts: FontSystem,
    outlines: SwashCache,
}
impl TypeSet {
    fn new() -> Self {
        let fonts = FontSystem::new();
        Self {
            fonts,
            outlines: SwashCache::new(),
        }
    }
}

fn fonts() -> &'static Mutex<TypeSet> {
    static INSTANCE: OnceLock<Mutex<TypeSet>> = OnceLock::new();
    INSTANCE.get_or_init(|| Mutex::new(TypeSet::new()))
}

#[derive(PartialEq)]
struct Design {
    text: String,
    family: String,
    weight: u16,
    italic: bool,
    align: String,
    fill: String,
    accent: String,
    back: String,
    stroke: String,
    stroke_width: f32,
    shadow: String,
    size: f32,
    wrap: f32,
    height: f32,
    leading: f32,
    tracking: f32,
    padding: f32,
    radius: f32,
    blur: f32,
    ratio: f32,
}

struct Stamp {
    pixels: Pixmap,
    style: Design,
    valid: bool,
}
#[derive(Default)]
pub(super) struct Cache {
    items: HashMap<String, Stamp>,
}

fn content(c: &Clip, look: &Look, t: f64, pose: &mut Pose) -> String {
    match c.kind.as_str() {
        "captions" => {
            let words = c.words.as_deref().unwrap_or_default();
            let Some(now) = words.partition_point(|v| v.t <= t + 1e-7).checked_sub(1) else {
                return String::new();
            };
            let elapsed = t - words[now].t;
            if elapsed > words[now].d + 0.18 {
                return String::new();
            }
            let per = if look.id == "solo" {
                1
            } else {
                c.max_words.unwrap_or(look.max_words).max(1) as usize
            };
            let first = now / per * per;
            let end = if look.id == "mono" {
                now + 1
            } else {
                (first + per).min(words.len())
            };
            let f = (elapsed as f32 / 0.24).clamp(0., 1.);
            let rise = 1. - anim::ease("out", f);
            let unit = pose.w * 0.035;
            let beat = if now % 2 == 0 { 1. } else { -1. };
            match c.cadence.as_deref().unwrap_or("default") {
                "stomp" => {
                    pose.scale *= 1. + rise * 0.68;
                    pose.angle += beat * rise * 7.;
                }
                "drift" => {
                    pose.y += unit * rise;
                    pose.alpha *= 1. - rise;
                }
                "ticker" => {
                    pose.x -= unit * 0.75 * rise;
                    pose.letters = 0.48 + f;
                }
                "springboard" => {
                    pose.y -= unit * (f * std::f32::consts::PI).sin();
                    pose.angle += beat * 3. * rise
                }
                "flipbook" => {
                    pose.angle -= rise * 24.;
                    pose.scale *= 1. - rise * 0.5;
                }
                "pendulum" => {
                    pose.angle += beat * 4. * (1. - 2. * rise);
                    pose.x += unit * beat * 0.24;
                }
                "reel" => {
                    pose.y -= unit * 1.5 * rise;
                    pose.blur += rise * 7.;
                }
                "focus" => {
                    pose.scale *= 1. + rise * 0.17;
                    pose.blur += rise * 16.;
                }
                "stutter" => {
                    pose.x += unit * 0.28 * rise * (f * 26.).sin();
                    pose.alpha *= if (0.16..0.32).contains(&f) { 0.24 } else { 1. }
                }
                "pulseLine" => {
                    pose.scale *= 1. + 0.12 * (f * std::f32::consts::PI).sin();
                }
                "crawl" => {
                    pose.x += unit * 1.1 * (0.5 - f);
                    pose.alpha *= (1. - rise) * 0.5 + 0.5;
                }
                "stair" => {
                    pose.y += unit * (0.8 - (now % 3) as f32 * 0.8);
                    pose.x += unit * ((now % 3) as f32 - 1.);
                }
                "flutter" => {
                    pose.angle += rise * (f * 17.).cos() * 12.;
                    pose.y += unit * rise * 0.6;
                }
                "wave" => {
                    pose.y += unit * 0.46 * beat * (f * std::f32::consts::PI).cos();
                }
                "slam" => {
                    pose.x += beat * rise * unit * 2.8;
                    pose.scale *= 1. - rise * 0.37;
                }
                "breathe" => {
                    pose.alpha *= 1. - 0.4 * rise;
                    pose.scale *= 0.94 + 0.06 * f;
                }
                _ => {}
            }
            if matches!(look.id, "pulse" | "neon" | "solo") {
                let intensity = if look.id == "solo" { 0.25 } else { 0.065 };
                pose.scale *=
                    1. + intensity * (anim::ease("outBack", (elapsed / 0.16) as f32) - 1.);
            }
            words[first..end]
                .iter()
                .enumerate()
                .map(|(i, v)| {
                    let highlighted = match look.id {
                        "karaoke" => i + first <= now,
                        _ => i + first == now,
                    };
                    let s = v.w.replace('*', "");
                    if highlighted {
                        format!("*{s}*")
                    } else {
                        s
                    }
                })
                .collect::<Vec<_>>()
                .join(" ")
        }
        "number" => {
            let progress = anim::ease("out", (t / c.duration) as f32) as f64;
            let start = c.from.unwrap_or(0.);
            let value = start + (c.to.unwrap_or(0.) - start) * progress;
            format!(
                "{}{:.*}{}",
                c.prefix.as_deref().unwrap_or(""),
                c.decimals.unwrap_or(0).min(8) as usize,
                value,
                c.suffix.as_deref().unwrap_or("")
            )
        }
        _ => c.text.clone().unwrap_or_default(),
    }
}

impl Cache {
    pub fn begin(&mut self) {
        for v in self.items.values_mut() {
            v.valid = false
        }
    }
    pub fn finish(&mut self) {
        self.items.retain(|_, v| v.valid)
    }
    pub fn draw(
        &mut self,
        dst: &mut Pixmap,
        p: &Project,
        c: &Clip,
        t: f64,
        mut pose: Pose,
        ratio: f32,
    ) -> Result<()> {
        let cap = c.kind == "captions";
        let look = LOOKS
            .iter()
            .find(|s| Some(s.id) == c.style.as_deref())
            .unwrap_or(&LOOKS[0]);
        let mut s = content(c, look, t, &mut pose);
        if s.trim().is_empty() {
            return Ok(());
        }
        if c.uppercase.unwrap_or(cap && look.uppercase) {
            s = s.to_uppercase()
        }
        if pose.words < 1. {
            let count = (s.split_whitespace().count() as f32 * pose.words).ceil() as usize;
            s = s
                .split_whitespace()
                .take(count)
                .collect::<Vec<_>>()
                .join(" ");
        }
        if pose.letters < 1. {
            s = s
                .chars()
                .take((s.chars().count() as f32 * pose.letters).ceil() as usize)
                .collect();
        }
        if s.is_empty() {
            return Ok(());
        }
        let short = p.width.min(p.height) as f32;
        let default = if cap {
            match look.id {
                "solo" => 0.144,
                "film" | "hush" => 0.054,
                _ => 0.069,
            }
        } else {
            0.087
        };
        let size = c
            .at("size", t, c.size, short * default, 1.)
            .clamp(1., 2000.);
        let back =
            c.background
                .as_deref()
                .unwrap_or(if cap { look.background } else { "transparent" });
        let thickness = if cap {
            match look.id {
                "ice" | "outline" => 0.078,
                "pulse" | "neon" | "solo" | "karaoke" => 0.033,
                _ => 0.,
            }
        } else {
            0.
        };
        let padding = c.padding.unwrap_or(if back != "transparent" {
            size * 0.25
        } else {
            0.
        });
        let family = c
            .font
            .as_deref()
            .unwrap_or(if cap { look.font } else { "Segoe UI" });
        let design = Design {
            text: s,
            family: family.into(),
            weight: c.weight.unwrap_or(if cap { look.weight } else { 700 }),
            italic: c.italic.unwrap_or(cap && look.italic),
            align: c.align.clone().unwrap_or_else(|| "center".into()),
            fill: c
                .fill
                .clone()
                .unwrap_or_else(|| if cap { look.fill } else { "#ffffff" }.into()),
            accent: c
                .highlight
                .clone()
                .unwrap_or_else(|| if cap { look.highlight } else { "#c7ff46" }.into()),
            back: back.into(),
            stroke: c.stroke.clone().unwrap_or_else(|| {
                if look.id == "ice" {
                    "#082044"
                } else {
                    "#04050e"
                }
                .into()
            }),
            stroke_width: c
                .at(
                    "strokeWidth",
                    t,
                    c.stroke_width,
                    if c.stroke.is_some() {
                        size * 0.045
                    } else {
                        size * thickness
                    },
                    1.,
                )
                .max(0.),
            shadow: c.shadow.clone().unwrap_or_else(|| {
                if cap && back == "transparent" {
                    format!("0 {} {} #000000c9", size * 0.065, size * 0.085)
                } else {
                    String::new()
                }
            }),
            size,
            wrap: pose.w,
            height: pose.h,
            leading: c.line_height.unwrap_or(1.14),
            tracking: c.tracking.unwrap_or(0.),
            padding,
            radius: if c.radius.is_some() || c.keys.contains_key("radius") {
                pose.radius
            } else if cap && look.id == "ink" {
                size * 0.61
            } else {
                size * 0.08
            },
            blur: pose.blur,
            ratio,
        };
        if self.items.get(&c.id).is_none_or(|v| v.style != design) {
            let pic = rasterize(&design)?;
            self.items.insert(
                c.id.clone(),
                Stamp {
                    pixels: pic,
                    style: design,
                    valid: true,
                },
            );
        }
        let stamp = self.items.get_mut(&c.id).unwrap();
        stamp.valid = true;
        let pic = &stamp.pixels;
        pose.w = pic.width() as f32 / ratio;
        pose.h = pic.height() as f32 / ratio;
        design::typography(dst, c, t, &mut pose, ratio)?;
        let mut transform = pose.transform(ratio).pre_scale(1. / ratio, 1. / ratio);
        if pose.angle == 0. && pose.scale == 1. {
            transform.tx = transform.tx.round();
            transform.ty = transform.ty.round();
        }
        let mask = pose.mask(dst, ratio);
        dst.draw_pixmap(
            0,
            0,
            pic.as_ref(),
            &PixmapPaint {
                opacity: pose.alpha,
                blend_mode: pose.blend,
                quality: FilterQuality::Bilinear,
            },
            transform,
            mask.as_ref(),
        );
        Ok(())
    }
}

pub(super) fn lettering(c: &Clip) -> Result<[Option<tiny_skia::Path>; 2]> {
    let style = Design {
        text: c
            .lettering
            .as_deref()
            .unwrap_or("MICA")
            .chars()
            .take(48)
            .collect::<String>()
            .replace('*', "＊"),
        family: c.typeface.as_deref().unwrap_or("Arial Black").into(),
        weight: 900,
        italic: false,
        align: "center".into(),
        fill: String::new(),
        accent: String::new(),
        back: String::new(),
        stroke: String::new(),
        stroke_width: 0.,
        shadow: String::new(),
        size: 128.,
        wrap: 12000.,
        height: 1024.,
        leading: 1.1,
        tracking: 0.02,
        padding: 0.,
        radius: 0.,
        blur: 0.,
        ratio: 1.,
    };
    Ok(outlines_of(&style)?.0)
}
fn outlines_of(style: &Design) -> Result<([Option<tiny_skia::Path>; 2], f32, f32)> {
    let mut lock = fonts()
        .lock()
        .map_err(|_| "Restart the renderer to reload fonts.")?;
    let TypeSet { fonts, outlines } = &mut *lock;
    if outlines.outline_command_cache.len() > 2048 {
        outlines.outline_command_cache.clear();
    }
    let metrics = Metrics::new(style.size, style.size * style.leading);
    let mut buffer = Buffer::new(fonts, metrics);
    let attrs = Attrs::new()
        .family(Family::Name(&style.family))
        .weight(Weight(style.weight))
        .style(if style.italic {
            Style::Italic
        } else {
            Style::Normal
        })
        .letter_spacing(style.tracking);
    let spans = style
        .text
        .split('*')
        .enumerate()
        .map(|(i, s)| (s, attrs.clone().metadata(i % 2)));
    buffer.set_size(
        Some((style.wrap - 2. * style.padding).max(1.)),
        Some(style.height.max(metrics.line_height)),
    );
    buffer.set_rich_text(spans, &attrs, Shaping::Advanced, None);
    buffer.shape_until_scroll(fonts, false);
    let (mut w, mut h) = (1f32, 1f32);
    for run in buffer.layout_runs() {
        w = w.max(run.line_w);
        h = h.max(run.line_top + run.line_height);
    }
    let mut normal = PathBuilder::new();
    let mut emphasis = PathBuilder::new();
    for run in buffer.layout_runs() {
        let shift = match style.align.as_str() {
            "left" => 0.,
            "right" => w - run.line_w,
            _ => (w - run.line_w) / 2.,
        };
        for glyph in run.glyphs {
            let path = if glyph.metadata == 1 {
                &mut emphasis
            } else {
                &mut normal
            };
            let key = glyph.physical((0., 0.), 1.).cache_key;
            let Some(commands) = outlines.get_outline_commands(fonts, key) else {
                continue;
            };
            let x = shift + glyph.x + glyph.x_offset * glyph.font_size;
            let y = run.line_y + glyph.y - glyph.y_offset * glyph.font_size;
            for cmd in commands {
                match cmd {
                    Command::MoveTo(p) => path.move_to(x + p.x, y - p.y),
                    Command::LineTo(p) => path.line_to(x + p.x, y - p.y),
                    Command::QuadTo(a, p) => path.quad_to(x + a.x, y - a.y, x + p.x, y - p.y),
                    Command::CurveTo(a, b, p) => {
                        path.cubic_to(x + a.x, y - a.y, x + b.x, y - b.y, x + p.x, y - p.y)
                    }
                    Command::Close => path.close(),
                }
            }
        }
    }
    drop(lock);
    Ok(([normal.finish(), emphasis.finish()], w, h))
}
fn rasterize(style: &Design) -> Result<Pixmap> {
    let (paths, w, h) = outlines_of(style)?;
    let shadow: Vec<_> = style.shadow.split_whitespace().collect();
    let component = |i: usize| {
        shadow
            .get(i)
            .and_then(|v| v.parse::<f32>().ok())
            .filter(|v| v.is_finite())
            .unwrap_or_default()
            .clamp(-1000., 1000.)
    };
    let (dx, dy, soft) = (component(0), component(1), component(2).max(0.));
    let pad = style.padding;
    let margin = pad.max(
        style.size * 0.16 + style.stroke_width + dx.abs().max(dy.abs()) + soft + style.blur.max(0.),
    );
    let s = style.ratio;
    let width = ((w + 2. * margin) * s).ceil().max(1.) as u32;
    let height = ((h + 2. * margin) * s).ceil().max(1.) as u32;
    let mut img = canvas(width, height)?;
    let form = Transform::from_translate(margin, margin).post_scale(s, s);
    let fill = |ink: &str| pigment(ink, w, h, 1., BlendMode::SourceOver);
    if let Some(color) = shadow.get(3) {
        for shape in paths.iter().flatten() {
            img.fill_path(
                shape,
                &fill(color),
                FillRule::Winding,
                form.post_translate(dx * s, dy * s),
                None,
            )
        }
        let r = (soft * s * 0.68).round() as usize;
        if r > 0 {
            media::blur(&mut img, r);
            media::blur(&mut img, r);
        }
    }
    if style.back != "transparent" {
        if let Some(shape) = vector::rect(
            -pad,
            -pad * 0.66,
            w + pad * 2.,
            h + pad * 1.32,
            style.radius,
        ) {
            img.fill_path(&shape, &fill(&style.back), FillRule::Winding, form, None)
        }
    }
    if style.stroke_width > 0. {
        for shape in paths.iter().flatten() {
            img.stroke_path(
                shape,
                &fill(&style.stroke),
                &Stroke {
                    width: style.stroke_width * 2.,
                    line_join: LineJoin::Round,
                    ..Default::default()
                },
                form,
                None,
            );
        }
    }
    for (p, color) in paths.iter().zip([&style.fill, &style.accent]) {
        if let Some(p) = p {
            img.fill_path(p, &fill(color), FillRule::Winding, form, None)
        }
    }
    if style.blur > 0. {
        media::blur(&mut img, (style.blur * s).round() as usize)
    }
    Ok(img)
}
