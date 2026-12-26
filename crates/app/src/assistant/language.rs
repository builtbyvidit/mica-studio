//! Interpret short commands locally or ask an explicitly selected model for
//! a small list of known skills. The model cannot request a file, URL or tool.
use super::*;
use std::{
    env,
    io::Write,
    process::{Command, Stdio},
};

fn env_setting(key: &str) -> Option<String> {
    env::var(key)
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
}

pub fn agents() -> Value {
    let local = settings("ollama");
    let compatible = settings("openai");
    let describe = |id: &str, name: &str, config: Res<Settings>| {
        let ready = config.is_ok();
        let setup = match config {
            Ok(s) => format!(
                "Configured for {}. Sends your prompt and anonymous timing and clip counts.",
                s.model
            ),
            Err(message) => message,
        };
        json!({"id":id,"name":name,"ready":ready,"setup":setup})
    };
    json!([
        {"id":"offline","name":"Mica commands","ready":true,
         "setup":"Offline editing commands. Try “Slow zoom”, “Make it vertical” or “Add title The crossing”."},
        describe("ollama","Ollama",local),
        describe("openai","OpenAI compatible",compatible)
    ])
}

struct Settings {
    model: String,
    url: String,
    key: Option<String>,
}

fn loopback(url: &str) -> bool {
    let Some((scheme, address)) = url.split_once("://") else {
        return false;
    };
    if !matches!(scheme, "http" | "https") {
        return false;
    }
    let host = address.split('/').next().unwrap_or_default();
    ["localhost", "127.0.0.1", "[::1]"].iter().any(|name| {
        host == *name
            || host
                .strip_prefix(*name)
                .and_then(|s| s.strip_prefix(':'))
                .is_some_and(|port| port.parse::<u16>().is_ok())
    })
}

fn settings(id: &str) -> Res<Settings> {
    let (mut url, model, key) = match id {
        "ollama" => {
            let url =
                env_setting("MICA_OLLAMA_URL").unwrap_or_else(|| "http://127.0.0.1:11434".into());
            let model = env_setting("MICA_OLLAMA_MODEL")
                .ok_or("Set MICA_OLLAMA_MODEL to an installed Ollama model, then restart.")?;
            if !loopback(&url) {
                return Err("Use a loopback URL for Ollama.".into());
            }
            (url, model, None)
        }
        "openai" => {
            let url = env_setting("MICA_OPENAI_URL")
                .unwrap_or_else(|| "https://api.openai.com/v1".into());
            let model = env_setting("MICA_OPENAI_MODEL")
                .ok_or("Set MICA_OPENAI_MODEL and MICA_OPENAI_KEY, then restart.")?;
            let key = env_setting("MICA_OPENAI_KEY");
            if !loopback(&url) && (!url.starts_with("https://") || key.is_none()) {
                return Err(
                    "For a remote model configure an HTTPS endpoint and MICA_OPENAI_KEY.".into(),
                );
            }
            (url, model, key)
        }
        _ => return Err("Choose an available model.".into()),
    };
    if url.contains(['\n', '\r', '\\', '@', '#', '?', ' '])
        || key
            .as_ref()
            .is_some_and(|s| !s.bytes().all(|b| b.is_ascii_graphic()))
    {
        return Err("Check your model URL and key.".into());
    }
    url = url.trim_end_matches('/').to_owned();
    let path = if id == "ollama" {
        "/api/chat"
    } else {
        "/chat/completions"
    };
    if !url.ends_with(path) {
        url.push_str(path);
    }
    Ok(Settings { model, url, key })
}

pub(super) fn model(
    p: &Project,
    selected: &[&str],
    t: f64,
    text: &str,
    agent: &Value,
) -> Res<Vec<Value>> {
    let id = agent.as_str().ok_or("Choose a model.")?;
    let config = settings(id)?;
    let mut counts = std::collections::BTreeMap::<String, usize>::new();
    let mut selection = vec![];
    for c in p.tracks.iter().flat_map(|tr| &tr.clips) {
        *counts.entry(c.kind.clone()).or_default() += 1;
        if selected.contains(&c.id.as_str()) {
            selection.push(&c.kind);
        }
    }
    let catalog = skills();
    let choices: Vec<_> = catalog
        .as_array()
        .into_iter()
        .flatten()
        .map(|s| {
            let mut args = json!({});
            for a in s["args"].as_array().into_iter().flatten() {
                args[a["name"].as_str().unwrap_or_default()] = a["default"].clone();
            }
            json!({"id":s["id"],"args":args,"goal":s["about"]})
        })
        .collect();
    let context = json!({"clipCounts":counts,"selectedKinds":selection,"playheadSeconds":t,
                         "durationSeconds":p.length(),"width":p.width,"height":p.height,"request":text});
    let instruction = format!(
        "You plan video edits. Output a JSON object only, with a steps array of 1 to 8 objects. \
        Each object has a listed id and args with user-requested values. Example: \
        {{\"steps\":[{{\"id\":\"push\",\"args\":{{\"amount\":14}}}}]}}. \
        Use numeric percentages for volume and amount. Caption styles are pulse, film, ink, signal, \
        neon, mono, solo, paper, ice, karaoke, outline, hush. Use an empty array for unsupported \
        requests. Only propose edits the user requested. Available skills with default arguments: {}",
        Value::Array(choices)
    );
    let mut body = json!({"model":config.model,"stream":false,"messages":[
        {"role":"system","content":instruction},{"role":"user","content":context.to_string()}
    ]});
    if id == "ollama" {
        body["format"] = json!("json");
        body["options"] = json!({"temperature":0,"num_predict":600});
    } else {
        body["response_format"] = json!({"type":"json_object"});
    }
    let response = chat(&config, &body)?;
    parse_reply(&response, id)
}

fn parse_reply(response: &Value, id: &str) -> Res<Vec<Value>> {
    let reply = if id == "ollama" {
        &response["message"]["content"]
    } else {
        &response["choices"][0]["message"]["content"]
    };
    let s = reply
        .as_str()
        .ok_or("The model returned no message. Check model and credentials.")?
        .trim();
    let fence = "\u{60}\u{60}\u{60}";
    let s = s
        .strip_prefix(fence)
        .and_then(|s| s.strip_suffix(fence))
        .unwrap_or(s)
        .trim();
    let s = s.strip_prefix("json").unwrap_or(s).trim();
    let mut plan: Value = serde_json::from_str(s)
        .map_err(|_| "The model did not return valid JSON. Try a shorter request.")?;
    if let Value::Array(steps) = plan["steps"].take() {
        Ok(steps)
    } else {
        Err("The model did not provide any editing steps.".into())
    }
}

fn chat(settings: &Settings, body: &Value) -> Res<Value> {
    let mut curl = Command::new("curl");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        curl.creation_flags(0x08000000);
    }
    // No credentials or project content on the process command line. Disallow
    // command-line redirects and any per-user curl configuration.
    curl.args([
        "-q",
        "--silent",
        "--globoff",
        "--fail",
        "--proto",
        "=http,https",
        "--connect-timeout",
        "7",
        "--max-time",
        "120",
        "--max-filesize",
        "262144",
        "-H",
        "Content-Type: application/json",
        "-A",
        "MicaStudio/0.1",
        "--url",
        &settings.url,
        "-K",
        "-",
    ]);
    if loopback(&settings.url) {
        curl.args(["--noproxy", "*"]);
    }
    let mut input = String::new();
    let quoted = |s: &str| format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""));
    if let Some(key) = &settings.key {
        input.push_str(&format!(
            "header = {}\n",
            quoted(&format!("Authorization: Bearer {key}"))
        ));
    }
    input.push_str(&format!("data-raw = {}\n", quoted(&body.to_string())));
    let mut child = curl
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "Install curl to use an external model.")?;
    let sent = child
        .stdin
        .take()
        .ok_or("Cannot open model input.")?
        .write_all(input.as_bytes());
    let out = child
        .wait_with_output()
        .map_err(|_| "The model connection closed.")?;
    if sent.is_err() || !out.status.success() {
        return Err(
            "Model request failed. Check its endpoint, model, credentials and JSON mode.".into(),
        );
    }
    serde_json::from_slice(&out.stdout)
        .map_err(|_| "The model returned an unreadable response.".into())
}

pub(super) fn offline(text: &str) -> Res<Vec<Value>> {
    let mut steps = Vec::new();
    for section in text
        .split([';', '\n'])
        .flat_map(|s| s.split(" then "))
        .filter(|s| !s.trim().is_empty())
    {
        steps.push(command(section.trim())?);
    }
    Ok(steps)
}

fn command(text: &str) -> Res<Value> {
    let lower = text.to_ascii_lowercase();
    let trimmed = lower.trim_end_matches(['.', '!', '?']);
    let words: Vec<_> = trimmed.split_whitespace().collect();
    let has = |s: &str| words.contains(&s);
    let includes = |s: &str| trimmed.contains(s);
    let invalid = "Try “Make it vertical”, “Cinematic grade”, “Slow zoom”, “Lower the music”, “Use neon captions” or “Add title Night run”.";
    for (prefix, id) in [
        ("add a title", "title"),
        ("add title", "title"),
        ("title", "title"),
        ("add a lower third", "lowerThird"),
        ("add lower third", "lowerThird"),
        ("lower third", "lowerThird"),
        ("lower-third", "lowerThird"),
    ] {
        if let Some(rest) = lower.strip_prefix(prefix) {
            if !rest.is_empty() && !rest.starts_with([' ', ':']) {
                continue;
            }
            let label = text[prefix.len()..]
                .trim_start_matches([' ', ':'])
                .trim_matches(['"', '“', '”']);
            if label.is_empty() {
                return Err(
                    "Include the words to show, for example ‘Title Into the valley’.".into(),
                );
            }
            return Ok(json!({"id":id,"args":{"text":label}}));
        }
    }
    if [
        "not", "don't", "don’t", "never", "undo", "without", "remove", "disable",
    ]
    .iter()
    .any(|w| has(w))
        && !matches!(
            trimmed,
            "remove gaps" | "remove pauses" | "remove silence" | "remove silences" | "remove color"
        )
    {
        return Err(invalid.into());
    }
    let numeric = words
        .iter()
        .find_map(|w| w.trim_end_matches(['x', '%', 's', '×']).parse::<f64>().ok());
    let mut args = json!({});
    let id = if has("9:16") || has("portrait") || has("vertical") || has("reels") || has("shorts") {
        "portrait"
    } else if has("16:9") || has("landscape") || has("horizontal") || has("widescreen") {
        "landscape"
    } else if has("square") || has("1:1") {
        "square"
    } else if has("captions") || has("caption") || has("subtitles") || has("karaoke") {
        let style = skills::caption_style(trimmed)
            .ok_or("Name a caption style, for example ‘Use neon captions’.")?;
        args["style"] = json!(style);
        "captions"
    } else if has("cinematic") || has("cinema") || includes("film look") || includes("film grade") {
        "cinema"
    } else if has("mono")
        || has("monochrome")
        || has("grayscale")
        || has("greyscale")
        || has("b&w")
        || includes("black and white")
        || includes("black & white")
        || includes("remove color")
    {
        "mono"
    } else if has("punch") || has("punch-in") || has("zoom") || has("push") || has("push-in") {
        if has("out") {
            return Err(
                "Use ‘Slow zoom’ for a push in, or adjust scale keys for a zoom out.".into(),
            );
        }
        if let Some(n) = numeric {
            args["amount"] = json!(n);
        }
        if has("punch") || has("punch-in") {
            "punch"
        } else {
            "push"
        }
    } else if has("fades") || has("fade") {
        if let Some(n) = numeric {
            args["seconds"] = json!(n);
        }
        "fades"
    } else if has("mute") || has("silence") && !has("remove") && !has("shorten") {
        "mute"
    } else if has("music") || has("soundtrack") || has("mix") {
        if !has("lower") && !has("softer") && !has("reduce") && !has("mix") && numeric.is_none() {
            return Err("Use ‘Lower the music’ or ‘Music 25%’ to set a level.".into());
        }
        if let Some(n) = numeric {
            args["volume"] = json!(n);
        }
        "mix"
    } else if has("speed") || has("faster") || has("slower") || includes("slow motion") {
        let mut rate = numeric.unwrap_or(if has("slower") || includes("slow motion") {
            0.5
        } else {
            1.25
        });
        if text.contains('%') {
            rate /= 100.0;
        }
        args["rate"] = json!(rate);
        "speed"
    } else if has("split") || includes("cut here") {
        "split"
    } else if has("gaps") || has("gapless") {
        "gapless"
    } else if has("pauses") || has("silence") || has("silences") || includes("jump cuts") {
        if let Some(n) = numeric {
            args["minimum"] = json!(n);
        }
        "pauses"
    } else {
        return Err(invalid.into());
    };
    Ok(json!({"id":id,"args":args}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_loopback_http() {
        assert!(loopback("http://127.0.0.1:11434/api/chat"));
        assert!(!loopback("http://localhost.example"));
        assert!(!loopback("http://127.0.0.1:123@example.test"));
    }

    #[test]
    fn reads_both_response_shapes() {
        let reply = json!({"steps":[{"id":"mono"}]}).to_string();
        assert_eq!(
            parse_reply(&json!({"message":{"content":reply}}), "ollama").unwrap()[0]["id"],
            "mono"
        );
        assert_eq!(
            parse_reply(
                &json!({"choices":[{"message":{"content":reply}}]}),
                "openai"
            )
            .unwrap()[0]["id"],
            "mono"
        );
    }

    #[test]
    fn send_to_local_mock() {
        use std::{
            io::{BufRead, BufReader, Read},
            net::TcpListener,
        };
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let settings = Settings {
            url: format!("http://{}/api/chat", listener.local_addr().unwrap()),
            model: "mock".into(),
            key: Some("abc".into()),
        };
        let mock = std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(&mut s);
            let mut size = 0;
            let mut auth = false;
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if line.trim().is_empty() {
                    break;
                }
                if let Some(n) = line.strip_prefix("Content-Length:") {
                    size = n.trim().parse().unwrap();
                }
                if line.trim() == "Authorization: Bearer abc" {
                    auth = true;
                }
            }
            assert!(auth);
            let mut data = vec![0u8; size];
            reader.read_exact(&mut data).unwrap();
            let value: Value = serde_json::from_slice(&data).unwrap();
            write!(
                s,
                "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{{}}"
            )
            .unwrap();
            value
        });
        let input = json!({"text":"He said \"Café\"\nMore text."});
        assert_eq!(chat(&settings, &input).unwrap(), json!({}));
        assert_eq!(mock.join().unwrap(), input);
    }
}
