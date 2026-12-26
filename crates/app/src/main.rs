//! Mica Studio. The desktop and command line use the same timeline and renderer.
mod assistant;
mod color;
mod library;
mod presets;
mod studio;
use mica_core::{edit, project::Project};
use serde_json::{json, Value};
use std::{
    env, fs,
    io::Write,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};
type Res<T> = Result<T, String>;
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
fn export_range(p: &Project, v: &Value) -> Res<Option<(f64, f64)>> {
    if v["start"].is_null() && v["end"].is_null() {
        return Ok(None);
    }
    let a = v["start"].as_f64().ok_or("Enter a numeric start.")?;
    let b = v["end"].as_f64().ok_or("Enter a numeric end.")?;
    mica_draw::range(p, a, b).map(Some)
}
fn nonce() -> String {
    static SERIAL: AtomicUsize = AtomicUsize::new(0);
    format!(
        "{}-{}-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis(),
        std::process::id(),
        SERIAL.fetch_add(1, Ordering::Relaxed)
    )
}
fn home() -> PathBuf {
    if let Some(s) = env::var_os("MICA_HOME") {
        return s.into();
    }
    if let Ok(app) = env::current_exe() {
        if let Some(bin) = app
            .parent()
            .filter(|base| base.join("portable.txt").is_file())
        {
            return bin.join("data");
        }
    }
    #[cfg(windows)]
    if Path::new("D:/").exists() {
        return "D:/MicaStudio/data".into();
    }
    PathBuf::from(
        env::var_os("LOCALAPPDATA")
            .or_else(|| env::var_os("HOME"))
            .unwrap_or_else(|| ".".into()),
    )
    .join("MicaStudio/data")
}
fn write(path: &Path, content: impl AsRef<[u8]>) -> Res<()> {
    let stage = path.with_extension(format!("{}.partial", nonce()));
    let save = || -> std::io::Result<()> {
        let mut f = fs::File::create_new(&stage)?;
        f.write_all(content.as_ref())?;
        f.sync_all()?;
        drop(f);
        fs::rename(&stage, path)
    };
    save().map_err(|e| {
        let _ = fs::remove_file(&stage);
        format!("Cannot save {}. {e}", path.display())
    })
}
fn parse(raw: &str) -> Res<Project> {
    Project::parse(raw).map_err(|v| {
        v.iter()
            .take(12)
            .map(|e| format!("{} — {}", e.path, e.problem))
            .collect::<Vec<_>>()
            .join("\n")
    })
}
fn schema() -> Value {
    let mut s = edit::schema();
    s["captionStyles"] = mica_draw::styles();
    s["fonts"] = json!([
        "Arial",
        "Arial Black",
        "Georgia",
        "Segoe UI",
        "Impact",
        "Tahoma",
        "Times New Roman",
        "Verdana",
        "Courier New",
        "Trebuchet MS",
        "Nirmala UI",
        "Calibri",
        "Cambria"
    ]);
    s
}
fn parent(p: &Path) -> &Path {
    p.parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}
fn run() -> Res<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    let arg = |i: usize| {
        args.get(i)
            .map(String::as_str)
            .ok_or("Missing argument. Run mica help.".to_string())
    };
    if env::var_os("MICA_HOME").is_none() {
        env::set_var("MICA_HOME", home());
    }
    let cmd = args.first().map(String::as_str).unwrap_or("studio");
    let response = match cmd {
        "studio" | "serve" => {
            return studio::serve(
                &home(),
                args.is_empty() || args.iter().any(|s| s == "--open"),
            )
        }
        "mcp" => return assistant::mcp(),
        "live" => assistant::live_command(arg(1)?, args.get(2).map(String::as_str))?,
        "new" => {
            let path = Path::new(arg(1)?);
            if path.exists() {
                return Err("Please choose a new project filename.".into());
            }
            let width = args
                .get(2)
                .and_then(|s| s.parse::<u32>().ok())
                .unwrap_or(1280);
            let height = args
                .get(3)
                .and_then(|s| s.parse::<u32>().ok())
                .unwrap_or(720);
            let p=parse(&json!({"mica":1,"width":width,"height":height,"name":path.file_stem().unwrap_or_default().to_string_lossy(),"tracks":[{"id":"music","name":"Music"},{"id":"footage","name":"Footage"},{"id":"titles","name":"Titles"}]}).to_string())?;
            write(path, p.to_json())?;
            json!({"project":path})
        }
        "profiles" => json!(color::directory()),
        "profile" => {
            let source = arg(1)?;
            if let Ok(id) = source.parse::<usize>() {
                color::remote(id, &std::env::temp_dir().join("MicaColors"))?
            } else {
                json!({"lut":color::cube(&fs::read_to_string(source).map_err(err)?)?,"mix":1,"lutName":Path::new(source).file_name().unwrap_or_default().to_string_lossy()})
            }
        }
        "presets" => presets::page(
            arg(1)?,
            args.get(2).and_then(|s| s.parse().ok()).unwrap_or(0),
            24,
            1280,
        )?,
        "scene" => {
            let p = parse(&fs::read_to_string(arg(1)?).map_err(err)?)?;
            let id: usize = arg(2)?.parse().map_err(err)?;
            let t: f64 = arg(5)?.parse().map_err(err)?;
            let recipe = presets::scene(
                &p,
                &json!({"id":id,"title":arg(3)?,"subtitle":arg(4)?,"t":t}),
            )?;
            let result = edit::apply(&p, &recipe["ops"])?;
            write(Path::new(arg(6)?), result.to_json())?;
            json!({"label":recipe["label"],"file":arg(6)?,"layers":recipe["ops"].as_array().unwrap().len()/2})
        }
        "preset" => {
            let p = parse(&fs::read_to_string(arg(1)?).map_err(err)?)?;
            let it = presets::item(arg(2)?, arg(3)?.parse().map_err(err)?, p.width)?;
            let new = edit::apply(&p, &json!([{"op":"set","id":arg(4)?,"props":it["props"]}]))?;
            write(Path::new(arg(5)?), new.to_json())?;
            it
        }
        "subtitles" => {
            let p = parse(&fs::read_to_string(arg(1)?).map_err(err)?)?;
            let words = mica_speech::read_subtitles(&fs::read_to_string(arg(2)?).map_err(err)?)?;
            let duration = words.iter().map(|w| w.t + w.d).fold(0., f64::max);
            let id = nonce();
            let props = presets::item(
                "captions",
                args.get(4).and_then(|s| s.parse().ok()).unwrap_or(0),
                p.width,
            )?["props"]
                .clone();
            let new = edit::apply(
                &p,
                &json!([{"op":"addTrack","name":"Captions","id":id},{"op":"add","track":id,"clip":{"id":format!("sub-{id}"),"type":"captions","duration":duration,"words":words}},{"op":"set","id":format!("sub-{id}"),"props":props}]),
            )?;
            write(Path::new(arg(3)?), new.to_json())?;
            json!({"words":words.len()})
        }
        "fonts" => json!(mica_draw::families()),
        "media" => {
            library::seed(&home())?;
            library::list(&home())?
        }
        "import" => {
            library::seed(&home())?;
            let f = Path::new(arg(1)?);
            library::upload(
                &home(),
                &f.file_name().unwrap_or_default().to_string_lossy(),
                fs::File::open(f).map_err(err)?,
            )?
        }
        "sounds" => json!({"moods":mica_stock::moods(),"effects":mica_stock::effects()}),
        "music" | "effect" | "speak" => {
            let dest = Path::new(arg(2)?);
            if dest.exists() {
                return Err("Choose an unused WAV filename.".into());
            }
            let seed = args.get(4).and_then(|x| x.parse().ok()).unwrap_or(1);
            match cmd {
                "music" => mica_stock::compose(
                    &mica_stock::Score {
                        mood: arg(1)?.into(),
                        seconds: arg(3)?.parse().map_err(err)?,
                        bpm: 0.,
                        seed,
                    },
                    dest,
                )?,
                "effect" => mica_stock::effect(arg(1)?, seed, dest)?,
                _ => mica_speech::speak(
                    arg(1)?,
                    args.get(3).map(String::as_str).unwrap_or("windows"),
                    1.,
                    dest,
                )?,
            }
            json!({"file":dest})
        }
        "stock" => json!(mica_stock::search(&mica_stock::Query {
            text: arg(1)?.into(),
            kind: arg(2)?.into(),
            provider: args.get(3).cloned(),
            commercial: false,
            page: 1
        })?),
        "stock-fetch" => {
            let item =
                serde_json::from_str(&fs::read_to_string(arg(1)?).map_err(err)?).map_err(err)?;
            json!(mica_stock::fetch(&item, Path::new(arg(2)?))?)
        }
        "schema" => schema(),
        "skills" => assistant::skills(),
        "styles" => mica_draw::styles(),
        "speech" => json!({"engines":mica_speech::engines(),"voices":mica_speech::voices()}),
        "probe" => json!(mica_av::probe(Path::new(arg(1)?))?),
        "edit" => {
            let path = Path::new(arg(1)?);
            let p = parse(&fs::read_to_string(path).map_err(err)?)?;
            let dest = Path::new(arg(3)?);
            let proposal = assistant::plan(&p, &json!({"text":arg(2)?,"agent":"offline"}))?;
            let next = edit::apply(&p, &proposal["ops"])?;
            write(dest, next.to_json())?;
            proposal
        }
        "transcribe" => {
            let o = mica_speech::Options {
                engine: args.get(2).cloned().unwrap_or("faster-whisper".into()),
                model: args.get(3).cloned().unwrap_or("small".into()),
                ..Default::default()
            };
            json!(mica_speech::transcribe(
                Path::new(arg(1)?),
                &o,
                &mut |_, msg| eprintln!("{msg}")
            )?)
        }
        "validate" | "render" | "apply" | "plan" | "credits" => {
            let f = Path::new(arg(1)?);
            let p = parse(&fs::read_to_string(f).map_err(err)?)?;
            match cmd {
                "render" => {
                    let dest = Path::new(arg(2)?);
                    if dest.exists() {
                        return Err("Choose a new file name for the export.".into());
                    }
                    let mut last = -1;
                    let range = if args.len() > 4 {
                        Some(mica_draw::range(
                            &p,
                            arg(4)?.parse().map_err(err)?,
                            arg(5)?.parse().map_err(err)?,
                        )?)
                    } else {
                        None
                    };
                    let r = mica_draw::render_range(
                        &p,
                        parent(f),
                        dest,
                        args.get(3).map(String::as_str).unwrap_or("standard"),
                        1.,
                        range,
                        &mut |v| {
                            let pct = (v * 100.) as i32;
                            if pct != last {
                                last = pct;
                                eprint!("\r{pct}% ")
                            }
                        },
                    );
                    eprintln!();
                    r?;
                    json!({"file":dest,"seconds":range.map_or(p.length(),|(a,b)|b-a)})
                }
                "apply" => {
                    let ops: Value =
                        serde_json::from_str(&fs::read_to_string(arg(2)?).map_err(err)?)
                            .map_err(err)?;
                    let next = edit::apply(&p, ops.get("ops").unwrap_or(&ops))?;
                    let dest = Path::new(arg(3)?);
                    write(dest, next.to_json())?;
                    json!({"file":dest,"seconds":next.length()})
                }
                "plan" => assistant::plan(
                    &p,
                    &json!({"text":arg(2)?,"agent":args.get(3).map(String::as_str).unwrap_or("offline")}),
                )?,
                "credits" => json!({"credits":mica_stock::credits(&p)}),
                _ => json!({"valid":true,"seconds":p.length(),"frames":p.frames()}),
            }
        }
        _ => {
            println!("Mica Studio\n  mica studio [--open]\n  mica new PROJECT [WIDTH HEIGHT]\n  mica live tools | mica live TOOL [ARGUMENTS.json]\n  mica scene PROJECT NUMBER TITLE SUBTITLE START OUTPUT.json\n  mica presets KIND [OFFSET]\n  mica profiles | mica profile NUMBER_OR_CUBE\n  mica preset PROJECT KIND NUMBER CLIP_ID OUTPUT.json\n  mica subtitles PROJECT INPUT.srt OUTPUT.json [NUMBER]\n  mica schema | skills | styles | speech | fonts | sounds | media\n  mica import MEDIA\n  mica music MOOD OUTPUT.wav SECONDS [SEED]\n  mica effect NAME OUTPUT.wav\n  mica speak TEXT OUTPUT.wav [VOICE]\n  mica stock QUERY image|audio|video [PROVIDER]\n  mica stock-fetch ITEM.json DIRECTORY\n  mica probe MEDIA\n  mica validate PROJECT\n  mica edit PROJECT \"slow zoom\" OUTPUT.json\n  mica plan PROJECT \"slow zoom\" [offline|ollama|openai]\n  mica apply PROJECT OPS.json OUTPUT.json\n  mica render PROJECT OUTPUT.mp4 [draft|standard|high] [START END]\n  mica credits PROJECT\n  mica transcribe MEDIA [ENGINE] [MODEL]\n  mica mcp --live | mica mcp PROJECT");
            return Ok(());
        }
    };
    println!("{}", response);
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1)
    }
}
