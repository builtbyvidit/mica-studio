use mica_av::{ffmpeg, frame_at, probe, Kind};
use mica_core::project::Project;
use mica_draw::{frame, render, render_scaled, styles};
use serde_json::{json, Value};
use std::{
    path::{Path, PathBuf},
    process::Command,
};

struct Media(PathBuf);
impl Media {
    fn new(name: &str) -> Self {
        let tick = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir()
            .canonicalize()
            .unwrap()
            .join(format!("mica-{name}-{}-{tick}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        Self(dir)
    }
    fn run(&self, args: &[&str]) {
        let mut cmd = Command::new(ffmpeg().unwrap());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        let out = cmd
            .current_dir(&self.0)
            .args(["-loglevel", "error", "-nostdin", "-y"])
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
}
impl Drop for Media {
    fn drop(&mut self) {
        if let (Ok(temp), Ok(dir)) = (std::env::temp_dir().canonicalize(), self.0.canonicalize()) {
            if dir.parent() == Some(temp.as_path()) && dir == self.0 {
                for name in [
                    "source.mp4",
                    "tile.png",
                    "sound.wav",
                    "mix.wav",
                    "mix.mp4",
                    "mix.mov",
                    "mix.gif",
                    "mix.webm",
                    "preview.mp4",
                ] {
                    let _ = std::fs::remove_file(dir.join(name));
                }
                let _ = std::fs::remove_dir(dir);
            }
        }
    }
}

fn project(tracks: Value) -> Project {
    Project::parse(&json!({"mica":1,"name":"Studio fixtures","background":"#000000","width":320,"height":180,"fps":12,"duration":1,"tracks":tracks}).to_string()).unwrap()
}
fn sample(frame: &[u8], x: usize, y: usize) -> [u8; 4] {
    let i = (y * 320 + x) * 4;
    frame[i..i + 4].try_into().unwrap()
}
#[test]
fn keyframes_and_styles_are_visible() {
    let p = project(
        json!([{"clips":[{"type":"shape","shape":"ellipse","fill":"red","duration":1,"w":40,"h":40,"keys":{"x":[{"t":0,"v":"25%"},{"t":1,"v":"75%","ease":"linear"}]}}]}]),
    );
    for (t, x) in [(0., 80), (0.5, 160), (0.75, 200)] {
        let f = frame(&p, Path::new("."), t, 320).unwrap().0;
        assert_eq!(sample(&f, x, 90), [255, 0, 0, 255]);
        assert_eq!(sample(&f, 10, 10), [0, 0, 0, 255]);
    }
    let mut fingerprints = Vec::new();
    for style in styles().as_array().unwrap() {
        let p = project(
            json!([{"clips":[{"type":"captions","words":[{"w":"Catch","t":0,"d":0.5},{"w":"light","t":0.5,"d":0.5}],"style":style["id"],"duration":1,"size":25}]}]),
        );
        let f = frame(&p, Path::new("."), 0.7, 320).unwrap().0;
        let pixels = f
            .chunks_exact(4)
            .filter(|v| v[0] > 90 || v[1] > 90 || v[2] > 90)
            .count();
        assert!(pixels > 40, "{} failed to draw", style["id"]);
        fingerprints.push(f.iter().map(|v| *v as u64).sum::<u64>());
        if style["id"] == "pulse" {
            assert!(f
                .chunks_exact(4)
                .any(|v| v[0] > 170 && v[1] > 220 && v[2] < 110));
        }
    }
    fingerprints.sort_unstable();
    fingerprints.dedup();
    assert_eq!(fingerprints.len(), 12);
}
#[test]
fn image_video_audio_and_compressed_exports() {
    let m = Media::new("streams");
    m.run(&[
        "-f",
        "lavfi",
        "-i",
        "color=c=red:size=320x180:rate=12:duration=0.5",
        "-f",
        "lavfi",
        "-i",
        "color=c=blue:size=320x180:rate=12:duration=0.5",
        "-f",
        "lavfi",
        "-i",
        "sine=frequency=440:sample_rate=48000:duration=1",
        "-filter_complex",
        "[0:v][1:v]concat=n=2:v=1:a=0[v]",
        "-map",
        "[v]",
        "-map",
        "2:a",
        "-c:v",
        "libx264",
        "-c:a",
        "aac",
        "source.mp4",
    ]);
    m.run(&[
        "-f",
        "lavfi",
        "-i",
        "color=c=green:s=48x48",
        "-frames:v",
        "1",
        "tile.png",
    ]);
    m.run(&[
        "-f",
        "lavfi",
        "-i",
        "sine=frequency=210:duration=0.5",
        "sound.wav",
    ]);
    assert_eq!(probe(&m.0.join("source.mp4")).unwrap().kind, Kind::Video);
    assert_eq!(probe(&m.0.join("sound.wav")).unwrap().kind, Kind::Audio);
    assert_eq!(probe(&m.0.join("tile.png")).unwrap().kind, Kind::Image);
    let p = project(json!([
    {"clips":[{"type":"video","src":"source.mp4","duration":1,"trim":0.1,"volume":0.25}]},
    {"clips":[{"type":"image","src":"tile.png","duration":1,"w":48,"h":48}]},
    {"clips":[{"type":"audio","src":"sound.wav","start":0.2,"duration":0.8,"speed":0.8,"fadeIn":0.1,"fadeOut":0.1,"loop":true,"duck":true,"keys":{"volume":[{"t":0,"v":0.8},{"t":0.6,"v":0.2}]}}]}
    ]));
    for (t, color) in [(0., 0), (0.7, 2), (0.25, 0)] {
        let f = frame(&p, &m.0, t, 320).unwrap().0;
        assert!(sample(&f, 10, 10)[color] > 210);
        assert!(sample(&f, 160, 90)[1] > 110);
    }
    let wav = m.0.join("mix.wav");
    mica_av::mix(&p, &m.0, &wav, Some((0.1, 0.8))).unwrap();
    let samples = std::fs::read(&wav).unwrap();
    assert!(samples[1000..]
        .chunks_exact(2)
        .any(|s| i16::from_le_bytes([s[0], s[1]]).unsigned_abs() > 100));
    assert!((probe(&wav).unwrap().duration - 0.7).abs() < 0.02);
    for ext in ["mp4", "webm", "gif", "mov"] {
        let out = m.0.join(format!("mix.{ext}"));
        let mut progress = 0.;
        render(&p, &m.0, &out, "draft", &mut |v| progress = v).unwrap();
        assert_eq!(progress, 1.);
        let info = probe(&out).unwrap();
        assert_eq!((info.width, info.height), (320, 180));
        assert_eq!(info.has_audio, ext != "gif");
        assert!((info.duration - 1.).abs() < 0.12, "{ext}: {info:?}");
        if ext == "mp4" {
            for (t, color) in [(0., 0), (0.7, 2)] {
                let decoded = frame_at(&out, t, 320, 180).unwrap();
                assert!(sample(&decoded, 10, 10)[color] > 180);
                assert!(sample(&decoded, 160, 90)[1] > 90);
            }
        }
    }
    let path = m.0.join("preview.mp4");
    render_scaled(&p, &m.0, &path, "draft", 0.5, &mut |_| {}).unwrap();
    assert_eq!(probe(&path).unwrap().width, 160);
    frame(&project(json!([])), &m.0, 0., 160).unwrap();
}
#[test]
fn invalid_media_cannot_escape_the_project() {
    let m = Media::new("paths");
    for bad in [
        "..\\elsewhere.mp4",
        "../elsewhere.mp4",
        "/elsewhere.mp4",
        "http://example.org/clip.mp4",
        "",
    ] {
        assert!(mica_av::source(&m.0, bad).is_err());
    }
}
