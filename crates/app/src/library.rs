//! Shared media bin. Imports stay on disk. Only metadata and a small waveform enter the UI.
use super::*;
use mica_speech as speech;
use mica_stock as stock;
use std::{
    io::Read,
    process::{Command, Stdio},
};
pub const DEMO: &str = include_str!("../../../starter/film.json");
pub fn seed(base: &Path) -> Res<()> {
    for folder in ["media", "exports", "cache"] {
        fs::create_dir_all(base.join(folder)).map_err(err)?
    }
    if base.join(".seeded").exists() {
        return Ok(());
    }
    macro_rules! pack{($($file:literal),*)=>{$(
 let path=base.join("media").join($file);if !path.exists(){write(&path,include_bytes!(concat!("../../../starter/",$file)))?;
 write(&cache(base,&path,"jpg")?,include_bytes!(concat!("../../../starter/thumbs/",$file)))?}
 )*}}
    pack!(
        "01 - Highlands.jpg",
        "02 - First light.jpg",
        "03 - The crossing.jpg",
        "04 - Still water.jpg",
        "05 - Base camp.jpg",
        "06 - Nightfall.jpg",
        "07 - Aurora.jpg",
        "08 - Ridgelines.jpg",
        "09 - Snowline.jpg",
        "10 - Timberline.jpg"
    );
    let path = base.join("media/Horizon.wav");
    if !path.exists() {
        stock::compose(
            &stock::Score {
                mood: "horizon".into(),
                seconds: 24.,
                bpm: 0.,
                seed: 91,
            },
            &path,
        )?
    }
    let glass = base.join("media/Glass.wav");
    if !glass.exists() {
        stock::compose(
            &stock::Score {
                mood: "glass".into(),
                seconds: 8.,
                bpm: 0.,
                seed: 37,
            },
            &glass,
        )?;
    }
    for (name, src) in [
        ("wild-north", DEMO),
        ("nova", include_str!("../../../starter/nova.json")),
        ("orbital", include_str!("../../../starter/orbital.json")),
        ("phase-shift", include_str!("../../../starter/phase.json")),
        (
            "before-sunrise",
            include_str!("../../../starter/vertical.json"),
        ),
    ] {
        let path = base.join(format!("{name}.mica.json"));
        if path.exists() {
            continue;
        }
        let mut p = parse(src)?;
        p.credits =
            serde_json::from_str(include_str!("../../../starter/credits.json")).map_err(err)?;
        p.credits.retain(|key, _| {
            p.tracks
                .iter()
                .flat_map(|t| &t.clips)
                .any(|c| c.src.as_ref() == Some(key))
        });
        write(&path, p.to_json())?;
    }
    write(&base.join(".seeded"), "1")
}
pub fn mime(path: &Path) -> Option<&'static str> {
    Some(
        match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
            "jpg" | "jpeg" => "image/jpeg",
            "webp" => "image/webp",
            "png" => "image/png",
            "gif" => "image/gif",
            "mp4" | "m4v" => "video/mp4",
            "mov" => "video/quicktime",
            "webm" => "video/webm",
            "mkv" => "video/x-matroska",
            "avi" => "video/x-msvideo",
            "wav" => "audio/wav",
            "flac" => "audio/flac",
            "mp3" => "audio/mpeg",
            "ogg" | "oga" | "opus" => "audio/ogg",
            "aac" => "audio/aac",
            "m4a" => "audio/mp4",
            _ => return None,
        },
    )
}
pub fn local(base: &Path, src: &str, folder: &str) -> Res<PathBuf> {
    let name = src
        .strip_prefix(folder)
        .and_then(|x| x.strip_prefix('/'))
        .ok_or("Select media from the library.")?;
    if name.contains(['\\', '/', ':']) || mime(Path::new(name)).is_none() {
        return Err("Unsupported file name or media format.".into());
    }
    mica_av::source(&base.join(folder), name)
}
pub fn check(p: &Project, base: &Path) -> Res<()> {
    for clip in p
        .tracks
        .iter()
        .flat_map(|tr| &tr.clips)
        .filter(|c| c.shape.as_deref() == Some("mesh"))
    {
        mica_draw::check_obj(clip.model.as_deref().unwrap_or(""))?;
    }
    for src in p
        .tracks
        .iter()
        .flat_map(|t| &t.clips)
        .filter_map(|c| c.src.as_deref())
    {
        local(base, src, "media")?;
    }
    Ok(())
}
fn cache(base: &Path, path: &Path, ext: &str) -> Res<PathBuf> {
    let info = path.metadata().map_err(err)?;
    let stamp = info
        .modified()
        .map_err(err)?
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    Ok(base.join("cache").join(format!("{name}-{stamp}.{ext}")))
}
fn load_json(p: &Path) -> Option<Value> {
    serde_json::from_str(&fs::read_to_string(p).ok()?).ok()
}
fn entry(base: &Path, path: &Path) -> Res<Value> {
    let src = format!(
        "media/{}",
        path.file_name().unwrap_or_default().to_string_lossy()
    );
    let path = local(base, &src, "media")?;
    let data = cache(base, &path, "json")?;
    let mut v = if let Some(v) = load_json(&data) {
        v
    } else {
        let mut meta = if src.starts_with("media/0")
            && src.ends_with(".jpg")
            && starter_credits().get(&src).is_some()
        {
            json!({"width":1600,"height":900,"kind":"image","duration":0,"hasAudio":false})
        } else {
            json!(mica_av::probe(&path)?)
        };
        meta["src"] = json!(src);
        meta["bytes"] = json!(path.metadata().map_err(err)?.len());
        write(&data, meta.to_string())?;
        meta
    };
    if let Some(credit) = load_json(&path.with_extension("credit.json"))
        .or_else(|| starter_credits().get(&src).cloned())
    {
        v["credit"] = credit
    }
    Ok(v)
}
fn starter_credits() -> &'static Value {
    static C: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    C.get_or_init(|| serde_json::from_str(include_str!("../../../starter/credits.json")).unwrap())
}
pub fn list(base: &Path) -> Res<Value> {
    let mut paths: Vec<_> = fs::read_dir(base.join("media"))
        .map_err(err)?
        .flatten()
        .map(|f| f.path())
        .filter(|p| mime(p).is_some())
        .collect();
    paths.sort();
    Ok(Value::Array(
        paths.iter().filter_map(|p| entry(base, p).ok()).collect(),
    ))
}
fn safe_stem(s: &str) -> String {
    let name: String = s
        .chars()
        .filter(|c| c.is_alphanumeric() || " _-".contains(*c))
        .take(70)
        .collect();
    if name.trim().is_empty() {
        "media".into()
    } else {
        name.trim().to_owned()
    }
}
pub fn upload(base: &Path, name: &str, mut body: impl Read) -> Res<Value> {
    let file = Path::new(name);
    mime(file).ok_or("Choose a supported image, video or audio file.")?;
    let stem = safe_stem(&file.file_stem().unwrap_or_default().to_string_lossy());
    let ext = file.extension().unwrap_or_default().to_string_lossy();
    let dest = base.join("media").join(format!("{stem}-{}.{ext}", nonce()));
    let mut save = || -> Res<Value> {
        let mut out = fs::File::create_new(&dest).map_err(err)?;
        let bytes = std::io::copy(
            &mut body.by_ref().take(8 * 1024 * 1024 * 1024 + 1),
            &mut out,
        )
        .map_err(err)?;
        if bytes > 8 * 1024 * 1024 * 1024 {
            return Err("File exceeds the 8 GB import limit.".into());
        }
        drop(out);
        entry(base, &dest)
    };
    let r = save();
    if r.is_err() {
        let _ = fs::remove_file(&dest);
    }
    r
}
fn run_ffmpeg() -> Res<Command> {
    let mut cmd = Command::new(mica_av::ffmpeg()?);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    cmd.args([
        "-nostdin",
        "-v",
        "error",
        "-threads",
        "1",
        "-filter_threads",
        "1",
        "-protocol_whitelist",
        "file,pipe",
        "-i",
    ]);
    Ok(cmd)
}
pub fn peaks(base: &Path, src: &str) -> Res<Value> {
    let path = local(base, src, "media")?;
    let c = cache(base, &path, "peaks")?;
    if let Some(v) = load_json(&c) {
        return Ok(v);
    }
    let duration = mica_av::probe(&path)?.duration;
    let mut child = run_ffmpeg()?
        .arg(path)
        .args(["-vn", "-ac", "1", "-ar", "4000", "-f", "s16le", "-"])
        .stdout(Stdio::piped())
        .spawn()
        .map_err(err)?;
    let block = ((duration * 4000. / 1400.).ceil() as usize).clamp(32, 200000);
    let mut buf = vec![0; block * 2];
    let mut bars = vec![];
    let mut pipe = child.stdout.take().unwrap();
    loop {
        let mut got = 0;
        while got < buf.len() {
            let n = pipe.read(&mut buf[got..]).map_err(err)?;
            if n == 0 {
                break;
            }
            got += n;
        }
        if got == 0 {
            break;
        }
        let peak = buf[..got]
            .chunks_exact(2)
            .map(|b| i16::from_le_bytes([b[0], b[1]]).unsigned_abs())
            .max()
            .unwrap_or(0);
        if bars.len() < 5000 {
            bars.push((peak / 129) as u8)
        }
    }
    if !child.wait().map_err(err)?.success() {
        return Err("Unable to read audio.".into());
    }
    let v = json!(bars);
    write(&c, v.to_string())?;
    Ok(v)
}
pub fn thumb(base: &Path, src: &str) -> Res<Vec<u8>> {
    let path = local(base, src, "media")?;
    let c = cache(base, &path, "jpg")?;
    if let Ok(data) = fs::read(&c) {
        return Ok(data);
    }
    let result = run_ffmpeg()?
        .arg(path)
        .args([
            "-vf",
            "scale=320:180:force_original_aspect_ratio=increase,crop=320:180",
            "-frames:v",
            "1",
            "-f",
            "image2pipe",
            "-vcodec",
            "mjpeg",
            "-",
        ])
        .output()
        .map_err(err)?;
    if result.stdout.is_empty() {
        return Err("No image preview available.".into());
    }
    write(&c, &result.stdout)?;
    Ok(result.stdout)
}
pub fn action(base: &Path, route: &str, v: &Value) -> Res<Value> {
    let s = |key: &str| v[key].as_str().unwrap_or_default();
    let seed = v["seed"].as_u64().unwrap_or(1);
    let dir = base.join("media");
    let track = |label: &str| dir.join(format!("{}-{}.wav", safe_stem(label), nonce()));
    let file = match route {
        "/api/music" => {
            let p = track(s("mood"));
            stock::compose(&serde_json::from_value(v.clone()).map_err(err)?, &p)?;
            p
        }
        "/api/effect" => {
            let p = track(s("id"));
            stock::effect(s("id"), seed, &p)?;
            p
        }
        "/api/speak" => {
            let p = track("Narration");
            speech::speak(
                s("text"),
                s("voice"),
                v["rate"].as_f64().unwrap_or(1.) as f32,
                &p,
            )?;
            p
        }
        "/api/stock/search" => {
            return Ok(json!(stock::search(
                &serde_json::from_value(v.clone()).map_err(err)?
            )?))
        }
        "/api/stock/fetch" => {
            let r = stock::fetch(
                &serde_json::from_value(v["item"].clone()).map_err(err)?,
                &dir,
            )?;
            write(
                &r.file.with_extension("credit.json"),
                json!(r.credit).to_string(),
            )?;
            r.file
        }
        "/api/transcribe" => {
            let p = local(base, s("src"), "media")?;
            let opts: speech::Options = serde_json::from_value(v.clone()).map_err(err)?;
            let tr = speech::transcribe(&p, &opts, &mut |_, _| {})?;
            return Ok(json!(tr));
        }
        "/api/subtitles/import" => return Ok(json!({"words":speech::read_subtitles(s("text"))?})),
        "/api/subtitles/export" => {
            return Ok(
                json!({"text":speech::write_subtitles(&serde_json::from_value::<Vec<_>>(v["words"].clone()).map_err(err)?,s("format"))?}),
            )
        }
        _ => return Err("Unknown action.".into()),
    };
    entry(base, &file)
}
