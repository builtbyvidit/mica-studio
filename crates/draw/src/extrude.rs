//! Tessellate glyphs and vector marks. The front, back and contour walls
//! share a coordinate system, so counters stay open as the camera orbits.
use super::*;
use lyon_tessellation::{
    math::{point, Point},
    path::{iterator::PathIterator, PathEvent},
    BuffersBuilder, FillOptions, FillTessellator, FillVertex, VertexBuffers,
};
use tiny_skia::PathSegment;

pub(super) fn solid(c: &Clip) -> Result<Mesh> {
    let mut paths = Vec::new();
    if c.shape.as_deref() == Some("symbol") {
        let bytes = design::unpack(
            include_bytes!("../art/symbols.bin"),
            c.symbol.unwrap_or(0).min(971) as usize,
        );
        let tree = resvg::usvg::Tree::from_data(&bytes, &Default::default(), &Default::default())
            .map_err(|e| e.to_string())?;
        fn walk(group: &resvg::usvg::Group, paths: &mut Vec<tiny_skia::Path>) {
            for node in group.children() {
                match node {
                    resvg::usvg::Node::Group(g) => walk(g, paths),
                    resvg::usvg::Node::Path(p) => {
                        if let Some(path) = p.data().clone().transform(p.abs_transform()) {
                            paths.push(path)
                        }
                    }
                    _ => {}
                }
            }
        }
        walk(tree.root(), &mut paths);
    } else {
        paths.extend(text::lettering(c)?.into_iter().flatten());
    }
    if paths.is_empty() {
        return Ok(Mesh::default());
    }
    let mut bounds = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for p in &paths {
        let b = p.bounds();
        bounds = [
            bounds[0].min(b.left()),
            bounds[1].min(b.top()),
            bounds[2].max(b.right()),
            bounds[3].max(b.bottom()),
        ]
    }
    let [l, t, r, b] = bounds;
    let scale = 1.92 / (r - l).max(b - t).max(1.);
    let v =
        |p: tiny_skia::Point| point((p.x - (l + r) * 0.5) * scale, (p.y - (t + b) * 0.5) * scale);
    let mut mesh = Mesh::default();
    let tol = 0.00085;
    for path in paths {
        let mut src = lyon_tessellation::path::Path::builder();
        let mut open = false;
        for seg in path.segments() {
            match seg {
                PathSegment::MoveTo(p) => {
                    if open {
                        src.close();
                    }
                    src.begin(v(p));
                    open = true;
                }
                PathSegment::LineTo(p) => {
                    src.line_to(v(p));
                }
                PathSegment::QuadTo(a, p) => {
                    src.quadratic_bezier_to(v(a), v(p));
                }
                PathSegment::CubicTo(a, b, p) => {
                    src.cubic_bezier_to(v(a), v(b), v(p));
                }
                PathSegment::Close => {
                    if open {
                        src.close();
                    }
                    open = false;
                }
            }
        }
        if open {
            src.close();
        }
        let path = src.build();
        let mut buf: VertexBuffers<Point, u32> = VertexBuffers::new();
        FillTessellator::new()
            .tessellate_path(
                &path,
                &FillOptions::non_zero().with_tolerance(tol),
                &mut BuffersBuilder::new(&mut buf, |x: FillVertex| x.position()),
            )
            .map_err(|_| "Choose a simpler outline.")?;
        for z in [-1., 1.] {
            let i = mesh.points.len();
            mesh.points
                .extend(buf.vertices.iter().map(|v| [v.x, v.y, z]));
            for f in buf.indices.chunks_exact(3) {
                mesh.faces
                    .push([i + f[0] as usize, i + f[1] as usize, i + f[2] as usize]);
            }
        }
        for ev in path.iter().flattened(tol) {
            let (a, b) = match ev {
                PathEvent::Line { from, to } => (from, to),
                PathEvent::End { last, first, .. } => (last, first),
                _ => continue,
            };
            if a == b {
                continue;
            }
            let i = mesh.points.len();
            mesh.points.extend([
                [a.x, a.y, -1.],
                [b.x, b.y, -1.],
                [b.x, b.y, 1.],
                [a.x, a.y, 1.],
            ]);
            mesh.faces.extend([[i, i + 1, i + 2], [i + 2, i + 3, i]]);
        }
        if mesh.faces.len() > 180000 {
            return Err("Reduce the 3D title length.".into());
        }
    }
    Ok(mesh)
}
