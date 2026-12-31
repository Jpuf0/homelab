//! cerberus: checks a model's tool calls before they run.
//!
//! It sits between the chat page and llama-server. Everything passes straight through,
//! except tool calls, which have to get past the guard first.
//!
//! - `main.rs`     passes requests along, and stops tool calls for a check
//! - `chats.rs`    remembers what each chat is about, by watching it go past
//! - `guard.rs`    decides: quick rules first, then it asks the model
//! - `memory.rs`   shows a model what it remembers when a chat starts
//! - `questions.rs` asks you about a tool call, and remembers what it asked
//! - `prompt.js`   the box you see on the page when it asks
//! - `examples.rs` good and bad tool calls, to test the guard with (`cerberus --test`)
//!
//! Settings (environment variables):
//! - `CERBERUS_LISTEN`        default `127.0.0.1:8090`
//! - `CERBERUS_UPSTREAM`      where llama-server is, default `http://127.0.0.1:8080`
//! - `CERBERUS_SHELL_NOTE`    added to the shell tool's description, for the model to read
//! - `CERBERUS_API_KEY_FILE`  only needed for `--test`

mod chats;
mod examples;
mod guard;
mod memory;
mod questions;

use std::{env, io::Read, sync::Arc};

use axum::{
    Router,
    body::{Body, Bytes, to_bytes},
    extract::{Request, State},
    http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode, header},
    response::{IntoResponse, Response},
};
use flate2::read::GzDecoder;
use futures_util::{Stream, StreamExt, stream};
use serde_json::{Value, json};
use tokio::sync::mpsc;

use chats::{Chat, Chats, ReplyReader};
use guard::{Decision, Guard, Verdict};
use memory::Memory;
use questions::Questions;

/// Tool calls bigger than this are refused, since they're too long to check properly.
const MAX_TOOL_CALL: usize = 1024 * 1024;
/// Room for a long chat with plenty of pictures in it
const MAX_CHAT: usize = 1024 * 1024 * 1024;

/// Added to the chat page
const PROMPT_SCRIPT: &str = include_str!("prompt.js");

struct Cerberus {
    client: reqwest::Client,
    upstream: String,
    guard: Guard,
    chats: Chats,
    memory: Memory,
    questions: Questions,
    shell_note: String,
}

#[tokio::main]
async fn main() {
    let setting = |name: &str, default: &str| env::var(name).unwrap_or(default.to_string());
    let upstream = setting("CERBERUS_UPSTREAM", "http://127.0.0.1:8080");
    let client = reqwest::Client::new();
    let guard = Guard::new(client.clone(), upstream.clone());
    if env::args().any(|arg| arg == "--test") {
        examples::test(&guard).await;
        return;
    }

    let shell_note = setting("CERBERUS_SHELL_NOTE", "");
    let chats = Chats::default();
    let questions = Questions::default();
    let memory = Memory::default();
    let cerberus = Cerberus { client, upstream, guard, chats, memory, questions, shell_note };
    let cerberus = Arc::new(cerberus);
    let app = Router::new().fallback(handle).with_state(cerberus);
    let address = setting("CERBERUS_LISTEN", "127.0.0.1:8090");
    let listener = tokio::net::TcpListener::bind(&address).await.expect("can't use that address");
    println!("Guarding tool calls on {address}");
    axum::serve(listener, app).await.expect("the server stopped");
}

async fn handle(State(cerberus): State<Arc<Cerberus>>, request: Request) -> Response {
    let path = request.uri().path();
    let posting = request.method() == Method::POST;
    if posting && path == "/tools" {
        cerberus.check_tool_call(request).await
    } else if request.method() == Method::GET && path == "/tools" {
        cerberus.list_tools(request).await
    } else if request.method() == Method::GET && (path == "/" || path == "/index.html") {
        cerberus.add_script(request).await
    } else if posting && path.ends_with("/chat/completions") {
        cerberus.watch_chat(request).await
    } else if posting
        && (path.starts_with("/tools") || path.contains('%'))
        && path != "/tools/tasks"
    {
        // Nothing should be sending these, so don't let them be a way round the guard.
        refuse(StatusCode::NOT_FOUND, "cerberus doesn't know this address")
    } else {
        let (parts, body) = request.into_parts();
        cerberus.pass_on(&parts, reqwest::Body::wrap_stream(body.into_data_stream()), None).await
    }
}

impl Cerberus {
    async fn check_tool_call(&self, request: Request) -> Response {
        let (parts, body) = request.into_parts();
        let Ok(body) = to_bytes(body, MAX_TOOL_CALL).await else {
            return refuse(StatusCode::PAYLOAD_TOO_LARGE, "This tool call is too big to check.");
        };
        let call: Value = serde_json::from_slice(&body).unwrap_or_default();
        let (tool, arguments) = (call["tool"].as_str().unwrap_or(""), &call["params"]);

        // Is this the page sending your answer to an earlier question?
        if let Some(allowed) = self.questions.answer(&parts.headers, tool, arguments) {
            log(if allowed { "you allowed" } else { "you denied" }, tool, "", arguments);
            if allowed {
                return self.pass_on(&parts, body.into(), None).await;
            }
            return tool_error(&call, guard::USER_SAID_NO);
        }

        let (chat, verdict) = if guard::always_allowed(tool) {
            (None, Verdict::allow("always allowed"))
        } else if let Some(chat) = self.chats.find(tool, arguments, chat_id(&parts.headers)) {
            let verdict = self.guard.check(&chat, tool, arguments, &parts.headers).await;
            (Some(chat), verdict)
        } else {
            (None, Verdict::block("I can't tell which chat this came from. Please try it again."))
        };
        log(&verdict.decision.to_string(), tool, &verdict.reason, arguments);

        // Ask with a box on the page if we can
        if verdict.decision == Decision::Ask && Questions::can_ask(&parts.headers) {
            return self.questions.ask(tool, arguments, &verdict.reason);
        }
        // Otherwise the model sees this as the tool's result, and asks in the chat
        if let Some(message) = verdict.message_for_model() {
            if let Some(chat) = chat {
                self.chats.remember_asking(&chat, tool, arguments, &verdict);
            }
            return tool_error(&call, &message);
        }
        self.pass_on(&parts, body.into(), None).await
    }

    /// The chat page, with our script added so the guard can ask you things.
    async fn add_script(&self, request: Request) -> Response {
        let (mut parts, _) = request.into_parts();
        // llama-server only has the page zipped. Don't let it say "same as last time".
        parts.headers.insert(header::ACCEPT_ENCODING, HeaderValue::from_static("gzip"));
        parts.headers.remove(header::IF_NONE_MATCH);
        let reply = self.pass_on(&parts, reqwest::Body::default(), None).await;

        let (mut parts, body) = reply.into_parts();
        let body = to_bytes(body, MAX_TOOL_CALL).await.unwrap_or_default();
        let mut page = String::new();
        let read = match parts.headers.get(header::CONTENT_ENCODING) {
            Some(_) => GzDecoder::new(&body[..]).read_to_string(&mut page),
            None => (&body[..]).read_to_string(&mut page),
        };
        if read.is_err() {
            return (parts, body).into_response(); // the page still works without our script
        }
        let page = page.replacen("<head>", &format!("<head><script>{PROMPT_SCRIPT}</script>"), 1);
        parts.headers.remove(header::CONTENT_ENCODING);
        parts.headers.remove(header::CONTENT_LENGTH);
        parts.headers.remove(header::ETAG);
        (parts, page).into_response()
    }

    /// The list of tools, with our note added to the shell's description.
    async fn list_tools(&self, request: Request) -> Response {
        let (mut parts, _) = request.into_parts();
        parts.headers.remove(header::ACCEPT_ENCODING); // it has to be readable
        let reply = self.pass_on(&parts, reqwest::Body::default(), None).await;

        let (mut parts, body) = reply.into_parts();
        let body = to_bytes(body, MAX_TOOL_CALL).await.unwrap_or_default();
        let Ok(mut tools) = serde_json::from_slice::<Value>(&body) else {
            return (parts, body).into_response();
        };
        add_shell_note(&mut tools, &self.shell_note);
        parts.headers.remove(header::CONTENT_LENGTH);
        (parts, tools.to_string()).into_response()
    }

    /// Pass a chat on, making a note of what the user said and which tools the model uses.
    /// This is also where the model gets shown its memories.
    async fn watch_chat(&self, request: Request) -> Response {
        let (mut parts, body) = request.into_parts();
        let Ok(body) = to_bytes(body, MAX_CHAT).await else {
            return refuse(StatusCode::PAYLOAD_TOO_LARGE, "This chat is too big.");
        };
        parts.headers.remove(header::ACCEPT_ENCODING); // it has to be readable
        let mut request: Value = serde_json::from_slice(&body).unwrap_or_default();
        let chat = Chat::new(&request, chat_id(&parts.headers));
        let (client, upstream) = (&self.client, &self.upstream);
        let changed =
            self.memory.add_to(&mut request, &chat, client, upstream, &parts.headers).await;
        let body = if changed {
            parts.headers.remove(header::CONTENT_LENGTH); // it's longer now
            request.to_string().into()
        } else {
            body
        };
        self.pass_on(&parts, body.into(), Some(self.chats.reader(chat))).await
    }

    /// llama-server only accepts requests from its own page, and thinks its address is
    /// the one we use. So if this came from our page, say it came from there. Requests
    /// from any other website keep their real origin, and llama-server refuses them.
    fn request_headers(&self, headers: &HeaderMap) -> HeaderMap {
        let mut passed_on = headers_to_pass_on(headers);
        passed_on.remove(header::HOST); // the right one gets added when it's sent
        let text = |name| headers.get(name).and_then(|value: &HeaderValue| value.to_str().ok());
        if let (Some(origin), Some(host)) = (text(header::ORIGIN), text(header::HOST))
            && origin == format!("http://{host}")
            && let Ok(upstream) = HeaderValue::from_str(&self.upstream)
        {
            passed_on.insert(header::ORIGIN, upstream);
        }
        passed_on
    }

    /// Send a request to llama-server, and stream back its reply.
    async fn pass_on(
        &self,
        parts: &axum::http::request::Parts,
        body: reqwest::Body,
        reader: Option<ReplyReader>,
    ) -> Response {
        let path = parts.uri.path_and_query().map_or("/", |path| path.as_str());
        let request = self
            .client
            .request(parts.method.clone(), format!("{}{path}", self.upstream))
            .headers(self.request_headers(&parts.headers))
            .body(body);
        let reply = match request.send().await {
            Ok(reply) => reply,
            Err(_) => return refuse(StatusCode::BAD_GATEWAY, "llama-server isn't answering."),
        };

        let (status, headers) = (reply.status(), headers_to_pass_on(reply.headers()));
        let body = match reader.filter(|_| status.is_success()) {
            Some(reader) => Body::from_stream(read_along(reply, reader)),
            None => Body::from_stream(reply.bytes_stream()),
        };
        (status, headers, body).into_response()
    }
}

fn add_shell_note(tools: &mut Value, note: &str) {
    for tool in tools.as_array_mut().into_iter().flatten() {
        if tool["tool"] == "exec_shell_command"
            && let Some(Value::String(description)) =
                tool.pointer_mut("/definition/function/description")
        {
            *description = format!("{description}\n\n{note}").trim().to_string();
        }
    }
}

/// Pass a chat's reply on while picking out the tool calls.
///
/// If the chat page loses its connection, like when a phone locks, llama-server carries
/// on writing and the page catches up later. So this carries on reading too.
fn read_along(
    reply: reqwest::Response,
    mut reader: ReplyReader,
) -> impl Stream<Item = reqwest::Result<Bytes>> {
    let can_catch_up = reader.can_catch_up();
    let (sender, receiver) = mpsc::channel(32);
    tokio::spawn(async move {
        let mut chunks = reply.bytes_stream();
        while let Some(chunk) = chunks.next().await {
            if let Ok(chunk) = &chunk {
                reader.read(chunk);
            }
            if sender.send(chunk).await.is_err() && !can_catch_up {
                break; // nobody's listening, and hanging up tells llama-server to stop
            }
        }
    });
    stream::unfold(receiver, async |mut receiver| Some((receiver.recv().await?, receiver)))
}

/// Everything except headers that are only about this one connection.
fn headers_to_pass_on(headers: &HeaderMap) -> HeaderMap {
    let mut headers = headers.clone();
    for name in [header::CONNECTION, header::TRANSFER_ENCODING, header::UPGRADE] {
        headers.remove(name);
    }
    headers.remove(HeaderName::from_static("keep-alive"));
    headers
}

/// The chat page labels its requests with this. Sometimes it adds the model's name on
/// the end, like "3d955c33::qwen4-35b-a3b".
fn chat_id(headers: &HeaderMap) -> Option<&str> {
    let label = headers.get("x-conversation-id")?.to_str().ok()?;
    label.split("::").next()
}

/// See these with: journalctl -u cerberus
fn log(decision: &str, tool: &str, reason: &str, arguments: &Value) {
    let arguments: String = arguments.to_string().chars().take(200).collect();
    println!("{decision} {tool}: {reason} | {arguments}");
}

/// A tool's result, saying that it didn't run. The page wants shell commands streamed.
fn tool_error(call: &Value, message: &str) -> Response {
    let result = json!({ "done": true, "error": message });
    if call["stream"] == true {
        let event_stream = [(header::CONTENT_TYPE, "text/event-stream")];
        (event_stream, format!("data: {result}\n\n")).into_response()
    } else {
        axum::Json(result).into_response()
    }
}

fn refuse(status: StatusCode, message: &str) -> Response {
    (status, axum::Json(json!({ "error": message }))).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_the_note_to_the_shell_only() {
        let tool = |name: &str| json!({ "tool": name, "definition": { "function": { "description": "Hi." } } });
        let mut tools = json!([tool("exec_shell_command"), tool("read_file")]);
        add_shell_note(&mut tools, "Use nix.");
        assert_eq!(tools[0]["definition"]["function"]["description"], "Hi.\n\nUse nix.");
        assert_eq!(tools[1], tool("read_file"));
    }

    #[test]
    fn chat_labels_match_with_or_without_a_model() {
        let label = |text: &'static str| {
            HeaderMap::from_iter([(
                HeaderName::from_static("x-conversation-id"),
                HeaderValue::from_static(text),
            )])
        };
        assert_eq!(chat_id(&label("3d95::qwen4")), chat_id(&label("3d95")));
        assert_eq!(chat_id(&HeaderMap::new()), None);
    }
}
