//! Works out what's fastest, and saves results so models can be compared later.

use std::{
    collections::HashMap,
    fs,
    io::{self, Write},
    path::Path,
};

use serde_json::{Value, json};

const FILE: &str = "/var/lib/bench/results.jsonl";

/// A typical reply. It turns two speeds into one number that's easy to compare.
pub const READ_TOKENS: f64 = 2000.0;
pub const WRITE_TOKENS: f64 = 500.0;

/// Ignore improvements smaller than this (5%), they're mostly luck.
const WORTH_IT: f64 = 0.05;

/// How fast one set of settings was, in tokens/s.
#[derive(Clone, Default)]
pub struct Speed {
    pub read: f64,
    pub write: f64,
    /// Writing speed when there's already a lot in the chat (speed tests only)
    pub write_long: f64,
}

impl Speed {
    /// Seconds for a typical reply
    pub fn reply_time(&self) -> f64 {
        READ_TOKENS / self.read + WRITE_TOKENS / self.write
    }
}

/// Do some settings leave room for the context size the model is set to use?
#[derive(Clone, Copy, PartialEq)]
pub enum Fit {
    Yes,
    No,
    /// llama.cpp can't work it out for every split-mode
    Unknown,
}

/// One row of results.
#[derive(Clone)]
pub struct Row {
    /// The value of each setting being tuned
    pub values: Vec<String>,
    pub speed: Speed,
    /// Is this what the model uses now?
    pub current: bool,
    pub fit: Fit,
}

/// What to tell the user after tuning. `names` are the settings that were tuned.
pub fn verdict(model: &str, names: &[String], rows: &[Row]) -> String {
    let time = |row: &&Row| row.speed.reply_time();
    let fitting = rows.iter().filter(|row| row.fit != Fit::No);
    let Some(best) = fitting.min_by(|a, b| time(a).total_cmp(&time(b))) else {
        return "None of these leave enough room for the model's context size.".into();
    };
    let Some(now) = rows.iter().find(|row| row.current) else {
        return "Your current settings didn't finish, so there's nothing to compare with.".into();
    };
    let faster = 1.0 - best.speed.reply_time() / now.speed.reply_time();
    if faster < WORTH_IT {
        return "Your current settings are already as good as any of these.".into();
    }
    let mut text = format!(
        "The best is {:.0}% quicker than now. Put this in {model}'s settings in llama.nix:\n",
        faster * 100.0
    );
    for ((name, value), old) in names.iter().zip(&best.values).zip(&now.values) {
        if value != old {
            text += &format!("\n  {name} = \"{value}\";");
        }
    }
    if best.fit == Fit::Unknown {
        text += "\n\nllama.cpp can't tell if this will fit, so check the model still loads.";
    }
    text
}

/// Everything we know about a model.
#[derive(Default)]
pub struct Saved {
    pub date: String,
    pub speed: Option<SpeedTest>,
    pub quiz: Option<Quiz>,
}

pub struct SpeedTest {
    pub size_gb: f64,
    pub speed: Speed,
}

pub struct Quiz {
    pub right: u64,
    pub total: u64,
}

pub fn save_speed(model: &str, size_gb: f64, speed: &Speed, hottest: u32) -> io::Result<()> {
    save(json!({
        "model": model,
        "date": now(),
        "size_gb": size_gb,
        "read": speed.read,
        "write": speed.write,
        "write_long": speed.write_long,
        "peak_temp": hottest,
    }))
}

pub fn save_quiz(model: &str, right: usize, total: usize, tokens_each: u64) -> io::Result<()> {
    save(json!({
        "model": model,
        "date": now(),
        "right": right,
        "total": total,
        "tokens_each": tokens_each,
    }))
}

fn now() -> String {
    chrono::Local::now().format("%d %b %H:%M").to_string()
}

/// Add one line to the results file.
fn save(result: Value) -> io::Result<()> {
    fs::create_dir_all(Path::new(FILE).parent().unwrap())?;
    let mut file = fs::OpenOptions::new().create(true).append(true).open(FILE)?;
    writeln!(file, "{result}")
}

/// The newest speed test and quiz for each model.
pub fn load() -> HashMap<String, Saved> {
    parse(&fs::read_to_string(FILE).unwrap_or_default())
}

fn parse(text: &str) -> HashMap<String, Saved> {
    let mut all: HashMap<String, Saved> = HashMap::new();
    for json in text.lines().filter_map(|line| serde_json::from_str::<Value>(line).ok()) {
        let number = |key: &str| json[key].as_f64().unwrap_or(0.0);
        let saved = all.entry(json["model"].as_str().unwrap_or("").to_string()).or_default();
        saved.date = json["date"].as_str().unwrap_or("").to_string();
        if json["right"].is_number() {
            saved.quiz =
                Some(Quiz { right: number("right") as u64, total: number("total") as u64 });
        } else {
            let speed = Speed {
                read: number("read"),
                write: number("write"),
                write_long: number("write_long"),
            };
            saved.speed = Some(SpeedTest { size_gb: number("size_gb"), speed });
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(value: &str, read: f64, current: bool, fit: Fit) -> Row {
        let speed = Speed { read, write: 70.0, write_long: 0.0 };
        Row { values: vec!["layer".into(), value.into()], speed, current, fit }
    }

    #[test]
    fn verdicts() {
        let names = ["split-mode".to_string(), "ubatch-size".to_string()];
        let verdict = |rows: &[Row]| verdict("m", &names, rows);
        let now = row("512", 400.0, true, Fit::Yes);

        // Only mentions what needs to change
        let better = verdict(&[now.clone(), row("2048", 800.0, false, Fit::Yes)]);
        assert!(better.contains("ubatch-size = \"2048\"") && !better.contains("split-mode"));
        // A tiny improvement isn't worth it, and nor is one that doesn't fit
        for other in [row("2048", 410.0, false, Fit::Yes), row("2048", 800.0, false, Fit::No)] {
            assert!(verdict(&[now.clone(), other]).contains("already as good"));
        }
    }

    #[test]
    fn keeps_the_newest_of_each() {
        let all = parse(
            r#"{"model":"m","date":"a","read":1,"write":2}
               {"model":"m","date":"b","read":3,"write":4}
               {"model":"m","date":"c","right":5,"total":6}"#,
        );
        let saved = &all["m"];
        assert_eq!(saved.date, "c");
        assert_eq!(saved.speed.as_ref().unwrap().speed.read, 3.0);
        assert_eq!(saved.quiz.as_ref().unwrap().right, 5);
    }
}
