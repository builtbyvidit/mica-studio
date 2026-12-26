//! Named cuts and filters. Effects sample the original frame in premultiplied RGBA.
use super::*;
use std::f32::consts::{PI, TAU};
fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
fn noise(x: i32, y: i32) -> f32 {
    let mut n = (x as u32)
        .wrapping_mul(374761393)
        .wrapping_add((y as u32).wrapping_mul(668265263));
    n = (n ^ (n >> 13)).wrapping_mul(1274126177);
    (n ^ (n >> 16)) as f32 / u32::MAX as f32
}
fn smooth(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
pub(super) fn cut(dst: &mut Pixmap, old: &Pixmap, kind: &str, t: f32) {
    if t <= 0. {
        dst.data_mut().copy_from_slice(old.data());
        return;
    }
    if t >= 1. {
        return;
    }
    let w = dst.width() as usize;
    let h = dst.height() as usize;
    let new = dst.data().to_vec();
    let prev = old.data();
    let arc = 4. * t * (1. - t);
    for (i, p) in dst.data_mut().chunks_exact_mut(4).enumerate() {
        let u = ((i % w) as f32 + 0.5) / w as f32;
        let v = ((i / w) as f32 + 0.5) / h as f32;
        let (x, y) = (2. * u - 1., 2. * v - 1.);
        let mut a = (u, v);
        let mut b = a;
        let mut glow = 0.;
        let mut gain = 1.;
        let mut softness = 0.018;
        let d = match kind {
            "pageTurn" => {
                let fold = 1.12 - 1.24 * t + 0.12 * (v - 0.5);
                if u >= fold && u < fold + 0.12 {
                    a.0 = fold - (u - fold) * 3.;
                    gain = 0.42 + 0.65 * ((u - fold) * 26.).sin();
                }
                if u >= fold + 0.12 {
                    1.
                } else {
                    0.
                }
            }
            "filmGate" => {
                let s = t * t * 2.;
                a.1 = (v + s).fract();
                b.1 = a.1;
                gain = smooth((a.1 - 0.5).abs().mul_add(-1., 0.492) * 60.);
                if v + s >= 1. {
                    1.
                } else {
                    0.
                }
            }
            "clockwork" => {
                let r = (x * x + y * y).sqrt();
                let angle = x.atan2(-y) / TAU;
                let blade = (6. * angle + 0.9 * t).rem_euclid(1.);
                (1.42 * t - 0.4 * r - 0.49 * blade + 0.04) / 0.4
            }
            "inkWash" => {
                softness = 0.08;
                let ripple =
                    (16. * u + 3. * (15. * v).cos()).sin() * 0.055 + 0.035 * (24. * v).sin();
                let r = ((x + 0.38).powi(2) + (y + 0.22).powi(2)).sqrt();
                let r2 = ((x - 0.69).powi(2) + (y - 0.52).powi(2)).sqrt();
                (t * 1.9 - 0.1 - r.min(r2 + 0.32) + ripple) / 0.2
            }
            "whirlpool" => {
                let r = x * x + y * y;
                let (s, c) = (arc * 3.1 * (-2. * r).exp()).sin_cos();
                a = (0.5 + (x * c - y * s) * 0.5, 0.5 + (x * s + y * c) * 0.5);
                b = a;
                smooth(t * 3. - r * 0.82 - 0.17)
            }
            "glassTiles" => {
                let (i, j) = ((u * 10.) as i32, (v * 6.) as i32);
                let f = smooth(t * 2.6 - 1.55 * noise(i, j));
                let k = 0.055 * (f * PI).sin();
                a.0 += k;
                a.1 -= k;
                b.0 -= k;
                b.1 += k;
                glow = k * 3.;
                f
            }
            "burnLine" => {
                let edge = t * 1.25 - 0.12 - u
                    + 0.064 * (8. * v).sin()
                    + 0.029 * (v * 43.).cos()
                    + 0.014 * noise((u * 520.) as i32, (v * 290.) as i32);
                glow = 1.25 * (-edge.abs() * 60.).exp();
                edge * 180.
            }
            "lightLeak" => {
                glow =
                    arc * (0.2 + 0.91 * (-((u + v * 0.23 - t * 1.9 + 0.34) * 3.2).powi(2)).exp());
                smooth(t * 2. - 0.5)
            }
            "tunnel" => {
                let r = x.abs().max(y.abs());
                let zoom = 1. + 2.4 * t;
                a = (0.5 + 0.5 * x / zoom, 0.5 + 0.5 * y / zoom);
                b = (0.5 + 0.5 * x / t, 0.5 + 0.5 * y / t);
                smooth((t - r) * 34. + 0.5)
            }
            "concertina" => {
                let j = (u * 8.).floor();
                let f = (u * 8.).fract();
                let z = (1. - 2. * t).abs().max(0.001);
                let s = if j % 2. == 0. { f } else { 1. - f };
                let m = if s < z {
                    s / z
                } else {
                    (s - z) / (1. - z).max(0.001)
                };
                a.0 = (j + if j % 2. == 0. { m } else { 1. - m }) / 8.;
                b = a;
                gain = 1. - arc * 0.68 * (1. - m);
                if t > 0.5 {
                    1.
                } else {
                    0.
                }
            }
            "ripplePool" => {
                let r = (x * x + y * y).sqrt();
                let amp = arc * 0.045 * (r * 29. - t * 19.).sin();
                a = (u + x * amp, v + y * amp);
                b = a;
                smooth(3. * t - 1.4 * r)
            }
            "shutter" => {
                let q = 1. - (2. * t - 1.).abs();
                gain = 1. - smooth((y.abs() + q - 1.) * 44. + q);
                if t > 0.5 {
                    1.
                } else {
                    0.
                }
            }
            "broadcast" => {
                let r = noise((v * 26.) as i32, (t * 18.) as i32);
                a.0 = (u + arc.powi(5) * (r - 0.5) * 0.6).rem_euclid(1.);
                b = a;
                glow = noise((u * 500.) as i32, (v * 360.) as i32) * arc.powi(12) * 0.38;
                if t > 0.2 + r * 0.6 {
                    1.
                } else {
                    0.
                }
            }
            "ribbonCut" => {
                let offset = (u * PI * 3. + t * 4.).cos() * 0.12;
                a.1 = v - t * 0.23;
                b.1 = v + (1. - t) * 0.24;
                let q = v - 1.32 * t + 0.16 + offset;
                glow = 0.4 * (-(q * 25.).powi(2)).exp();
                -q * 90.
            }
            "newsprint" => {
                let r = ((u * 29.).fract() - 0.5).hypot((v * 17.).fract() - 0.5);
                (1.5 * t - 0.76 * u - r) * 45.
            }
            "zipper" => {
                let row = (v * 30.).floor();
                let z = (t * 1.55 - v * 0.55).clamp(0., 1.);
                a.0 += if x < 0. { z } else { -z };
                (z - x.abs() * 0.91 - 0.052 * (row % 2.)) * 60.
            }
            _ => t,
        };
        let alpha = if matches!(kind, "clockwork" | "inkWash") {
            smooth(d / softness)
        } else {
            d.clamp(0., 1.)
        };
        let index = |(x, y): (f32, f32)| {
            4 * ((y * h as f32) as usize).min(h - 1) * w + 4 * ((x * w as f32) as usize).min(w - 1)
        };
        let (ia, ib) = (index(a), index(b));
        for ch in 0..4 {
            let k = mix(prev[ia + ch] as f32, new[ib + ch] as f32, alpha);
            p[ch] = if ch == 3 {
                k as u8
            } else {
                (k * gain + glow * [255., 159., 65.][ch]) as u8
            };
        }
        for ch in 0..3 {
            p[ch] = p[ch].min(p[3]);
        }
    }
}
pub(super) fn effect(img: &mut Pixmap, name: &str, k: f32, frame: u32) {
    let (w, h) = (img.width() as usize, img.height() as usize);
    let src = img.data().to_vec();
    let sample = |x: i32, y: i32| {
        let i = 4 * (x.clamp(0, w as i32 - 1) as usize + w * y.clamp(0, h as i32 - 1) as usize);
        [src[i], src[i + 1], src[i + 2], src[i + 3]].map(|v| v as f32)
    };
    let luma = |p: [f32; 4]| p[0] * 0.2126 + p[1] * 0.7152 + p[2] * 0.0722;
    let mut halo = None;
    if matches!(name, "bloom" | "highpass" | "tiltShift" | "halation") {
        let mut blur = img.clone();
        media::blur(&mut blur, (w / 86).max(2));
        media::blur(&mut blur, (w / 118).max(1));
        halo = Some(blur)
    }
    for (i, p) in img.data_mut().chunks_exact_mut(4).enumerate() {
        let (x, y) = ((i % w) as i32, (i / w) as i32);
        let (u, v) = ((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32);
        let c = sample(x, y);
        let l = luma(c);
        let edge = || {
            (luma(sample(x + 1, y)) - luma(sample(x - 1, y)))
                .hypot(luma(sample(x, y + 1)) - luma(sample(x, y - 1)))
        };
        let mut rgb = [0.; 3];
        match name {
            "bloom" | "highpass" | "tiltShift" | "halation" => {
                let d = &halo.as_ref().unwrap().data()[i * 4..];
                let light = luma([d[0] as f32, d[1] as f32, d[2] as f32, 0.]);
                for j in 0..3 {
                    let bl = d[j] as f32;
                    rgb[j] = match name {
                        "bloom" => c[j] + bl * smooth((light - 68.) / 134.) * 0.83,
                        "highpass" => c[j] + (c[j] - bl) * 1.7,
                        "tiltShift" => mix(
                            c[j] * 1.18,
                            bl,
                            smooth(((v - 0.56 + u * 0.1).abs() - 0.09) * 4.),
                        ),
                        _ => {
                            c[j] + [1.3, 0.24, 0.06][j] * (light - l).max(0.) * smooth(light / 100.)
                        }
                    }
                }
            }
            "blueprint" => {
                let grid = if (x % 24) == 0 || (y % 24) == 0 {
                    18.
                } else {
                    0.
                };
                rgb = [7., 39., 84.].map(|b| b + grid + edge() * 2.1)
            }
            "engraving" => {
                let hatch = ((x + y) % 5 == 0 && l < 170.) || ((x - y) % 4 == 0 && l < 88.);
                let q = if hatch {
                    0.12
                } else {
                    1. - smooth(edge() / 112.)
                };
                rgb = [246. * q, 231. * q, 200. * q]
            }
            "thermal" => {
                let f = l / 255.;
                rgb = [
                    smooth(f * 4. - 0.6),
                    smooth(f * 3. - 1.3),
                    ((f * TAU - 0.15).sin() * 0.5 + 0.52),
                ]
                .map(|n| n * 255.)
            }
            "charcoal" => {
                let f = 255. - edge() * 2.4 - (255. - l) * noise(x, y) * 0.37;
                rgb.fill(f)
            }
            "dotMatrix" => {
                let r = (x % 6 - 3).pow(2) + (y % 6 - 3).pow(2);
                let f = if (r as f32) < luma(sample(x - x % 6 + 3, y - y % 6 + 3)) / 19. {
                    1.
                } else {
                    0.08
                };
                rgb = [247. * f, 171. * f, 53. * f]
            }
            "solar" => rgb = [c[0], c[1], c[2]].map(|x| 255. - (x * 2. - 255.).abs()),
            "prism" => {
                let r = (u - 0.5).hypot(v - 0.5);
                let a = (v - 0.5).atan2(u - 0.5);
                let a = (a.rem_euclid(PI / 3.) - PI / 6.).abs();
                let q = sample(
                    (w as f32 * (0.38 + r * a.cos())) as i32,
                    (h as f32 * (0.41 + r * a.sin())) as i32,
                );
                rgb.copy_from_slice(&q[..3])
            }
            "streaks" => {
                for b in -6..=6 {
                    let q = sample(x + b * (w as i32 / 185).max(1), y + b);
                    for j in 0..3 {
                        rgb[j] += q[j] / 13.
                    }
                }
            }
            "redOnly" => {
                let f = smooth((c[0] - c[1].max(c[2]) - 7.) / 42.);
                for j in 0..3 {
                    rgb[j] = mix(l, c[j], f)
                }
            }
            "emboss" => {
                let q = 128. + (luma(sample(x - 2, y - 2)) - luma(sample(x + 2, y + 2))) * 1.7;
                rgb = [q * 1.15, q, q * 0.76]
            }
            "rainGlass" => {
                let row = (u * 58.).floor();
                let f = noise(row as i32, 1);
                let dx = (0.012 * w as f32 * ((u * 58.).fract() * PI).cos()) as i32;
                let dy =
                    (0.043 * h as f32 * (v * 11. + frame as f32 * 0.07 + f * 12.).sin()) as i32;
                rgb.copy_from_slice(&sample(x + dx, y + dy)[..3]);
            }
            "crossfire" => {
                let m = 0.5 + 0.5 * (l * 0.067 + u * 4. - frame as f32 * 0.135).sin();
                rgb = [l * 1.6, 255. * m, 238. - l * 0.67]
            }
            _ => return,
        }
        for j in 0..3 {
            p[j] = mix(c[j], rgb[j].clamp(0., c[3]), k).round() as u8
        }
    }
}
