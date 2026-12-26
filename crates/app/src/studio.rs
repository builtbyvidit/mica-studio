use super::*;
use std::{
    collections::{HashMap, VecDeque},
    hash::{BuildHasher, RandomState},
    io::{Read, Seek, SeekFrom},
    sync::{atomic::AtomicU32, Arc, Mutex},
    thread,
};
use tiny_http::{Header, Method, Request, Response, Server};

struct Session {
    file: String,
    project: Project,
    disk: String,
    rev: u64,
    past: VecDeque<Project>,
    future: Vec<Project>,
}
struct Studio {
    dir: PathBuf,
    token: String,
    host: String,
    session: Mutex<Session>,
    progress: AtomicU32,
    encoder: Mutex<()>,
    speech: Mutex<()>,
}
fn project_name(s: &str) -> bool {
    s.ends_with(".mica.json") && !s.contains(['/', ':', '\\']) && s.len() < 150
}
impl Session {
    fn open(base: &Path, name: &str, rev: u64) -> Res<Self> {
        if !project_name(name) {
            return Err("Choose a Mica project.".into());
        }
        let path = mica_av::source(base, name)?;
        let disk = fs::read_to_string(path).map_err(err)?;
        let project = parse(&disk)?;
        Ok(Self {
            file: name.into(),
            project,
            rev,
            disk,
            past: Default::default(),
            future: vec![],
        })
    }
    fn info(&self, dir: &Path) -> Value {
        json!({"project":self.project,"file":self.file,"path":dir.join(&self.file),"length":self.project.length(),"canUndo":!self.past.is_empty(),"canRedo":!self.future.is_empty(),"rev":self.rev})
    }
    fn apply(&mut self, dir: &Path, route: &str, v: &Value) -> Res<Value> {
        if v["rev"].as_u64() != Some(self.rev) {
            return Err("The project changed. Refresh and review the latest edit.".into());
        }
        if route == "/api/open" || route == "/api/new" {
            let name = if route == "/api/open" {
                v["file"].as_str().unwrap_or_default().to_string()
            } else {
                let name = format!("film-{}.mica.json", nonce());
                let p = if let Some(doc) = v.get("project") {
                    parse(&doc.to_string())?
                } else {
                    parse(&json!({"mica":1,"name":v["name"].as_str().unwrap_or("Untitled"),"background":v["background"].as_str().unwrap_or("#101116"),"width":v["width"],"height":v["height"],"fps":v["fps"],"tracks":[{"name":"Music","id":"music"},{"name":"Footage","id":"footage"},{"name":"Titles","id":"titles"}]}).to_string())?
                };
                library::check(&p, dir)?;
                write(&dir.join(&name), p.to_json())?;
                name
            };
            let new = Self::open(dir, &name, self.rev + 1)?;
            write(&dir.join("active"), name)?;
            *self = new;
            return Ok(self.info(dir));
        }
        let file = dir.join(&self.file);
        if fs::read_to_string(&file).map_err(err)? != self.disk {
            return Err(
                "Another app changed this file. Reopen it from Projects before editing.".into(),
            );
        }
        let next = match route {
            "/api/ops" => edit::apply(&self.project, &v["ops"])?,
            "/api/undo" => self.past.back().ok_or("Nothing to undo.")?.clone(),
            "/api/redo" => self.future.last().ok_or("Nothing to redo.")?.clone(),
            _ => return Err("Unknown edit.".into()),
        };
        library::check(&next, dir)?;
        let raw = next.to_json();
        write(&file, &raw)?;
        self.disk = raw;
        self.rev += 1;
        let old = std::mem::replace(&mut self.project, next);
        if route == "/api/undo" {
            self.past.pop_back();
            self.future.push(old)
        } else {
            if route == "/api/redo" {
                self.future.pop();
            } else {
                self.future.clear()
            }
            self.past.push_back(old);
            let cap = (32_000_000 / self.disk.len().max(1)).clamp(1, 75);
            while self.past.len() > cap {
                self.past.pop_front();
            }
        }
        Ok(self.info(dir))
    }
}
type Params = HashMap<String, String>;
fn decode(s: &str) -> String {
    let mut a = s.as_bytes().iter().copied();
    let mut out = Vec::new();
    while let Some(b) = a.next() {
        if b == b'%' {
            let digit = |v: u8| (v as char).to_digit(16).unwrap_or(0) as u8;
            let (Some(x), Some(y)) = (a.next(), a.next()) else {
                break;
            };
            out.push(16 * digit(x) + digit(y))
        } else {
            out.push(if b == b'+' { b' ' } else { b })
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}
fn header(name: &str, val: &str) -> Header {
    Header::from_bytes(name.as_bytes(), val.as_bytes()).unwrap()
}
fn field<'a>(r: &'a Request, key: &str) -> &'a str {
    r.headers()
        .iter()
        .find(|h| h.field.as_str().as_str().eq_ignore_ascii_case(key))
        .map(|h| h.value.as_str())
        .unwrap_or("")
}
enum Reply {
    Json(Value),
    Bytes(&'static str, Vec<u8>, Vec<Header>),
    File(PathBuf),
}
fn bytes(kind: &'static str, v: impl Into<Vec<u8>>) -> Res<Reply> {
    Ok(Reply::Bytes(kind, v.into(), vec![]))
}
impl Studio {
    fn route(&self, r: &mut Request) -> Res<Reply> {
        let host = field(r, "Host");
        let origin = field(r, "Origin");
        if host != self.host || (!origin.is_empty() && origin != format!("http://{}", self.host)) {
            return Err("Use the local Mica address.".into());
        }
        let url = r.url().to_owned();
        let (route, query) = url.split_once('?').unwrap_or((&url, ""));
        let params: Params = query
            .split('&')
            .filter_map(|s| s.split_once('='))
            .map(|(k, v)| (decode(k), decode(v)))
            .collect();
        let q = |k: &str| params.get(k).map(String::as_str).unwrap_or_default();
        let dir = &self.dir;
        if r.method() == &Method::Get {
            if let Some(dev) = env::var_os("MICA_DEV_UI") {
                let path = PathBuf::from(dev);
                match route {
                    "/" => {
                        return bytes(
                            "text/html; charset=utf-8",
                            fs::read_to_string(path.join("index.html"))
                                .map_err(err)?
                                .replace("__SESSION__", &self.token),
                        )
                    }
                    "/app.js" => {
                        return bytes(
                            "text/javascript",
                            fs::read(path.join("app.js")).map_err(err)?,
                        )
                    }
                    "/style.css" => {
                        return bytes("text/css", fs::read(path.join("style.css")).map_err(err)?)
                    }
                    _ => {}
                }
            }

            match route {
                "/" => {
                    return bytes(
                        "text/html; charset=utf-8",
                        include_str!("../ui/index.html").replace("__SESSION__", &self.token),
                    )
                }
                "/app.js" => {
                    return bytes(
                        "text/javascript; charset=utf-8",
                        include_str!("../ui/app.js"),
                    )
                }
                "/icons.js" => return bytes("text/javascript", include_str!("../ui/icons.js")),
                "/style.css" => return bytes("text/css", include_str!("../ui/style.css")),
                "/favicon.ico" => return bytes("image/svg+xml", include_str!("../ui/mark.svg")),
                _ => {}
            }
        }
        if field(r, "x-mica-token") != self.token && q("token") != self.token {
            return Err("Expired session. Reload Mica.".into());
        }
        let session = || {
            self.session
                .lock()
                .map_err(|_| "Restart the studio to recover the last saved project.".to_string())
        };
        let snapshot = |v: &Value| -> Res<Project> {
            let s = session()?;
            if s.rev != v["rev"].as_u64().unwrap_or(0) {
                return Err("Project changed. Refresh first.".into());
            }
            Ok(s.project.clone())
        };
        let result = if r.method() == &Method::Get {
            match route {
                "/api/project" => session()?.info(dir),
                "/api/rev" => json!(session()?.rev),
                "/api/schema" => schema(),
                "/api/fonts" => json!(mica_draw::families()),
                "/api/object" => {
                    let shape = q("shape");
                    let p=parse(&json!({"mica":1,"width":320,"height":180,"background":"linear(125, #252437, #14141f)","tracks":[{"clips":[{"type":"shape","shape":shape,"w":162,"h":162,"tilt":-28,"yaw":q("angle").parse::<i32>().unwrap_or(32).clamp(-360,360),"fill":"#bea6ff","finish":"satin","duration":2}]}]}).to_string())?;
                    return bytes("image/png", mica_draw::card(&p, 0.4, 220)?);
                }
                "/api/recipe-preview" => {
                    return bytes(
                        "image/png",
                        presets::thumbnail(
                            q("kind"),
                            q("id").parse().map_err(err)?,
                            q("phase")
                                .parse::<f32>()
                                .ok()
                                .filter(|v| v.is_finite())
                                .unwrap_or(0.56)
                                .clamp(0., 1.),
                        )?,
                    )
                }
                "/api/my-presets" => fs::read_to_string(dir.join("my-presets.json"))
                    .ok()
                    .and_then(|s| serde_json::from_str(&s).ok())
                    .unwrap_or_else(|| json!([])),
                "/api/favorites" => fs::read_to_string(dir.join("favorites.json"))
                    .ok()
                    .and_then(|s| serde_json::from_str(&s).ok())
                    .unwrap_or_else(|| json!([])),
                "/api/profiles" => json!(color::directory()),
                "/api/catalogue" => presets::index(q("kind"))?,
                "/api/recipe" => presets::item(
                    q("kind"),
                    q("id").parse().map_err(err)?,
                    session()?.project.width,
                )?,
                "/api/presets" => presets::page(
                    q("kind"),
                    q("start").parse().unwrap_or_default(),
                    q("limit").parse().unwrap_or(24),
                    session()?.project.width,
                )?,
                "/api/projects" => {
                    let mut list = vec![];
                    for f in fs::read_dir(dir).map_err(err)?.flatten() {
                        let name = f.file_name().to_string_lossy().into_owned();
                        if project_name(&name) {
                            if let Ok(s) = Session::open(dir, &name, 0) {
                                list.push(json!({"name":s.project.name,"file":name,"seconds":s.project.length(),"width":s.project.width,"height":s.project.height}))
                            }
                        }
                    }
                    json!(list)
                }
                "/api/media" => library::list(dir)?,
                "/api/agents" => assistant::agents(),
                "/api/skills" => assistant::skills(),
                "/api/music" => {
                    json!({"moods":mica_stock::moods(),"effects":mica_stock::effects()})
                }
                "/api/stock/providers" => json!(mica_stock::providers()),
                "/api/speech" => {
                    json!({"voices":mica_speech::voices(),"engines":mica_speech::engines()})
                }
                "/api/credits" => json!({"text":mica_stock::credits(&session()?.project)}),
                "/api/peaks" => library::peaks(dir, q("src"))?,
                "/api/thumb" => return bytes("image/jpeg", library::thumb(dir, q("src"))?),
                "/media" => return Ok(Reply::File(library::local(dir, q("src"), "media")?)),
                "/export" => return Ok(Reply::File(library::local(dir, q("src"), "exports")?)),
                "/api/progress" => json!(self.progress.load(Ordering::Relaxed)),
                "/api/frame" => {
                    let (p, rev) = {
                        let s = session()?;
                        (s.project.clone(), s.rev)
                    };
                    let t = q("t").parse::<f64>().unwrap_or_default();
                    let max = (2048. * p.width as f64 / p.height as f64).clamp(16., 2048.) as u32;
                    let w = q("w").parse::<u32>().unwrap_or(800).clamp(16, max) & !1;
                    let (data, w, h) = mica_draw::frame(&p, dir, t.clamp(0., p.length()), w)?;
                    return Ok(Reply::Bytes(
                        "application/octet-stream",
                        data,
                        vec![
                            header("x-width", &w.to_string()),
                            header("x-height", &h.to_string()),
                            header("x-rev", &rev.to_string()),
                        ],
                    ));
                }
                _ => return Err("Unknown studio resource.".into()),
            }
        } else if r.method() == &Method::Post {
            if route == "/api/media" {
                return Ok(Reply::Json(library::upload(dir, q("name"), r.as_reader())?));
            }
            let mut raw = String::new();
            r.as_reader()
                .take(16 * 1024 * 1024)
                .read_to_string(&mut raw)
                .map_err(err)?;
            let v: Value = if raw.is_empty() {
                json!({})
            } else {
                serde_json::from_str(&raw).map_err(err)?
            };
            match route {
                "/api/profile" => {
                    if let Some(s) = v["cube"].as_str() {
                        json!({"lut":color::cube(s)?,"mix":1})
                    } else {
                        color::remote(v["id"].as_u64().ok_or("Choose a profile.")? as usize, dir)?
                    }
                }
                "/api/scene" => presets::scene(&snapshot(&v)?, &v)?,
                "/api/audition" => {
                    let mut p = snapshot(&v)?;
                    let id = v["id"].as_str().ok_or("Select a clip.")?;
                    let props = &v["props"];
                    if !props.as_object().is_some_and(|obj| {
                        obj.keys().all(|k| {
                            matches!(
                                k.as_str(),
                                "x" | "y"
                                    | "yaw"
                                    | "tilt"
                                    | "scale"
                                    | "rotation"
                                    | "light"
                                    | "depth"
                                    | "lens"
                                    | "strength"
                                    | "brightness"
                                    | "contrast"
                                    | "temperature"
                                    | "saturation"
                                    | "blur"
                                    | "mix"
                                    | "lut"
                                    | "thickness"
                                    | "rim"
                                    | "finish"
                                    | "fill"
                                    | "mask"
                                    | "maskX"
                                    | "maskY"
                                    | "maskWidth"
                                    | "maskHeight"
                                    | "maskAngle"
                                    | "maskSoft"
                                    | "keyColor"
                                    | "softness"
                                    | "despill"
                                    | "tolerance"
                                    | "invert"
                                    | "flipX"
                                    | "flipY"
                                    | "vignette"
                                    | "optics"
                                    | "effect"
                                    | "keys"
                            )
                        })
                    }) {
                        return Err("Unknown preview property.".into());
                    }
                    p = edit::apply(&p, &json!([{"op":"set","id":id,"props":props}]))?;
                    let t = v["t"].as_f64().unwrap_or(0.).clamp(0., p.length());
                    let width =
                        ((1024. * p.width as f64 / p.height as f64).clamp(16., 680.) as u32) & !1;
                    let (data, w, h) = mica_draw::frame(&p, dir, t, width)?;
                    return Ok(Reply::Bytes(
                        "application/octet-stream",
                        data,
                        vec![
                            header("x-width", &w.to_string()),
                            header("x-height", &h.to_string()),
                        ],
                    ));
                }
                "/api/my-presets" => {
                    let rows = v["items"]
                        .as_array()
                        .filter(|a| {
                            a.len() <= 5000
                                && a.iter().all(|it| {
                                    it["name"]
                                        .as_str()
                                        .is_some_and(|n| !n.is_empty() && n.len() <= 256)
                                        && it["props"].is_object()
                                        && it["kind"].as_str().is_some_and(|k| {
                                            [
                                                "captions",
                                                "templates",
                                                "effects",
                                                "transitions",
                                                "symbols",
                                            ]
                                            .contains(&k)
                                        })
                                })
                        })
                        .ok_or("Invalid local preset collection.")?;
                    write(&dir.join("my-presets.json"), v["items"].to_string())?;
                    json!({"count":rows.len()})
                }
                "/api/favorites" => {
                    let items = v["items"]
                        .as_array()
                        .filter(|a| {
                            a.len() <= 8192
                                && a.iter().all(|i| i.as_str().is_some_and(|s| s.len() <= 40))
                        })
                        .ok_or("Invalid favorite list.")?;
                    write(&dir.join("favorites.json"), v["items"].to_string())?;
                    json!({"saved":items.len()})
                }
                "/api/open" | "/api/new" | "/api/ops" | "/api/undo" | "/api/redo" => {
                    session()?.apply(dir, route, &v)?
                }
                "/api/chat" | "/api/skills/run" => assistant::plan(&snapshot(&v)?, &v)?,
                "/api/export" => {
                    let _lock = self
                        .encoder
                        .try_lock()
                        .map_err(|_| "An export is already in progress.")?;
                    let p = snapshot(&v)?;
                    library::check(&p, dir)?;
                    if p.frames() == 0 {
                        return Err("Add a clip before exporting.".into());
                    }
                    let range = crate::export_range(&p, &v)?;
                    let fmt = v["format"].as_str().unwrap_or("mp4");
                    if !["mp4", "webm", "mov", "gif", "wav", "png"].contains(&fmt) {
                        return Err("Unknown format.".into());
                    }
                    let preset = v["preset"].as_str().unwrap_or("standard");
                    let scale = v["scale"].as_f64().unwrap_or(1.).clamp(0.25, 1.);
                    let slug: String = p
                        .name
                        .chars()
                        .filter(|c| c.is_alphanumeric() || *c == '-')
                        .take(42)
                        .collect();
                    let src = format!("exports/{slug}-{}.{fmt}", nonce());
                    let file = dir.join(&src);
                    self.progress.store(0, Ordering::Relaxed);
                    let start = std::time::Instant::now();
                    if let Err(e) =
                        mica_draw::render_range(&p, dir, &file, preset, scale, range, &mut |x| {
                            self.progress.store((x * 100.) as u32, Ordering::Relaxed)
                        })
                    {
                        let _ = fs::remove_file(&file);
                        return Err(e);
                    }
                    let info = mica_av::probe(&file)?;
                    json!({"file":file,"src":src,"bytes":file.metadata().map_err(err)?.len(),"seconds":range.map_or(p.length(),|(a,b)|b-a),"elapsed":start.elapsed().as_secs_f64(),"info":info})
                }
                "/api/transcribe" => {
                    let _lock = self
                        .speech
                        .try_lock()
                        .map_err(|_| "Please finish the current transcription first.")?;
                    library::action(dir, route, &v)?
                }
                _ => library::action(dir, route, &v)?,
            }
        } else {
            return Err("Unsupported request.".into());
        };
        Ok(Reply::Json(result))
    }
    fn respond(&self, mut r: Request) {
        let result = self.route(&mut r);
        let (code, kind, data, extra) = match result {
            Ok(Reply::File(file)) => {
                let _ = stream(r, &file);
                return;
            }
            Ok(Reply::Json(v)) => (200, "application/json", v.to_string().into_bytes(), vec![]),
            Ok(Reply::Bytes(k, b, h)) => (200, k, b, h),
            Err(e) => (
                400,
                "application/json",
                json!({"error":e}).to_string().into_bytes(),
                vec![],
            ),
        };
        let mut resp=Response::from_data(data).with_status_code(code).with_header(header("Content-Type",kind)).with_header(header("Cache-Control","no-store")).with_header(header("Referrer-Policy","no-referrer")).with_header(header("X-Content-Type-Options","nosniff")).with_header(header("Content-Security-Policy","default-src 'self'; img-src 'self' data: blob: https:; media-src 'self' blob:; style-src 'self' 'unsafe-inline'; frame-ancestors 'none'; object-src 'none'; base-uri 'none'"));
        for h in extra {
            resp.add_header(h)
        }
        let _ = r.respond(resp);
    }
}
fn stream(r: Request, path: &Path) -> std::io::Result<()> {
    let mut f = fs::File::open(path)?;
    let total = f.metadata()?.len();
    let range = field(&r, "Range")
        .strip_prefix("bytes=")
        .and_then(|s| s.split_once('-'));
    let mut headers = vec![
        header(
            "Content-Type",
            library::mime(path).unwrap_or("application/octet-stream"),
        ),
        header("Accept-Ranges", "bytes"),
        header("X-Content-Type-Options", "nosniff"),
        header("Cache-Control", "private, max-age=3600"),
    ];
    let (start, end, code) = if let Some((lo, hi)) = range {
        let start = lo.parse().unwrap_or(0);
        let end = hi
            .parse::<u64>()
            .unwrap_or(total.saturating_sub(1))
            .min(total.saturating_sub(1));
        if start > end || start >= total {
            return r.respond(Response::empty(416));
        }
        headers.push(header(
            "Content-Range",
            &format!("bytes {start}-{end}/{total}"),
        ));
        (start, end + 1, 206)
    } else {
        (0, total, 200)
    };
    f.seek(SeekFrom::Start(start))?;
    r.respond(Response::new(
        tiny_http::StatusCode(code),
        headers,
        f.take(end - start),
        Some((end - start) as usize),
        None,
    ))
}
pub fn serve(dir: &Path, open: bool) -> Res<()> {
    fs::create_dir_all(dir).map_err(err)?;
    let instance = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join("studio.lock"))
        .map_err(err)?;
    if instance.try_lock().is_err() {
        let session: Value =
            serde_json::from_str(&fs::read_to_string(dir.join("session.json")).map_err(err)?)
                .map_err(err)?;
        let port = session["port"]
            .as_u64()
            .filter(|p| (1..=65535).contains(p))
            .ok_or("Mica is still starting.")?;
        let url = format!("http://127.0.0.1:{port}/");
        println!("Mica Studio is running at {url}");
        if open {
            open_browser(&url)
        }
        return Ok(());
    }
    library::seed(dir)?;
    thread::spawn(|| {
        let _ = mica_draw::families();
    });
    let active =
        fs::read_to_string(dir.join("active")).unwrap_or_else(|_| "wild-north.mica.json".into());
    let session = Session::open(dir, active.trim(), 1)?;
    let port = env::var("MICA_PORT")
        .ok()
        .and_then(|s| s.parse::<u16>().ok())
        .unwrap_or(0);
    let server = Arc::new(Server::http(("127.0.0.1", port)).map_err(err)?);
    let address = server.server_addr().to_ip().unwrap();
    let host = address.to_string();
    let token = format!(
        "{:016x}{:016x}",
        RandomState::new().hash_one(nonce()),
        RandomState::new().hash_one(nonce())
    );
    write(
        &dir.join("session.json"),
        json!({"token":token,"port":address.port(),"pid":std::process::id()}).to_string(),
    )?;
    let app = Arc::new(Studio {
        dir: dir.into(),
        token,
        host: host.clone(),
        session: Mutex::new(session),
        progress: AtomicU32::new(0),
        encoder: Mutex::new(()),
        speech: Mutex::new(()),
    });
    let url = format!("http://{host}/");
    println!(
        "Mica Studio   {url}\nProjects      {}\nUse Ctrl+C to stop.",
        dir.display()
    );
    if open {
        open_browser(&url)
    }
    let pool: Vec<_> = (0..6)
        .map(|_| {
            let (s, app) = (server.clone(), app.clone());
            thread::spawn(move || {
                for req in s.incoming_requests() {
                    app.respond(req)
                }
            })
        })
        .collect();
    for w in pool {
        let _ = w.join();
    }
    Ok(())
}
fn open_browser(url: &str) {
    #[cfg(windows)]
    let _ = std::process::Command::new("explorer.exe").arg(&url).spawn();
    #[cfg(not(windows))]
    let _ = std::process::Command::new(if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    })
    .arg(&url)
    .spawn();
}
