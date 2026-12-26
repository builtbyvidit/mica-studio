//! Small software rasterizer for overlays. Only the projected layer gets
//! a depth buffer, irrespective of the output frame resolution.
use super::*;
use std::{
    cell::RefCell,
    f32::consts::{PI, TAU},
    rc::Rc,
};
type V = [f32; 3];
type Face = [usize; 3];
fn sub(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] - b[i])
}
fn add(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] + b[i])
}
fn mul(v: V, s: f32) -> V {
    v.map(|x| x * s)
}
fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn norm(v: V) -> V {
    mul(v, 1. / dot(v, v).sqrt().max(1e-9))
}
#[derive(Default)]
struct Mesh {
    points: Vec<V>,
    faces: Vec<Face>,
    normals: Vec<V>,
}
fn obj(s: &str) -> Result<Mesh> {
    if s.len() > 2_000_000 {
        return Err("Choose an OBJ under 2 MB.".into());
    }
    let mut m = Mesh::default();
    let mut lo = [f32::MAX; 3];
    let mut hi = [-f32::MAX; 3];
    for line in s.lines() {
        let mut fields = line.split('#').next().unwrap_or("").split_whitespace();
        match fields.next() {
            Some("v") => {
                let mut p = [0.; 3];
                for i in 0..3 {
                    let mut x = fields
                        .next()
                        .and_then(|v| v.parse::<f32>().ok())
                        .filter(|v| v.is_finite() && v.abs() < 1e8)
                        .ok_or("Invalid OBJ vertex.")?;
                    if i == 1 {
                        x = -x;
                    }
                    lo[i] = lo[i].min(x);
                    hi[i] = hi[i].max(x);
                    p[i] = x;
                }
                m.points.push(p);
            }
            Some("f") => {
                let mut ids = Vec::new();
                for token in fields {
                    let v = token
                        .split('/')
                        .next()
                        .and_then(|v| v.parse::<i64>().ok())
                        .filter(|v| *v != 0)
                        .ok_or("Invalid OBJ face.")?;
                    let n = if v < 0 {
                        m.points.len() as i64 + v
                    } else {
                        v - 1
                    };
                    if n < 0 || n as usize >= m.points.len() {
                        return Err("OBJ face references an unknown vertex.".into());
                    }
                    ids.push(n as usize);
                    if ids.len() > 1024 {
                        return Err("Triangulate large faces before import.".into());
                    }
                }
                for i in 2..ids.len() {
                    m.faces.push([ids[0], ids[i - 1], ids[i]])
                }
            }
            _ => {}
        }
        if m.faces.len() > 24000 || m.points.len() > 32000 {
            return Err("Reduce this OBJ to 24,000 triangles or fewer.".into());
        }
    }
    if m.faces.is_empty() {
        return Err("Choose an OBJ with vertices and faces.".into());
    }
    let center = mul(add(lo, hi), 0.5);
    let radius = m
        .points
        .iter()
        .map(|v| sub(*v, center))
        .map(|v| dot(v, v))
        .fold(0., f32::max)
        .sqrt();
    if radius < 1e-7 {
        return Err("The model has no volume.".into());
    }
    for p in &mut m.points {
        *p = mul(sub(*p, center), 1. / radius)
    }
    Ok(m)
}
pub fn check_obj(s: &str) -> Result<usize> {
    Ok(obj(s)?.faces.len())
}

fn curve(knot: bool, u: f32) -> V {
    if knot {
        let r = 0.56 + 0.225 * (3. * u).cos();
        [
            r * (2. * u).cos(),
            r * (2. * u).sin(),
            0.32 * (3. * u).sin(),
        ]
    } else {
        [0.54 * u.cos(), u * 0.085 - 0.8, 0.54 * u.sin()]
    }
}
fn shape(name: &str, x: f32, y: f32) -> V {
    let u = x * TAU;
    let v = y * TAU;
    let (s, c) = u.sin_cos();
    let (sv, cv) = v.sin_cos();
    match name {
        "torus" => {
            let d = 0.67 + 0.29 * cv;
            [c * d, sv * 0.29, s * d]
        }
        "knot" | "helix" => {
            let knot = name == "knot";
            let a = if knot { u } else { u * 3. };
            let tangent = norm(sub(curve(knot, a + 0.001), curve(knot, a - 0.001)));
            let n = norm(cross(
                tangent,
                if knot { [0., 0., 1.] } else { [0., 1., 0.] },
            ));
            let r = if knot { 0.143 } else { 0.123 };
            add(
                curve(knot, a),
                add(mul(n, r * cv), mul(cross(tangent, n), r * sv)),
            )
        }
        "ribbon" => {
            let t = (y - 0.5) * 0.74;
            let r = 0.64 + t * (u * 1.5).cos();
            [r * c, t * (u * 1.5).sin(), r * s]
        }
        "wave" => [
            x * 1.7 - 0.85,
            y * 1.45 - 0.725,
            (2. * u + v).sin() * 0.155 + (2.5 * v).sin() * 0.095,
        ],
        "cylinder" | "cone" => {
            let radius = if name == "cone" { y * 0.77 } else { 0.64 };
            [c * radius, y * 1.54 - 0.77, s * radius]
        }
        "capsule" => {
            let angle = (y - 0.5) * PI;
            let r = angle.cos() * 0.5;
            [c * r, angle.sin() * 0.5 + angle.signum() * 0.46, s * r]
        }
        _ => {
            let (a, b) = ((y - 0.5) * PI).sin_cos();
            [b * c * 0.93, a * 0.93, b * s * 0.93]
        }
    }
}
fn procedural(name: &str) -> Mesh {
    if matches!(name, "cube" | "prism" | "gem" | "pyramid") {
        let mut mesh = Mesh::default();
        let sides = match name {
            "gem" => 8,
            "prism" => 6,
            _ => 4,
        };
        for sign in [-1., 1.] {
            for i in 0..sides {
                let a = TAU * (i as f32 + 0.5) / sides as f32;
                mesh.points.push([
                    a.cos() * 0.78,
                    if name == "gem" { 0. } else { 0.55 * sign },
                    a.sin() * 0.78,
                ])
            }
        }
        mesh.points.push([0., -1., 0.]);
        mesh.points.push([0., 1., 0.]);
        for i in 0..sides {
            let j = (i + 1) % sides;
            if name == "gem" {
                mesh.faces
                    .extend([[i, j, 2 * sides], [i, j, 2 * sides + 1]])
            } else {
                if i >= 2 {
                    mesh.faces.push([sides, sides + i - 1, sides + i])
                }
                if name == "pyramid" {
                    mesh.faces.push([i + sides, j + sides, 2 * sides])
                } else {
                    mesh.faces
                        .extend([[i, j, i + sides], [j, j + sides, i + sides]]);
                    if i >= 2 {
                        mesh.faces.push([0, i - 1, i])
                    }
                }
            }
        }
        return mesh;
    }
    let mut m = Mesh::default();
    let (w, h) = match name {
        "knot" | "helix" => (108, 14),
        "cone" | "cylinder" => (48, 3),
        "wave" => (36, 28),
        _ => (52, 26),
    };
    for i in 0..=w {
        for j in 0..=h {
            let (u, v) = (i as f32 / w as f32, j as f32 / h as f32);
            let p = shape(name, u, v);
            let du = sub(shape(name, u + 0.0005, v), shape(name, u - 0.0005, v));
            let dv = sub(shape(name, u, v + 0.0005), shape(name, u, v - 0.0005));
            let normal = if name == "sphere" {
                norm(p)
            } else {
                norm(cross(du, dv))
            };
            m.points.push(p);
            m.normals.push(normal);
            if i < w && j < h {
                let a = i * (h + 1) + j;
                let b = a + h + 1;
                m.faces.extend([[a, b, b + 1], [a, b + 1, a + 1]])
            }
        }
    }
    if matches!(name, "cylinder" | "cone") {
        for j in [0, h] {
            if j == 0 && name == "cone" {
                continue;
            }
            let base = m.points.len();
            let sign = if j == 0 { -1. } else { 1. };
            for i in 0..=w {
                m.points.push(m.points[i * (h + 1) + j]);
                m.normals.push([0., sign, 0.]);
            }
            for i in 1..w - 1 {
                m.faces.push([base, base + i, base + i + 1])
            }
        }
    }
    m
}
thread_local! {
    static CACHE:RefCell<Vec<(String,Rc<Mesh>)>>=const{RefCell::new(Vec::new())};
}
#[path = "extrude.rs"]
mod extrude;
fn geometry(c: &Clip) -> Result<Rc<Mesh>> {
    let name = c.shape.as_deref().unwrap_or("sphere");
    let solid_key;
    let key = if matches!(name, "lettering" | "symbol") {
        solid_key = format!("{name}/{:?}/{:?}/{:?}", c.symbol, c.lettering, c.typeface);
        &solid_key
    } else if name == "mesh" {
        c.model.as_deref().unwrap_or("")
    } else {
        name
    };
    CACHE.with(|store| {
        let mut list = store.borrow_mut();
        if let Some(found) = list.iter().find(|item| item.0 == key) {
            return Ok(found.1.clone());
        }
        let m = Rc::new(if name == "mesh" {
            obj(key)?
        } else if matches!(name, "symbol" | "lettering") {
            extrude::solid(c)?
        } else {
            procedural(name)
        });
        if list.len() >= 3 {
            list.remove(0);
        }
        list.push((key.into(), m.clone()));
        Ok(m)
    })
}
pub(super) fn draw(dst: &mut Pixmap, c: &Clip, t: f64, pose: Pose, ratio: f32) -> Result<()> {
    let mesh = geometry(c)?;
    let at = |key, v, d| c.at(key, t, v, d, 1.);
    let (sy, cy) = at("yaw", c.yaw, 36.).to_radians().sin_cos();
    let (sx, cx) = at("tilt", c.tilt, -22.).to_radians().sin_cos();
    let depth = if matches!(c.shape.as_deref(), Some("lettering" | "symbol")) {
        at("thickness", c.thickness, 0.105).clamp(0.01, 0.6)
    } else {
        at("depth", c.depth, 1.).clamp(0.05, 3.)
    };
    let edge = at("rim", c.rim, 0.).clamp(0., 2.);
    let lens = at("lens", c.lens, 4.6).clamp(2., 18.);
    let (ls, lc) = at("light", c.light, -125.).to_radians().sin_cos();
    let light = norm([lc, ls, 0.82]);
    let half = norm(add(light, [0., 0., 1.]));
    let rotate = |[x, y, z]: V| {
        let d = z * cy - x * sy;
        [x * cy + z * sy, y * cx - d * sx, y * sx + d * cx]
    };
    let w = (pose.w * pose.scale * ratio * 1.17).ceil().clamp(8., 2000.) as usize;
    let h = (pose.h * pose.scale * ratio * 1.17).ceil().clamp(8., 2000.) as usize;
    let mut surface = canvas(w as u32, h as u32)?;
    let mut zbuf = vec![f32::NEG_INFINITY; w * h];
    let pixels = surface.data_mut();
    let world: Vec<V> = mesh
        .points
        .iter()
        .map(|&[x, y, z]| mul(rotate([x, y, z * depth]), 1. / depth.max(1.)))
        .collect();
    let points: Vec<V> = world
        .iter()
        .map(|&[x, y, z]| {
            let f = 0.413 * lens / (lens - z).max(0.2);
            [
                w as f32 * (0.5 + x * f),
                h as f32 * (0.5 + y * f),
                1. / (lens - z).max(0.2),
            ]
        })
        .collect();
    let normals: Vec<V> = mesh
        .normals
        .iter()
        .map(|&[x, y, z]| norm(rotate([x, y, z / depth])))
        .collect();
    let base = c
        .fill
        .as_deref()
        .and_then(paint::color)
        .unwrap_or(Color::from_rgba8(178, 148, 255, 255));
    let ink = [base.red(), base.green(), base.blue()];
    let finish = c.finish.as_deref().unwrap_or("satin");
    let extruded = matches!(c.shape.as_deref(), Some("lettering" | "symbol"));
    let polished = extruded
        && matches!(
            finish,
            "pearl" | "gold" | "chrome" | "copper" | "obsidian" | "satin"
        );
    let shade = |n: V| {
        let n = if n[2] < 0. { mul(n, -1.) } else { n };
        let d = dot(n, light).clamp(0., 1.);
        let rim = (1. - n[2].min(1.)).powi(3);
        let spec = dot(n, half).clamp(0., 1.);
        let (fill, spark) = match finish {
            "chrome" => {
                let sky = 0.5 + 0.5 * (n[1] * 10. + ls + n[0] * 4.).sin();
                (
                    0.15 + sky * 0.8 + d * 0.17,
                    sky.powi(8) * 0.65 + spec.powi(18) * 0.83 + rim * 0.45,
                )
            }
            "clay" => (0.29 + 0.74 * d, 0.07 * spec.powi(8)),
            "wire" => (0.72, 0.23),
            "toon" => (
                if d > 0.77 {
                    1.
                } else if d > 0.3 {
                    0.7
                } else {
                    0.33
                },
                if spec > 0.98 { 0.45 } else { 0. },
            ),
            "neon" => (0.1 + 1.85 * rim + spec.powi(7), rim * 0.87 + 0.13 * d),
            _ => (
                0.27 + 0.72 * d + 0.33 * rim,
                spec.powi(32) * 0.54 + rim * 0.21,
            ),
        };
        let reflect = (0.5 + 0.5 * (8.5 * n[1] + 3. * n[0] + ls).sin()).powi(4);
        let out = match finish {
            "pearl" => {
                let wave = 4. * n[0] + 2.5 * n[1] + ls;
                [0., 2.1, 4.2].map(|a| {
                    0.37 + 0.20 * (wave + a).cos() + 0.38 * d + 0.27 * rim + 0.6 * spec.powi(16)
                })
            }
            "gold" | "copper" => {
                let tint = if finish == "gold" {
                    [1., 0.68, 0.22]
                } else {
                    [1., 0.36, 0.17]
                };
                tint.map(|ch| {
                    ch * (0.31 + d * 0.75 + reflect * 0.53)
                        + 0.36 * reflect
                        + spec.powi(23)
                        + 0.15 * rim
                })
            }
            "obsidian" => {
                ink.map(|ch| ch * (0.06 + 0.13 * d) + 0.34 * reflect + spec.powi(36) + 0.4 * rim)
            }
            _ => ink.map(|ch| ch * fill + spark),
        };
        out.map(|ch| ((ch + edge * rim).clamp(0., 1.) * 255.) as u8)
    };
    let mut work = 0usize;
    for &[i, j, k] in &mesh.faces {
        let [a, b, d] = [points[i], points[j], points[k]];
        let (u, v) = (sub(b, a), sub(d, a));
        let den = u[0] * v[1] - u[1] * v[0];
        if den.abs() < 0.0001 {
            continue;
        }
        let bounds = |k: usize, m: usize| {
            (
                (a[k].min(b[k]).min(d[k]) as usize).min(m),
                (a[k].max(b[k]).max(d[k]).ceil() as usize).min(m),
            )
        };
        let (x0, x1) = bounds(0, w);
        let (y0, y1) = bounds(1, h);
        work += (x1 - x0) * (y1 - y0);
        if work > 125_000_000 {
            return Err("Reduce the mesh complexity or size.".into());
        }
        let normal = norm(cross(sub(world[j], world[i]), sub(world[k], world[i])));
        let flat = shade(normal);
        for y in y0..y1 {
            let dy = y as f32 + 0.5 - a[1];
            for x in x0..x1 {
                let dx = x as f32 + 0.5 - a[0];
                let m = (dx * v[1] - dy * v[0]) / den;
                let n = (dy * u[0] - dx * u[1]) / den;
                let o = 1. - m - n;
                if m.min(n).min(o) < -0.00001 {
                    continue;
                }
                let index = y * w + x;
                let z = m * b[2] + n * d[2] + o * a[2];
                if z <= zbuf[index] {
                    continue;
                }
                zbuf[index] = z;
                let pixel = &mut pixels[4 * index..4 * index + 4];
                if finish == "wire" && m.min(n).min(o) * den.abs().sqrt() > 0.68 {
                    pixel.fill(0);
                    continue;
                }
                let rgb = if normals.is_empty() {
                    flat
                } else {
                    shade(norm(add(
                        add(mul(normals[i], o * a[2]), mul(normals[j], m * b[2])),
                        mul(normals[k], n * d[2]),
                    )))
                };
                // Use perspective-correct surface normals to light the caps independently
                // of their triangulation. A broad softbox spans the whole title.
                let rgb = if polished {
                    let side = normal[2].abs().min(1.);
                    let u = x as f32 / w as f32 - 0.5;
                    let v = y as f32 / h as f32 - 0.5;
                    let axis = u * lc + v * ls;
                    let reflection = (axis * 12. + 3. * ls + 2. * sy).cos() * 0.5 + 0.5;
                    let gleam = reflection.powi(6);
                    if finish == "pearl" {
                        let wave = 7. * u - 11. * v + ls + sy * 3.;
                        let sheen = 0.12 * reflection + 0.19 * gleam;
                        let level = (0.25 + 0.69 * side.powi(3)) * (1. + 0.22 * (axis * 5.).sin());
                        let film = [
                            0.76 + 0.16 * wave.sin(),
                            0.75 + 0.16 * (wave - 1.9).sin(),
                            0.99 + 0.05 * (wave + 1.3).sin(),
                        ];
                        std::array::from_fn(|i| {
                            ((film[i] * level + sheen + ink[i] * 0.075 + edge * (1. - side) * 0.42)
                                * 255.) as u8
                        })
                    } else {
                        rgb.map(|x| {
                            (x as f32 * (0.46 + 0.38 * side + 0.26 * reflection) + 68. * gleam)
                                as u8
                        })
                    }
                } else {
                    rgb
                };
                pixel[..3].copy_from_slice(&rgb);
                pixel[3] = 255;
            }
        }
    }
    if polished {
        let bevel = (w.min(h) / 330).clamp(1, 5);
        let threshold = 0.001 / (lens * lens);
        for y in bevel..h - bevel {
            for x in bevel..w - bevel {
                let j = y * w + x;
                let z = zbuf[j];
                if !z.is_finite() {
                    continue;
                }
                let mut glint = 0.;
                for step in 1..=bevel {
                    let edge = |i: usize| {
                        if z - zbuf[i] > threshold * 28. * step as f32 / bevel as f32 {
                            1.
                        } else {
                            0.
                        }
                    };
                    glint += (edge(j - step) - edge(j + step)) * 0.52
                        + (edge(j - step * w) - edge(j + step * w)) * 0.8;
                }
                let bias = glint * 88. / bevel as f32;
                for ch in &mut pixels[j * 4..j * 4 + 3] {
                    *ch = (*ch as f32 + bias) as u8
                }
            }
        }
    }
    let tr = pose
        .transform(ratio)
        .pre_scale(pose.w / w as f32, pose.h / h as f32);
    dst.draw_pixmap(
        0,
        0,
        surface.as_ref(),
        &tiny_skia::PixmapPaint {
            opacity: pose.alpha * base.alpha(),
            blend_mode: pose.blend,
            quality: tiny_skia::FilterQuality::Bilinear,
        },
        tr,
        pose.mask(dst, ratio).as_ref(),
    );
    Ok(())
}
#[test]
fn face_indices() {
    assert_eq!(
        check_obj("v 0 1 0\nv 0 0 1\nv 1 0 0\nf -3/1/2 -2 -1").unwrap(),
        1
    );
    assert!(check_obj("v 0 0 0\nf 1 2 3").is_err());
    assert!(check_obj("v NaN 0 0").is_err());
}
