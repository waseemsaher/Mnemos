//! Bounded JSON-RPC over stdio. Identity and permissions never come from the peer.
use crate::{Frame, Options, Vault, tools};
use serde_json::{Value, json};
use std::time::{Duration, Instant};
use zeroize::Zeroizing;

const MAX_SESSION: Duration = Duration::from_secs(3600);
const IDLE: Duration = Duration::from_secs(300);

const MODERN: &str = "2026-07-28";
const LEGACY: [&str; 2] = ["2025-11-25", "2025-06-18"];
const VERSION: &str = "io.modelcontextprotocol/protocolVersion";
const CAPABILITIES: &str = "io.modelcontextprotocol/clientCapabilities";
const MAX_REPLY: usize = 128 * 1024;

fn versions() -> Vec<&'static str> {
    std::iter::once(MODERN).chain(LEGACY).collect()
}

fn info() -> Value {
    json!({"name":"mnemos-mcp","version":env!("CARGO_PKG_VERSION")})
}

fn error(code: i32, message: &str) -> Value {
    json!({"code":code,"message":message})
}
fn invalid() -> Value {
    error(-32602, "Invalid parameters")
}

fn encode(id: Option<&Value>, reply: Result<Value, Value>) -> Frame {
    let mut envelope = json!({"jsonrpc":"2.0"});
    if let Some(id) = id {
        envelope["id"] = id.clone();
    }
    match reply {
        Ok(payload) => envelope["result"] = payload,
        Err(reason) => envelope["error"] = reason,
    };
    let mut bytes = Zeroizing::new(serde_json::to_vec(&envelope).expect("JSON value"));
    if bytes.len() >= MAX_REPLY {
        // The ID is bounded and only content-bearing results can hit this branch.
        envelope.as_object_mut().unwrap().remove("result");
        envelope["error"] = error(-32603, "Reply too large. Reduce the limit or budget.");
        bytes = Zeroizing::new(serde_json::to_vec(&envelope).expect("JSON error"));
    }
    bytes.push(b'\n');
    bytes
}

fn valid_id(id: &Value) -> bool {
    id.as_i64()
        .is_some_and(|i| i.unsigned_abs() <= 9_007_199_254_740_991)
        || id.as_str().is_some_and(|s| s.len() <= 256)
}

fn only(object: &Value, keys: &[&str]) -> bool {
    object
        .as_object()
        .is_some_and(|map| map.keys().all(|k| keys.contains(&k.as_str())))
}

#[derive(PartialEq)]
enum Legacy {
    None,
    Negotiated,
    Ready,
}

pub(super) struct Server {
    vault: Vault,
    options: Options,
    legacy: Legacy,
    started: Instant,
    active: Instant,
}

impl Server {
    pub fn new(vault: Vault, options: Options) -> Self {
        let started = Instant::now();
        Self {
            started,
            active: started,
            vault,
            options,
            legacy: Legacy::None,
        }
    }

    pub fn remaining(&self, now: Instant) -> Option<Duration> {
        let end = (self.active + IDLE).min(self.started + MAX_SESSION);
        (end > now).then(|| end.duration_since(now))
    }

    #[cfg(test)]
    fn reply(&mut self, line: &[u8]) -> Option<Frame> {
        self.reply_at(line, Instant::now())
    }

    pub fn reply_at(&mut self, line: &[u8], now: Instant) -> Option<Frame> {
        self.remaining(now)?;
        let request = match crate::json::parse(line) {
            Ok(value) => value,
            Err(_) => return Some(encode(None, Err(error(-32700, "Malformed JSON")))),
        };
        let id = request.get("id");
        if request["jsonrpc"] != "2.0"
            || !request["method"].is_string()
            || !only(&request, &["jsonrpc", "id", "method", "params"])
            || id.is_some_and(|i| !valid_id(i))
        {
            return Some(encode(
                id.filter(|i| valid_id(i)),
                Err(error(-32600, "Invalid request")),
            ));
        }
        let method = request["method"].as_str().unwrap();
        let empty = json!({});
        let params = request.get("params").unwrap_or(&empty);
        if id.is_none() {
            // Notifications never execute tools, even with a tools/call payload.
            if method == "notifications/initialized"
                && self.legacy == Legacy::Negotiated
                && only(params, &["_meta"])
            {
                self.legacy = Legacy::Ready;
            }
            return None;
        }
        let result = self.request(method, params);
        if method == "tools/call" && result.as_ref().is_ok_and(|r| r["isError"] == false) {
            self.active = now;
        }
        Some(encode(id, result))
    }

    fn request(&mut self, method: &str, params: &Value) -> Result<Value, Value> {
        if !params.is_object() || params.get("_meta").is_some_and(|v| !v.is_object()) {
            return Err(invalid());
        }
        if method == "initialize" {
            if self.legacy != Legacy::None
                || !params["capabilities"].is_object()
                || !params["clientInfo"]["name"].is_string()
                || !params["clientInfo"]["version"].is_string()
            {
                return Err(invalid());
            }
            let requested = params["protocolVersion"].as_str().ok_or_else(invalid)?;
            let version = if LEGACY.contains(&requested) {
                requested
            } else {
                LEGACY[0]
            };
            self.legacy = Legacy::Negotiated;
            return Ok(
                json!({"protocolVersion":version,"serverInfo":info(),"capabilities":{"tools":{}}}),
            );
        }

        let modern = if let Some(v) = params["_meta"].get(VERSION) {
            let v = v.as_str().filter(|s| s.len() <= 64).ok_or_else(invalid)?;
            if v != MODERN {
                return Err(
                    json!({"code":-32022,"message":"Unsupported protocol version",
                    "data":{"supported":versions(),"requested":v}}),
                );
            }
            if !params["_meta"][CAPABILITIES].is_object() {
                return Err(invalid());
            }
            true
        } else {
            if method == "server/discover" || (method != "ping" && self.legacy != Legacy::Ready) {
                return Err(invalid());
            }
            false
        };

        let mut result = match method {
            "server/discover" if only(params, &["_meta"]) => json!({
                "supportedVersions":versions(),"capabilities":{"tools":{}},
                "_meta":{"io.modelcontextprotocol/serverInfo":info()}}),
            "ping" if only(params, &["_meta"]) => json!({}),
            "tools/list" if only(params, &["_meta"]) => {
                let list: Vec<_> = tools::allowed(&mut self.vault, &self.options)
                    .into_iter()
                    .map(|t| t.schema())
                    .collect();
                json!({"tools":list})
            }
            "tools/call" if only(params, &["_meta", "name", "arguments"]) => self.call(params)?,
            "tools/list" | "tools/call" | "ping" | "server/discover" => return Err(invalid()),
            _ => return Err(error(-32601, "Method not found")),
        };
        if modern {
            result["resultType"] = json!("complete");
            if matches!(method, "tools/list" | "server/discover") {
                result["ttlMs"] = json!(0);
                result["cacheScope"] = json!("private");
            }
        }
        Ok(result)
    }

    fn call(&mut self, params: &Value) -> Result<Value, Value> {
        let name = params["name"].as_str().ok_or_else(invalid)?;
        let args = params
            .get("arguments")
            .cloned()
            .unwrap_or_else(|| json!({}));
        if !args.is_object() {
            return Err(invalid());
        }
        let tool = tools::allowed(&mut self.vault, &self.options)
            .into_iter()
            .find(|t| t.name == name)
            .ok_or_else(|| error(-32602, "Unknown or unavailable tool"))?;
        let result = tool.call(&mut self.vault, &self.options, args);
        let failed = result.is_err();
        let text = match result {
            Ok(value) => value.to_string(),
            Err(_) => {
                "Request declined. Check arguments, project permissions and limits.".to_owned()
            }
        };
        // Reserve room for the RPC envelope, ID and a second level of escaping.
        if text.len() > MAX_REPLY / 2 - 2048 {
            return Err(error(
                -32603,
                "Reply too large. Reduce the limit or budget.",
            ));
        }
        Ok(json!({"isError":failed,"content":[{"type":"text","text":text}]}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    fn server() -> Server {
        let opts = Options::try_parse_from([
            "mnemos-mcp",
            "--client",
            "mcp:demo",
            "--project",
            "1",
            "--allow-tool",
            "search_memory,save_memory",
            "--allow-write",
        ])
        .unwrap();
        let mut vault = Vault::incognito().unwrap();
        vault
            .execute(json!({"op":"project","name":"Synthetic"}))
            .unwrap();
        vault.execute(json!({"op":"permit","project":1,"client":"mcp:demo","access":"write","minutes":10})).unwrap();
        Server::new(vault, opts)
    }

    fn rpc(server: &mut Server, request: Value) -> Value {
        let raw = serde_json::to_vec(&request).unwrap();
        let frame = server.reply(&raw).unwrap();
        assert!(frame.len() <= MAX_REPLY && frame.ends_with(b"\n"));
        serde_json::from_slice(&frame).unwrap()
    }

    #[test]
    fn only_authorized_calls_extend_idle_time_and_lifetime_is_absolute() {
        let mut server = server();
        let start = server.started;
        let at = |seconds| start + Duration::from_secs(seconds);
        let message = |method, params: Value| {
            let mut req = json!({"jsonrpc":"2.0","id":"session","method":method,"params":params});
            req["params"]["_meta"] = json!({VERSION:MODERN,CAPABILITIES:{}});
            serde_json::to_vec(&req).unwrap()
        };
        let valid = message("tools/call", json!({"name":"search_memory"}));
        for frame in [
            message("ping", json!({})),
            message("server/discover", json!({})),
            message("tools/list", json!({})),
            message("tools/call", json!({"name":"unlisted"})),
            message(
                "tools/call",
                json!({"name":"search_memory","arguments":{"limit":21}}),
            ),
            b"not json".to_vec(),
        ] {
            server.reply_at(&frame, at(298));
            assert_eq!(server.remaining(at(299)), Some(Duration::from_secs(1)));
        }
        assert!(server.reply_at(&valid, at(300)).is_none());
        let mut server = super::tests::server();
        let start = server.started;
        for second in (200..3600).step_by(200) {
            let now = start + Duration::from_secs(second);
            assert!(server.reply_at(&valid, now).is_some());
            assert_eq!(
                server.remaining(now),
                Some(IDLE.min(Duration::from_secs(3600 - second)))
            );
        }
        assert!(server.reply_at(&valid, start + MAX_SESSION).is_none());
    }

    #[test]
    fn modern_inline_requests_require_per_request_capabilities_and_version() {
        let mut server = server();
        let mut request = json!({"jsonrpc":"2.0","id":"a","method":"tools/list","params":{"_meta":{
            "io.modelcontextprotocol/protocolVersion":MODERN,
            "io.modelcontextprotocol/clientCapabilities":{}}}});
        assert_eq!(
            rpc(&mut server, request.clone())["result"]["tools"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        request["method"] = json!("server/discover");
        let response = rpc(&mut server, request.clone());
        assert_eq!(response["result"]["resultType"], "complete");
        assert_eq!(response["result"]["supportedVersions"], json!(versions()));
        request["params"]["_meta"][VERSION] = json!("2040-01-01");
        let response = rpc(&mut server, request.clone());
        assert_eq!(response["error"]["code"], -32022);
        assert_eq!(response["error"]["data"]["supported"], json!(versions()));
        request["params"]["_meta"][VERSION] = json!(MODERN);
        request["params"]["_meta"][CAPABILITIES] = Value::Null;
        assert_eq!(rpc(&mut server, request.clone())["error"]["code"], -32602);
        request["params"] = json!({});
        assert_eq!(rpc(&mut server, request)["error"]["code"], -32602);
    }

    #[test]
    fn malformed_inputs_do_not_run_calls_or_echo_payloads() {
        let mut server = server();
        let message = json!({"jsonrpc":"2.0","method":"tools/call","params":{"_meta":{
            "io.modelcontextprotocol/protocolVersion":MODERN,"io.modelcontextprotocol/clientCapabilities":{}},
            "name":"save_memory","arguments":{"kind":"working","content":"fictional only"}}});
        assert!(
            server
                .reply(&serde_json::to_vec(&message).unwrap())
                .is_none()
        );
        for bad in [
            Value::Null,
            json!(true),
            json!("a".repeat(257)),
            json!(123.25),
        ] {
            let mut request = message.clone();
            request["id"] = bad;
            assert_eq!(rpc(&mut server, request)["error"]["code"], -32600);
        }
        assert_eq!(
            server.vault.execute(json!({"op":"stats"})).unwrap()["messages"],
            0
        );
        for bad in [
            br#"{"fictional":nonsense}"#.as_slice(),
            br#"{"id":1,"params":{"name":"fictional","name":"other"}}"#,
        ] {
            let reply = server.reply(bad).unwrap();
            let parsed: Value = serde_json::from_slice(&reply).unwrap();
            assert_eq!(parsed["error"]["code"], -32700);
            assert!(!parsed.to_string().contains("fictional"));
        }
        let huge = encode(Some(&json!("a")), Ok(json!({"text":"q".repeat(MAX_REPLY)})));
        assert!(huge.len() < 200);
    }

    #[test]
    fn legacy_requests_require_negotiation_and_ready_notification() {
        for (version, expected) in [
            (LEGACY[0], LEGACY[0]),
            (LEGACY[1], LEGACY[1]),
            ("unknown", LEGACY[0]),
        ] {
            let mut server = server();
            let request = json!({"jsonrpc":"2.0","id":47,"method":"tools/list"});
            assert_eq!(rpc(&mut server, request.clone())["error"]["code"], -32602);
            let hello = json!({"jsonrpc":"2.0","id":"test","method":"initialize","params":{
                "protocolVersion":version,"capabilities":{},"clientInfo":{"name":"untrusted","version":"0"}}});
            assert_eq!(
                rpc(&mut server, hello)["result"]["protocolVersion"],
                expected
            );
            assert_eq!(rpc(&mut server, request.clone())["error"]["code"], -32602);
            assert!(
                server
                    .reply(br#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#)
                    .is_none()
            );
            let reply = rpc(&mut server, request);
            assert_eq!(reply["id"], 47);
            assert!(reply["result"].get("resultType").is_none());
            assert_eq!(reply["result"]["tools"].as_array().unwrap().len(), 2);
        }
    }
}
