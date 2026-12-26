use super::*;
fn smooth(v: f32) -> f32 {
    let v = v.clamp(0., 1.);
    v * v * (3. - 2. * v)
}
/// Mask coordinates follow the source, including its crop, pan and rotation.
pub(super) fn cut(p: &mut Pixmap, c: &Clip, t: f64) {
    let at = |k, v, d| c.at(k, t, v, d, 1.);
    let key = c
        .key_color
        .as_deref()
        .and_then(paint::color)
        .map(|v| [v.red(), v.green(), v.blue()]);
    let mask = c.mask.as_deref().unwrap_or("off");
    if mask == "off" && key.is_none() {
        return;
    }
    let tol = at("tolerance", c.tolerance, 0.18);
    let soft = at("softness", c.softness, 0.1).max(0.001);
    let spill = at("despill", c.despill, 0.55);
    let w = p.width() as f32;
    let h = p.height() as f32;
    let cx = at("maskX", c.mask_x, 0.5) * w;
    let cy = at("maskY", c.mask_y, 0.5) * h;
    let sx = 2. / (w * at("maskWidth", c.mask_w, 0.7)).max(0.01);
    let sy = 2. / (h * at("maskHeight", c.mask_h, 0.7)).max(0.01);
    let (sin, cos) = at("maskAngle", c.mask_angle, 0.).to_radians().sin_cos();
    let feather = at("maskSoft", c.mask_soft, 0.04).max(sx.max(sy));
    let chroma = |[r, g, b]: [f32; 3]| [r - g, b - g];
    let target = chroma(key.unwrap_or_default());
    let norm = (target[0] * target[0] + target[1] * target[1]).max(1e-5);
    for (row, line) in p.data_mut().chunks_exact_mut(w as usize * 4).enumerate() {
        let dy = row as f32 + 0.5 - cy;
        for (col, px) in line.chunks_exact_mut(4).enumerate() {
            if px[3] == 0 {
                continue;
            }
            let mut alpha = 1.;
            if mask != "off" {
                let dx = col as f32 + 0.5 - cx;
                let x = (dx * cos + dy * sin) * sx;
                let y = (dy * cos - dx * sin) * sy;
                let dist = match mask {
                    "split" => x,
                    "stripe" => y.abs() - 1.,
                    "rectangle" => x.abs().max(y.abs()) - 1.,
                    "diamond" => x.abs() + y.abs() - 1.,
                    "heart" => {
                        let v = y + 0.54 * x.abs().sqrt() - 0.27;
                        (x * x + v * v).sqrt() - 0.83
                    }
                    "star" => {
                        let a = (x.atan2(-y) / std::f32::consts::TAU * 5.).rem_euclid(1.);
                        (x * x + y * y).sqrt() - 1. / (1. + (1. - (2. * a - 1.).abs()) * 1.25)
                    }
                    _ => (x * x + y * y).sqrt() - 1.,
                };
                alpha = smooth(0.5 - dist / feather);
                if c.invert.unwrap_or(false) {
                    alpha = 1. - alpha
                }
            }
            let a = px[3] as f32;
            let mut rgb = [px[0], px[1], px[2]].map(|v| v as f32 / a);
            if let Some(color) = key {
                let uv = chroma(rgb);
                let distance = if norm < 0.04 {
                    (0..3)
                        .map(|i| (rgb[i] - color[i]).powi(2))
                        .sum::<f32>()
                        .sqrt()
                        * 0.57735
                } else {
                    ((uv[0] - target[0]).powi(2) + (uv[1] - target[1]).powi(2)).sqrt() * 0.7071
                };
                alpha *= smooth((distance - tol) / soft);
                let projection = (uv[0] * target[0] + uv[1] * target[1]) / norm;
                let suppression = spill
                    * projection.clamp(0., 1.)
                    * (1. - smooth((distance - tol - soft) / 0.35));
                let mid = (color[0] + color[1] + color[2]) / 3.;
                for k in 0..3 {
                    rgb[k] = (rgb[k] - suppression * (color[k] - mid)).clamp(0., 1.)
                }
            }
            px[3] = (a * alpha + 0.5) as u8;
            for k in 0..3 {
                px[k] = (rgb[k] * px[3] as f32 + 0.5) as u8
            }
        }
    }
}

/// A fixed 17³ RGB grid, red axis fastest. Projects embed the table for offline export.
pub(super) fn lut(p: &mut Pixmap, hex: &str, strength: f32) {
    if hex.len() != 17 * 17 * 17 * 6 || !hex.is_ascii() || strength <= 0. {
        return;
    }
    let Ok(table) = (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16))
        .collect::<std::result::Result<Vec<_>, _>>()
    else {
        return;
    };
    let lerp = |a: f32, b: f32, k: f32| a + (b - a) * k;
    for v in p.data_mut().chunks_exact_mut(4) {
        let a = v[3] as f32;
        if a == 0. {
            continue;
        }
        let [r, g, b] = [v[0], v[1], v[2]].map(|x| (16. * x as f32 / a).min(16.));
        let [x, y, z] = [r, g, b].map(|x| (x as usize).min(15));
        let start = 3 * (x + 17 * (y + 17 * z));
        for i in 0..3 {
            let row = |n: usize| lerp(table[n] as f32, table[n + 3] as f32, r - x as f32);
            let plane = |n: usize| lerp(row(n), row(n + 51), g - y as f32);
            let k = lerp(plane(start + i), plane(start + i + 867), b - z as f32);
            v[i] = (lerp(v[i] as f32, k * a / 255., strength.clamp(0., 1.)) + 0.5) as u8
        }
    }
}

#[test]
fn key_and_mask_preserve_alpha() {
    let mut pic = canvas(5, 5).unwrap();
    pic.fill(Color::from_rgba8(0, 255, 0, 255));
    pic.data_mut()[48..52].copy_from_slice(&[128, 0, 0, 128]);
    let mut c = Clip {
        key_color: Some("#00ff00".into()),
        ..Default::default()
    };
    cut(&mut pic, &c, 0.);
    assert_eq!(&pic.data()[..4], &[0; 4]);
    assert_eq!(&pic.data()[48..52], &[128, 0, 0, 128]);
    c.mask = Some("circle".into());
    c.invert = Some(true);
    cut(&mut pic, &c, 0.);
    assert_eq!(&pic.data()[48..52], &[0; 4]);
}
