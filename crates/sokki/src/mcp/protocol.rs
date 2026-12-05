//! The Model Context Protocol over stdio: one JSON-RPC message per line, the
//! client starts the process and closes stdin to end it. Local only, no port,
//! no network.
//!
//! Both eras of the protocol, because clients move at their own pace: the
//! `initialize` handshake (revisions up to 2025-11-25) and the stateless
//! requests of 2026-07-28, which carry their version in `_meta`
//! (modelcontextprotocol.io/specification/2026-07-28/basic/versioning).
//! Only tools: no resources, prompts or requests to the client.

use serde_json::{json, Value};
use std::io::{BufRead, Write};

/// The stateless revision.
const MODERN: &str = "2026-07-28";
/// Revisions that open with `initialize`, newest first.
const LEGACY: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

const META_VERSION: &str = "io.modelcontextprotocol/protocolVersion";
const META_CLIENT: &str = "io.modelcontextprotocol/clientInfo";
const META_CAPABILITIES: &str = "io.modelcontextprotocol/clientCapabilities";
const META_SERVER: &str = "io.modelcontextprotocol/serverInfo";

const PARSE_ERROR: i64 = -32700;
const INVALID_REQUEST: i64 = -32600;
const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;
const UNSUPPORTED_VERSION: i64 = -32022;

/// What the server offers; the tools themselves are in [`super::tools`].
pub trait Tools {
    fn list(&self) -> Value;
    /// `None`: no tool of that name. `Err`: the call failed; the text goes
    /// to the model, which can try again.
    fn call(&self, name: &str, arguments: &Value, client: &str) -> Option<Result<Value, String>>;
    fn instructions(&self) -> &str;
}

struct Failure {
    code: i64,
    message: String,
    data: Option<Value>,
}

fn failure(code: i64, message: impl Into<String>) -> Failure {
    Failure {
        code,
        message: message.into(),
        data: None,
    }
}

fn server_info() -> Value {
    json!({ "name": "sokki", "title": "Sokki", "version": env!("CARGO_PKG_VERSION") })
}

fn supported() -> Vec<&'static str> {
    std::iter::once(MODERN).chain(LEGACY).collect()
}

fn client_name(info: &Value) -> Option<String> {
    let name = info["name"].as_str()?.trim();
    (!name.is_empty()).then(|| name.chars().filter(|c| !c.is_control()).take(60).collect())
}

/// Serves until stdin closes.
pub fn serve(
    input: impl BufRead,
    mut output: impl Write,
    tools: &dyn Tools,
) -> std::io::Result<()> {
    // The name a legacy client gave in `initialize`, for the access log.
    let mut legacy_client = String::new();
    for line in input.split(b'\n') {
        let line = line?;
        let text = String::from_utf8_lossy(&line);
        if text.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<Value>(&text) {
            Err(e) => Some(error_reply(
                Value::Null,
                failure(PARSE_ERROR, format!("not JSON: {e}")),
            )),
            Ok(message) => handle(&message, tools, &mut legacy_client),
        };
        if let Some(reply) = reply {
            // `to_string` escapes newlines inside strings: one message, one line.
            writeln!(output, "{reply}")?;
            output.flush()?;
        }
    }
    Ok(())
}

fn error_reply(id: Value, f: Failure) -> Value {
    let mut error = json!({ "code": f.code, "message": f.message });
    if let Some(data) = f.data {
        error["data"] = data;
    }
    json!({ "jsonrpc": "2.0", "id": id, "error": error })
}

fn handle(message: &Value, tools: &dyn Tools, legacy_client: &mut String) -> Option<Value> {
    if !message.is_object() {
        return Some(error_reply(
            Value::Null,
            failure(INVALID_REQUEST, "one JSON-RPC object per line"),
        ));
    }
    // No method: an answer to a request we never send. No id: a
    // notification (`initialized`, `cancelled`); nothing to reply.
    let method = message["method"].as_str()?;
    let id = message.get("id").filter(|id| !id.is_null())?.clone();
    let params = &message["params"];
    Some(match request(method, params, tools, legacy_client) {
        Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
        Err(f) => error_reply(id, f),
    })
}

fn request(
    method: &str,
    params: &Value,
    tools: &dyn Tools,
    legacy_client: &mut String,
) -> Result<Value, Failure> {
    let meta = &params["_meta"];
    // A request that states its version in `_meta` is a stateless one.
    let modern = meta.get(META_VERSION).is_some();
    if modern {
        let asked = meta[META_VERSION].as_str().unwrap_or("");
        if asked != MODERN {
            return Err(Failure {
                code: UNSUPPORTED_VERSION,
                message: "Unsupported protocol version".into(),
                data: Some(json!({ "supported": supported(), "requested": asked })),
            });
        }
        if !meta[META_CAPABILITIES].is_object() {
            return Err(failure(
                INVALID_PARAMS,
                format!("_meta needs {META_CAPABILITIES}"),
            ));
        }
    }
    let client = client_name(&meta[META_CLIENT]).unwrap_or_else(|| legacy_client.clone());
    let mut result = match method {
        "initialize" if !modern => {
            if let Some(name) = client_name(&params["clientInfo"]) {
                *legacy_client = name;
            }
            let asked = params["protocolVersion"].as_str().unwrap_or("");
            let version = LEGACY.iter().find(|v| **v == asked).unwrap_or(&LEGACY[0]);
            json!({
                "protocolVersion": version,
                "capabilities": { "tools": {} },
                "serverInfo": server_info(),
                "instructions": tools.instructions(),
            })
        }
        "server/discover" if modern => json!({
            "supportedVersions": supported(),
            "capabilities": { "tools": {} },
            "instructions": tools.instructions(),
            "ttlMs": 3_600_000,
            "cacheScope": "private",
        }),
        "ping" => json!({}),
        "tools/list" => {
            let mut r = json!({ "tools": tools.list() });
            if modern {
                r["ttlMs"] = json!(3_600_000);
                r["cacheScope"] = json!("private");
            }
            r
        }
        "tools/call" => {
            let name = params["name"]
                .as_str()
                .ok_or_else(|| failure(INVALID_PARAMS, "tools/call needs a name"))?;
            let empty = json!({});
            let arguments = match &params["arguments"] {
                Value::Null => &empty,
                a @ Value::Object(_) => a,
                _ => return Err(failure(INVALID_PARAMS, "arguments must be an object")),
            };
            // A note that trips up a tool must not end the server.
            let called = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                tools.call(name, arguments, &client)
            }))
            .unwrap_or_else(|_| Some(Err("Sokki failed on this request (a bug).".into())));
            match called {
                None => return Err(failure(INVALID_PARAMS, format!("unknown tool {name:?}"))),
                Some(Ok(v)) => json!({
                    "content": [{ "type": "text", "text": v.to_string() }],
                    "isError": false,
                }),
                Some(Err(why)) => json!({
                    "content": [{ "type": "text", "text": why }],
                    "isError": true,
                }),
            }
        }
        other => {
            return Err(failure(
                METHOD_NOT_FOUND,
                format!("method not found: {other}"),
            ))
        }
    };
    if modern {
        result["resultType"] = json!("complete");
        result["_meta"] = json!({ META_SERVER: server_info() });
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Echo;

    impl Tools for Echo {
        fn list(&self) -> Value {
            json!([{ "name": "echo" }])
        }
        fn call(
            &self,
            name: &str,
            arguments: &Value,
            client: &str,
        ) -> Option<Result<Value, String>> {
            match name {
                "echo" => Some(Ok(json!({ "got": arguments, "client": client }))),
                "fail" => Some(Err("no".into())),
                "panic" => panic!("made-up panic"),
                _ => None,
            }
        }
        fn instructions(&self) -> &str {
            "read only"
        }
    }

    fn talk(lines: &[Value]) -> Vec<Value> {
        let input: String = lines.iter().map(|l| format!("{l}\n")).collect();
        let mut out = Vec::new();
        serve(input.as_bytes(), &mut out, &Echo).unwrap();
        String::from_utf8(out)
            .unwrap()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }

    fn req(id: u64, method: &str, params: Value) -> Value {
        json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })
    }

    #[test]
    fn the_handshake_clients_use_today() {
        let r = talk(&[
            req(
                1,
                "initialize",
                json!({ "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "claude-code", "version": "1" } }),
            ),
            json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
            req(2, "tools/list", json!({})),
            req(
                3,
                "tools/call",
                json!({ "name": "echo", "arguments": { "a": "zwei\nZeilen" } }),
            ),
            req(4, "ping", json!({})),
        ]);
        assert_eq!(r.len(), 4, "a notification gets no reply: {r:?}");
        assert_eq!(r[0]["result"]["protocolVersion"], "2025-06-18");
        assert_eq!(r[0]["result"]["serverInfo"]["name"], "sokki");
        assert_eq!(r[0]["result"]["instructions"], "read only");
        assert!(r[1]["result"].get("resultType").is_none());
        let text: Value =
            serde_json::from_str(r[2]["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
        assert_eq!(text["client"], "claude-code");
        assert_eq!(text["got"]["a"], "zwei\nZeilen");
        assert_eq!(r[3]["result"], json!({}));
        // An unknown version gets our newest handshake one.
        let r = talk(&[req(
            1,
            "initialize",
            json!({ "protocolVersion": "1999-01-01" }),
        )]);
        assert_eq!(r[0]["result"]["protocolVersion"], "2025-11-25");
    }

    #[test]
    fn the_stateless_revision() {
        let meta = json!({ META_VERSION: MODERN, META_CAPABILITIES: {}, META_CLIENT: { "name": "inspector" } });
        let r = talk(&[
            req(1, "server/discover", json!({ "_meta": meta })),
            req(2, "tools/list", json!({ "_meta": meta })),
            req(
                3,
                "tools/call",
                json!({ "_meta": meta, "name": "echo", "arguments": {} }),
            ),
            req(
                4,
                "tools/list",
                json!({ "_meta": { META_VERSION: "1900-01-01", META_CAPABILITIES: {} } }),
            ),
            req(
                5,
                "tools/list",
                json!({ "_meta": { META_VERSION: MODERN } }),
            ),
        ]);
        assert_eq!(r[0]["result"]["supportedVersions"][0], MODERN);
        assert_eq!(r[0]["result"]["resultType"], "complete");
        assert_eq!(r[1]["result"]["cacheScope"], "private");
        assert!(r[1]["result"]["ttlMs"].is_u64());
        assert_eq!(r[2]["result"]["resultType"], "complete");
        assert_eq!(r[2]["result"]["_meta"][META_SERVER]["name"], "sokki");
        assert_eq!(r[3]["error"]["code"], UNSUPPORTED_VERSION);
        assert_eq!(r[3]["error"]["data"]["requested"], "1900-01-01");
        assert_eq!(r[4]["error"]["code"], INVALID_PARAMS);
    }

    #[test]
    fn mistakes_are_answered_and_the_server_stays_up() {
        let mut out = Vec::new();
        serve("{nope\n\n[1]\n".as_bytes(), &mut out, &Echo).unwrap();
        let text = String::from_utf8(out).unwrap();
        assert!(text.contains("-32700") && text.contains("-32600"), "{text}");
        let r = talk(&[
            req(1, "resources/list", json!({})),
            req(2, "tools/call", json!({ "name": "delete_everything" })),
            req(3, "tools/call", json!({ "name": "fail" })),
            req(4, "tools/call", json!({ "name": "panic" })),
            req(5, "tools/call", json!({ "name": "echo", "arguments": [1] })),
            req(6, "ping", json!({})),
        ]);
        assert_eq!(r[0]["error"]["code"], METHOD_NOT_FOUND);
        assert_eq!(r[1]["error"]["code"], INVALID_PARAMS);
        assert_eq!(r[2]["result"]["isError"], true);
        assert_eq!(r[3]["result"]["isError"], true);
        assert_eq!(r[4]["error"]["code"], INVALID_PARAMS);
        assert_eq!(r[5]["id"], 6);
    }
}
