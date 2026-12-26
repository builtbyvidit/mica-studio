//! Time curves used by both the compositor and timed audio controls.
pub const EASES: &[&str] = &[
    "linear",
    "hold",
    "in",
    "out",
    "inOut",
    "inQuart",
    "outQuart",
    "inOutQuart",
    "inExpo",
    "outExpo",
    "inOutExpo",
    "inBack",
    "outBack",
    "spring",
    "bounce",
];
pub fn is_ease(s: &str) -> bool {
    EASES.contains(&s)
}
pub fn ease(mode: &str, x: f32) -> f32 {
    if x <= 0. {
        return 0.;
    }
    if x >= 1. {
        return 1.;
    }
    let reverse = mode.starts_with("out") || (mode.starts_with("inOut") && x > 0.5);
    let weight = if mode.starts_with("inOut") { 0.5 } else { 1. };
    let u = (if reverse { 1. - x } else { x }) / weight;
    let y = match mode {
        "linear" => return x,
        "hold" => return 0.,
        "bounce" => return 1. - (1. - x).powi(2) * (x * 9.4).cos().abs(),
        "spring" => return 1. - (-6. * x).exp() * (10. * x).cos(),
        "inQuart" | "outQuart" | "inOutQuart" => u.powi(4),
        "inExpo" | "outExpo" | "inOutExpo" => ((u * 10.).exp2() - 1.) / 1023.,
        "inBack" | "outBack" => u * u * (2.6 * u - 1.6),
        _ => u * u * u,
    } * weight;
    if reverse {
        1. - y
    } else {
        y
    }
}
#[test]
fn endpoints() {
    for id in EASES {
        assert_eq!(ease(id, 0.), 0.);
        assert_eq!(ease(id, 1.), 1.)
    }
}
