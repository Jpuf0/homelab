//! Talks to llama-server.
//!
//! Settings (environment variables):
//! - `BENCH_LLAMA_URL`     default `http://127.0.0.1:8080`
//! - `BENCH_API_KEY_FILE`  default `/var/lib/secrets/llama-api-key`

use std::{
    io::{BufRead, BufReader},
    sync::atomic::{AtomicBool, Ordering::Relaxed},
    time::Duration,
};

use serde_json::{Value, json};

use crate::settings::Settings;

#[derive(Clone)]
pub struct Model {
    pub name: String,
    /// loaded, loading, unloaded or downloading
    pub status: String,
    /// Its settings from llama.nix
    pub settings: Settings,
}

impl Model {
    /// Its name on Hugging Face
    pub fn repo(&self) -> &str {
        self.settings.get("hf-repo").unwrap_or(&self.name)
    }

    /// Leave off who made it: "unsloth/Qwen4" -> "Qwen4"
    pub fn short_name(&self) -> &str {
        self.name.rsplit('/').next().unwrap_or(&self.name)
    }
}

/// What a model said
#[derive(Default)]
pub struct Reply {
    pub text: String,
    /// Including any thinking
    pub tokens: u64,
}

pub struct Server {
    agent: ureq::Agent,
    url: String,
    key: String,
}

impl Server {
    pub fn new() -> Self {
        let env = |name, default: &str| std::env::var(name).unwrap_or(default.to_string());
        let key_file = env("BENCH_API_KEY_FILE", "/var/lib/secrets/llama-api-key");
        let config =
            ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(20))).build();
        Self {
            agent: config.into(),
            url: env("BENCH_LLAMA_URL", "http://127.0.0.1:8080"),
            key: std::fs::read_to_string(key_file).unwrap_or_default().trim().to_string(),
        }
    }

    pub fn models(&self) -> Result<Vec<Model>, String> {
        let reply = self.get("/models")?;
        let model = |json: &Value| {
            let preset = json["status"]["preset"].as_str().unwrap_or("");
            let setting = |line: &str| {
                line.split_once(" = ").map(|(name, value)| (name.to_string(), value.to_string()))
            };
            Model {
                name: json["id"].as_str().unwrap_or("").to_string(),
                status: json["status"]["value"].as_str().unwrap_or("").to_string(),
                settings: preset.lines().filter_map(setting).collect(),
            }
        };
        Ok(reply["data"].as_array().into_iter().flatten().map(model).collect())
    }

    pub fn status(&self, name: &str) -> Result<String, String> {
        let model = self.models()?.into_iter().find(|model| model.name == name);
        Ok(model.map(|model| model.status).unwrap_or_default())
    }

    /// Ask a model something. It gives up early if `stop` becomes true.
    pub fn ask(
        &self,
        model: &str,
        prompt: &str,
        max_tokens: u64,
        stop: &AtomicBool,
    ) -> Result<Reply, String> {
        let body = json!({
            "model": model,
            "messages": [{ "role": "user", "content": prompt }],
            "max_tokens": max_tokens,
            "stream": true,
        });
        let request = self.agent.post(format!("{}/v1/chat/completions", self.url));
        let request = request.header("Authorization", self.auth());
        let request = request.header("Content-Type", "application/json");
        // Long answers can take many minutes
        let request = request.config().timeout_global(Some(Duration::from_secs(1800))).build();
        let problem = |error: String| format!("{model} stopped answering ({error})");
        let response = request.send(body.to_string()).map_err(|e| problem(e.to_string()))?;

        // The answer arrives a token at a time, one line of JSON for each.
        let mut reply = Reply::default();
        for line in BufReader::new(response.into_body().into_reader()).lines() {
            let line = line.map_err(|error| problem(error.to_string()))?;
            if line == "data: [DONE]" || stop.load(Relaxed) {
                return Ok(reply);
            }
            let Some(json) = line.strip_prefix("data: ") else { continue };
            let json: Value = serde_json::from_str(json).unwrap_or_default();
            reply.text += json["choices"][0]["delta"]["content"].as_str().unwrap_or("");
            if let Some(tokens) = json["timings"]["predicted_n"].as_u64() {
                reply.tokens = tokens;
            }
        }
        Err(problem("the connection closed".into()))
    }

    /// The model that's on the GPUs, if there is one.
    pub fn in_use(&self) -> Result<Option<String>, String> {
        let on_gpus = |model: &Model| model.status == "loaded" || model.status == "loading";
        Ok(self.models()?.into_iter().find(on_gpus).map(|model| model.name))
    }

    /// Is this model in the middle of a reply?
    pub fn is_busy(&self, model: &str) -> bool {
        let request = self.agent.get(format!("{}/slots", self.url));
        let request = request.query("model", model).query("autoload", "false");
        let slots = self.send(request.header("Authorization", self.auth()).call());
        slots.is_ok_and(|slots| {
            slots.as_array().into_iter().flatten().any(|slot| slot["is_processing"] == true)
        })
    }

    pub fn load(&self, model: &str) -> Result<(), String> {
        self.post("/models/load", model)
    }

    pub fn unload(&self, model: &str) -> Result<(), String> {
        self.post("/models/unload", model)
    }

    fn get(&self, path: &str) -> Result<Value, String> {
        let request = self.agent.get(format!("{}{path}", self.url));
        self.send(request.header("Authorization", self.auth()).call())
    }

    fn post(&self, path: &str, model: &str) -> Result<(), String> {
        let request = self.agent.post(format!("{}{path}", self.url));
        let request = request.header("Authorization", self.auth());
        let request = request.header("Content-Type", "application/json");
        self.send(request.send(json!({ "model": model }).to_string())).map(|_| ())
    }

    fn auth(&self) -> String {
        format!("Bearer {}", self.key)
    }

    fn send(
        &self,
        reply: Result<ureq::http::Response<ureq::Body>, ureq::Error>,
    ) -> Result<Value, String> {
        let problem = |error: ureq::Error| format!("Can't reach llama-server ({error})");
        let text = reply.map_err(problem)?.body_mut().read_to_string().map_err(problem)?;
        Ok(serde_json::from_str(&text).unwrap_or_default())
    }
}
