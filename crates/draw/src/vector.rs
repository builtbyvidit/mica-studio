use super::*;
use std::f32::consts::{FRAC_PI_2, TAU};
use tiny_skia::{LineCap, LineJoin, Path as Outline, Stroke};

pub(super) fn rect(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<Outline> {
    let r = r.max(0.).min(w.min(h) * 0.5);
    if r <= 0. {
        return Some(PathBuilder::from_rect(Rect::from_xywh(x, y, w, h)?));
    }
    let (right, bottom) = (x + w, y + h);
    let mut b = PathBuilder::new();
    let c = r * 0.447715;
    b.move_to(x + r, y);
    b.line_to(right - r, y);
    b.cubic_to(right - c, y, right, y + c, right, y + r);
    b.line_to(right, bottom - r);
    b.cubic_to(right, bottom - c, right - c, bottom, right - r, bottom);
    b.line_to(x + r, bottom);
    b.cubic_to(x + c, bottom, x, bottom - c, x, bottom - r);
    b.line_to(x, y + r);
    b.cubic_to(x, y + c, x + c, y, x + r, y);
    b.close();
    b.finish()
}

fn svg(path: &str, w: f32, h: f32) -> Result<Option<Outline>> {
    use svgtypes::SimplePathSegment::*;
    let mut b = PathBuilder::new();
    for cmd in svgtypes::SimplifyingPathParser::from(path) {
        match cmd.map_err(|e| format!("Check the shape path. {e}"))? {
            MoveTo { x, y } => b.move_to(x as f32, y as f32),
            LineTo { x, y } => b.line_to(x as f32, y as f32),
            Quadratic { x1, y1, x, y } => b.quad_to(x1 as f32, y1 as f32, x as f32, y as f32),
            CurveTo {
                x1,
                y1,
                x2,
                y2,
                x,
                y,
            } => b.cubic_to(
                x1 as f32, y1 as f32, x2 as f32, y2 as f32, x as f32, y as f32,
            ),
            ClosePath => b.close(),
        }
    }
    Ok(b.finish().and_then(|p| {
        let r = p.bounds();
        let transform = Transform::from_translate(-r.x(), -r.y())
            .post_scale(w / r.width().max(1.), h / r.height().max(1.));
        p.transform(transform)
    }))
}

fn chart(dst: &mut Pixmap, c: &Clip, pose: Pose, ratio: f32) -> Result<()> {
    let data = c
        .data
        .as_deref()
        .filter(|v| !v.is_empty())
        .ok_or("Add data to this chart.")?;
    let n = data.len() as f32;
    let peak = data.iter().map(|d| d.value.abs()).fold(1e-10, f64::max);
    let total = data.iter().map(|d| d.value.abs()).sum::<f64>().max(1e-10);
    let xform = pose.transform(ratio);
    let mask = pose.mask(dst, ratio);
    let (w, h) = (pose.w, pose.h);
    let palette = ["#a9ef70", "#63c8fd", "#fdc557", "#cc99ff", "#fd857e"];
    let kind = c.chart.as_deref().unwrap_or("column");
    let mut path = PathBuilder::new();
    let mut theta = -FRAC_PI_2;
    for (i, d) in data.iter().enumerate() {
        let v = (d.value.abs() / peak) as f32;
        let fill = d
            .color
            .as_deref()
            .or(c.fill.as_deref())
            .unwrap_or(palette[i % palette.len()]);
        let ink = pigment(fill, w, h, pose.alpha, pose.blend);
        let shape = match kind {
            "bar" => rect(
                0.,
                (i as f32 + 0.1) * h / n,
                v * w,
                h / n * 0.8,
                pose.radius,
            ),
            "donut" => {
                let mut outline = PathBuilder::new();
                let radius = w.min(h) * 0.4;
                let angle = TAU * (d.value.abs() / total) as f32;
                let steps = (angle * 32.).ceil().max(1.) as u32;
                for s in 0..=steps {
                    let a = theta + angle * s as f32 / steps as f32;
                    let (x, y) = (w * 0.5 + radius * a.cos(), h * 0.5 + radius * a.sin());
                    if s == 0 {
                        outline.move_to(x, y)
                    } else {
                        outline.line_to(x, y)
                    }
                }
                theta += angle;
                if let Some(outline) = outline.finish() {
                    dst.stroke_path(
                        &outline,
                        &ink,
                        &Stroke {
                            width: radius * 0.47,
                            ..Default::default()
                        },
                        xform,
                        mask.as_ref(),
                    )
                }
                None
            }
            "line" => {
                let x = w * i as f32 / (n - 1.).max(1.);
                let y = h * (1. - v);
                if i == 0 {
                    path.move_to(x, y)
                } else {
                    path.line_to(x, y)
                }
                PathBuilder::from_circle(x, y, (h * 0.02).max(2.))
            }
            _ => rect(
                (i as f32 + 0.1) * w / n,
                h * (1. - v),
                w / n * 0.8,
                v * h,
                pose.radius,
            ),
        };
        if let Some(shape) = shape {
            dst.fill_path(&shape, &ink, FillRule::Winding, xform, mask.as_ref())
        }
    }
    if let Some(path) = path.finish() {
        let ink = pigment(
            c.stroke
                .as_deref()
                .or(c.fill.as_deref())
                .unwrap_or("#ffffff"),
            w,
            h,
            pose.alpha,
            pose.blend,
        );
        dst.stroke_path(
            &path,
            &ink,
            &Stroke {
                width: c.stroke_width.unwrap_or((h * 0.01).max(2.)),
                line_join: LineJoin::Round,
                ..Default::default()
            },
            xform,
            mask.as_ref(),
        );
    }
    Ok(())
}

pub(super) fn draw(dst: &mut Pixmap, c: &Clip, t: f64, mut pose: Pose, ratio: f32) -> Result<()> {
    if c.kind == "chart" {
        return chart(dst, c, pose, ratio);
    }
    let (w, h) = (pose.w, pose.h);
    let shape = c.shape.as_deref().unwrap_or("rect");
    if matches!(
        shape,
        "torus"
            | "knot"
            | "sphere"
            | "helix"
            | "cylinder"
            | "cone"
            | "ribbon"
            | "wave"
            | "capsule"
            | "symbol"
            | "lettering"
            | "mesh"
    ) {
        return mesh::draw(dst, c, t, pose, ratio);
    }
    if shape == "sticker" {
        return design::sticker(
            dst,
            c.ornament.unwrap_or(0),
            pose.transform(ratio).pre_scale(w / 32., h / 32.),
            pose.alpha,
            pose.blend,
            pose.mask(dst, ratio).as_ref(),
        );
    }
    if matches!(shape, "cube" | "gem" | "pyramid" | "prism") {
        if c.finish.is_some() {
            return mesh::draw(dst, c, t, pose, ratio);
        }
        return solid(dst, c, t, pose, ratio, shape);
    }
    let outline = match shape {
        "ellipse" => Rect::from_xywh(0., 0., w, h).and_then(PathBuilder::from_oval),
        "polygon" | "star" => {
            let mut b = PathBuilder::new();
            let count = c.points.unwrap_or(5) * if shape == "star" { 2 } else { 1 };
            for i in 0..count {
                let a = TAU * i as f32 / count as f32 - FRAC_PI_2;
                let r = if shape == "star" && i % 2 == 1 {
                    0.225
                } else {
                    0.5
                };
                let (x, y) = ((0.5 + r * a.cos()) * w, (0.5 + r * a.sin()) * h);
                if i == 0 {
                    b.move_to(x, y)
                } else {
                    b.line_to(x, y)
                }
            }
            b.close();
            b.finish()
        }
        "path" => svg(c.path.as_deref().unwrap_or(""), w, h)?,
        "line" => {
            let mut b = PathBuilder::new();
            b.move_to(0., h * 0.5);
            b.line_to(w, h * 0.5);
            b.finish()
        }
        _ => rect(0., 0., w, h, pose.radius),
    };
    let Some(outline) = outline else {
        return Ok(());
    };
    let stroke = c.at(
        "strokeWidth",
        t,
        c.stroke_width,
        if shape == "line" || c.stroke.is_some() {
            4.
        } else {
            0.
        },
        1.,
    );
    pose.reveal = pose
        .reveal
        .min(c.at("draw", t, c.draw, 1., 1.).clamp(0., 1.));
    if pose.reveal <= 0. {
        return Ok(());
    }
    let m = pose.mask(dst, ratio);
    let transform = pose.transform(ratio);
    let draw_raw = |surface: &mut Pixmap, xform: Transform| {
        let color = c.fill.as_deref().unwrap_or("#ffffff");
        if shape != "line" {
            let ink = pigment(color, w, h, pose.alpha, pose.blend);
            surface.fill_path(&outline, &ink, FillRule::Winding, xform, m.as_ref())
        }
        if stroke > 0. {
            let ink = pigment(
                c.stroke.as_deref().unwrap_or(color),
                w,
                h,
                pose.alpha,
                pose.blend,
            );
            surface.stroke_path(
                &outline,
                &ink,
                &Stroke {
                    width: stroke,
                    line_join: LineJoin::Round,
                    line_cap: LineCap::Round,
                    ..Default::default()
                },
                xform,
                m.as_ref(),
            )
        }
    };
    if pose.blur > 0. {
        let mut tmp = canvas(dst.width(), dst.height())?;
        draw_raw(&mut tmp, transform);
        media::blur(&mut tmp, (pose.blur * ratio).round() as usize);
        dst.draw_pixmap(
            0,
            0,
            tmp.as_ref(),
            &Default::default(),
            Transform::identity(),
            None,
        );
    } else {
        draw_raw(dst, transform)
    }
    Ok(())
}

// Convex primitives in camera space. Sort faces by depth before projecting.
fn solid(dst: &mut Pixmap, c: &Clip, t: f64, pose: Pose, ratio: f32, shape: &str) -> Result<()> {
    let yaw = c.at("yaw", t, c.yaw, 36., 1.).to_radians();
    let pitch = c.at("tilt", t, c.tilt, -22., 1.).to_radians();
    let (sy, cy) = yaw.sin_cos();
    let (sx, cx) = pitch.sin_cos();
    let transform = |[x, y, z]: [f32; 3]| {
        let z1 = z * cy - x * sy;
        [x * cy + z * sy, y * cx - z1 * sx, y * sx + z1 * cx]
    };
    let count = match shape {
        "cube" | "pyramid" => 4,
        "prism" => 6,
        _ => 8,
    };
    let ring = |i: usize, h: f32| {
        let a = (i as f32 + 0.5) * TAU / count as f32;
        transform([a.cos(), h, a.sin()])
    };
    let mut faces = Vec::new();
    for i in 0..count {
        match shape {
            "gem" => {
                for h in [-1.35, 1.35] {
                    faces.push(vec![ring(i, 0.), ring(i + 1, 0.), transform([0., h, 0.])]);
                }
            }
            "pyramid" => faces.push(vec![
                ring(i, 0.7),
                ring(i + 1, 0.7),
                transform([0., -1.2, 0.]),
            ]),
            _ => faces.push(vec![
                ring(i, 0.7),
                ring(i + 1, 0.7),
                ring(i + 1, -0.7),
                ring(i, -0.7),
            ]),
        }
    }
    if shape != "gem" {
        faces.push((0..count).map(|i| ring(i, 0.7)).collect())
    }
    if matches!(shape, "cube" | "prism") {
        faces.push((0..count).map(|i| ring(i, -0.7)).collect())
    }
    let center = |f: &Vec<[f32; 3]>, k: usize| f.iter().map(|p| p[k]).sum::<f32>() / f.len() as f32;
    faces.sort_by(|a, b| center(a, 2).total_cmp(&center(b, 2)));
    let m = pose.mask(dst, ratio);
    let transform = pose.transform(ratio);
    let base = c
        .fill
        .as_deref()
        .and_then(paint::color)
        .unwrap_or(Color::from_rgba8(183, 151, 255, 255));
    for face in faces {
        let delta = |i: usize, j: usize| face[i][j] - face[0][j];
        let cross = |i: usize, j: usize| delta(1, i) * delta(2, j) - delta(2, i) * delta(1, j);
        let (x, y, z) = (cross(1, 2), cross(2, 0), cross(0, 1));
        let len = (x * x + y * y + z * z).sqrt().max(0.001);
        let sign = (x * center(&face, 0) + y * center(&face, 1) + z * center(&face, 2)).signum();
        let light = ((-x * 0.45 - y * 0.75 + z * 0.49) * sign / len).max(0.);
        let channel = |ch: f32| (ch * (0.38 + light * 0.73) + 0.18 * light.powi(7)).min(1.);
        let mut ink = Paint::default();
        ink.blend_mode = pose.blend;
        ink.set_color(
            Color::from_rgba(
                channel(base.red()),
                channel(base.green()),
                channel(base.blue()),
                base.alpha() * pose.alpha,
            )
            .unwrap_or(base),
        );
        let mut outline = PathBuilder::new();
        for (i, [x, y, z]) in face.iter().enumerate() {
            let f = 1.45 / (4.65 - z);
            let (u, v) = (pose.w * (0.5 + x * f), pose.h * (0.5 + y * f));
            if i == 0 {
                outline.move_to(u, v)
            } else {
                outline.line_to(u, v)
            }
        }
        outline.close();
        if let Some(path) = outline.finish() {
            dst.fill_path(&path, &ink, FillRule::Winding, transform, m.as_ref());
            if let Some(stroke) = &c.stroke {
                dst.stroke_path(
                    &path,
                    &pigment(stroke, pose.w, pose.h, pose.alpha, pose.blend),
                    &Stroke {
                        width: c.stroke_width.unwrap_or(1.),
                        ..Default::default()
                    },
                    transform,
                    m.as_ref(),
                );
            }
        }
    }
    Ok(())
}
