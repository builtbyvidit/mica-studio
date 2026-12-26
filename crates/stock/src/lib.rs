//! Stock search and credit-preserving imports. All music and SFX run offline.
use mica_core::project::{Credit, Project};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    env, fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicUsize, Ordering},
};

macro_rules! record {
    ($name:ident { $($field:ident: $ty:ty),* $(,)? }) => {
        #[derive(Clone, Debug, Default, Serialize, Deserialize)]
        #[serde(rename_all="camelCase",default)]
        pub struct $name { $(pub $field:$ty),* }
    };
}
record!(Provider{id:String,name:String,kinds:Vec<String>,needs_key:bool,has_key:bool,about:String,key_url:String});
record!(Query{text:String,kind:String,provider:Option<String>,commercial:bool,page:u32});
record!(Results{items:Vec<Item>,warnings:Vec<String>,more:bool});
record!(Item {
    id: String,
    provider: String,
    kind: String,
    title: String,
    author: String,
    license: String,
    license_url: String,
    page: String,
    thumb: String,
    url: String,
    width: u32,
    height: u32,
    duration: f64,
    bytes: u64
});
record!(Fetched {
    file: PathBuf,
    credit: Credit
});
record!(Score {
    mood: String,
    seconds: f64,
    bpm: f64,
    seed: u64
});
record!(Mood {
    id: String,
    name: String,
    about: String,
    bpm: f64
});
record!(Effect {
    id: String,
    name: String,
    about: String
});
mod synth;
pub use synth::{compose, effect, effects, moods};

fn key(id: &str) -> Option<String> {
    let envname = format!("{}_API_KEY", id.to_ascii_uppercase());
    env::var(format!("MICA_{envname}"))
        .or_else(|_| env::var(&envname))
        .ok()
        .filter(|s| {
            !s.is_empty()
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        })
}
pub fn providers() -> Vec<Provider> {
    [
        (
            "openverse",
            "Openverse",
            "image audio",
            "Creative Commons photos and sound recordings",
            "",
        ),
        (
            "commons",
            "Wikimedia Commons",
            "image",
            "Free media with attribution metadata",
            "",
        ),
        (
            "nasa",
            "NASA",
            "image video audio",
            "Space, Earth and science. Check the NASA usage guidelines.",
            "",
        ),
        (
            "pexels",
            "Pexels",
            "image video",
            "Set MICA_PEXELS_API_KEY",
            "https://www.pexels.com/api/",
        ),
        (
            "pixabay",
            "Pixabay",
            "image video",
            "Set MICA_PIXABAY_API_KEY",
            "https://pixabay.com/api/docs/",
        ),
        (
            "freesound",
            "Freesound",
            "audio",
            "HQ MP3 previews with MICA_FREESOUND_API_KEY",
            "https://freesound.org/apiv2/apply/",
        ),
    ]
    .into_iter()
    .map(|(id, name, kinds, about, url)| Provider {
        id: id.into(),
        name: name.into(),
        kinds: kinds.split_whitespace().map(String::from).collect(),
        needs_key: !url.is_empty(),
        has_key: url.is_empty() || key(id).is_some(),
        about: about.into(),
        key_url: url.into(),
    })
    .collect()
}

fn encode(text: &str) -> String {
    let mut out = String::new();
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || b"._~-".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}
// No redirects, arbitrary hosts, URLs with userinfo, or user-controlled curl switches.
fn host(url: &str) -> Option<&str> {
    if url.len() > 8192
        || url
            .bytes()
            .any(|b| b <= 32 || b == 127 || matches!(b, b'\\' | b'"' | b'#'))
    {
        return None;
    }
    let (host, _) = url.strip_prefix("https://")?.split_once('/')?;
    if !host
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b".-".contains(&b))
    {
        return None;
    }
    Some(host)
}
fn trusted(provider: &str, url: &str) -> bool {
    let Some(h) = host(url) else { return false };
    match provider {
        "nasa" => h == "images-assets.nasa.gov",
        "commons" => h == "upload.wikimedia.org",
        "openverse" => matches!(
            h,
            "live.staticflickr.com"
                | "upload.wikimedia.org"
                | "cdn.freesound.org"
                | "images-assets.nasa.gov"
                | "api.openverse.org"
                | "files.freemusicarchive.org"
                | "www.jamendo.com"
        ),
        "freesound" => h == "cdn.freesound.org",
        "pexels" => matches!(h, "images.pexels.com" | "videos.pexels.com"),
        "pixabay" => matches!(h, "cdn.pixabay.com" | "pixabay.com"),
        _ => false,
    }
}
fn download(
    url: &str,
    header: Option<&str>,
    out: &mut impl Write,
    limit: u64,
    timeout: &str,
) -> Result<(), String> {
    if host(url).is_none() {
        return Err("The stock source provided an invalid address.".into());
    }
    let mut cmd = Command::new("curl");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    // Keep both API headers and token-bearing URLs out of the process list.
    let mut config = format!("url = \"{url}\"\n");
    if let Some(auth) = header {
        config.push_str(&format!("header = \"Authorization: {auth}\"\n"));
    }
    let mut proc = cmd
        .args([
            "-q",
            "--globoff",
            "--silent",
            "--fail",
            "--proto",
            "=https",
            "--connect-timeout",
            "6",
            "--max-time",
            timeout,
            "--max-filesize",
            &limit.to_string(),
            "-A",
            "MicaStudio/0.1",
            "-K",
            "-",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "Stock search requires curl on PATH.")?;
    let send = proc.stdin.take().unwrap().write_all(config.as_bytes());
    let copied = io::copy(&mut proc.stdout.take().unwrap().take(limit + 1), out);
    if copied.as_ref().is_err() || copied.as_ref().is_ok_and(|n| *n > limit) {
        let _ = proc.kill();
    }
    let status = proc
        .wait()
        .map_err(|_| "Stock transfer interrupted. Try again.")?;
    let n = copied.map_err(|_| "Failed to save stock media. Check free space.")?;
    if n > limit || status.code() == Some(63) {
        return Err(format!(
            "This item exceeds the {} MB transfer limit. Choose a smaller file.",
            limit / 1_048_576
        ));
    }
    if send.is_err() || !status.success() || n == 0 {
        return Err(
            "Could not reach the stock file. Check the connection, provider or API key.".into(),
        );
    }
    Ok(())
}
fn api(url: &str, auth: Option<&str>) -> Result<Value, String> {
    let mut bytes = Vec::new();
    download(url, auth, &mut bytes, 4 << 20, "15")?;
    serde_json::from_slice(&bytes)
        .map_err(|_| "The stock source returned an unreadable response.".into())
}
fn string(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}
fn list(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
fn text(v: &Value) -> String {
    let mut tag = false;
    string(v)
        .chars()
        .filter(|c| match c {
            '<' => {
                tag = true;
                false
            }
            '>' => {
                tag = false;
                false
            }
            _ => !tag && !c.is_control(),
        })
        .take(220)
        .collect::<String>()
        .replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#039;", "'")
        .trim()
        .into()
}
fn https(s: &str) -> String {
    let upgraded = s.replacen("http://", "https://", 1).replace(' ', "%20");
    if host(&upgraded).is_some() {
        upgraded
    } else {
        String::new()
    }
}
fn number(v: &Value) -> u32 {
    v.as_u64().unwrap_or_default().min(u32::MAX as u64) as u32
}
fn asset(row: &Value, provider: &str, kind: &str) -> Item {
    Item {
        provider: provider.into(),
        kind: kind.into(),
        id: string(&row["id"]),
        title: text(&row["title"]),
        author: text(&row["creator"]),
        width: number(&row["width"]),
        height: number(&row["height"]),
        duration: row["duration"].as_f64().unwrap_or_default(),
        ..Default::default()
    }
}
fn commons(q: &str, page: u32) -> Result<(Vec<Item>, bool), String> {
    let data=api(&format!("https://commons.wikimedia.org/w/api.php?action=query&format=json&formatversion=2&generator=search&gsrsearch={q}%20filetype:bitmap&gsrnamespace=6&gsrlimit=8&gsroffset={}&prop=imageinfo&iiprop=url%7Csize%7Cextmetadata&iiextmetadatafilter=Artist%7CLicenseShortName%7CLicenseUrl",(page-1)*8),None)?;
    if data.get("error").is_some() {
        return Err("Wikimedia is busy. Try again or switch to Openverse.".into());
    }
    let mut items = vec![];
    for row in list(&data["query"]["pages"]) {
        let v = &row["imageinfo"][0];
        let md = &v["extmetadata"];
        let mut it = asset(v, "commons", "image");
        it.id = string(&row["pageid"]);
        it.title = text(&row["title"]).trim_start_matches("File:").into();
        it.author = text(&md["Artist"]["value"]);
        it.license = text(&md["LicenseShortName"]["value"]);
        it.license_url = string(&md["LicenseUrl"]["value"]);
        it.page = string(&v["descriptionurl"]);
        it.url = string(&v["url"])
            .split('?')
            .next()
            .unwrap_or_default()
            .into();
        if let Some(name) = it.url.rsplit('/').next() {
            it.thumb = format!(
                "{}/330px-{name}",
                it.url.replacen("/commons/", "/commons/thumb/", 1)
            );
        }
        it.bytes = v["size"].as_u64().unwrap_or_default();
        let e = it.url.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
        if matches!(e.as_str(), "jpg" | "png" | "jpeg" | "webp") {
            items.push(it);
        }
    }
    items.sort_by_key(|i| i.bytes);
    Ok((items, data.get("continue").is_some()))
}
fn nasa(q: &str, kind: &str, page: u32) -> Result<(Vec<Item>, bool), String> {
    let data = api(
        &format!(
            "https://images-api.nasa.gov/search?q={q}&media_type={kind}&page_size=16&page={page}"
        ),
        None,
    )?;
    let mut items = vec![];
    for row in list(&data["collection"]["items"]) {
        let v = &row["data"][0];
        let links = list(&row["links"]);
        let mut it = asset(v, "nasa", kind);
        it.id = string(&v["nasa_id"]);
        let id = encode(&it.id);
        it.author = format!("NASA / {}", text(&v["center"]));
        for key in ["photographer", "secondary_creator"] {
            if v[key].is_string() {
                it.author.push_str(&format!(" · {}", text(&v[key])));
            }
        }
        it.page = format!("https://images.nasa.gov/details/{id}");
        it.license = "NASA media guidelines · verify rights".into();
        it.license_url = "https://www.nasa.gov/nasa-brand-center/images-and-media/".into();
        it.thumb = links
            .iter()
            .find(|v| v["rel"] == "preview" && v["render"] == "image")
            .map(|v| string(&v["href"]))
            .unwrap_or_default();
        if kind == "image" {
            let Some(best) = links
                .iter()
                .filter(|v| v["render"] == "image" && v["rel"] != "canonical")
                .max_by_key(|v| number(&v["width"]))
            else {
                continue;
            };
            it.url = string(&best["href"]);
            it.width = number(&best["width"]);
            it.height = number(&best["height"]);
            it.bytes = best["size"].as_u64().unwrap_or_default();
        } else if kind == "video" {
            it.url = format!("https://images-assets.nasa.gov/video/{id}/{id}~medium.mp4");
        } else {
            it.url = format!("https://images-assets.nasa.gov/audio/{id}/{id}~orig.mp3");
        }
        items.push(it);
    }
    Ok((
        items,
        number(&data["collection"]["metadata"]["total_hits"]) > page * 16,
    ))
}
fn openverse(
    q: &str,
    kind: &str,
    page: u32,
    commercial: bool,
) -> Result<(Vec<Item>, bool), String> {
    let endpoint = if kind == "image" { "images" } else { "audio" };
    let filter = if commercial {
        "&license_type=commercial"
    } else {
        ""
    };
    let data = api(
        &format!("https://api.openverse.org/v1/{endpoint}/?q={q}&page={page}&page_size=16{filter}"),
        None,
    )?;
    let mut items = vec![];
    for row in list(&data["results"]) {
        let mut it = asset(row, "openverse", kind);
        let license = string(&row["license"]);
        it.license = match license.as_str() {
            "pdm" => "Public Domain Mark".into(),
            "cc0" => "CC0".into(),
            _ => format!(
                "CC {} {}",
                license.to_ascii_uppercase(),
                string(&row["license_version"])
            ),
        };
        it.license_url = string(&row["license_url"]);
        it.page = string(&row["foreign_landing_url"]);
        it.thumb = if kind == "image" {
            string(&row["thumbnail"])
        } else {
            String::new()
        };
        it.url = string(&row["url"]);
        it.duration /= 1000.;
        it.bytes = row["filesize"].as_u64().unwrap_or_default();
        items.push(it);
    }
    Ok((items, number(&data["page_count"]) > page))
}
fn keyed(provider: &str, q: &str, kind: &str, page: u32) -> Result<(Vec<Item>, bool), String> {
    let token = key(provider).ok_or("Set the provider API key first.")?;
    let video = kind == "video";
    let mut items = vec![];
    let more = match provider {
        "pexels" => {
            let path = if video { "videos" } else { "v1" };
            let data = api(
                &format!("https://api.pexels.com/{path}/search?query={q}&page={page}&per_page=16"),
                Some(&token),
            )?;
            for row in list(&data[if video { "videos" } else { "photos" }]) {
                let mut it = asset(row, provider, kind);
                it.page = string(&row["url"]);
                it.license = "Pexels License".into();
                it.license_url = "https://www.pexels.com/license/".into();
                if video {
                    let Some(file) = list(&row["video_files"])
                        .iter()
                        .filter(|f| f["file_type"] == "video/mp4")
                        .min_by_key(|f| number(&f["width"]).abs_diff(1280))
                    else {
                        continue;
                    };
                    it.url = string(&file["link"]);
                    it.thumb = string(&row["image"]);
                    it.author = text(&row["user"]["name"]);
                    it.width = number(&file["width"]);
                    it.height = number(&file["height"]);
                    it.title = format!("Pexels video {}", it.id);
                } else {
                    it.url = string(&row["src"]["large2x"]);
                    it.thumb = string(&row["src"]["medium"]);
                    it.author = text(&row["photographer"]);
                    it.title = text(&row["alt"]);
                }
                items.push(it);
            }
            data["next_page"].is_string()
        }
        "pixabay" => {
            let path = if video { "videos/" } else { "" };
            let data=api(&format!("https://pixabay.com/api/{path}?q={q}&key={token}&safesearch=true&page={page}&per_page=16"),None)?;
            for row in list(&data["hits"]) {
                let mut it = asset(row, provider, kind);
                it.page = string(&row["pageURL"]);
                it.author = text(&row["user"]);
                it.title = text(&row["tags"]);
                it.license = "Pixabay Content License".into();
                it.license_url = "https://pixabay.com/service/license-summary/".into();
                if video {
                    let v = &row["videos"]["medium"];
                    it.url = string(&v["url"]);
                    it.thumb = string(&v["thumbnail"]);
                    it.width = number(&v["width"]);
                    it.height = number(&v["height"]);
                } else {
                    it.url = string(&row["largeImageURL"]);
                    it.thumb = string(&row["previewURL"]);
                    it.width = number(&row["webformatWidth"]);
                    it.height = number(&row["webformatHeight"]);
                }
                items.push(it);
            }
            number(&data["totalHits"]) > page * 16
        }
        "freesound" => {
            let data=api(&format!("https://freesound.org/apiv2/search/text/?query={q}&page={page}&page_size=16&fields=id,name,username,previews,license,url,duration"),Some(&format!("Token {token}")))?;
            for row in list(&data["results"]) {
                let mut it = asset(row, provider, kind);
                it.title = text(&row["name"]);
                it.author = text(&row["username"]);
                it.page = string(&row["url"]);
                it.url = string(&row["previews"]["preview-hq-mp3"]);
                it.license_url = string(&row["license"]);
                it.license = if it.license_url.contains("/zero/") {
                    "CC0"
                } else if it.license_url.contains("/by/") {
                    "CC BY"
                } else if it.license_url.contains("/by-nc/") {
                    "CC BY-NC"
                } else {
                    "Review Freesound license"
                }
                .into();
                items.push(it);
            }
            data["next"].is_string()
        }
        _ => return Err("Choose an available provider.".into()),
    };
    Ok((items, more))
}
pub fn search(q: &Query) -> Result<Results, String> {
    if q.text.trim().is_empty() || q.text.len() > 300 {
        return Err("Enter a short stock search.".into());
    }
    if !matches!(q.kind.as_str(), "image" | "video" | "audio") {
        return Err("Select image, video or audio.".into());
    }
    let page = q.page.clamp(1, 500);
    let wanted = q
        .provider
        .as_deref()
        .filter(|s| !matches!(*s, "" | "all" | "auto"));
    let providers = providers()
        .into_iter()
        .filter(|p| p.kinds.contains(&q.kind) && wanted.map_or(p.has_key, |s| p.id == s))
        .collect::<Vec<_>>();
    if providers.is_empty() {
        return Err("Choose a provider that supports this media type.".into());
    }
    let query = encode(q.text.trim());
    let mut result = Results::default();
    std::thread::scope(|scope| {
        let mut tasks = vec![];
        for p in &providers {
            let query = &query;
            tasks.push((
                p,
                scope.spawn(move || match p.id.as_str() {
                    "commons" => commons(query, page),
                    "nasa" => nasa(query, &q.kind, page),
                    "openverse" => openverse(query, &q.kind, page, q.commercial),
                    id => keyed(id, query, &q.kind, page),
                }),
            ));
        }
        for (p, task) in tasks {
            let (items, more) = match task
                .join()
                .unwrap_or_else(|_| Err("Stock search interrupted.".into()))
            {
                Ok(data) => data,
                Err(e) => {
                    result.warnings.push(format!("{} · {}", p.name, e));
                    continue;
                }
            };
            result.more |= more;
            for mut it in items {
                it.url = https(&it.url);
                if !trusted(&p.id, &it.url) || it.license.is_empty() || it.bytes > MAX_BYTES {
                    continue;
                }
                if q.commercial {
                    let rights = it.license.to_ascii_lowercase();
                    if !(rights.starts_with("cc ")
                        || rights.starts_with("cc0")
                        || rights.contains("public domain")
                        || p.id == "pexels"
                        || p.id == "pixabay")
                        || rights.contains("-nc")
                        || rights.contains("-nd")
                    {
                        continue;
                    }
                }
                it.thumb = https(&it.thumb);
                if !trusted(&p.id, &it.thumb) {
                    it.thumb = String::new();
                }
                it.page = https(&it.page);
                it.license_url = https(&it.license_url);
                if it.title.is_empty() {
                    it.title = it.id.clone();
                }
                if !it.page.is_empty() {
                    result.items.push(it);
                }
            }
        }
    });
    if q.commercial && wanted == Some("nasa") {
        result.warnings.push("NASA items require a separate rights review. Turn off the commercial filter to inspect them.".into());
    }
    Ok(result)
}

const MAX_BYTES: u64 = 96 * 1024 * 1024;
fn extension(kind: &str, b: &[u8]) -> Option<&'static str> {
    if b.len() < 16 {
        return None;
    }
    match kind {
        "image" if b.starts_with(&[0xff, 0xd8, 0xff]) => Some("jpg"),
        "image" if b.starts_with(b"\x89PNG\r\n\x1a\n") => Some("png"),
        "image" if b.starts_with(b"RIFF") && &b[8..12] == b"WEBP" => Some("webp"),
        "video" if &b[4..8] == b"ftyp" && !matches!(&b[8..12], b"avif" | b"heic" | b"mif1") => {
            Some("mp4")
        }
        "audio" if b.starts_with(b"RIFF") && &b[8..12] == b"WAVE" => Some("wav"),
        "audio" if b.starts_with(b"OggS") => Some("ogg"),
        "audio" if b.starts_with(b"fLaC") => Some("flac"),
        "audio" if b.starts_with(b"ID3") || b[0] == 255 && b[1] & 224 == 224 => Some("mp3"),
        _ => None,
    }
}
pub fn fetch(item: &Item, dir: &Path) -> Result<Fetched, String> {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    if !trusted(&item.provider, &item.url)
        || item.bytes > MAX_BYTES
        || item.license.trim().is_empty()
        || host(&item.page).is_none()
    {
        return Err("Choose a supported item from stock search with a source and license.".into());
    }
    fs::create_dir_all(dir).map_err(|_| "Cannot create media folder.")?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let name = format!(
        "{}-{stamp}-{}",
        item.provider,
        NEXT.fetch_add(1, Ordering::Relaxed)
    );
    let part = dir.join(format!("{name}.part"));
    let tmp = fs::File::create_new(&part).map_err(|_| "Cannot write to the stock folder.")?;
    let result = (|| {
        let mut writer = io::BufWriter::new(tmp);
        download(&item.url, None, &mut writer, MAX_BYTES, "120")?;
        writer
            .flush()
            .map_err(|_| "Out of disk space. Free up space and retry.")?;
        drop(writer);
        let mut bytes = [0; 16];
        fs::File::open(&part)
            .and_then(|mut f| f.read_exact(&mut bytes))
            .map_err(|_| "Stock response was incomplete.")?;
        let ext = extension(&item.kind, &bytes)
            .ok_or("The file did not match the selected media type. Choose another result.")?;
        let file = dir.join(format!("{name}.{ext}"));
        fs::rename(&part, &file).map_err(|_| "Could not save downloaded media.")?;
        let credit = Credit {
            title: item.title.clone(),
            author: item.author.clone(),
            license: item.license.clone(),
            license_url: https(&item.license_url),
            source: item.provider.clone(),
            page: item.page.clone(),
        };
        Ok(Fetched { file, credit })
    })();
    if result.is_err() {
        let _ = fs::remove_file(&part);
    }
    result
}
pub fn credits(project: &Project) -> String {
    project
        .credits
        .values()
        .map(|c| {
            format!(
                "{} — {} ({})\n{} {}",
                c.title, c.author, c.license, c.page, c.license_url
            )
            .trim()
            .to_string()
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn boundaries() {
        assert!(trusted("commons", "https://upload.wikimedia.org/path.jpg"));
        for u in [
            "http://upload.wikimedia.org/path",
            "https://upload.wikimedia.org@localhost/t",
            "https://127.0.0.1/t",
            "https://upload.wikimedia.org:8888/t",
            "https://upload.wikimedia.org.evil.test/a",
            "https://upload.wikimedia.org/\nconfig",
        ] {
            assert!(!trusted("commons", u));
        }
        assert!(extension("image", b"<html>Error page</html>").is_none());
        assert_eq!(encode("ocean & rain"), "ocean%20%26%20rain");
    }
    #[test]
    #[ignore = "requires live providers"]
    fn live() {
        let mut passed = 0;
        for (p, k, q) in [
            ("nasa", "image", "earth"),
            ("commons", "image", "earth"),
            ("openverse", "image", "mountains"),
            ("openverse", "audio", "waves"),
            ("nasa", "video", "earth"),
        ] {
            let r = search(&Query {
                text: q.into(),
                kind: k.into(),
                provider: Some(p.into()),
                page: 1,
                commercial: false,
            })
            .unwrap();
            eprintln!("{p} {k}: {} results, {:?}", r.items.len(), r.warnings);
            let Some(first) = r.items.first() else {
                continue;
            };
            if k == "video" {
                passed += 1;
                continue;
            }
            match fetch(first, &env::temp_dir()) {
                Ok(item) => {
                    eprintln!("saved {} bytes", item.file.metadata().unwrap().len());
                    assert!(!item.credit.page.is_empty());
                    fs::remove_file(item.file).unwrap();
                    passed += 1;
                }
                Err(e) => eprintln!("{}: {e}", first.url),
            }
        }
        assert_eq!(passed, 5);
    }
}

/// Only called with an entry from the bundled color directory.
pub fn hald_png(path: &str) -> Result<Vec<u8>, String> {
    if !path
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b"_+-/".contains(&b))
        || !path.contains("/clut/")
    {
        return Err("Invalid profile name.".into());
    }
    let mut data = Vec::new();
    download(
        &format!("https://gmic.eu/color_presets/{path}.png"),
        None,
        &mut data,
        12 << 20,
        "30",
    )?;
    Ok(data)
}
