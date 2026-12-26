use super::*;
use mica_av::{Info, ReadOptions, Reader};
use std::{collections::HashMap, path::PathBuf};
use tiny_skia::{FilterQuality, Pattern, SpreadMode};

#[derive(Default)]
pub(super) struct Cache {
    entries: HashMap<String, Entry>,
}

struct Entry {
    path: PathBuf,
    info: Info,
    valid: bool,
    pixels: Pixmap,
    reader: Option<Reader>,
    time: f64,
    fps: f64,
    looped: bool,
    opaque: bool,
    has_frame: bool,
}

impl Entry {
    fn open(path: PathBuf) -> Result<Self> {
        let info = mica_av::probe(&path)?;
        if info.width == 0 || info.height == 0 {
            return Err("Choose a source with a video or image stream.".into());
        }
        Ok(Self {
            path,
            info,
            valid: true,
            pixels: canvas(1, 1)?,
            reader: None,
            time: 0.,
            fps: 0.,
            looped: false,
            opaque: false,
            has_frame: false,
        })
    }
    fn sample(&mut self, c: &Clip, t: f64, p: &Project, ratio: f32) -> Result<()> {
        let still = c.kind == "image";
        let speed = c.speed.unwrap_or(1.);
        let looped = !still && c.r#loop.unwrap_or(false);
        let mut target = if still {
            0.
        } else {
            c.trim.unwrap_or(0.) + t * speed
        };
        let total = self.info.duration;
        if total > 0. && !still && !looped {
            target = target.min((total - 1. / self.info.fps.max(1.)).max(0.));
        }
        let source_rate = p.fps / speed;
        let iw = self.info.width as f32;
        let ih = self.info.height as f32;
        // Retain the native aspect ratio, while avoiding full 4K decoding in a
        // small viewport. A frame never requires a larger allocation than twice
        // the output area, even when rotating horizontal footage into portrait.
        let max_area = (p.width as f32 * p.height as f32 * ratio * ratio * 2.).min(34_000_000.);
        let res = (p.width as f32 * ratio / iw)
            .max(p.height as f32 * ratio / ih)
            .min((max_area / (iw * ih)).sqrt())
            .min(1.);
        let (w, h) = (
            (iw * res).round().max(1.) as u32,
            (ih * res).round().max(1.) as u32,
        );
        let changed = self.pixels.width() != w || self.pixels.height() != h;
        if changed {
            self.pixels = canvas(w, h)?;
            self.reader = None;
            self.has_frame = false;
        }
        if self.has_frame && self.time == target && self.looped == looped {
            return Ok(());
        }
        let delta = (target - self.time) * source_rate;
        let mut frames = delta.round() as i32;
        if self.reader.is_none()
            || self.fps != source_rate
            || self.looped != looped
            || !(-0.49..=6.49).contains(&delta)
        {
            let start = if looped && total > 0. {
                target % total
            } else {
                target
            };
            self.reader = None;
            self.reader = Some(Reader::open(
                &self.path,
                &ReadOptions {
                    start,
                    fps: if still { 0. } else { p.fps },
                    width: w,
                    height: h,
                    speed,
                    looped,
                },
            )?);
            self.fps = source_rate;
            self.looped = looped;
            self.time = target;
            self.has_frame = false;
            frames = 1;
        } else if frames > 0 {
            self.time += frames as f64 / source_rate;
        }
        if frames < 1 {
            return Ok(());
        }
        let reader = self.reader.as_mut().ok_or("No active decoder.")?;
        let mut got = false;
        for _ in 0..frames {
            if !reader.next(self.pixels.data_mut())? {
                break;
            }
            got = true;
        }
        if !got && !self.has_frame {
            return Err(format!(
                "No frame in {} at {:.3} seconds. Check the trim.",
                self.path.display(),
                target
            ));
        }
        if got {
            self.has_frame = true;
            self.opaque = true;
            for v in self.pixels.data_mut().chunks_exact_mut(4) {
                let a = v[3] as u16;
                if a != 255 {
                    self.opaque = false;
                    for x in &mut v[..3] {
                        *x = ((*x as u16 * a + 127) / 255) as u8;
                    }
                }
            }
        }
        if still {
            self.reader = None;
        }
        Ok(())
    }
}
impl Cache {
    pub fn begin(&mut self) {
        for e in self.entries.values_mut() {
            e.valid = false
        }
    }
    pub fn finish(&mut self) {
        self.entries.retain(|_, e| e.valid);
    }
    pub fn release(&mut self) {
        self.entries.retain(|_, e| e.reader.is_none());
    }

    pub fn draw(
        &mut self,
        dst: &mut Pixmap,
        p: &Project,
        base: &Path,
        c: &Clip,
        t: f64,
        pose: Pose,
        ratio: f32,
    ) -> Result<()> {
        let path = mica_av::source(base, c.src.as_deref().ok_or("Missing picture source.")?)?;
        if self.entries.get(&c.id).is_none_or(|e| e.path != path) {
            self.entries.remove(&c.id);
            self.entries.insert(c.id.clone(), Entry::open(path)?);
        }
        let entry = self.entries.get_mut(&c.id).unwrap();
        entry.valid = true;
        entry.sample(c, t, p, ratio)?;
        let pixels = &entry.pixels;
        let mut transform = pose.transform(ratio);
        let flip_x = c.flip_x.unwrap_or(false);
        let flip_y = c.flip_y.unwrap_or(false);
        if flip_x || flip_y {
            transform = transform
                .pre_translate(
                    if flip_x { pose.w } else { 0. },
                    if flip_y { pose.h } else { 0. },
                )
                .pre_scale(if flip_x { -1. } else { 1. }, if flip_y { -1. } else { 1. });
        }
        let mask = pose.mask(dst, ratio);
        let n = |name: &str, value: Option<f32>, default: f32| c.at(name, t, value, default, 1.);
        let grades = [
            n("brightness", c.brightness, 0.),
            n("contrast", c.contrast, 0.),
            n("saturation", c.saturation, 0.),
            n("temperature", c.temperature, 0.),
            n("vignette", c.vignette, 0.),
        ];
        let mut adjusted;
        let fx = c.effect.as_deref().unwrap_or("none");
        let strength = n("strength", c.strength, 0.6);
        let cut = c.key_color.is_some() || c.mask.as_deref().is_some_and(|m| m != "off");
        let image = if cut
            || c.lut.is_some()
            || ((fx != "none" || c.optics.is_some()) && strength > 0.)
            || grades.iter().any(|v| v.abs() > 0.0001)
            || pose.blur > 0.
        {
            adjusted = pixels.clone();
            if cut {
                composite::cut(&mut adjusted, c, t)
            }
            if let Some(lut) = &c.lut {
                composite::lut(&mut adjusted, lut, n("mix", c.mix, 1.));
            }
            if let Some(id) = c.optics {
                design::optics(&mut adjusted, id, strength);
            }
            if grades.iter().any(|v| v.abs() > 0.0001) {
                grade(&mut adjusted, grades)
            }
            if pose.blur > 0. {
                blur(&mut adjusted, (pose.blur * ratio).round() as usize)
            }
            if fx != "none" && strength > 0. {
                finish(&mut adjusted, fx, strength, (t * p.fps) as u32)
            }
            &adjusted
        } else {
            pixels
        };
        let iw = image.width() as f32;
        let ih = image.height() as f32;
        let (sx, sy) = (pose.w / iw, pose.h / ih);
        let fit = c.fit.as_deref().unwrap_or("cover");
        let fx = n("focusX", c.focus_x, 0.5).clamp(0., 1.);
        let fy = n("focusY", c.focus_y, 0.5).clamp(0., 1.);
        if entry.opaque
            && !cut
            && !flip_x
            && !flip_y
            && mask.is_none()
            && pose.radius == 0.
            && pose.alpha == 1.
            && pose.blend == BlendMode::SourceOver
            && image.width() == dst.width()
            && image.height() == dst.height()
            && transform.tx.abs() < 0.01
            && transform.ty.abs() < 0.01
            && (sx * transform.sx - 1.).abs() < 0.0001
            && (sy * transform.sy - 1.).abs() < 0.0001
            && pose.angle == 0.
        {
            dst.data_mut().copy_from_slice(image.data());
            return Ok(());
        }
        let mut draw = |source: &Pixmap, fit: &str| -> Result<()> {
            let (kx, ky) = match fit {
                "fill" => (sx, sy),
                "contain" => (sx.min(sy), sx.min(sy)),
                _ => (sx.max(sy), sx.max(sy)),
            };
            let (x, y) = ((pose.w - iw * kx) * fx, (pose.h - ih * ky) * fy);
            let placement = Transform::from_scale(kx, ky).post_translate(x, y);
            let paint = Paint {
                shader: Pattern::new(
                    source.as_ref(),
                    SpreadMode::Pad,
                    FilterQuality::Bilinear,
                    pose.alpha,
                    placement,
                ),
                blend_mode: pose.blend,
                ..Default::default()
            };
            let (x, y, w, h) = if fit == "contain" {
                (x, y, iw * kx, ih * ky)
            } else {
                (0., 0., pose.w, pose.h)
            };
            if let Some(path) = vector::rect(x, y, w, h, pose.radius) {
                dst.fill_path(&path, &paint, FillRule::Winding, transform, mask.as_ref())
            }
            Ok(())
        };
        if fit == "blur" {
            let mut backdrop = image.clone();
            blur(&mut backdrop, (iw.min(ih) / 23.).round().max(1.) as usize);
            draw(&backdrop, "cover")?;
            draw(image, "contain")
        } else {
            draw(image, fit)
        }
    }
}

pub(super) fn grade(
    image: &mut Pixmap,
    [brightness, contrast, saturation, warm, vignette]: [f32; 5],
) {
    let k = (1. + contrast).max(0.);
    let b = 127.5 * (1. - k) + brightness * 255.;
    let sx = 2. / image.width() as f32;
    let sy = 2. / image.height() as f32;
    let stride = image.width() as usize * 4;
    for (y, row) in image.data_mut().chunks_exact_mut(stride).enumerate() {
        let dy = (y as f32 * sy - 1.).powi(2);
        for (x, v) in row.chunks_exact_mut(4).enumerate() {
            let inv = v[3] as f32 / 255.;
            let l = v[0] as f32 * 0.2126 + v[1] as f32 * 0.7152 + v[2] as f32 * 0.0722;
            let attenuation = (1. - vignette * 0.53 * ((x as f32 * sx - 1.).powi(2) + dy)).max(0.);
            let y = b * inv - saturation * l * k;
            let a = k * (1. + saturation);
            let limit = v[3] as f32;
            for (ch, bias) in v[..3].iter_mut().zip([warm * 44., 0., -warm * 44.]) {
                *ch =
                    ((*ch as f32 * a + y + bias * inv) * attenuation + 0.5).clamp(0., limit) as u8;
            }
        }
    }
}

/// Running sums bound work independently of the blur radius.
pub(super) fn blur(image: &mut Pixmap, radius: usize) {
    let (width, height) = (image.width() as usize, image.height() as usize);
    let r = radius.min(512).min(width.min(height).saturating_sub(1));
    if r == 0 {
        return;
    }
    let mut buffer = vec![0; image.data().len()];
    let pass = |src: &[u8], dst: &mut [u8], w: usize, h: usize| {
        for y in 0..h {
            let line = &src[y * w * 4..(y + 1) * w * 4];
            let mut sums = [0u32; 4];
            for v in line.chunks_exact(4).take(r) {
                for c in 0..4 {
                    sums[c] += v[c] as u32
                }
            }
            for x in 0..w {
                let end = (x + r + 1).min(w);
                let count = (end - x.saturating_sub(r)) as u32;
                for c in 0..4 {
                    if x + r < w {
                        sums[c] += line[(x + r) * 4 + c] as u32;
                    }
                    if x > r {
                        sums[c] -= line[(x - r - 1) * 4 + c] as u32;
                    }
                    dst[(x * h + y) * 4 + c] = ((sums[c] + count / 2) / count) as u8;
                }
            }
        }
    };
    pass(image.data(), &mut buffer, width, height);
    pass(&buffer, image.data_mut(), height, width);
}

// Non-destructive finishing passes over premultiplied pixels. Grain is seeded
// by source position so scrubbing back to a frame always gives the same look.
pub(super) fn finish(p: &mut Pixmap, effect: &str, amount: f32, phase: u32) {
    let amount = amount.clamp(0., 1.);
    if [
        "bloom",
        "highpass",
        "tiltShift",
        "halation",
        "blueprint",
        "engraving",
        "thermal",
        "charcoal",
        "dotMatrix",
        "solar",
        "prism",
        "streaks",
        "redOnly",
        "emboss",
        "rainGlass",
        "crossfire",
    ]
    .contains(&effect)
    {
        return select::effect(p, effect, amount, phase);
    }
    let w = p.width() as usize;
    let h = p.height() as usize;
    let stride = w * 4;
    let pixels = p.data_mut();
    match effect {
        "mosaic" => {
            let block = (amount * w as f32 * 0.028).round().max(2.) as usize;
            for y in (0..h).step_by(block) {
                for x in (0..w).step_by(block) {
                    let index = ((y + block / 2).min(h - 1) * w + (x + block / 2).min(w - 1)) * 4;
                    let color: [u8; 4] = pixels[index..index + 4].try_into().unwrap();
                    for row in y..(y + block).min(h) {
                        for pix in pixels[(row * w + x) * 4..(row * w + (x + block).min(w)) * 4]
                            .chunks_exact_mut(4)
                        {
                            pix.copy_from_slice(&color)
                        }
                    }
                }
            }
        }
        "rgbSplit" | "tape" => {
            let mut scratch = vec![0; stride];
            for (y, row) in pixels.chunks_exact_mut(stride).enumerate() {
                scratch.copy_from_slice(row);
                let offset = (w as f32 * amount * 0.018).max(1.) as usize;
                let wobble = if effect == "tape" {
                    ((phase as f32 * 0.13 + y as f32 * 0.019).sin() * offset as f32) as isize
                } else {
                    0
                };
                for (x, v) in row.chunks_exact_mut(4).enumerate() {
                    let i = x.saturating_add_signed(wobble).min(w - 1);
                    v[0] = scratch[(i + offset).min(w - 1) * 4].min(v[3]);
                    v[2] = scratch[i.saturating_sub(offset) * 4 + 2].min(v[3]);
                    if effect == "tape" && y % 4 == 0 {
                        for k in &mut v[..3] {
                            *k = (*k as f32 * (1. - 0.42 * amount)) as u8
                        }
                    }
                }
            }
        }
        "mirror" => {
            for row in pixels.chunks_exact_mut(stride) {
                for x in 0..w / 2 {
                    for k in 0..4 {
                        row[(w - 1 - x) * 4 + k] = row[x * 4 + k]
                    }
                }
            }
        }
        _ => {
            let mut seed = phase.wrapping_add(991);
            let step = 8. + amount * 75.;
            for (i, v) in pixels.chunks_exact_mut(4).enumerate() {
                let max = v[3] as f32;
                let delta = match effect {
                    "grain" => {
                        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                        ((seed >> 24) as f32 - 128.) * 0.42 * amount
                    }
                    "scanlines" if i / w % 3 == 0 => -max * 0.33 * amount,
                    _ => 0.,
                };
                for ch in &mut v[..3] {
                    let a = *ch as f32;
                    let output = match effect {
                        "poster" => (a / step).round() * step,
                        "negative" => a + (max - 2. * a) * amount,
                        _ => a + delta,
                    };
                    *ch = output.clamp(0., max) as u8
                }
            }
        }
    }
}
