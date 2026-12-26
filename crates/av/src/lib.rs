//! FFmpeg is only used at stream boundaries. Keep one decoder per active video.
//! A single sample-timed graph feeds both the preview mix and the final muxer.
use mica_core::project::{Clip, Project};
use serde::Serialize;
use serde_json::Value;
use std::{
    collections::HashMap,
    env,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread::{self, JoinHandle},
};
type Result<T> = std::result::Result<T, String>;

fn locate(program: &str) -> Result<PathBuf> {
    let key = format!("MICA_{}", program.to_uppercase());
    if let Some(path) = env::var_os(&key) {
        let path = PathBuf::from(path);
        if path.is_file() {
            return Ok(path);
        }
        return Err(format!("Check {key}. The file was not found."));
    }
    let file = format!("{program}{}", env::consts::EXE_SUFFIX);
    let mut dirs = vec![];
    if program == "ffprobe" {
        if let Some(path) = env::var_os("MICA_FFMPEG") {
            dirs.push(PathBuf::from(path).with_file_name(&file));
        }
    }
    if let Ok(bin) = env::current_exe() {
        dirs.push(bin.with_file_name(&file))
    }
    dirs.extend(
        env::split_paths(&env::var_os("PATH").unwrap_or_default()).map(|dir| dir.join(&file)),
    );
    dirs.into_iter()
        .find(|p| p.is_absolute() && p.is_file())
        .ok_or_else(|| format!("Install FFmpeg with {file} on your PATH, or set {key}."))
}
pub fn ffmpeg() -> Result<PathBuf> {
    locate("ffmpeg")
}
pub fn ffprobe() -> Result<PathBuf> {
    locate("ffprobe")
}
fn command(program: PathBuf) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    cmd.stdin(Stdio::null())
        .args(["-hide_banner", "-loglevel", "error"]);
    cmd
}
fn processor() -> Result<Command> {
    let mut cmd = command(ffmpeg()?);
    cmd.args([
        "-nostdin",
        "-y",
        "-filter_threads",
        "1",
        "-filter_complex_threads",
        "1",
    ]);
    Ok(cmd)
}
fn start_error(e: std::io::Error) -> String {
    format!("Cannot start FFmpeg. Check the installation. {e}")
}
fn report(stderr: &[u8]) -> String {
    let msg = String::from_utf8_lossy(stderr);
    format!(
        "FFmpeg failed. {}",
        msg.trim().chars().take(1000).collect::<String>()
    )
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Image,
    Video,
    Audio,
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Info {
    pub kind: Kind,
    pub duration: f64,
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub has_audio: bool,
    pub codec: String,
}

fn number(v: &Value) -> f64 {
    v.as_f64()
        .or_else(|| v.as_str()?.parse().ok())
        .filter(|x| x.is_finite())
        .unwrap_or_default()
}

pub fn probe(path: &Path) -> Result<Info> {
    if !path.is_file() {
        return Err(format!("Cannot find media at {}.", path.display()));
    }
    const FIELDS: &str = concat!(
        "format=format_name,duration:",
        "stream=index,codec_type,codec_name,width,height,duration,avg_frame_rate,r_frame_rate:",
        "stream_disposition=attached_pic:stream_side_data=rotation"
    );
    let out = command(ffprobe()?)
        .args([
            "-of",
            "json",
            "-show_entries",
            FIELDS,
            "-protocol_whitelist",
            "file,pipe",
            "-i",
        ])
        .arg(path)
        .output()
        .map_err(start_error)?;
    if !out.status.success() {
        return Err(report(&out.stderr));
    }
    let v: Value = serde_json::from_slice(&out.stdout)
        .map_err(|e| format!("Invalid FFprobe metadata: {e}"))?;
    let streams = v["streams"].as_array().ok_or("No media streams found.")?;
    let audio = streams.iter().find(|s| s["codec_type"] == "audio");
    let video = streams
        .iter()
        .find(|s| s["codec_type"] == "video" && s["disposition"]["attached_pic"] != 1);
    let main = video
        .or(audio)
        .ok_or("No video, audio or image was found in this file.")?;
    let format = &v["format"];
    let fmt = format["format_name"].as_str().unwrap_or_default();
    let mut duration = number(&format["duration"]);
    if duration <= 0.0 {
        duration = number(&main["duration"]);
    }
    let kind = if video.is_none() {
        Kind::Audio
    } else if fmt.ends_with("_pipe")
        || fmt.starts_with("image2")
        || (duration == 0.0 && audio.is_none())
    {
        Kind::Image
    } else {
        Kind::Video
    };
    let (mut width, mut height) = (
        number(&main["width"]) as u32,
        number(&main["height"]) as u32,
    );
    if (number(&main["side_data_list"][0]["rotation"]) as i32) % 180 != 0 {
        std::mem::swap(&mut width, &mut height);
    }
    let fps = ["avg_frame_rate", "r_frame_rate"]
        .iter()
        .find_map(|s| {
            let (a, b) = main[s].as_str()?.split_once('/')?;
            let rate = a.parse::<f64>().ok()? / b.parse::<f64>().ok()?;
            (rate.is_finite() && rate > 0.0).then_some(rate)
        })
        .unwrap_or(0.);
    Ok(Info {
        duration: if kind == Kind::Image {
            0.
        } else {
            duration.max(0.)
        },
        width,
        height,
        fps: if kind == Kind::Video { fps } else { 0. },
        kind,
        has_audio: audio.is_some(),
        codec: main["codec_name"].as_str().unwrap_or_default().to_owned(),
    })
}

pub fn source(base: &Path, src: &str) -> Result<PathBuf> {
    if src.is_empty()
        || !Path::new(src).components().all(|c| {
            matches!(
                c,
                std::path::Component::Normal(_) | std::path::Component::CurDir
            )
        })
        || src.contains(':')
    {
        return Err("Keep media inside your project folder.".into());
    }
    let base = if base.as_os_str().is_empty() {
        Path::new(".")
    } else {
        base
    };
    let root = base
        .canonicalize()
        .map_err(|e| format!("Cannot open project folder. {e}"))?;
    let path = root
        .join(src)
        .canonicalize()
        .map_err(|e| format!("Cannot open {src}. {e}"))?;
    if !path.starts_with(&root) || !path.is_file() {
        return Err(format!("Use a file from the project folder for {src}."));
    }
    Ok(path)
}

pub struct Reader {
    child: Child,
    size: usize,
    ended: bool,
}
pub struct ReadOptions {
    pub start: f64,
    pub fps: f64,
    pub width: u32,
    pub height: u32,
    pub speed: f64,
    pub looped: bool,
}
impl Reader {
    pub fn open(path: &Path, o: &ReadOptions) -> Result<Self> {
        let mut cmd = processor()?;
        cmd.args(["-threads", "1", "-protocol_whitelist", "file,pipe"]);
        if o.looped {
            cmd.args(["-stream_loop", "-1"]);
        }
        if o.start > 0.0 {
            cmd.args(["-ss", &format!("{:.9}", o.start)]);
        }
        cmd.arg("-i")
            .arg(path)
            .args(["-map", "0:V:0", "-an", "-sn", "-dn"]);
        let mut filter = format!("scale={}:{}:flags=bilinear", o.width, o.height);
        if o.fps > 0.0 {
            filter = format!(
                "fps={:.9}:round=near:eof_action=pass,{filter}",
                o.fps / o.speed
            );
        } else {
            cmd.args(["-frames:v", "1"]);
        }
        let child = cmd
            .args([
                "-vf",
                &filter,
                "-fps_mode",
                "passthrough",
                "-threads",
                "1",
                "-f",
                "rawvideo",
                "-pix_fmt",
                "rgba",
                "pipe:1",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(start_error)?;
        Ok(Self {
            child,
            size: o.width as usize * o.height as usize * 4,
            ended: false,
        })
    }
    pub fn next(&mut self, pixels: &mut [u8]) -> Result<bool> {
        if self.ended {
            return Ok(false);
        }
        if pixels.len() != self.size {
            return Err("Decoder dimensions do not match buffer.".into());
        }
        match self
            .child
            .stdout
            .as_mut()
            .ok_or("No decoder output.")?
            .read_exact(pixels)
        {
            Ok(()) => Ok(true),
            Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => {
                self.ended = true;
                if self.child.wait().is_ok_and(|s| s.success()) {
                    Ok(false)
                } else {
                    Err("Failed to decode media. Check the file, format and source timing.".into())
                }
            }
            Err(e) => Err(format!("Cannot read video frame: {e}")),
        }
    }
}
impl Drop for Reader {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
pub fn frame_at(path: &Path, t: f64, width: u32, height: u32) -> Result<Vec<u8>> {
    let mut r = Reader::open(
        path,
        &ReadOptions {
            start: t,
            fps: 0.0,
            width,
            height,
            speed: 1.0,
            looped: false,
        },
    )?;
    let mut bytes = vec![0; r.size];
    if !r.next(&mut bytes)? {
        return Err(format!("No picture at {t:.2} s in {}.", path.display()));
    }
    Ok(bytes)
}

fn tempo(mut factor: f64) -> String {
    let mut chain = String::new();
    while factor < 0.5 {
        chain.push_str(",atempo=0.5");
        factor *= 2.;
    }
    while factor > 2.0 {
        chain.push_str(",atempo=2");
        factor /= 2.;
    }
    if factor != 1.0 {
        chain.push_str(&format!(",atempo={factor:.9}"));
    }
    chain
}
fn gain(clip: &Clip, voice: &[(f64, f64)]) -> Result<String> {
    let mut value = clip.volume.unwrap_or(1.).to_string();
    if let Some(keys) = clip.keys.get("volume").filter(|k| !k.is_empty()) {
        if keys.len() > 64 {
            return Err("Use at most 64 volume keyframes per clip.".into());
        }
        value = keys.last().unwrap().v.px(1.).to_string();
        for pair in keys.windows(2).rev() {
            let (a, b) = (&pair[0], &pair[1]);
            let (av, bv) = (a.v.px(1.), b.v.px(1.));
            let r = format!("clip((t-({:.7}))/{:.7},0,1)", a.t, (b.t - a.t).max(1e-6));
            let curve = match b.ease.as_str() {
                "hold" => "0".into(),
                "linear" => r,
                "in" => format!("({r})^3"),
                "out" => format!("1-(1-{r})^3"),
                _ => format!("if(lt({r},0.5),4*({r})^3,1-4*(1-{r})^3)"),
            };
            value = format!("if(lt(t,{:.7}),{av}+({})*({curve}),{value})", b.t, bv - av);
        }
    }
    if clip.duck == Some(true) {
        let ranges = voice
            .iter()
            .filter(|(a, b)| *a < clip.end() && *b > clip.start)
            .map(|(a, b)| format!("between(t,{:.6},{:.6})", a - clip.start, b - clip.start))
            .collect::<Vec<_>>();
        if !ranges.is_empty() {
            value = format!("({value})*if({},0.26,1)", ranges.join("+"));
        }
    }
    Ok(format!(",volume='{value}':eval=frame"))
}

// Delay long clips using a generated silence stream. FFmpeg's adelay would
// allocate a buffer proportional to the clip's absolute timeline position.
fn audio(
    cmd: &mut Command,
    p: &Project,
    base: &Path,
    first: usize,
    range: Option<(f64, f64)>,
) -> Result<()> {
    let mut files = HashMap::new();
    let mut active = Vec::new();
    let mut voice = Vec::new();
    let (begin, end) = range.unwrap_or((0., p.length()));
    if begin < 0. || end <= begin {
        return Err("Enter a non-empty time range.".into());
    }
    let length = end - begin;
    for track in p.tracks.iter().filter(|t| !t.muted && !t.hidden) {
        for c in track
            .clips
            .iter()
            .filter(|c| c.has_sound() && c.hidden != Some(true) && c.end() > begin && c.start < end)
        {
            if c.volume == Some(0.) && !c.keys.contains_key("volume") {
                continue;
            }
            let src = c.src.as_deref().ok_or("Sound clip is missing its file.")?;
            if !files.contains_key(src) {
                let path = source(base, src)?;
                let info = probe(&path)?;
                files.insert(src, (path, info));
            }
            let (path, info) = &files[src];
            if !info.has_audio {
                continue;
            }
            if c.duck != Some(true)
                && (c.kind == "video" || track.name.eq_ignore_ascii_case("voice"))
            {
                voice.push((c.start, c.end()))
            }
            active.push((c, path.clone(), info.duration));
        }
    }
    let mut graph = String::new();
    let mut streams = "[silence]".to_owned();
    graph.push_str(&format!(
        "anullsrc=r=48000:cl=stereo:d={length:.9}[silence];"
    ));
    for (idx, (c, path, total)) in active.iter().enumerate() {
        let speed = c.speed.unwrap_or(1.);
        if !(0.1..=16.0).contains(&speed) {
            return Err("Choose a playback speed between 0.1 and 16.".into());
        }
        let mut skip = c.trim.unwrap_or(0.);
        if c.r#loop == Some(true) && *total > 0. {
            cmd.args(["-stream_loop", "-1"]);
            skip %= *total;
        }
        if skip > 0. {
            cmd.args(["-ss", &format!("{skip:.9}")]);
        }
        cmd.args([
            "-threads",
            "1",
            "-protocol_whitelist",
            "file,pipe",
            "-t",
            &format!("{:.9}", c.duration * speed),
            "-i",
        ])
        .arg(path);
        let start = (c.start - begin).max(0.);
        let offset = (begin - c.start).max(0.);
        let mut f = format!(
            "[{}:a:0]aresample=48000,aformat=channel_layouts=stereo,asetpts=N/SR/TB{},asetpts=N/SR/TB{}",
            idx + first, tempo(speed), gain(c, &voice)?
        );
        if let Some(d) = c.fade_in.filter(|v| *v > 0.) {
            f.push_str(&format!(",afade=t=in:d={d:.9}"));
        }
        if let Some(d) = c.fade_out.filter(|v| *v > 0.) {
            f.push_str(&format!(
                ",afade=t=out:st={:.9}:d={:.9}",
                (c.duration - d).max(0.),
                d.min(c.duration)
            ));
        }
        f.push_str(&format!(
            ",atrim=start={offset:.9}:end={:.9},asetpts=N/SR/TB",
            c.duration
        ));
        if start > 0.0 {
            f.push_str(&format!("[c{idx}];anullsrc=r=48000:cl=stereo:d={start:.9}[d{idx}];[d{idx}][c{idx}]concat=n=2:v=0:a=1"));
        }
        graph.push_str(&format!("{f}[a{idx}];"));
        streams.push_str(&format!("[a{idx}]"));
    }
    graph.push_str(&format!(
        "{streams}amix=inputs={}:duration=first:normalize=0,alimiter=limit=0.84:level=0:latency=1[mix]",
        active.len()+1
    ));
    #[cfg(windows)]
    if graph.len()
        + active
            .iter()
            .map(|v| v.1.as_os_str().len() + 110)
            .sum::<usize>()
        > 30200
    {
        return Err("Audio graph exceeds Windows command length. Split the edit or combine some audio clips.".into());
    }
    cmd.args(["-filter_complex", &graph, "-map", "[mix]"]);
    Ok(())
}

pub fn mix(p: &Project, base: &Path, out: &Path, range: Option<(f64, f64)>) -> Result<()> {
    let mut cmd = processor()?;
    audio(&mut cmd, p, base, 0, range)?;
    let result = cmd
        .args(["-c:a", "pcm_s16le", "-f", "wav"])
        .arg(std::path::absolute(out).map_err(|e| e.to_string())?)
        .output()
        .map_err(start_error)?;
    if result.status.success() {
        Ok(())
    } else {
        Err(report(&result.stderr))
    }
}

/// Pipe straight RGBA to the encoder. This keeps frame conversion in FFmpeg's
/// optimized CPU paths and avoids a disk-backed frame sequence.
pub struct Encoder {
    child: Child,
    stderr: Option<JoinHandle<Vec<u8>>>,
}
impl Encoder {
    pub fn start(p: &Project, base: &Path, out: &Path, preset: &str) -> Result<Self> {
        Self::start_range(p, base, out, preset, None)
    }
    pub fn start_range(
        p: &Project,
        base: &Path,
        out: &Path,
        preset: &str,
        range: Option<(f64, f64)>,
    ) -> Result<Self> {
        let ext = out
            .extension()
            .and_then(|v| v.to_str())
            .unwrap_or("")
            .to_lowercase();
        let mut cmd = processor()?;
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .args([
                "-f",
                "rawvideo",
                "-pix_fmt",
                "rgba",
                "-video_size",
                &format!("{}x{}", p.width, p.height),
                "-framerate",
                &p.fps.to_string(),
                "-threads",
                "1",
                "-i",
                "pipe:0",
            ]);
        if ext != "gif" {
            audio(&mut cmd, p, base, 1, range)?;
        }
        cmd.args(["-map", "0:v:0", "-threads", "2"]);
        let (speed, crf) = match preset {
            "draft" => ("ultrafast", "25"),
            "high" => ("medium", "17"),
            _ => ("veryfast", "20"),
        };
        match ext.as_str() {
            "mp4" => cmd.args([
                "-c:v", "libx264", "-preset", speed, "-crf", crf, "-pix_fmt", "yuv420p",
                "-movflags", "+faststart", "-c:a", "aac", "-b:a", "160k"
            ]),
            "webm" => cmd.args([
                "-c:v", "libvpx-vp9", "-deadline", "realtime", "-cpu-used", "5", "-b:v", "0",
                "-crf", crf, "-pix_fmt", "yuv420p", "-c:a", "libopus", "-b:a", "128k"
            ]),
            "mov" => cmd.args([
                "-c:v", "prores_ks", "-profile:v", "4", "-pix_fmt", "yuva444p10le", "-c:a", "pcm_s16le"
            ]),
            "gif" => cmd.args([
                "-an", "-vf",
                "split[pal][img];[pal]palettegen=stats_mode=single[colors];[img][colors]paletteuse=new=1:dither=bayer",
                "-loop", "0"
            ]),
            _ => return Err("Choose MP4, WebM, MOV or GIF.".into())
        };
        let mut child = cmd
            .arg(std::path::absolute(out).map_err(|e| e.to_string())?)
            .spawn()
            .map_err(start_error)?;
        let mut pipe = child
            .stderr
            .take()
            .ok_or("FFmpeg error stream unavailable.")?;
        let stderr = Some(thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = pipe.by_ref().take(8192).read_to_end(&mut bytes);
            let _ = std::io::copy(&mut pipe, &mut std::io::sink());
            bytes
        }));
        Ok(Self { child, stderr })
    }
    fn error(&mut self) -> String {
        report(
            &self
                .stderr
                .take()
                .and_then(|h| h.join().ok())
                .unwrap_or_default(),
        )
    }
    pub fn write(&mut self, pixels: &[u8]) -> Result<()> {
        if self
            .child
            .stdin
            .as_mut()
            .ok_or("Encoder has stopped.")?
            .write_all(pixels)
            .is_err()
        {
            self.child.stdin.take();
            return Err(self.error());
        }
        Ok(())
    }
    pub fn finish(mut self) -> Result<()> {
        self.child.stdin.take();
        let status = self.child.wait().map_err(|e| e.to_string())?;
        if !status.success() {
            return Err(self.error());
        }
        Ok(())
    }
}
impl Drop for Encoder {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        if let Some(h) = self.stderr.take() {
            let _ = h.join();
        }
    }
}
