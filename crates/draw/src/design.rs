//! Immutable motion scores and independent, randomly accessible design assets.
//! The working set is limited to recent entries on a render worker.
use super::*;
use serde::Deserialize;
use std::{cell::RefCell, rc::Rc};
use tiny_skia::{LineCap, LineJoin, Stroke};

const FIELDS: &[u8] = include_bytes!("../art/wipes.bin");
const OPTICS: &[u8] = include_bytes!("../art/optics.bin");
const STICKERS: &[u8] = include_bytes!("../art/stickers.bin");

pub(super) fn unpack(pack: &[u8], n: usize) -> Vec<u8> {
    let at = |i: usize| u32::from_le_bytes(pack[i * 4..i * 4 + 4].try_into().unwrap()) as usize;
    miniz_oxide::inflate::decompress_to_vec_zlib(&pack[at(n)..at(n + 1)]).expect("built-in design")
}
thread_local! {
 static RECENT:RefCell<Vec<(u8,u16,Rc<Vec<u8>>)>>=const{RefCell::new(Vec::new())};
 static ICONS:RefCell<Vec<(u16,Rc<resvg::usvg::Tree>)>>=const{RefCell::new(Vec::new())};
}
fn data(bank: u8, n: u16) -> Rc<Vec<u8>> {
    RECENT.with(|cache| {
        let mut v = cache.borrow_mut();
        if let Some(d) = v.iter().find(|item| item.0 == bank && item.1 == n) {
            return d.2.clone();
        }
        let d = Rc::new(unpack(
            if bank == 0 { FIELDS } else { OPTICS },
            n.min(767) as usize,
        ));
        if v.len() >= 8 {
            v.remove(0);
        }
        v.push((bank, n, d.clone()));
        d
    })
}
pub fn sticker(
    dst: &mut Pixmap,
    n: u16,
    tr: Transform,
    opacity: f32,
    blend: BlendMode,
    mask: Option<&Mask>,
) -> Result<()> {
    let tree = ICONS.with(|cache| -> Result<_> {
        let mut v = cache.borrow_mut();
        if let Some(d) = v.iter().find(|item| item.0 == n) {
            return Ok(d.1.clone());
        }
        let tree = Rc::new(
            resvg::usvg::Tree::from_data(
                &unpack(STICKERS, n.min(767) as usize),
                &Default::default(),
                &Default::default(),
            )
            .map_err(|e| e.to_string())?,
        );
        if v.len() >= 6 {
            v.remove(0);
        }
        v.push((n, tree.clone()));
        Ok(tree)
    })?;
    if opacity >= 1. && blend == BlendMode::SourceOver && mask.is_none() {
        resvg::render(&tree, tr, &mut dst.as_mut());
    } else {
        let side = (tr.sx.hypot(tr.ky).max(tr.sy.hypot(tr.kx)) * 32.)
            .ceil()
            .clamp(32., 1600.) as u32;
        let mut layer = canvas(side, side)?;
        let scale = side as f32 / 32.;
        resvg::render(
            &tree,
            Transform::from_scale(scale, scale),
            &mut layer.as_mut(),
        );
        dst.draw_pixmap(
            0,
            0,
            layer.as_ref(),
            &tiny_skia::PixmapPaint {
                opacity,
                blend_mode: blend,
                quality: tiny_skia::FilterQuality::Bilinear,
            },
            tr.pre_scale(1. / scale, 1. / scale),
            mask,
        );
    }
    Ok(())
}

#[inline]
fn mix(a: f32, b: f32, f: f32) -> f32 {
    a + (b - a) * f
}
#[inline]
fn grid<const W: usize, const H: usize, const C: usize>(
    field: &[u8],
    x: f32,
    y: f32,
    k: usize,
) -> f32 {
    let u = x * (W - 1) as f32;
    let v = y * (H - 1) as f32;
    let i = (u as usize).min(W - 2);
    let j = (v as usize).min(H - 2);
    let t = u - i as f32;
    let at = |i: usize| mix(field[i] as f32, field[i + C] as f32, t);
    let p = (j * W + i) * C + k;
    mix(at(p), at(p + W * C), v - j as f32)
}

pub(super) fn matte(dst: &mut Pixmap, old: &Pixmap, id: u16, progress: f32, soft: f32) {
    if progress <= 0. {
        dst.data_mut().copy_from_slice(old.data());
        return;
    }
    if progress >= 1. {
        return;
    }
    let ranks = data(0, id);
    let w = dst.width() as usize;
    let h = dst.height() as usize;
    let edge = soft.clamp(0.002, 0.5);
    let cutoff = progress * (1. + edge);
    for (y, (base, pic)) in old
        .data()
        .chunks_exact(w * 4)
        .zip(dst.data_mut().chunks_exact_mut(w * 4))
        .enumerate()
    {
        let v = (y as f32 + 0.5) / h as f32;
        for (x, out) in pic.chunks_exact_mut(4).enumerate() {
            let q = grid::<80, 48, 1>(&ranks, (x as f32 + 0.5) / w as f32, v, 0) / 255.;
            let a = ((cutoff - q) / edge).clamp(0., 1.);
            if a >= 1. {
                continue;
            }
            let src = &base[x * 4..x * 4 + 4];
            if a <= 0. {
                out.copy_from_slice(src);
                continue;
            }
            let k = a * a * (3. - 2. * a);
            for j in 0..4 {
                out[j] = (mix(src[j] as f32, out[j] as f32, k) + 0.5) as u8;
            }
        }
    }
}
pub(super) fn optics(img: &mut Pixmap, id: u16, amount: f32) {
    let map = data(1, id);
    let k = amount.clamp(0., 1.);
    if k == 0. {
        return;
    }
    if id % 2 == 0 {
        for p in img.data_mut().chunks_exact_mut(4) {
            if p[3] == 0 {
                continue;
            }
            let a = p[3] as f32;
            let [r, g, b] = [p[0], p[1], p[2]].map(|v| (v as f32 / a * 8.).min(8.));
            let i = (r as usize).min(7);
            let j = (g as usize).min(7);
            let l = (b as usize).min(7);
            let off = ((i * 9 + j) * 9 + l) * 3;
            for ch in 0..3 {
                let row = |n: usize| mix(map[n] as f32, map[n + 3] as f32, b - l as f32);
                let plane = |n: usize| mix(row(n), row(n + 27), g - j as f32);
                let raw = mix(plane(off + ch), plane(off + ch + 243), r - i as f32);
                p[ch] = (mix(p[ch] as f32, raw * a / 255., k) + 0.5) as u8;
            }
        }
    } else {
        let w = img.width() as usize;
        let h = img.height() as usize;
        let src = img.data().to_vec();
        let mirror = |v: f32| 1. - (v.rem_euclid(2.) - 1.).abs();
        for (y, row) in img.data_mut().chunks_exact_mut(w * 4).enumerate() {
            let v = y as f32 / h.max(2).saturating_sub(1) as f32;
            for (x, p) in row.chunks_exact_mut(4).enumerate() {
                let u = x as f32 / w.max(2).saturating_sub(1) as f32;
                let coord = |v0: f32, z: usize| {
                    mirror(v0 + (grid::<40, 26, 2>(&map, u, v, z) - 128.) * k / 252.)
                };
                let sx = coord(u, 0) * (w - 1) as f32;
                let sy = coord(v, 1) * (h - 1) as f32;
                let (i, j) = (sx as usize, sy as usize);
                let left = i.min(w - 1) * 4;
                let right = (i + 1).min(w - 1) * 4;
                for ch in 0..4 {
                    let sample = |y: usize| {
                        mix(
                            src[y * w * 4 + left + ch] as f32,
                            src[y * w * 4 + right + ch] as f32,
                            sx - i as f32,
                        )
                    };
                    p[ch] = (mix(
                        sample(j.min(h - 1)),
                        sample((j + 1).min(h - 1)),
                        sy - j as f32,
                    ) + 0.5) as u8;
                }
            }
        }
    }
}
#[derive(Deserialize)]
struct Score {
    path: [[f32; 4]; 9],
    outline: Vec<[f32; 2]>,
}
fn score(id: u16, cap: bool) -> &'static Score {
    static TITLES: OnceLock<Vec<Score>> = OnceLock::new();
    static CAPS: OnceLock<Vec<Score>> = OnceLock::new();
    let all = if cap {
        CAPS.get_or_init(|| serde_json::from_str(include_str!("../art/captions.json")).unwrap())
    } else {
        TITLES.get_or_init(|| serde_json::from_str(include_str!("../art/templates.json")).unwrap())
    };
    &all[id.min(767) as usize]
}
pub(super) fn typography(
    dst: &mut Pixmap,
    c: &Clip,
    t: f64,
    pose: &mut Pose,
    ratio: f32,
) -> Result<()> {
    let Some(id) = c.design else { return Ok(()) };
    let cap = c.kind == "captions";
    let score = score(id, cap);
    let n = id as usize;
    let elapsed = if cap {
        let words = c.words.as_deref().unwrap_or_default();
        let word = words.get(words.partition_point(|w| w.t <= t + 1e-7).saturating_sub(1));
        word.map_or(1., |w| ((t - w.t) / w.d.clamp(0.12, 0.34)).clamp(0., 1.)) as f32
    } else {
        (t / (c.duration * 0.45).min(0.84)).clamp(0., 1.) as f32
    };
    let a = (elapsed * 8.).floor().min(7.) as usize;
    let k = elapsed * 8. - a as f32;
    let intensity = c.at("energy", t, c.energy, 1., 1.).clamp(0., 2.);
    let value = |j: usize| mix(score.path[a][j], score.path[a + 1][j], k) * intensity;
    let (w, h) = (pose.w, pose.h);
    let base = h.min(w * 0.48);
    pose.x += value(0) * base * if cap { 0.32 } else { 1.15 };
    pose.y += value(1) * base * if cap { 0.31 } else { 1.24 };
    pose.angle += value(2) * if cap { 10. } else { 32. };
    pose.scale *= (1. + value(3) * if cap { 0.31 } else { 0.69 }).clamp(0.15, 2.);
    if !cap {
        pose.alpha *= (elapsed * 5.).min(1.)
    }
    let mask = pose.mask(dst, ratio);
    let tr = pose.transform(ratio);
    let paint = |color: &str| pigment(color, w, h, pose.alpha, pose.blend);
    let accent = c.highlight.as_deref().unwrap_or("#bcf65e");
    let ink = paint(accent);
    let plate = paint(c.plate.as_deref().unwrap_or("#141524ed"));
    let thickness = (base * 0.03).max(0.6);
    let stroke = Stroke {
        width: thickness,
        line_join: LineJoin::Round,
        line_cap: LineCap::Round,
        ..Default::default()
    };
    let mut contour = PathBuilder::new();
    let mut pen = PathBuilder::new();
    let mut shade = PathBuilder::new();
    let style = n % 16;
    let total = score.outline.len();
    let mut last = (0., 0.);
    let depth = if cap { 0.19 } else { 0.3 };
    for (i, &[u, v]) in score.outline.iter().enumerate() {
        let x = w * u;
        let y = if i == total / 2 - 1 || i == total - 1 {
            h * 0.5
        } else if i < total / 2 {
            h * 0.07 - v * base * depth
        } else {
            h * 0.93 + (v - 1.) * base * depth
        };
        let y = match style {
            1 | 7 | 13 => h * 0.95 + v * base * 0.096,
            3 | 10 => h * 0.63 + v * base * 0.198,
            6 => h * 0.03 - v * base * 0.10,
            _ => y,
        };
        if i == 0 {
            contour.move_to(x, y);
            shade.move_to(x, y + thickness * 2.);
        } else if matches!(style, 0 | 5 | 8 | 14) {
            contour.quad_to(last.0, last.1, (last.0 + x) * 0.5, (last.1 + y) * 0.5);
            shade.line_to(x, y + thickness * 2.);
        } else {
            contour.line_to(x, y);
            shade.line_to(x, y + thickness * 2.)
        }
        if style == 7 || style == 10 || style == 13 {
            pen.move_to(x, h * 1.04);
            pen.line_to(x, h * 1.04 + (v - 0.8) * base * 0.18);
        }
        last = (x, y);
    }
    contour.close();
    shade.close();
    if matches!(style, 2 | 4 | 5 | 8 | 12 | 14) {
        if let Some(p) = shade.finish() {
            dst.fill_path(&p, &ink, FillRule::EvenOdd, tr, mask.as_ref());
        }
    }
    if let Some(p) = contour.finish() {
        if !matches!(style, 7 | 13 | 15) {
            dst.fill_path(
                &p,
                if matches!(style, 1 | 6) { &ink } else { &plate },
                FillRule::EvenOdd,
                tr,
                mask.as_ref(),
            );
        }
        if matches!(style, 0 | 4 | 9 | 11 | 15) {
            dst.stroke_path(&p, &ink, &stroke, tr, mask.as_ref());
        }
    }
    if matches!(style, 1 | 3 | 6 | 9 | 11 | 12 | 15) {
        let d = base * 0.14;
        for (i, &[u, v]) in score.outline.iter().enumerate().take(total / 2 - 1) {
            if i % 2 == 0 && style != 11 {
                continue;
            }
            let x = u * w;
            let y = if style == 6 {
                h + base * v * 0.11
            } else {
                -base * v * 0.25
            };
            if style == 9 || style == 11 {
                pen.move_to(x, y);
                pen.line_to(x + d * 0.6, y - d * v);
            } else if let Some(p) = PathBuilder::from_circle(x, y, d * (v * 0.32 + 0.06)) {
                dst.fill_path(&p, &ink, FillRule::Winding, tr, mask.as_ref());
            }
        }
    }
    if let Some(p) = pen.finish() {
        dst.stroke_path(&p, &ink, &stroke, tr, mask.as_ref());
    }
    if let Some(i) = c.ornament {
        let size = base * if cap { 0.72 } else { 0.92 };
        let center = if matches!(style, 0 | 1 | 4 | 6 | 10 | 13) {
            w * 0.5
        } else if style % 2 == 0 {
            0.09 * w
        } else {
            w * 0.91
        };
        let y = if matches!(style, 6 | 13) {
            h + size * 0.43
        } else {
            -size * 0.36
        };
        let art = tr
            .pre_translate(center, y)
            .pre_rotate(value(0) * 30.)
            .pre_scale(size / 32., size / 32.)
            .pre_translate(-16., -16.);
        sticker(dst, i, art, pose.alpha, pose.blend, mask.as_ref())?;
    }
    Ok(())
}
