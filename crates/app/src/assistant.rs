//! Agent entry points. A planner can propose edits but cannot touch the
//! filesystem, publish changes, or execute instructions embedded in a project.
use mica_core::{
    edit,
    project::{Clip, Project, Track},
};
use serde_json::{json, Value};

mod bridge;
mod language;
mod skills;

pub use bridge::{live_command, mcp};
pub use language::agents;
pub use skills::skills;

type Res<T> = Result<T, String>;

pub fn plan(p: &Project, request: &Value) -> Res<Value> {
    let t = request["t"].as_f64().unwrap_or(0.0);
    if !(0.0..=86400.0).contains(&t) {
        return Err("Choose a time on the timeline.".into());
    }
    let selection = match &request["selection"] {
        Value::Null => Vec::new(),
        Value::String(s) if s.is_empty() => Vec::new(),
        Value::String(s) => vec![s.as_str()],
        Value::Array(ids) => ids
            .iter()
            .map(|id| id.as_str().ok_or("Use clip IDs for selection."))
            .collect::<Result<Vec<_>, _>>()?,
        _ => return Err("Select a clip on the timeline.".into()),
    };
    if selection.iter().any(|id| p.find(id).is_none()) {
        return Err("The selection changed. Select a clip again.".into());
    }
    let commands = if request.get("id").is_some() {
        vec![request.clone()]
    } else {
        let text = request["text"].as_str().unwrap_or("").trim();
        if text.is_empty() || text.chars().count() > 4000 {
            return Err("Describe your edit in 1 to 4000 characters.".into());
        }
        match request["agent"].as_str().unwrap_or("offline") {
            "offline" | "" => language::offline(text)?,
            "ollama" | "openai" => language::model(p, &selection, t, text, &request["agent"])?,
            _ => return Err("Select an available assistant.".into()),
        }
    };
    if commands.is_empty() || commands.len() > 8 {
        return Err(
            "Try one to eight supported edits, for example ‘slow zoom then fade out’.".into(),
        );
    }
    let mut ops = Vec::new();
    let mut labels = Vec::new();
    let mut descriptions = Vec::new();
    let mut next = None;
    for command in &commands {
        let id = command["id"].as_str().ok_or("Choose an editing skill.")?;
        let current = next.as_ref().unwrap_or(p);
        let draft = skills::propose(current, id, &command["args"], &selection, t)?;
        if draft.ops.is_empty() {
            return Err(draft.description);
        }
        labels.push(draft.name);
        descriptions.push(draft.description);
        let changes = Value::Array(draft.ops);
        next = Some(edit::apply(current, &changes)?);
        if let Value::Array(batch) = changes {
            ops.extend(batch);
        }
    }
    if ops.len() > 4096 {
        return Err("Try a smaller selection.".into());
    }
    Ok(json!({"label":labels.join(" + "),"text":descriptions.join(" "),"ops":ops}))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Project {
        Project::parse(&json!({"mica":1,"width":1280,"height":720,"tracks":[
          {"id":"v","clips":[{"id":"a","type":"video","duration":6,"src":"a.mp4"},
                             {"id":"b","type":"image","start":8,"duration":2,"src":"b.jpg"}]},
          {"id":"m","name":"Music","clips":[{"id":"score","type":"audio","duration":10,"src":"song.wav"}]},
          {"id":"c","clips":[{"id":"sub","type":"captions","duration":6,"words":[
            {"t":0.1,"d":0.6,"w":"Hello"},{"t":2.0,"d":0.5,"w":"again"},
            {"t":4.0,"d":0.5,"w":"there"}]}]}
        ]}).to_string()).unwrap()
    }

    #[test]
    fn skills_have_runnable_defaults() {
        for skill in skills().as_array().unwrap() {
            let id = &skill["id"];
            let p = sample();
            let mut p = p;
            if id == "landscape" {
                p.width = 720;
                p.height = 1280;
            }
            let proposal =
                plan(&p, &json!({"id":id, "t":1.2})).unwrap_or_else(|e| panic!("{id}: {e}"));
            let updated = edit::apply(&p, &proposal["ops"]).unwrap();
            assert_ne!(p, updated, "{id}");
        }
    }

    #[test]
    fn compound_proposal_uses_new_geometry_and_preserves_case() {
        let p = sample();
        let changes = plan(
            &p,
            &json!({"text":"Make it vertical then add title Café No. 8"}),
        )
        .unwrap();
        let result = edit::apply(&p, &changes["ops"]).unwrap();
        assert!(result.width < result.height);
        assert_eq!(
            result
                .tracks
                .last()
                .unwrap()
                .clips
                .last()
                .unwrap()
                .text
                .as_deref(),
            Some("Café No. 8")
        );
        assert_eq!(p.width, 1280);
        assert!(plan(&p, &json!({"text":"make a sandwich"})).is_err());
        assert!(plan(&p, &json!({"text":"don't mute this"})).is_err());
    }

    #[test]
    fn pause_tightening_keeps_words_and_footage_together() {
        let p = sample();
        let proposal = plan(&p, &json!({"id":"pauses","args":{"keep":0.2}})).unwrap();
        let result = edit::apply(&p, &proposal["ops"]).unwrap();
        assert_eq!(result.tracks[0].clips.len(), 4);
        assert!((result.tracks[0].clips[3].start - 5.6).abs() < 1e-6);
        let words: Vec<_> = result.tracks[2]
            .clips
            .iter()
            .flat_map(|c| {
                c.words
                    .iter()
                    .flatten()
                    .map(|w| (c.start + w.t, w.w.as_str()))
            })
            .collect();
        assert_eq!(words.len(), 3);
        assert_eq!(words[2].1, "there");
        assert!((words[2].0 - 1.6).abs() < 1e-6);
        let end = result.tracks[1]
            .clips
            .iter()
            .map(|c| c.start + c.duration)
            .fold(0.0, f64::max);
        assert!((end - 7.6).abs() < 1e-6);
    }

    #[test]
    fn selection_scopes_grade() {
        let proposal = plan(
            &sample(),
            &json!({"text":"black and white","selection":["b"]}),
        )
        .unwrap();
        assert_eq!(proposal["ops"].as_array().unwrap().len(), 1);
        assert_eq!(proposal["ops"][0]["id"], "b");
    }
}
