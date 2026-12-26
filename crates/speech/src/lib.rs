//! CPU speech engines and timed transcripts. No model is fetched by discovery.
use mica_core::project::Word;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    env, fs,
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicUsize, Ordering},
        OnceLock,
    },
};

mod subtitles;
pub use subtitles::{align, fillers, read_subtitles, write_subtitles};

macro_rules! record {
    ($name:ident { $($field:ident: $ty:ty),* $(,)? }) => {
        #[derive(Clone, Debug, Default, Serialize, Deserialize)]
        #[serde(rename_all="camelCase",default)]
        pub struct $name { $(pub $field:$ty),* }
    };
}

record!(Engine{id:String,name:String,about:String,installed:bool,offline:bool,models:Vec<Model>,setup:String});
record!(Model {
    id: String,
    name: String,
    about: String,
    megabytes: u32,
    installed: bool,
    words: bool,
    languages: String
});
record!(Options{engine:String,model:String,language:Option<String>,allow_download:bool,prompt:Option<String>});
record!(Transcript{language:String,words:Vec<Word>});
record!(Voice {
    id: String,
    name: String,
    about: String,
    offline: bool
});

fn command(name: &str) -> Command {
    let mut cmd = Command::new(name);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    cmd
}
fn python() -> Command {
    let mut c = command(&env::var("MICA_PYTHON").unwrap_or_else(|_| "python".into()));
    c.arg("-I");
    c
}
fn model_dir() -> PathBuf {
    env::var_os("MICA_MODELS")
        .map(PathBuf::from)
        .or_else(|| env::var_os("MICA_HOME").map(|d| PathBuf::from(d).join("models")))
        .unwrap_or_else(|| {
            PathBuf::from(
                env::var_os("USERPROFILE")
                    .or_else(|| env::var_os("HOME"))
                    .unwrap_or_default(),
            )
            .join(".mica/models")
        })
}
fn local_whisper(name: &str) -> Option<PathBuf> {
    let complete = |d: &Path| {
        ["model.bin", "config.json", "tokenizer.json"]
            .iter()
            .all(|f| d.join(f).metadata().is_ok_and(|m| m.len() > 0))
    };
    let d = model_dir().join(name);
    if complete(&d) {
        return Some(d);
    }
    let home = env::var_os("USERPROFILE").or_else(|| env::var_os("HOME"))?;
    let hub = env::var_os("HF_HUB_CACHE")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            env::var_os("HF_HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from(home).join(".cache/huggingface"))
                .join("hub")
        });
    let vendor = if name == "large-v3-turbo" {
        "mobiuslabsgmbh"
    } else {
        "Systran"
    };
    fs::read_dir(hub.join(format!("models--{vendor}--faster-whisper-{name}/snapshots")))
        .ok()?
        .flatten()
        .map(|d| d.path())
        .find(|d| complete(d))
}
fn vosk_path() -> PathBuf {
    env::var_os("MICA_VOSK_MODEL")
        .map(PathBuf::from)
        .unwrap_or_else(|| model_dir().join("vosk"))
}
fn piper_path() -> PathBuf {
    env::var_os("MICA_PIPER_MODEL")
        .map(PathBuf::from)
        .unwrap_or_else(|| model_dir().join("piper.onnx"))
}
fn ggml_path() -> PathBuf {
    env::var_os("MICA_WHISPER_MODEL")
        .map(PathBuf::from)
        .unwrap_or_else(|| model_dir().join("ggml-base.bin"))
}
fn ffmpeg() -> String {
    if let Ok(path) = env::var("MICA_FFMPEG") {
        return path;
    }
    if let Some(path) = env::current_exe()
        .ok()
        .and_then(|p| {
            p.parent().map(|d| {
                d.join(if cfg!(windows) {
                    "ffmpeg.exe"
                } else {
                    "ffmpeg"
                })
            })
        })
        .filter(|p| p.is_file())
    {
        return path.to_string_lossy().into();
    }
    "ffmpeg".into()
}
fn whisper_cli() -> String {
    env::var("MICA_WHISPER_CLI").unwrap_or_else(|_| "whisper-cli".into())
}
fn native_engines() -> (bool, bool) {
    static NATIVE: OnceLock<(bool, bool)> = OnceLock::new();
    *NATIVE.get_or_init(|| {
        let filter = command(&ffmpeg())
            .args(["-nostdin", "-hide_banner", "-filters"])
            .output()
            .is_ok_and(|p| {
                String::from_utf8_lossy(&p.stdout)
                    .lines()
                    .any(|l| l.split_whitespace().nth(1) == Some("whisper"))
            });
        let cli = command(&whisper_cli())
            .arg("--help")
            .output()
            .is_ok_and(|p| p.status.success());
        (filter, cli)
    })
}
fn python_engines() -> &'static str {
    static MODULES: OnceLock<String> = OnceLock::new();
    MODULES.get_or_init(||python().args(["-c","import importlib.util as u; print([m for m in ['vosk','faster_whisper'] if u.find_spec(m)])"]).output()
        .map(|out|String::from_utf8_lossy(&out.stdout).to_string()).unwrap_or_default())
}
pub fn engines() -> Vec<Engine> {
    let modules = python_engines();
    let models = [
        ("small", "Small", 484, "Balanced multilingual transcription"),
        ("tiny", "Tiny", 76, "Fastest for older CPUs"),
        ("base", "Base", 145, "Lightweight multilingual"),
        ("medium", "Medium", 1530, "Higher accuracy, more memory"),
        (
            "large-v3-turbo",
            "Turbo",
            1620,
            "For higher-memory machines",
        ),
    ]
    .into_iter()
    .map(|(id, n, mb, a)| Model {
        id: id.into(),
        name: n.into(),
        about: a.into(),
        megabytes: mb,
        installed: local_whisper(id).is_some(),
        words: true,
        languages: "Multilingual".into(),
    })
    .collect();
    let vosk = Model {
        id: "local".into(),
        name: "Local Vosk".into(),
        about: "Set MICA_VOSK_MODEL to an unpacked Vosk model folder".into(),
        megabytes: 0,
        installed: vosk_path().join("am/final.mdl").is_file(),
        words: true,
        languages: "Model language".into(),
    };
    let ggml = ggml_path();
    let local = Model {
        id: "local".into(),
        name: ggml
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into(),
        about: "GGML model with estimated word timing from subtitle cues".into(),
        megabytes: ggml.metadata().map_or(0, |m| (m.len() / 1_000_000) as u32),
        installed: ggml.is_file(),
        words: false,
        languages: "Model languages".into(),
    };
    let (filter, cli) = native_engines();
    vec![Engine{id:"faster-whisper".into(),name:"Faster Whisper".into(),about:"Word timing · CPU int8 · two threads".into(),installed:modules.contains("faster_whisper"),offline:true,models,
        setup:"Install faster-whisper in Python (MICA_PYTHON). Models use the Hugging Face cache or MICA_MODELS/<id>.".into()},
        Engine{id:"vosk".into(),name:"Vosk".into(),about:"Streaming recognition for low-memory machines".into(),installed:modules.contains("vosk"),offline:true,models:vec![vosk],
        setup:"Install the Python vosk package and set MICA_VOSK_MODEL to a local model folder from alphacephei.com/vosk/models.".into()},
        Engine{id:"ffmpeg-whisper".into(),name:"FFmpeg Whisper".into(),about:"CPU filter · estimated word timing".into(),installed:filter,offline:true,models:vec![local.clone()],
            setup:"Use FFmpeg with the whisper filter and set MICA_WHISPER_MODEL to a local GGML .bin file.".into()},
        Engine{id:"whisper-cpp".into(),name:"whisper.cpp".into(),about:"Native CPU engine · estimated word timing".into(),installed:cli,offline:true,models:vec![local],
            setup:"Set MICA_WHISPER_CLI to whisper-cli and MICA_WHISPER_MODEL to a local GGML .bin file.".into()}]
}

struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Result<Self, String> {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        for _ in 0..16 {
            let d = env::temp_dir().join(format!(
                "mica-stt-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            if fs::create_dir(&d).is_ok() {
                return Ok(Self(d));
            }
        }
        Err("Cannot create temporary audio. Check the free space in your temp folder.".into())
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_file(self.0.join("audio.wav"));
        let _ = fs::remove_file(self.0.join("words.srt"));
        let _ = fs::remove_dir(&self.0);
    }
}
fn run_native(
    id: &str,
    model: &Path,
    dir: &Path,
    language: Option<&str>,
) -> Result<Transcript, String> {
    let language = language.unwrap_or("auto");
    if language.len() > 10 || !language.bytes().all(|b| b.is_ascii_alphabetic()) {
        return Err("Choose a language code such as en or auto.".into());
    }
    let file = model
        .canonicalize()
        .map_err(|_| "The selected GGML model is missing.")?;
    let mut proc = if id == "whisper-cpp" {
        let mut cmd = command(&whisper_cli());
        cmd.args(["--no-gpu", "--threads", "2", "-l", language, "-m"])
            .arg(&file)
            .args(["-f", "audio.wav", "-osrt", "-of", "words"]);
        cmd
    } else {
        let mut cmd = command(&ffmpeg());
        let path = file
            .to_string_lossy()
            .trim_start_matches(r"\\?\")
            .replace('\\', "/")
            .replace(':', r"\:");
        if path.contains(['\'', '\r', '\n']) {
            return Err("Move the GGML model to a folder without apostrophes.".into());
        }
        let filter=format!("whisper=model='{path}':language={language}:use_gpu=0:queue=12:format=srt:destination=words.srt");
        cmd.args([
            "-nostdin",
            "-v",
            "error",
            "-threads",
            "2",
            "-filter_threads",
            "2",
            "-i",
            "audio.wav",
            "-af",
            &filter,
            "-f",
            "null",
            "-",
        ]);
        cmd
    };
    let success = proc
        .current_dir(dir)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    if !success {
        return Err(
            "Whisper failed. Check the GGML file and language, and try a smaller model.".into(),
        );
    }
    let srt = fs::read_to_string(dir.join("words.srt"))
        .map_err(|_| "Whisper returned no subtitle cues.")?;
    Ok(Transcript {
        language: language.into(),
        words: read_subtitles(&srt)?,
    })
}

pub fn transcribe(
    audio: &Path,
    o: &Options,
    progress: &mut dyn FnMut(f32, &str),
) -> Result<Transcript, String> {
    let engines = engines();
    let id = if o.engine.is_empty() {
        "faster-whisper"
    } else {
        &o.engine
    };
    let e = engines
        .iter()
        .find(|e| e.id == id)
        .ok_or("Choose a speech engine from the list.")?;
    if !e.installed {
        return Err(e.setup.clone());
    }
    let m = if o.model.is_empty() {
        e.models.iter().find(|m| m.installed).or(e.models.first())
    } else {
        e.models.iter().find(|m| m.id == o.model)
    }
    .ok_or("Choose a model listed under this engine.")?;
    let native = matches!(id, "ffmpeg-whisper" | "whisper-cpp");
    let model = if native {
        if !m.installed {
            return Err(e.setup.clone());
        }
        ggml_path()
    } else if id == "vosk" {
        if !m.installed {
            return Err(e.setup.clone());
        }
        vosk_path()
    } else if let Some(d) = local_whisper(&m.id) {
        d
    } else if o.allow_download {
        PathBuf::from(&m.id)
    } else {
        return Err(format!("{} is not installed. Allow a {} MB download from Hugging Face or choose a cached model.",m.name,m.megabytes));
    };
    let language = o
        .language
        .as_deref()
        .filter(|s| !s.is_empty() && *s != "auto");
    progress(0.02, "Preparing a mono audio track");
    let temp = Scratch::new()?;
    let wav = temp.0.join("audio.wav");
    let ffmpeg = ffmpeg();
    let input = audio
        .canonicalize()
        .map_err(|_| "The audio source was not found.")?;
    let status = command(&ffmpeg)
        .args([
            "-nostdin",
            "-v",
            "error",
            "-threads",
            "2",
            "-protocol_whitelist",
            "file,pipe",
            "-i",
        ])
        .arg(input)
        .args([
            "-vn",
            "-map",
            "0:a:0",
            "-ar",
            "16000",
            "-ac",
            "1",
            "-c:a",
            "pcm_s16le",
        ])
        .arg(&wav)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|_| "Install FFmpeg or set MICA_FFMPEG.")?;
    if !status.success() {
        return Err(
            "Could not extract audio. Choose a file with an audio track and check disk space."
                .into(),
        );
    }
    progress(
        0.1,
        if m.installed {
            "Loading speech model on CPU"
        } else {
            "Downloading speech model from Hugging Face"
        },
    );
    if native {
        let r = run_native(id, &model, &temp.0, language)?;
        progress(1.0, "Subtitle cues ready");
        return Ok(r);
    }
    let mut cmd = python();
    if m.installed {
        cmd.env("HF_HUB_OFFLINE", "1");
    }
    let mut child = cmd
        .args(["-c", include_str!("local.py")])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| e.setup.clone())?;
    let opts = json!({"file":wav,"model":model,"engine":id,"download":!m.installed&&o.allow_download,"language":language,"prompt":o.prompt});
    let mut transcript = Transcript {
        language: language.unwrap_or("und").into(),
        words: vec![],
    };
    let read = (|| -> Result<(), String> {
        serde_json::to_writer(child.stdin.take().unwrap(), &opts).map_err(|_| e.setup.clone())?;
        for line in BufReader::new(child.stdout.take().unwrap()).lines() {
            let line = line.map_err(|_| "Could not read speech results.")?;
            let Ok(row) = serde_json::from_str::<Value>(&line) else {
                continue;
            };
            if let Some(err) = row["error"].as_str() {
                return Err(format!(
                    "{} could not transcribe. {}",
                    e.name,
                    err.chars().take(300).collect::<String>()
                ));
            }
            if let Some(lang) = row["language"].as_str() {
                transcript.language = lang.into();
            }
            if row["words"].is_array() {
                transcript.words.extend(
                    serde_json::from_value::<Vec<Word>>(row["words"].clone())
                        .map_err(|_| "Invalid speech timings received.")?,
                );
            }
            if let Some(p) = row["progress"].as_f64() {
                progress(
                    0.12 + 0.87 * p.clamp(0., 1.) as f32,
                    "Transcribing speech on CPU",
                );
            }
        }
        Ok(())
    })();
    if read.is_err() {
        let _ = child.kill();
    }
    let status = child
        .wait()
        .map_err(|_| "Speech engine exited unexpectedly.")?;
    read?;
    if !status.success() {
        return Err(format!(
            "{} exited. Check available memory and your Python setup.",
            e.name
        ));
    }
    if transcript.words.is_empty() {
        return Err("No speech detected. Check the recording and language.".into());
    }
    progress(1.0, "Word timings ready");
    Ok(transcript)
}

fn windows_ps(script: &str) -> Command {
    let mut cmd = command("powershell.exe");
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", script]);
    cmd
}
pub fn voices() -> Vec<Voice> {
    static WINDOWS: OnceLock<Vec<Voice>> = OnceLock::new();
    let mut list=WINDOWS.get_or_init(||{
        if !cfg!(windows){return vec![];}
        let Ok(out)=windows_ps(r#"[Console]::OutputEncoding=[Text.Encoding]::UTF8; Add-Type -AssemblyName System.Speech; $s=New-Object System.Speech.Synthesis.SpeechSynthesizer; foreach($v in $s.GetInstalledVoices()){if($v.Enabled){Write-Output ($v.VoiceInfo.Name+'|'+$v.VoiceInfo.Culture.Name)}}; $s.Dispose()"#).output() else{return vec![]};
        String::from_utf8_lossy(&out.stdout).lines().filter_map(|line|{
            let (name,language)=line.trim_start_matches('\u{feff}').split_once('|')?;
            Some(Voice{id:format!("windows:{name}"),name:name.into(),about:format!("Windows · {language}"),offline:true})
        }).collect()
    }).clone();
    if piper_path().is_file() {
        list.push(Voice {
            id: "piper".into(),
            name: "Piper".into(),
            about: "Local ONNX voice".into(),
            offline: true,
        });
    }
    list
}

pub fn speak(text: &str, voice: &str, rate: f32, out: &Path) -> Result<(), String> {
    if text.trim().is_empty() || text.len() > 32_000 {
        return Err("Enter narration between 1 and 32,000 bytes.".into());
    }
    if !(0.5..=2.0).contains(&rate) {
        return Err("Choose a voice speed from 0.5 to 2.".into());
    }
    let mut cmd = if voice == "piper" {
        if !piper_path().is_file() {
            return Err("Set MICA_PIPER_MODEL to a local Piper .onnx file.".into());
        }
        let mut c = command(&env::var("MICA_PIPER").unwrap_or_else(|_| "piper".into()));
        c.arg("--model")
            .arg(piper_path())
            .arg("--length_scale")
            .arg((1. / rate).to_string())
            .arg("--output_file")
            .arg(out);
        c.env("PYTHONUTF8", "1");
        c
    } else if cfg!(windows)
        && (voice == "windows" || voice.is_empty() || voice.starts_with("windows:"))
    {
        let mut c = windows_ps(
            r#"$ErrorActionPreference='Stop'; Add-Type -AssemblyName System.Speech; $s=New-Object System.Speech.Synthesis.SpeechSynthesizer; try { if($env:MICA_VOICE_NAME){$s.SelectVoice($env:MICA_VOICE_NAME)}; $s.Rate=[int]$env:MICA_RATE; $s.SetOutputToWaveFile($env:MICA_WAV); $reader=New-Object IO.StreamReader([Console]::OpenStandardInput(),[Text.Encoding]::UTF8); $s.Speak($reader.ReadToEnd()) } finally {$s.Dispose()}"#,
        );
        c.env(
            "MICA_VOICE_NAME",
            voice.strip_prefix("windows:").unwrap_or(""),
        )
        .env("MICA_RATE", format!("{:.0}", rate.log2() * 6.))
        .env("MICA_WAV", out);
        c
    } else {
        return Err("Choose an installed Windows or Piper voice.".into());
    };
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| {
            "Voice engine unavailable. Check Windows Speech or your Piper installation."
        })?;
    let sent = child.stdin.take().unwrap().write_all(text.as_bytes());
    let result = child
        .wait()
        .map_err(|_| "Voice engine stopped unexpectedly.")?;
    if sent.is_err() || !result.success() || !out.metadata().is_ok_and(|m| m.len() > 44) {
        return Err(
            "The voice did not produce audio. Check the selected voice and output folder.".into(),
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invalid_model() {
        assert!(transcribe(
            Path::new("none"),
            &Options {
                model: "../other".into(),
                allow_download: true,
                ..Default::default()
            },
            &mut |_, _| {}
        )
        .is_err());
    }
    #[test]
    #[ignore = "requires Windows Speech and a local faster-whisper small model"]
    fn roundtrip() {
        let tmp = Scratch::new().unwrap();
        let voice = voices()
            .into_iter()
            .find(|v| v.id.starts_with("windows:"))
            .unwrap();
        let wave = tmp.0.join("audio.wav");
        speak(
            "The sky is clear and today is a perfect day for a walk by the sea.",
            &voice.id,
            1.,
            &wave,
        )
        .unwrap();
        let r = transcribe(
            &wave,
            &Options {
                engine: "faster-whisper".into(),
                language: Some("en".into()),
                model: "small".into(),
                ..Default::default()
            },
            &mut |_, _| {},
        )
        .unwrap();
        eprintln!("{:?}", r);
        assert!(r.words.len() >= 6);
        assert!(r.words.iter().any(|w| w.w.to_lowercase().contains("sky")));
    }
}
