use tiny_skia::{
    Color, GradientStop, LinearGradient, Point, RadialGradient, Shader, SpreadMode, Transform,
};
#[derive(Clone, Debug, PartialEq)]
pub enum Fill {
    Solid(Color),
    Linear(f32, Vec<Color>),
    Radial(Vec<Color>),
}
pub fn color(value: &str) -> Option<Color> {
    let s = value.trim().to_ascii_lowercase();
    let code = match s.as_str() {
        "transparent" => "00000000",
        "white" => "fff",
        "black" => "000",
        "gray" | "grey" => "808080",
        "red" => "f00",
        "green" => "008000",
        "blue" => "00f",
        "orange" => "ffa500",
        "pink" => "ffc0cb",
        "purple" => "800080",
        "teal" => "008080",
        "yellow" => "ff0",
        "lime" => "0f0",
        "navy" => "000080",
        "cyan" => "0ff",
        "magenta" => "f0f",
        "gold" => "ffd700",
        "ivory" => "fffff0",
        _ => s.strip_prefix('#')?,
    };
    let digits = code.as_bytes();
    let stride = match digits.len() {
        3 | 4 => 1,
        6 | 8 => 2,
        _ => return None,
    };
    let mut rgba = [255; 4];
    for (p, bytes) in rgba.iter_mut().zip(digits.chunks(stride)) {
        *p = u8::from_str_radix(std::str::from_utf8(bytes).ok()?, 16).ok()?
            * if stride == 1 { 17 } else { 1 };
    }
    Some(Color::from_rgba8(rgba[0], rgba[1], rgba[2], rgba[3]))
}
pub fn parse(s: &str) -> Option<Fill> {
    if let Some(c) = color(s) {
        return Some(Fill::Solid(c));
    }
    let (kind, list) = s.trim().strip_suffix(')')?.split_once('(')?;
    let mut fields = list.split(',').map(str::trim);
    let angle = match kind {
        "linear" => Some(
            fields
                .next()?
                .trim_end_matches("deg")
                .parse::<f32>()
                .ok()
                .filter(|a| a.is_finite())?,
        ),
        "radial" => None,
        _ => return None,
    };
    let ramp: Vec<_> = fields.map(color).collect::<Option<_>>()?;
    if !(2..=64).contains(&ramp.len()) {
        return None;
    }
    Some(match angle {
        None => Fill::Radial(ramp),
        Some(a) => Fill::Linear(a, ramp),
    })
}
impl Fill {
    pub fn shader(&self, x: f32, y: f32, w: f32, h: f32) -> Shader<'static> {
        let (palette, dir) = match self {
            Self::Solid(c) => return Shader::SolidColor(*c),
            Self::Linear(a, p) => (p, Some(a.to_radians())),
            Self::Radial(p) => (p, None),
        };
        let m = Point::from_xy(x + w * 0.5, y + h * 0.5);
        let ramp = palette
            .iter()
            .enumerate()
            .map(|(i, c)| GradientStop::new(i as f32 / (palette.len() - 1) as f32, *c))
            .collect();
        let map = Transform::identity();
        let mode = SpreadMode::Pad;
        if let Some(rad) = dir {
            let dx = rad.sin();
            let dy = -rad.cos();
            let len = (dx.abs() * w + dy.abs() * h) * 0.5;
            let at = |d: f32| Point::from_xy(m.x + dx * d, m.y + dy * d);
            LinearGradient::new(at(-len), at(len), ramp, mode, map)
        } else {
            RadialGradient::new(m, 0., m, w.hypot(h) * 0.5, ramp, mode, map)
        }
        .unwrap_or(Shader::SolidColor(palette[0]))
    }
}
#[test]
fn tint() {
    assert_eq!(color("#acf8"), color("#aaccff88"));
    assert!(parse("linear(45, red, #fbe)").is_some())
}
