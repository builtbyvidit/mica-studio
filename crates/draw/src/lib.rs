//! Resolution-independent CPU compositor. Each image lives in local clip units.
//! The last transform is the project → display scale, shared by preview and export.
mod composite;
mod design;
mod media;
mod mesh;
mod select;
mod text;
mod vector;
pub use mesh::check_obj;
use mica_core::{
    anim, paint,
    project::{Clip, Len, Project},
};
use std::{
    path::Path,
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};
pub use text::{families, styles};
use tiny_skia::{BlendMode, Color, FillRule, Mask, Paint, PathBuilder, Pixmap, Rect, Transform};
type Result<T> = std::result::Result<T, String>;

#[derive(Default)]
struct Scene {
    media: media::Cache,
    text: text::Cache,
}

#[derive(Clone, Copy)]
struct Pose {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    ax: f32,
    ay: f32,
    scale: f32,
    angle: f32,
    alpha: f32,
    blur: f32,
    radius: f32,
    blend: BlendMode,
    reveal: f32,
    words: f32,
    letters: f32,
    direction: u8,
}
impl Pose {
    fn new(c: &Clip, t: f64, p: &Project) -> Self {
        let (pw, ph) = (p.width as f32, p.height as f32);
        let len = |name: &str, a: &Option<Len>, whole: f32, default: f32| {
            c.at(name, t, a.as_ref().map(|v| v.px(whole)), default, whole)
        };
        let n = |name: &str, a: Option<f32>, default: f32| c.at(name, t, a, default, 1.);
        let (w, h) = match c.kind.as_str() {
            "text" | "captions" | "number" => (pw * 0.91, ph),
            "shape" => (pw * 0.4, ph * 0.25),
            "chart" => (pw * 0.8, ph * 0.6),
            _ => (pw, ph),
        };
        let anchor = c.anchor.as_deref().unwrap_or("center");
        let (ax, ay) = match anchor {
            "topLeft" => (0., 0.),
            "topRight" => (1., 0.),
            "bottomLeft" => (0., 1.),
            "bottomRight" => (1., 1.),
            "top" => (0.5, 0.),
            "left" => (0., 0.5),
            "right" => (1., 0.5),
            "bottom" => (0.5, 1.),
            _ => (0.5, 0.5),
        };
        let blend = match c.blend.as_deref() {
            Some("multiply") => BlendMode::Multiply,
            Some("screen") => BlendMode::Screen,
            Some("overlay") => BlendMode::Overlay,
            Some("add") => BlendMode::Plus,
            Some("softLight") => BlendMode::SoftLight,
            _ => BlendMode::SourceOver,
        };
        let mut pose = Pose {
            x: len("x", &c.x, pw, pw * 0.5),
            y: len(
                "y",
                &c.y,
                ph,
                ph * if c.kind == "captions" { 0.78 } else { 0.5 },
            ),
            w: len("w", &c.w, pw, w).clamp(0., 32768.),
            h: len("h", &c.h, ph, h).clamp(0., 32768.),
            ax,
            ay,
            scale: n("scale", c.scale, 1.),
            angle: n("rotation", c.rotation, 0.),
            alpha: n("opacity", c.opacity, 1.),
            blur: n("blur", c.blur, 0.),
            radius: n("radius", c.radius, 0.),
            blend,
            reveal: 1.,
            words: 1.,
            letters: 1.,
            direction: 0,
        };
        for (m, elapsed) in [(&c.transition, t), (&c.enter, t), (&c.exit, c.duration - t)] {
            let Some(m) = m else { continue };
            let duration = m.duration.unwrap_or(0.36).min(c.duration);
            if elapsed >= duration || duration <= 0. {
                continue;
            }
            let progress = anim::ease(
                m.ease
                    .as_deref()
                    .unwrap_or(if m.kind == "pop" { "outBack" } else { "out" }),
                (elapsed / duration) as f32,
            );
            let q = 1. - progress;
            match m.kind.as_str() {
                "fade" | "dip" => pose.alpha *= progress,
                "rise" => {
                    pose.y += q * ph * 0.085;
                    pose.alpha *= progress
                }
                "drop" => {
                    pose.y -= q * ph * 0.085;
                    pose.alpha *= progress
                }
                "slideLeft" | "pushLeft" => pose.x += q * pw,
                "slideRight" | "pushRight" => pose.x -= q * pw,
                "grow" => {
                    pose.scale *= 1. - q * 0.35;
                    pose.alpha *= progress
                }
                "shrink" | "zoom" => {
                    pose.scale *= 1. + q * 0.27;
                    pose.alpha *= progress
                }
                "pop" => {
                    pose.scale *= 1. - q * 0.38;
                    pose.alpha *= (progress * 2.).min(1.)
                }
                "letters" | "typewriter" => pose.letters = progress.clamp(0., 1.),
                "words" => pose.words = progress.clamp(0., 1.),
                "blur" => {
                    pose.blur += q * ph * 0.018;
                    pose.alpha *= progress
                }
                "wipe" | "wipeLeft" | "wipeRight" | "wipeUp" | "iris" | "diamond" | "blinds"
                | "diagonal" => {
                    pose.reveal = progress.clamp(0., 1.);
                    pose.direction = match m.kind.as_str() {
                        "wipeLeft" => 1,
                        "wipeUp" => 2,
                        "iris" => 3,
                        "diamond" => 4,
                        "blinds" => 5,
                        "diagonal" => 6,
                        _ => 0,
                    }
                }
                _ => {}
            }
        }
        pose.alpha = pose.alpha.clamp(0., 1.);
        pose
    }
    fn transform(&self, ratio: f32) -> Transform {
        Transform::from_translate(-self.w * self.ax, -self.h * self.ay)
            .post_scale(self.scale, self.scale)
            .post_rotate(self.angle)
            .post_translate(self.x, self.y)
            .post_scale(ratio, ratio)
    }
    fn mask(&self, dst: &Pixmap, ratio: f32) -> Option<Mask> {
        if self.reveal >= 1. {
            return None;
        }
        if self.direction >= 3 {
            let (w, h) = (dst.width(), dst.height());
            let mut mask = Mask::new(w, h)?;
            for (i, v) in mask.data_mut().iter_mut().enumerate() {
                let x = (i as u32 % w) as f32 / w as f32;
                let y = (i as u32 / w) as f32 / h as f32;
                let d = match self.direction {
                    3 => (2. * ((x - 0.5).powi(2) + (y - 0.5).powi(2))).sqrt(),
                    4 => (x - 0.5).abs() + (y - 0.5).abs(),
                    5 => (y * 10.).fract(),
                    _ => (x + y) * 0.5,
                };
                *v = ((self.reveal - d) * w as f32 * 255.).clamp(0., 255.) as u8;
            }
            return Some(mask);
        }
        let (x, y, w, h) = match self.direction {
            1 => (
                self.w * (1. - self.reveal),
                0.,
                self.w * self.reveal,
                self.h,
            ),
            2 => (
                0.,
                self.h * (1. - self.reveal),
                self.w,
                self.h * self.reveal,
            ),
            _ => (0., 0., self.w * self.reveal, self.h),
        };
        let mut mask = Mask::new(dst.width(), dst.height())?;
        if let Some(r) = Rect::from_xywh(x, y, w, h) {
            mask.fill_path(
                &PathBuilder::from_rect(r),
                FillRule::Winding,
                true,
                self.transform(ratio),
            );
        }
        Some(mask)
    }
}
fn pigment(source: &str, w: f32, h: f32, alpha: f32, blend: BlendMode) -> Paint<'static> {
    let mut shader = paint::parse(source)
        .unwrap_or(paint::Fill::Solid(Color::WHITE))
        .shader(0., 0., w, h);
    shader.apply_opacity(alpha.clamp(0., 1.));
    Paint {
        shader,
        blend_mode: blend,
        ..Paint::default()
    }
}
fn canvas(w: u32, h: u32) -> Result<Pixmap> {
    if w > 16384 || h > 16384 || u64::from(w) * u64::from(h) > 34_000_000 {
        return Err("Use a smaller preview or frame size (up to 34 megapixels).".into());
    }
    Pixmap::new(w, h).ok_or_else(|| "Cannot allocate an empty frame.".into())
}

impl Scene {
    fn layer(
        &mut self,
        dst: &mut Pixmap,
        p: &Project,
        base: &Path,
        c: &Clip,
        t: f64,
        ratio: f32,
    ) -> Result<()> {
        let pose = Pose::new(c, t, p);
        if pose.alpha <= 0. || pose.scale <= 0. || pose.w <= 0. || pose.h <= 0. || pose.reveal <= 0.
        {
            return Ok(());
        }
        match c.kind.as_str() {
            "video" | "image" => self.media.draw(dst, p, base, c, t, pose, ratio),
            "captions" | "text" | "number" => self.text.draw(dst, p, c, t, pose, ratio),
            _ => vector::draw(dst, c, t, pose, ratio),
        }
    }
    fn draw(&mut self, p: &Project, base: &Path, t: f64, width: u32) -> Result<Pixmap> {
        if width == 0 || !t.is_finite() || p.width == 0 {
            return Err("Check the requested time and dimensions.".into());
        }
        let ratio = width as f32 / p.width as f32;
        let height = (p.height as f32 * ratio).round().max(1.) as u32;
        let mut dst = canvas(width, height)?;
        match paint::parse(&p.background) {
            Some(paint::Fill::Solid(col)) => dst.fill(col),
            _ => dst.fill_rect(
                Rect::from_xywh(0., 0., width as f32, height as f32).unwrap(),
                &pigment(
                    &p.background,
                    width as f32,
                    height as f32,
                    1.,
                    BlendMode::SourceOver,
                ),
                Transform::identity(),
                None,
            ),
        }
        self.media.begin();
        self.text.begin();
        for track in p.tracks.iter().filter(|tr| !tr.hidden) {
            for c in track
                .clips
                .iter()
                .filter(|c| c.has_picture() && c.start <= t && t < c.end())
            {
                let local = t - c.start;
                if let Some(m) = c
                    .transition
                    .as_ref()
                    .filter(|m| m.kind != "dip" && local < m.duration.unwrap_or(0.36))
                {
                    // Hold the outgoing frame when the edit has no handles. An actual
                    // overlap already supplies the background and needs no freeze.
                    if let Some(prev) = track
                        .clips
                        .iter()
                        .find(|v| v.has_picture() && (v.end() - c.start).abs() < 1e-6)
                    {
                        let mut old = prev.clone();
                        old.exit = None;
                        if matches!(m.kind.as_str(), "pushLeft" | "pushRight") {
                            let f = anim::ease(
                                m.ease.as_deref().unwrap_or("out"),
                                (local / m.duration.unwrap_or(0.36)) as f32,
                            );
                            let pw = p.width as f32;
                            let x = old.x.as_ref().map(|v| v.px(pw)).unwrap_or(pw * 0.5);
                            old.keys.remove("x");
                            old.x = Some(Len::Px(
                                x + f * pw * if m.kind == "pushLeft" { -1. } else { 1. },
                            ));
                        }
                        self.layer(
                            &mut dst,
                            p,
                            base,
                            &old,
                            (old.duration - 1. / p.fps).max(0.),
                            ratio,
                        )?;
                    }
                }
                let wipe = c.transition.as_ref().filter(|m| {
                    (m.kind == "matte" || SELECT_CUTS.contains(&m.kind.as_str()))
                        && local < m.duration.unwrap_or(0.36).min(c.duration)
                });
                let before = wipe.map(|_| dst.clone());
                self.layer(&mut dst, p, base, c, local, ratio)?;
                if let (Some(old), Some(m)) = (before, wipe) {
                    let f = anim::ease(
                        m.ease.as_deref().unwrap_or("linear"),
                        (local / m.duration.unwrap_or(0.36).min(c.duration)) as f32,
                    );
                    if m.kind != "matte" {
                        select::cut(&mut dst, &old, &m.kind, f);
                        continue;
                    }
                    design::matte(
                        &mut dst,
                        &old,
                        c.matte.unwrap_or(0),
                        f,
                        c.at("feather", local, c.feather, 0.05, 1.),
                    );
                }
            }
        }
        self.media.finish();
        self.text.finish();
        Ok(dst)
    }
}

// The browser requests frames from different worker threads. Retain only
// the previous active scene, and release idle decoders after scrubbing stops.
fn preview() -> &'static Mutex<(Scene, Instant)> {
    static STATE: OnceLock<Mutex<(Scene, Instant)>> = OnceLock::new();
    STATE.get_or_init(|| {
        let _ = std::thread::Builder::new()
            .name("preview cleanup".into())
            .spawn(|| loop {
                std::thread::sleep(Duration::from_secs(2));
                if let Some(mut state) = STATE.get().and_then(|s| s.try_lock().ok()) {
                    if state.1.elapsed() > Duration::from_secs(2) {
                        state.0.media.release();
                    }
                }
            });
        Mutex::new((Scene::default(), Instant::now()))
    })
}

fn straighten(pixmap: &mut Pixmap) {
    for v in pixmap.data_mut().chunks_exact_mut(4) {
        let a = v[3] as u32;
        if a > 0 && a < 255 {
            for ch in &mut v[..3] {
                *ch = (((*ch as u32) * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
}

pub fn frame(p: &Project, base: &Path, t: f64, width: u32) -> Result<(Vec<u8>, u32, u32)> {
    let mut state = preview()
        .lock()
        .map_err(|_| "Please restart the preview.")?;
    let mut image = state.0.draw(p, base, t, width)?;
    state.1 = Instant::now();
    let height = image.height();
    if !matches!(paint::parse(&p.background),Some(paint::Fill::Solid(c)) if c.alpha()==1.) {
        straighten(&mut image);
    }
    Ok((image.take(), width, height))
}

pub fn render(
    p: &Project,
    base: &Path,
    out: &Path,
    preset: &str,
    progress: &mut dyn FnMut(f32),
) -> Result<()> {
    render_scaled(p, base, out, preset, 1., progress)
}

// Single-frame title cards, stills and gaps only need compositing once.
// Time-dependent layers or crossings force a redraw on the very next frame.
fn static_until(p: &Project, t: f64) -> f64 {
    let mut until = p.length();
    for track in p.tracks.iter().filter(|track| !track.hidden) {
        for c in track
            .clips
            .iter()
            .filter(|c| c.has_picture() && c.end() > t)
        {
            if c.start > t {
                until = until.min(c.start);
                continue;
            }
            if c.design.is_some()
                || matches!(
                    c.effect.as_deref(),
                    Some("grain" | "tape" | "rainGlass" | "crossfire")
                )
                || !c.keys.is_empty()
                || matches!(c.kind.as_str(), "video" | "captions" | "number")
            {
                return t;
            }
            for m in [&c.enter, &c.transition].into_iter().flatten() {
                if t - c.start < m.duration.unwrap_or(0.36) {
                    return t;
                }
            }
            let exit = c.exit.as_ref().map_or(0., |m| m.duration.unwrap_or(0.36));
            until = until.min(c.end() - exit);
        }
    }
    until
}

pub fn render_scaled(
    p: &Project,
    base: &Path,
    out: &Path,
    preset: &str,
    scale: f64,
    progress: &mut dyn FnMut(f32),
) -> Result<()> {
    render_range(p, base, out, preset, scale, None, progress)
}
pub fn range(p: &Project, start: f64, end: f64) -> Result<(f64, f64)> {
    if !start.is_finite()
        || !end.is_finite()
        || start < 0.
        || end > p.length() + 1e-6
        || end <= start
    {
        return Err("Choose an ordered range within the timeline.".into());
    }
    let a = (start * p.fps).round() / p.fps;
    let b = if end >= p.length() - 1e-6 {
        p.length()
    } else {
        ((end * p.fps).round() / p.fps).min(p.length())
    };
    if b - a < 0.0001 {
        return Err("Choose at least one frame.".into());
    }
    Ok((a, b))
}
pub fn render_range(
    p: &Project,
    base: &Path,
    out: &Path,
    preset: &str,
    scale: f64,
    range: Option<(f64, f64)>,
    progress: &mut dyn FnMut(f32),
) -> Result<()> {
    let (begin, end) = range.unwrap_or((0., p.length()));
    let count = ((end - begin) * p.fps - 1e-8).ceil() as u64;
    if count == 0 {
        return Err("Add a clip or set a project duration before exporting.".into());
    }
    if !scale.is_finite() || scale <= 0. || scale > 8. {
        return Err("Use an export scale in (0, 8].".into());
    }
    let mut output = p.clone();
    let even = |n: f64| 2 * (n * 0.5).round().max(1.) as u32;
    output.width = even(f64::from(p.width) * scale);
    output.height = even(output.width as f64 * p.height as f64 / p.width as f64);
    if u64::from(output.width) * u64::from(output.height) > 34_000_000
        || output.width.max(output.height) > 16_384
    {
        return Err("Use an output size up to 34 megapixels.".into());
    }
    let mut scene = Scene::default();
    if out
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("png"))
    {
        let image = scene.draw(p, base, begin, output.width)?;
        image.save_png(out).map_err(|e| e.to_string())?;
        progress(1.);
        return Ok(());
    }
    if out
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("wav"))
    {
        mica_av::mix(p, base, out, range)?;
        progress(1.);
        return Ok(());
    }
    let mut encoder = mica_av::Encoder::start_range(&output, base, out, preset, range)?;
    let alpha = out
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("mov") || s.eq_ignore_ascii_case("gif"));
    let mut last = Instant::now();
    progress(0.);
    let mut i = 0;
    while i < count {
        let t = begin + i as f64 / p.fps;
        let until = static_until(p, t);
        let mut image = scene.draw(p, base, t, output.width)?;
        if image.height() != output.height {
            let mut even = canvas(output.width, output.height)?;
            even.draw_pixmap(
                0,
                0,
                image.as_ref(),
                &Default::default(),
                Transform::identity(),
                None,
            );
            image = even;
        }
        if alpha {
            straighten(&mut image);
        }
        loop {
            encoder.write(image.data())?;
            i += 1;
            if last.elapsed().as_millis() >= 100 {
                progress(i as f32 / count as f32);
                last = Instant::now();
            }
            if i >= count || begin + i as f64 / p.fps >= until - 1e-9 {
                break;
            }
        }
    }
    encoder.finish()?;
    progress(1.);
    Ok(())
}

pub fn thumbnail(p: &Project) -> Result<Vec<u8>> {
    card(p, 0.85, 276)
}
pub fn card(p: &Project, t: f64, width: u32) -> Result<Vec<u8>> {
    Scene::default()
        .draw(p, Path::new("."), t, width)?
        .encode_png()
        .map_err(|e| e.to_string())
}
const SELECT_CUTS: &[&str] = &[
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
pub fn swatch(png: &[u8], c: &Clip, step: f32) -> Result<Vec<u8>> {
    let mut image = Pixmap::decode_png(png).map_err(|e| e.to_string())?;
    if let Some(id) = c.optics {
        design::optics(&mut image, id, c.strength.unwrap_or(0.84));
    }
    if c.optics.is_none() && c.effect.is_some() {
        media::grade(
            &mut image,
            [
                c.brightness.unwrap_or(0.),
                c.contrast.unwrap_or(0.),
                c.saturation.unwrap_or(0.),
                c.temperature.unwrap_or(0.),
                c.vignette.unwrap_or(0.),
            ],
        );
        if let Some(fx) = c.effect.as_deref().filter(|s| *s != "none") {
            media::finish(&mut image, fx, c.strength.unwrap_or(0.6), 1)
        }
    }
    if let Some(m) = c
        .transition
        .as_ref()
        .filter(|m| SELECT_CUTS.contains(&m.kind.as_str()))
    {
        let mut old = image.clone();
        old.fill(Color::from_rgba8(35, 32, 56, 255));
        select::cut(&mut image, &old, &m.kind, step);
    } else if let Some(id) = c.matte {
        let mut old = image.clone();
        old.fill(Color::from_rgba8(35, 32, 56, 255));
        design::matte(&mut image, &old, id, step, c.feather.unwrap_or(0.05));
    }
    image.encode_png().map_err(|e| e.to_string())
}

#[cfg(test)]
mod frame_ranges {
    use super::*;
    #[test]
    fn quantized_and_clamped() {
        let p = Project::parse(
            r#"{"mica":1,"width":320,"height":180,"fps":24,"duration":2,"tracks":[]}"#,
        )
        .unwrap();
        assert_eq!(range(&p, 0.497, 1.501), Ok((0.5, 1.5)));
        assert!(range(&p, 1.001, 1.002).is_err());
        assert!(range(&p, 0., 3.).is_err());
    }
}
