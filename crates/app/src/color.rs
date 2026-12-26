use super::*;
use std::sync::OnceLock;
pub fn directory() -> &'static Vec<[String; 3]> {
    static ENTRIES: OnceLock<Vec<[String; 3]>> = OnceLock::new();
    ENTRIES.get_or_init(|| serde_json::from_str(include_str!("color-index.json")).unwrap())
}
fn sample(n: usize, at: impl Fn(usize) -> [f32; 3]) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(17 * 17 * 17 * 6);
    for b in 0..17 {
        for g in 0..17 {
            for r in 0..17 {
                let xyz = [r, g, b].map(|k| k as f32 * (n - 1) as f32 / 16.);
                let mut value = [0.; 3];
                for i in 0..8 {
                    let mut weight = 1.;
                    let mut index = 0;
                    for j in (0..3).rev() {
                        let u = xyz[j];
                        let d = (i >> j) & 1;
                        weight *= if d == 0 { 1. - u.fract() } else { u.fract() };
                        index = index * n + (u as usize + d).min(n - 1)
                    }
                    let rgb = at(index);
                    for j in 0..3 {
                        value[j] += weight * rgb[j]
                    }
                }
                for v in value {
                    write!(out, "{:02x}", (v.clamp(0., 1.) * 255.).round() as u8).unwrap()
                }
            }
        }
    }
    out
}
pub fn cube(s: &str) -> Res<String> {
    let mut n = 0usize;
    let mut rows = Vec::new();
    for line in s.trim_start_matches('\u{feff}').lines() {
        let s = line.split('#').next().unwrap().trim();
        if s.is_empty() {
            continue;
        }
        let mut words = s.split_ascii_whitespace();
        match words.next().unwrap_or("") {
            "TITLE" => continue,
            "LUT_3D_SIZE" => {
                n = words
                    .next()
                    .and_then(|s| s.parse().ok())
                    .filter(|v| (2..=65).contains(v))
                    .ok_or("Use a 3D LUT with 2 to 65 samples per channel.")?;
            }
            "DOMAIN_MIN" | "DOMAIN_MAX" => {
                let expected = if s.starts_with("DOMAIN_MIN") { 0. } else { 1. };
                if !words.all(|v| v.parse::<f32>() == Ok(expected)) {
                    return Err("Only 0–1 domain LUTs are supported.".into());
                }
            }
            _ => {
                if rows.len() >= 65usize.pow(3) {
                    return Err("LUT is too large.".into());
                }
                let mut cols = s
                    .split_ascii_whitespace()
                    .map(|v| v.parse::<f32>().ok().filter(|x| x.is_finite()));
                let (Some(Some(r)), Some(Some(g)), Some(Some(b)), None) =
                    (cols.next(), cols.next(), cols.next(), cols.next())
                else {
                    return Err("Choose a standard 3D .cube file.".into());
                };
                rows.push([r, g, b]);
            }
        }
    }
    if n < 2 || rows.len() != n.pow(3) {
        return Err("Incomplete 3D LUT.".into());
    }
    Ok(sample(n, |i| rows[i]))
}
fn hald(bytes: &[u8]) -> Res<String> {
    let head = bytes.get(16..24).ok_or("Invalid HaldCLUT.")?;
    let w = u32::from_be_bytes(head[..4].try_into().unwrap());
    let l = (2u32..=12)
        .find(|l| l.pow(3) == w && head[4..] == w.to_be_bytes())
        .ok_or("Unsupported Hald dimensions.")?;
    let pix = tiny_skia::Pixmap::decode_png(bytes).map_err(err)?;
    Ok(sample((l * l) as usize, |i| {
        let c = &pix.data()[i * 4..];
        [c[0], c[1], c[2]].map(|v| v as f32 / 255.)
    }))
}
pub fn remote(id: usize, dir: &Path) -> Res<Value> {
    let [name, pack, path] = directory().get(id).ok_or("Unknown G'MIC preset.")?;
    let file = dir
        .join("profiles")
        .join(format!("{}.rgb", path.replace('/', "-")));
    let data = match fs::read_to_string(&file) {
        Ok(s) if s.len() == 17 * 17 * 17 * 6 && s.bytes().all(|x| x.is_ascii_hexdigit()) => s,
        _ => {
            let result = hald(&mica_stock::hald_png(path)?)?;
            fs::create_dir_all(file.parent().unwrap()).map_err(err)?;
            write(&file, &result)?;
            result
        }
    };
    Ok(json!({"lut":data,"lutName":format!("{name} · {pack} · G'MIC"),"mix":1}))
}
#[test]
fn cube_samples() {
    let s = cube("LUT_3D_SIZE 2\n0 0 0\n1 0 0\n0 1 0\n1 1 0\n0 0 1\n1 0 1\n0 1 1\n1 1 1").unwrap();
    assert_eq!(&s[96..102], "ff0000");
    assert_eq!(&s[4912 * 6..], "ffffff");
    assert_eq!(&s[2456 * 6..2457 * 6], "808080");
    assert!(cube("LUT_3D_SIZE 1000").is_err());
    assert_eq!(directory().len(), 755);
}
