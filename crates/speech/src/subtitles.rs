use super::*;

fn timestamp(text: &str) -> Option<f64> {
    let mut hms = text.trim().split_whitespace().next()?.rsplit(':');
    let s: f64 = hms.next()?.replace(',', ".").parse().ok()?;
    let m: u32 = hms.next()?.parse().ok()?;
    let h: u32 = hms.next().unwrap_or("0").parse().ok()?;
    if !(0.0..60.0).contains(&s) || m >= 60 || hms.next().is_some() {
        return None;
    }
    Some(h as f64 * 3600. + m as f64 * 60. + s)
}
fn spread(text: &str, start: f64, end: f64, out: &mut Vec<Word>) -> Result<(), String> {
    if !(start >= 0.0 && end.is_finite() && end > start) {
        return Err("Each cue must end after it begins.".into());
    }
    let tokens = text.split_whitespace().collect::<Vec<_>>();
    let count: usize = tokens.iter().map(|w| w.chars().count() + 1).sum();
    let mut t = start;
    for token in tokens {
        let d = (end - start) * (token.chars().count() + 1) as f64 / count as f64;
        out.push(Word {
            t,
            d,
            w: token.into(),
        });
        t += d;
    }
    Ok(())
}
fn collect_json(data: &Value, words: &mut Vec<Word>) -> Result<(), String> {
    let list = data
        .as_array()
        .or_else(|| data["words"].as_array())
        .or_else(|| data["segments"].as_array())
        .ok_or("Expected a list of words or Whisper segments.")?;
    for item in list {
        if item["words"].as_array().is_some_and(|w| !w.is_empty()) {
            collect_json(&item["words"], words)?;
            continue;
        }
        let t = item["t"]
            .as_f64()
            .or_else(|| item["start"].as_f64())
            .ok_or("A word is missing its start time.")?;
        let end = item["end"]
            .as_f64()
            .or_else(|| item["d"].as_f64().map(|d| t + d))
            .ok_or("A word is missing its duration.")?;
        let text = item["w"]
            .as_str()
            .or_else(|| item["word"].as_str())
            .or_else(|| item["text"].as_str())
            .ok_or("A cue is missing text.")?;
        if item["w"].is_string() && end > t && t >= 0. {
            words.push(Word {
                t,
                d: item["d"].as_f64().unwrap_or(end - t),
                w: text.into(),
            });
        } else {
            spread(text, t, end, words)?;
        }
    }
    Ok(())
}
pub fn read_subtitles(text: &str) -> Result<Vec<Word>, String> {
    let text = text.trim_start_matches('\u{feff}').trim();
    let mut words = vec![];
    if text.starts_with(['[', '{']) {
        let data = serde_json::from_str(text).map_err(|e| format!("Invalid subtitle JSON. {e}"))?;
        collect_json(&data, &mut words)?;
    } else {
        let mut lines = text.lines();
        while let Some(line) = lines.next() {
            let Some((left, right)) = line.split_once("-->") else {
                continue;
            };
            let t = timestamp(left).ok_or("Invalid cue start. Use HH:MM:SS,mmm.")?;
            let end = timestamp(right).ok_or("Invalid cue end. Use HH:MM:SS,mmm.")?;
            let raw = lines
                .by_ref()
                .take_while(|l| !l.trim().is_empty())
                .collect::<Vec<_>>()
                .join(" ");
            let mut inside = false;
            let clean = raw
                .chars()
                .filter(|c| match c {
                    '<' => {
                        inside = true;
                        false
                    }
                    '>' => {
                        inside = false;
                        false
                    }
                    _ => !inside,
                })
                .collect::<String>();
            spread(
                &clean
                    .replace("&lt;", "<")
                    .replace("&gt;", ">")
                    .replace("&amp;", "&"),
                t,
                end,
                &mut words,
            )?;
        }
    }
    if words.is_empty() {
        return Err("No timed text. Choose an SRT, WebVTT or word JSON file.".into());
    }
    words.sort_by(|a, b| a.t.total_cmp(&b.t));
    Ok(words)
}
fn stamp(t: f64, vtt: bool) -> String {
    let ms = (t * 1000.).round() as u64;
    format!(
        "{:02}:{:02}:{:02}{}{:03}",
        ms / 3600000,
        ms / 60000 % 60,
        ms / 1000 % 60,
        if vtt { '.' } else { ',' },
        ms % 1000
    )
}
pub fn write_subtitles(words: &[Word], format: &str) -> Result<String, String> {
    let vtt = format == "vtt";
    match format {
        "json" => return serde_json::to_string_pretty(words).map_err(|e| e.to_string()),
        "txt" => {
            return Ok(words
                .iter()
                .map(|w| w.w.as_str())
                .collect::<Vec<_>>()
                .join(" "))
        }
        "srt" | "vtt" => (),
        _ => return Err("Choose srt, vtt, txt or json.".into()),
    }
    let mut out = String::from(if vtt { "WEBVTT\n\n" } else { "" });
    let mut i = 0;
    let mut number = 0;
    while i < words.len() {
        let start = words[i].t;
        let mut end = start;
        let mut text = String::new();
        while let Some(w) = words.get(i) {
            if !text.is_empty()
                && (w.t - end > 0.5
                    || w.t + w.d - start > 4.5
                    || text.chars().count() + w.w.chars().count() > 41)
            {
                break;
            }
            if !text.is_empty() {
                text.push(' ');
            }
            text.push_str(&w.w.replace(['\r', '\n'], " "));
            end = w.t + w.d;
            i += 1;
            if text.ends_with(['.', '?', '!', '।', '。']) {
                break;
            }
        }
        number += 1;
        let escaped = text
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        out.push_str(&format!(
            "{number}\n{} --> {}\n{escaped}\n\n",
            stamp(start, vtt),
            stamp(end.max(start + 0.001), vtt)
        ));
    }
    Ok(out)
}
fn token(s: &str) -> String {
    s.trim_matches(|c: char| !c.is_alphanumeric())
        .to_lowercase()
}
/// Preserve ordered exact matches. Fit a run of corrected words between its nearest anchors.
pub fn align(script: &str, heard: &[Word]) -> Vec<Word> {
    if heard.is_empty() {
        return vec![];
    }
    let tokens = script.split_whitespace().collect::<Vec<_>>();
    let mut out = vec![];
    let mut seek = 0;
    let mut from = 0;
    let mut t = heard[0].t;
    for (i, w) in tokens.iter().enumerate() {
        let key = token(w);
        let Some((j, anchor)) = heard
            .iter()
            .enumerate()
            .skip(seek)
            .take(12)
            .find(|(_, a)| token(&a.w) == key)
        else {
            continue;
        };
        let end = anchor.t + anchor.d;
        let at = if from < i && anchor.t <= t {
            t + (end - t) * (i - from) as f64 / (i - from + 1) as f64
        } else {
            anchor.t
        };
        if from < i {
            let _ = spread(&tokens[from..i].join(" "), t, at, &mut out);
        }
        out.push(Word {
            w: w.to_string(),
            t: at,
            d: (end - at).max(0.001),
        });
        seek = j + 1;
        from = i + 1;
        t = end;
    }
    if from < tokens.len() {
        let last = heard.last().unwrap();
        let end = last.t + last.d;
        if t >= end {
            if let Some(w) = out.last_mut() {
                w.d /= 2.;
                t = w.t + w.d;
            }
        }
        let _ = spread(&tokens[from..].join(" "), t, end, &mut out);
    }
    out
}
pub fn fillers(words: &[Word]) -> Vec<(f64, f64)> {
    let mut out = vec![];
    for (i, w) in words.iter().enumerate() {
        let key = token(&w.w);
        let repeated = words
            .get(i + 1)
            .is_some_and(|v| token(&v.w) == key && v.t - (w.t + w.d) < 0.3);
        if matches!(
            key.as_str(),
            "um" | "umm" | "uh" | "uhh" | "erm" | "er" | "hmm"
        ) || repeated
        {
            out.push((w.t, w.t + w.d));
        }
    }
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cues() {
        let w=read_subtitles("WEBVTT\r\n\r\n00:01.000 --> 00:03.005 align:left\r\n<b>Hi</b> world!\r\n\r\n00:04.000 --> 00:05.100\r\nHola").unwrap();
        assert_eq!(w.len(), 3);
        assert_eq!(w[0].w, "Hi");
        let srt = write_subtitles(&w, "srt").unwrap();
        assert!(srt.contains("00:00:03,005"));
        assert_eq!(read_subtitles(&srt).unwrap().len(), 3);
        assert_eq!(
            read_subtitles(&write_subtitles(&w, "json").unwrap()).unwrap(),
            w
        );
        assert!(read_subtitles("01:01.200 --> 01:00.900\nHi").is_err());
    }
    #[test]
    fn timing() {
        let w = read_subtitles(r#"{"segments":[{"start":0,"end":2,"text":"I um enjoy rain"}]}"#)
            .unwrap();
        assert_eq!(fillers(&w).len(), 1);
        let a = align("I really enjoy rain today!", &w);
        assert_eq!(a.len(), 5);
        assert_eq!(a[2].t, w[2].t);
        assert!((a.last().unwrap().t + a.last().unwrap().d - 2.).abs() < 1e-6);
    }
}
