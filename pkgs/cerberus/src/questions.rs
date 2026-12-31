//! Asks you about a tool call, with a box on the chat page (see `prompt.js`).
//!
//! Each question gets a random id, which only the page sees and only works once, for
//! exactly the same tool call. So a model can't answer its own question.

use std::{collections::HashMap, fs::File, io::Read, sync::Mutex};

use axum::{
    Json,
    http::HeaderMap,
    response::{IntoResponse, Response},
};
use serde_json::{Value, json};

/// Forget old questions once there are this many without an answer
const MOST: usize = 100;

#[derive(Default)]
pub struct Questions {
    /// id -> the tool call it's about
    waiting: Mutex<HashMap<String, (String, Value)>>,
}

impl Questions {
    /// Only our own page can show the box. Anything else gets asked in the chat.
    pub fn can_ask(headers: &HeaderMap) -> bool {
        headers.contains_key("x-cerberus-can-ask")
    }

    pub fn ask(&self, tool: &str, arguments: &Value, reason: &str) -> Response {
        let id = random_id();
        let mut waiting = self.waiting.lock().unwrap();
        if waiting.len() >= MOST {
            waiting.clear();
        }
        waiting.insert(id.clone(), (tool.to_string(), arguments.clone()));

        let question = json!({ "tool": tool, "reason": reason, "details": describe(arguments) });
        ([("X-Cerberus-Question", id)], Json(question)).into_response()
    }

    /// Your answer, if this request has one: true for allow, false for deny.
    pub fn answer(&self, headers: &HeaderMap, tool: &str, arguments: &Value) -> Option<bool> {
        let answer = headers.get("x-cerberus-answer")?.to_str().ok()?;
        let (answer, id) = answer.split_once(' ')?;
        let (asked_tool, asked_arguments) = self.waiting.lock().unwrap().remove(id)?;
        let same = asked_tool == tool && asked_arguments == *arguments;
        same.then_some(answer == "allow")
    }
}

/// Show a tool call without the JSON around it, one argument after another.
fn describe(arguments: &Value) -> String {
    let show = |(name, value): (&String, &Value)| match value {
        Value::String(text) => format!("{name}: {text}"),
        Value::Array(_) | Value::Object(_) => format!("{name}: {value:#}"),
        other => format!("{name}: {other}"),
    };
    arguments.as_object().into_iter().flatten().map(show).collect::<Vec<_>>().join("\n")
}

fn random_id() -> String {
    let mut bytes = [0; 16];
    let random = File::open("/dev/urandom").and_then(|mut file| file.read_exact(&mut bytes));
    random.expect("can't get random numbers");
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_work_once_for_the_same_call() {
        let questions = Questions::default();
        let call = json!({ "command": "ls" });
        let ask = || {
            let reply = questions.ask("run", &call, "why");
            reply.headers()["x-cerberus-question"].to_str().unwrap().to_string()
        };
        let answer = |answer: String, call: &Value| {
            let mut headers = HeaderMap::new();
            headers.insert("x-cerberus-answer", answer.parse().unwrap());
            questions.answer(&headers, "run", call)
        };

        let id = ask();
        assert_eq!(answer(format!("allow {id}"), &call), Some(true));
        assert_eq!(answer(format!("allow {id}"), &call), None); // used up
        assert_eq!(answer(format!("deny {}", ask()), &call), Some(false));
        assert_eq!(answer(format!("allow {}", ask()), &json!({ "command": "rm" })), None);
        assert_eq!(answer("allow made-up".into(), &call), None);
    }
}
