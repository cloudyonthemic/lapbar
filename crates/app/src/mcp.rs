//! `seatbelt mcp`: a Model Context Protocol server on standard input and output. It decides
//! nothing. Every call goes to the running app, which does.

use std::io::{self, BufRead as _, BufReader, Write as _};
use std::os::unix::net::UnixStream;
use std::path::Path;

use serde_json::{Value, json};

use crate::NAME;
use crate::files::Files;

const VERSIONS: &[&str] = &["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

pub fn run() -> io::Result<()> {
    let socket = Files::open()?.socket();
    let mut server = Server { client: String::new(), app: None };
    let mut out = io::stdout().lock();
    for line in io::stdin().lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<Value>(&line) {
            Ok(request) => server.reply(&request, &socket),
            Err(error) => Some(failure(&Value::Null, -32700, &error.to_string())),
        };
        if let Some(reply) = reply {
            writeln!(out, "{reply}")?;
            out.flush()?;
        }
    }
    Ok(())
}

fn failure(id: &Value, code: i32, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

struct Server {
    client: String,
    /// The connection to the app. Element numbers belong to it, so it stays open.
    app: Option<BufReader<UnixStream>>,
}

impl Server {
    fn reply(&mut self, request: &Value, socket: &Path) -> Option<Value> {
        // Without an ID, it's a notification.
        let id = request.get("id")?;
        let params = &request["params"];
        let result = match request["method"].as_str().unwrap_or_default() {
            "initialize" => {
                self.client = params["clientInfo"]["name"].as_str().unwrap_or_default().to_owned();
                let asked = params["protocolVersion"].as_str().unwrap_or_default();
                let version = VERSIONS.iter().find(|version| **version == asked);
                json!({
                    "protocolVersion": version.unwrap_or(&VERSIONS[0]),
                    "capabilities": { "tools": {} },
                    "serverInfo": { "name": NAME, "version": env!("CARGO_PKG_VERSION") },
                    "instructions": "Reads and presses things in Mac apps. The person who owns this \
                        Mac is asked about risky presses, which can take up to two minutes. If they \
                        refuse, don't look for another way to do it.",
                })
            }
            "ping" => json!({}),
            "tools/list" => json!({ "tools": tools() }),
            "tools/call" => {
                let call = json!({
                    "client": self.client,
                    "tool": params["name"],
                    "arguments": params["arguments"],
                });
                let (text, is_error) = match self.call(&call, socket) {
                    Ok(reply) => {
                        let text = reply["text"].as_str().unwrap_or_default().to_owned();
                        (text, reply["is_error"].as_bool().unwrap_or(true))
                    }
                    Err(_) => {
                        self.app = None;
                        (format!("{NAME} isn't running. Ask the person to open it."), true)
                    }
                };
                json!({ "content": [{ "type": "text", "text": text }], "isError": is_error })
            }
            method => return Some(failure(id, -32601, &format!("There's no method {method}."))),
        };
        Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
    }

    fn call(&mut self, call: &Value, socket: &Path) -> io::Result<Value> {
        let app = match &mut self.app {
            Some(app) => app,
            app => app.insert(BufReader::new(UnixStream::connect(socket)?)),
        };
        app.get_mut().write_all(format!("{call}\n").as_bytes())?;
        let mut line = String::new();
        if app.read_line(&mut line)? == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        Ok(serde_json::from_str(&line)?)
    }
}

fn tools() -> Value {
    let element = json!({ "type": "string", "description": "From read_app, such as e12" });
    json!([
        {
            "name": "list_apps",
            "description": "Lists the apps that are open, and which of them are off limits.",
            "inputSchema": { "type": "object", "properties": {} },
            "annotations": { "readOnlyHint": true },
        },
        {
            "name": "read_app",
            "description": "Lists the buttons, links, texts and fields that an app shows. Numbers \
                from an earlier call stop working.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "app": { "type": "string", "description": "Its name or bundle identifier" },
                },
                "required": ["app"],
            },
            "annotations": { "readOnlyHint": true },
        },
        {
            "name": "press",
            "description": "Presses a button, link, menu or checkbox.",
            "inputSchema": {
                "type": "object",
                "properties": { "element": element },
                "required": ["element"],
            },
            "annotations": { "destructiveHint": true },
        },
        {
            "name": "set_text",
            "description": "Replaces the text in a field. It doesn't press Return.",
            "inputSchema": {
                "type": "object",
                "properties": { "element": element, "text": { "type": "string" } },
                "required": ["element", "text"],
            },
            "annotations": { "destructiveHint": true },
        },
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reply(request: Value) -> Option<Value> {
        let mut server = Server { client: String::new(), app: None };
        server.reply(&request, Path::new("/nonexistent/gateway.sock"))
    }

    #[test]
    fn introduces_itself() {
        let hello = json!({
            "jsonrpc": "2.0", "id": 1, "method": "initialize",
            "params": { "protocolVersion": "2024-11-05", "clientInfo": { "name": "test" } },
        });
        let reply = reply(hello).unwrap();
        assert_eq!(reply["result"]["protocolVersion"], "2024-11-05");
        assert_eq!(reply["id"], 1);
    }

    #[test]
    fn says_so_when_the_app_is_not_running() {
        let call = json!({
            "id": "a", "method": "tools/call", "params": { "name": "list_apps", "arguments": {} },
        });
        let reply = reply(call).unwrap();
        assert_eq!(reply["result"]["isError"], true);
        assert!(reply["result"]["content"][0]["text"].as_str().unwrap().contains("isn't running"));
    }

    #[test]
    fn notifications_and_unknown_methods() {
        assert_eq!(reply(json!({ "method": "notifications/initialized" })), None);
        assert_eq!(reply(json!({ "id": 2, "method": "what" })).unwrap()["error"]["code"], -32601);
    }
}
