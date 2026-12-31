//! Runs tests in the background with llama-bench, llama.cpp's own speed tester.
//!
//! The model being tested gets the GPUs to itself. Whichever model was loaded before
//! is loaded again at the end, even if the test fails or you stop it.

use std::{
    fs::{self, File},
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
    thread,
    time::{Duration, Instant},
};

use serde_json::Value;

use crate::{
    quiz::Answer,
    results::{self, Fit, Row, Speed},
    server::{Model, Server},
    settings::{Choice, LLAMA_BENCH, Settings},
};

/// Stop if a GPU gets this hot (C).
const TOO_HOT: u32 = 82;
/// How much is already in the chat for the "long chat" speed, in tokens.
pub const LONG_CHAT: u64 = 16384;
/// Where llama-server keeps downloaded models
const MODELS_DIR: &str = "/var/cache/llama-cpp";

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    /// How fast is this model with the settings it has?
    Speed,
    /// Which settings are fastest?
    Tune,
    /// How many questions does it get right?
    Quiz,
}

#[derive(Clone)]
pub struct Plan {
    pub kind: Kind,
    pub model: Model,
    /// The settings being tuned, and the values to try for each
    pub tuning: Vec<(String, Vec<String>)>,
    /// What those settings are now, in the same order
    pub now: Vec<String>,
}

impl Plan {
    pub fn new(model: &Model, kind: Kind, choices: &[Choice]) -> Self {
        let mut plan = Self { kind, model: model.clone(), tuning: vec![], now: vec![] };
        for choice in choices {
            let on: Vec<String> =
                choice.values.iter().filter(|v| v.on).map(|v| v.text.clone()).collect();
            if on.len() > 1 {
                let now = choice.values.iter().find(|value| value.current);
                plan.now.push(now.map(|value| value.text.clone()).unwrap_or_default());
                plan.tuning.push((choice.name.clone(), on));
            }
        }
        plan
    }

    pub fn names(&self) -> Vec<String> {
        self.tuning.iter().map(|(name, _)| name.clone()).collect()
    }

    pub fn combinations(&self) -> Vec<Vec<String>> {
        let mut all = vec![vec![]];
        for (_, values) in &self.tuning {
            let add = |start: &Vec<String>| {
                let start = start.clone();
                values.iter().map(move |value| [start.clone(), vec![value.clone()]].concat())
            };
            all = all.iter().flat_map(add).collect();
        }
        all
    }
}

/// How a test is going. The background thread fills this in, and the UI draws it.
#[derive(Clone)]
pub struct Status {
    pub doing: String,
    pub started: Instant,
    /// How long it took, once it's finished
    pub took: Option<Duration>,
    pub hottest: u32,
    pub rows: Vec<Row>,
    /// For a quiz, one for each question
    pub answers: Vec<Answer>,
    /// What happened, once it's finished
    pub outcome: Option<Result<String, String>>,
}

pub struct Run {
    pub plan: Plan,
    pub status: Arc<Mutex<Status>>,
    cancelled: Arc<AtomicBool>,
}

impl Run {
    pub fn new(plan: Plan) -> Self {
        let status = Status {
            doing: "Starting".into(),
            started: Instant::now(),
            took: None,
            hottest: 0,
            rows: vec![],
            answers: vec![],
            outcome: None,
        };
        Self { plan, status: Arc::new(Mutex::new(status)), cancelled: Arc::default() }
    }

    pub fn start(plan: Plan) -> Self {
        let run = Self::new(plan.clone());
        let mut worker = Worker {
            plan,
            status: run.status.clone(),
            cancelled: run.cancelled.clone(),
            server: Server::new(),
        };
        thread::spawn(move || {
            let quiz = worker.plan.kind == Kind::Quiz;
            let outcome = if quiz { worker.quiz() } else { worker.with_the_gpus() };
            let mut status = worker.status.lock().unwrap();
            status.took = Some(status.started.elapsed());
            status.outcome = Some(outcome);
        });
        run
    }

    pub fn status(&self) -> Status {
        self.status.lock().unwrap().clone()
    }

    pub fn finished(&self) -> bool {
        self.status().outcome.is_some()
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Relaxed);
    }
}

pub struct Worker {
    pub plan: Plan,
    pub status: Arc<Mutex<Status>>,
    cancelled: Arc<AtomicBool>,
    pub server: Server,
}

impl Worker {
    pub fn doing(&self, what: &str) {
        self.status.lock().unwrap().doing = what.into();
    }

    /// Unload the current model, run the test, then load the model again.
    fn with_the_gpus(&mut self) -> Result<String, String> {
        let before = self.server.in_use()?;
        if let Some(model) = &before {
            if self.server.is_busy(model) {
                return Err(format!("{model} is busy with a chat. Try again when it's done."));
            }
            self.doing(&format!("Unloading {model}"));
            self.server.unload(model)?;
            while self.server.in_use()?.is_some() {
                thread::sleep(Duration::from_secs(1));
            }
            thread::sleep(Duration::from_secs(3)); // let the GPUs free their memory
        }
        let outcome = self.test();
        if let Some(model) = before
            && self.server.in_use()?.is_none()
        {
            self.server.load(&model)?;
        }
        outcome
    }

    fn test(&mut self) -> Result<String, String> {
        let mut skipped = String::new();
        if self.plan.kind == Kind::Tune {
            self.doing("Checking what fits on the GPUs");
            skipped = self.drop_values_that_never_fit();
            if self.plan.combinations().len() == 1 {
                return Err(format!("{skipped}\n\nThat leaves nothing to compare."));
            }
        }
        // With nothing being tuned, there's one combination: the settings it has now.
        let combinations = self.plan.combinations();
        let fits: Vec<Fit> = combinations.iter().map(|values| self.fit(values)).collect();

        let results = self.llama_bench(|worker, results| {
            let rows = worker.rows(results, &combinations, &fits);
            worker.status.lock().unwrap().rows = rows;
        })?;

        let status = self.status.lock().unwrap().clone();
        if status.rows.is_empty() {
            return Err("llama-bench didn't give any results.".into());
        }
        let name = &self.plan.model.name;
        if self.plan.kind == Kind::Tune {
            let verdict = results::verdict(name, &self.plan.names(), &status.rows);
            return Ok(format!("{verdict}\n\n{skipped}").trim().to_string());
        }
        let size = results[0]["model_size"].as_f64().unwrap_or(0.0) / 1e9;
        let speed = &status.rows[0].speed;
        results::save_speed(name, size, speed, status.hottest)
            .map_err(|error| format!("Couldn't save the result: {error}"))?;
        Ok("Saved. You can compare it with your other models on the first screen.".into())
    }

    /// Run llama-bench, calling `on_results` whenever there are new results.
    fn llama_bench(&self, on_results: impl Fn(&Self, &[Value])) -> Result<Vec<Value>, String> {
        let mut command = Command::new("llama-bench");
        command.env("LLAMA_CACHE", MODELS_DIR);
        command.args(["-hf", self.plan.model.repo(), "--offline", "-o", "jsonl"]);
        command.args(["-p", "2048", "-n", "128", "-r", "3"]);
        if self.plan.kind == Kind::Speed {
            command.args(["-d", &format!("0,{LONG_CHAT}")]);
        }
        let settings = &self.plan.model.settings;
        for (name, flag, _) in LLAMA_BENCH {
            let tuning = self.plan.tuning.iter().find(|(tuned, _)| tuned == name);
            let value = tuning.map(|(_, values)| values.join(","));
            if let Some(value) = value.or(settings.get(*name).cloned()) {
                command.args([*flag, &value]);
            }
        }
        if !settings.contains_key("n-gpu-layers") {
            // No settings in llama.nix, so fit it to the GPUs like llama-server would.
            command.args(["-fitt", "1024", "-fitc", "4096"]);
        }

        let folder = std::env::temp_dir().join(format!("bench-{}", std::process::id()));
        let (output, log) = (folder.join("output"), folder.join("log"));
        let failed = |error: std::io::Error| format!("Couldn't run llama-bench: {error}");
        fs::create_dir_all(&folder).map_err(failed)?;
        command.stdin(Stdio::null());
        command.stdout(File::create(&output).map_err(failed)?);
        command.stderr(File::create(&log).map_err(failed)?);

        self.doing("Loading the model");
        let mut child = command.spawn().map_err(failed)?;
        let mut results = vec![];
        let outcome = loop {
            let ended = child.try_wait().map_err(failed)?;
            let text = fs::read_to_string(&output).unwrap_or_default();
            let new: Vec<Value> =
                text.lines().filter_map(|line| serde_json::from_str(line).ok()).collect();
            if new.len() > results.len() {
                results = new;
                self.doing("Testing");
                on_results(self, &results);
            }
            if let Some(ended) = ended {
                break if ended.success() { Ok(()) } else { Err(last_lines(&log)) };
            }
            if let Err(reason) = self.should_carry_on() {
                break Err(reason);
            }
            thread::sleep(Duration::from_secs(1));
        };
        stop(&mut child);
        let _ = fs::remove_dir_all(folder);
        outcome.map(|()| results)
    }

    fn should_carry_on(&self) -> Result<(), String> {
        self.check_heat_and_cancel()?;
        if self.server.in_use().is_ok_and(|model| model.is_some()) {
            return Err("Stopped, because something else loaded a model.".into());
        }
        Ok(())
    }

    pub fn check_heat_and_cancel(&self) -> Result<(), String> {
        let hottest = hottest_gpu();
        let mut status = self.status.lock().unwrap();
        status.hottest = status.hottest.max(hottest);
        drop(status);
        if self.cancelled.load(Relaxed) {
            Err("Stopped.".into())
        } else if hottest >= TOO_HOT {
            Err(format!("Stopped, because a GPU reached {hottest}°C."))
        } else {
            Ok(())
        }
    }

    /// Would these settings leave room for the model's context size? This works it
    /// out without loading the model, so it only takes a second or two.
    fn fit(&self, values: &[String]) -> Fit {
        let settings = &self.plan.model.settings;
        let context = settings.get("ctx-size").map_or("4096", String::as_str);
        let mut try_with: Settings = settings.clone();
        try_with.retain(|name, _| LLAMA_BENCH.iter().any(|(known, ..)| known == name));
        try_with.extend(self.plan.names().into_iter().zip(values.iter().cloned()));

        let mut command = Command::new("llama-fit-params");
        command.env("LLAMA_CACHE", MODELS_DIR);
        command.args(["-hf", self.plan.model.repo(), "--offline", "-c", context]);
        for (name, value) in try_with.iter().filter(|(_, value)| *value != "auto") {
            command.args([&format!("--{name}"), value]);
        }
        let Ok(output) = command.output() else { return Fit::Unknown };
        if output.status.success() {
            Fit::Yes
        } else if String::from_utf8_lossy(&output.stderr).contains("not implemented") {
            Fit::Unknown
        } else {
            Fit::No
        }
    }

    /// Testing takes minutes, so skip any value that can't fit whatever it's paired with.
    /// Returns a message about what was skipped, if anything.
    fn drop_values_that_never_fit(&mut self) -> String {
        let mut skipped = vec![];
        let combinations = self.plan.combinations();
        let fitting: Vec<_> = combinations.into_iter().filter(|c| self.fit(c) != Fit::No).collect();
        let now = self.plan.now.clone();
        for (index, (name, values)) in self.plan.tuning.iter_mut().enumerate() {
            values.retain(|value| {
                let keep = *value == now[index] || fitting.iter().any(|c| c[index] == *value);
                if !keep {
                    skipped.push(format!("{name} {value}"));
                }
                keep
            });
        }
        if skipped.is_empty() {
            return String::new();
        }
        let context = self.plan.model.settings.get("ctx-size").map_or("4096", String::as_str);
        format!(
            "Skipped, because they don't fit alongside its {context} token context: {}. \
             A smaller ctx-size in llama.nix would make room.",
            skipped.join(", ")
        )
    }

    /// Turn llama-bench's results into one row for each combination of settings.
    fn rows(&self, results: &[Value], combinations: &[Vec<String>], fits: &[Fit]) -> Vec<Row> {
        let mut rows = vec![];
        for (values, fit) in combinations.iter().zip(fits) {
            let mine = |result: &&Value| {
                self.plan.names().iter().zip(values).all(|(name, value)| used(result, name, value))
            };
            let speed = |test: &str, depth: u64| {
                let mut mine = results.iter().filter(mine);
                let result = mine.find(|r| r[test] != 0 && r["n_depth"] == depth);
                result.and_then(|result| result["avg_ts"].as_f64())
            };
            // Wait for both numbers before showing it
            if let (Some(read), Some(write)) = (speed("n_prompt", 0), speed("n_gen", 0)) {
                let write_long = speed("n_gen", LONG_CHAT).unwrap_or(0.0);
                rows.push(Row {
                    values: values.clone(),
                    speed: Speed { read, write, write_long },
                    current: *values == self.plan.now,
                    fit: *fit,
                });
            }
        }
        rows
    }
}

/// Did this result use this value for this setting?
fn used(result: &Value, name: &str, value: &str) -> bool {
    let Some((.., key)) = LLAMA_BENCH.iter().find(|(known, ..)| *known == name) else {
        return false;
    };
    let actual = match &result[*key] {
        Value::String(text) => text.clone(),
        number => number.to_string(),
    };
    let value = match (name, value) {
        ("flash-attn", "on") => "1",
        ("flash-attn", "off") => "0",
        ("flash-attn", "auto") => "-1",
        _ => value,
    };
    actual == value
}

fn hottest_gpu() -> u32 {
    let mut command = Command::new("nvidia-smi");
    command.args(["--query-gpu=temperature.gpu", "--format=csv,noheader,nounits"]);
    let text = command.output().map(|output| output.stdout).unwrap_or_default();
    let temps = String::from_utf8_lossy(&text);
    let temps = temps.lines().filter_map(|line| line.trim().parse::<f64>().ok());
    temps.fold(0.0, f64::max) as u32
}

fn last_lines(log: &std::path::Path) -> String {
    let text = fs::read_to_string(log).unwrap_or_default();
    let lines: Vec<&str> = text.lines().collect();
    let last = lines[lines.len().saturating_sub(4)..].join("\n");
    format!("llama-bench stopped early. The last thing it said was:\n\n{last}")
}

fn stop(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}
