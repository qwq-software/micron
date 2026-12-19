use crate::*;
use serde_json::Value;
use serde_json::json;
use std::time::Duration;

use std::{cell::RefCell, thread};

pub fn base(raw: &str) -> Result<String, &'static str> {
    let mut u = url::Url::parse(raw.trim()).map_err(|_| "Invalid server URL")?;
    let local = matches!(u.host_str(), Some("127.0.0.1" | "localhost" | "[::1]"));
    if !(u.scheme() == "https" || local && u.scheme() == "http")
        || u.host().is_none()
        || u.query().is_some()
        || u.fragment().is_some()
        || !u.username().is_empty()
        || u.password().is_some()
    {
        return Err("Use HTTPS or local HTTP without credentials or query");
    }
    if let Some(base) = u
        .path()
        .trim_end_matches('/')
        .strip_suffix("/chat/completions")
        .map(str::to_owned)
    {
        u.set_path(&base);
    }
    if u.path() == "/" {
        u.set_path("/v1")
    }
    Ok(u.as_str().trim_end_matches('/').to_owned())
}

#[derive(Clone, PartialEq)]
pub struct Request {
    pub endpoint: String,
    pub key: String,
    pub saved: bool,
    pub chat: Option<(String, Value)>,
}
enum Reply {
    Models(Vec<String>),
    Plan(Value),
}

fn send(r: Request) -> Result<Reply, &'static str> {
    let endpoint = base(&r.endpoint)?;
    let key = if r.saved {
        settings::read_key(&endpoint)?
    } else {
        r.key
    };
    if key.trim().is_empty() {
        return Err("API key required");
    }
    if key.chars().any(char::is_control) {
        return Err("Invalid API key");
    }
    let client: ureq::Agent = ureq::Agent::config_builder()
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(if r.chat.is_some() {
            60
        } else {
            15
        })))
        .build()
        .into();
    let auth = format!("Bearer {key}");
    let chat = r.chat.is_some();
    let response = if let Some((model, data)) = r.chat {
        let body = payload(model, data)?;
        client
            .post(format!("{endpoint}/chat/completions"))
            .content_type("application/json")
            .header("Authorization", auth)
            .send(body)
    } else {
        client
            .get(format!("{endpoint}/models"))
            .header("Authorization", auth)
            .call()
    };
    let mut response = response.map_err(|e| match e {
        ureq::Error::StatusCode(401 | 403) => "Check API key and permissions",
        ureq::Error::StatusCode(404) => "Check server URL and model",
        ureq::Error::StatusCode(429) => "Rate limit or quota exceeded",
        _ => "Connection failed. Check server and retry",
    })?;
    if !response.status().is_success() {
        return Err("Server refused the request");
    }
    let bytes = response
        .body_mut()
        .with_config()
        .limit(2_000_000)
        .read_to_vec()
        .map_err(|_| "Cannot read response")?;
    parse(&bytes, chat)
}
fn payload(model: String, mut data: Value) -> Result<String, &'static str> {
    let effort = data
        .as_object_mut()
        .and_then(|d| d.remove("reasoning_effort"));
    let images = data
        .as_object_mut()
        .and_then(|o| o.remove("images"))
        .unwrap_or_default();
    let text = data.to_string();
    if text.len() > 384000 {
        return Err("Prompt too large");
    }
    let content = if let Some(images) = images.as_array().filter(|a| !a.is_empty()) {
        let mut parts = vec![json!({"type":"text","text":text})];
        for image in images {
            parts.push(json!({"type":"image_url","image_url":{"url":image}}))
        }
        Value::Array(parts)
    } else {
        Value::String(text)
    };
    let mut body = json!({"model":model,"messages":[{"role":"system","content":ai_design::SYSTEM},{"role":"user","content":content}]});
    if let Some(effort) = effort {
        body["reasoning_effort"] = effort;
    }
    let body = body.to_string();
    if body.len() > 7 * 1024 * 1024 {
        return Err("Prompt too large");
    }
    Ok(body)
}
fn parse(bytes: &[u8], chat: bool) -> Result<Reply, &'static str> {
    if bytes.len() > 2_000_000 {
        return Err("Cannot read response");
    }
    let data: Value = serde_json::from_slice(bytes).map_err(|_| "Invalid server response")?;
    if chat {
        let content = data["choices"][0]["message"]["content"]
            .as_str()
            .ok_or("Missing model output")?
            .trim();
        let content = content
            .strip_prefix("```json")
            .and_then(|v| v.trim().strip_suffix("```"))
            .unwrap_or(content);
        return match serde_json::from_str(content) {
            Ok(value) => Ok(Reply::Plan(value)),
            Err(_) if !content.is_empty() && !content.starts_with(['{', '[']) => {
                Ok(Reply::Plan(json!({"message":content})))
            }
            Err(_) => Err("Expected a JSON edit plan"),
        };
    }
    let mut ids: Vec<_> = data["data"]
        .as_array()
        .ok_or("Invalid model list")?
        .iter()
        .filter_map(|v| v["id"].as_str())
        .filter(|s| !s.trim().is_empty() && s.len() <= 256 && !s.chars().any(char::is_control))
        .map(str::to_owned)
        .collect();
    ids.sort();
    ids.dedup();
    if ids.is_empty() {
        return Err("No models available");
    }
    Ok(Reply::Models(ids))
}
fn complete(ed: Editor, target: Option<ai_design::Target>, result: Result<Reply, &'static str>) {
    let s = ed.settings;
    s.busy.set(false);
    match result {
        Ok(Reply::Models(ids)) => {
            s.models.set(ids);
            s.status.set("Choose a model");
        }
        Ok(Reply::Plan(v)) => {
            let result = target
                .ok_or("Document changed. Ask again.")
                .and_then(|t| ai_design::review(ed, t, v));
            if let Err(e) = result {
                s.chat.finish(e, String::new());
            }
        }
        Err(e) if target.is_some() => s.chat.finish(e, String::new()),
        Err(e) => s.status.set(e),
    }
}

struct Job {
    generation: u64,
    task: thread::JoinHandle<Result<Reply, &'static str>>,
    target: Option<ai_design::Target>,
}

pub fn watch(ed: Editor) {
    let s = ed.settings;
    // A cancelled HTTP call may still be draining until its timeout. Allow a
    // retry immediately, but never accumulate unbounded background requests.
    let running = RefCell::new(Vec::<Job>::new());
    let _timer = set_interval(Duration::from_millis(150), move || {
        let mut slot = running.borrow_mut();
        while let Some(index) = slot.iter().position(|j| j.task.is_finished()) {
            let job = slot.swap_remove(index);
            if s.generation.get() == job.generation {
                let result = job.task.join().unwrap_or(Err("Request failed"));
                complete(ed, job.target, result);
            }
        }
        s.chat.advance(ed);
        if slot.len() < 2
            && let Some(req) = s.pending.get()
        {
            s.pending.set(None);
            let target = if req.chat.is_some() {
                s.target.get()
            } else {
                None
            };
            s.target.set(None);
            slot.push(Job {
                generation: s.generation.get(),
                target,
                task: thread::spawn(move || send(req)),
            })
        }
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader, Read, Write},
        net::TcpListener,
    };
    #[test]
    fn compatible_server() {
        assert!(base("http://example.invalid").is_err());
        assert_eq!(
            base("https://example.invalid/api/v1/chat/completions/").unwrap(),
            "https://example.invalid/api/v1"
        );
        assert!(base("https://fixture@example.invalid/v1").is_err());
        assert_eq!(
            base("https://example.invalid").unwrap(),
            "https://example.invalid/v1"
        );
        for chat in [None, Some(("model".into(), json!({})))] {
            assert!(matches!(
                send(Request {
                    endpoint: "http://localhost:1".into(),
                    key: " ".into(),
                    saved: false,
                    chat
                }),
                Err("API key required")
            ));
        }
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = server.local_addr().unwrap();
        let endpoint = format!("http://{address}");
        let key = format!("fixture-{}", address.port());
        let expected = format!("authorization: bearer {key}");
        let worker = thread::spawn(move || {
            for chat in [false, true] {
                let (mut socket, _) = server.accept().unwrap();
                let mut reader = BufReader::new(&socket);
                let mut headers = String::new();
                while !headers.ends_with("\r\n\r\n") {
                    assert!(reader.read_line(&mut headers).unwrap() > 0)
                }
                assert!(headers.to_lowercase().contains(&expected));
                let body=if chat{
                assert!(headers.starts_with("POST /v1/chat/completions "));
                let size:usize=headers.to_lowercase().lines().find_map(|line|line.strip_prefix("content-length: ").and_then(|s|s.parse().ok())).unwrap();
                let mut b=vec![0;size];reader.read_exact(&mut b).unwrap();
                assert_eq!(serde_json::from_slice::<Value>(&b).unwrap()["model"],"chosen");
                json!({"choices":[{"message":{"content":"{\"steps\":[{\"field\":\"w\",\"value\":90}]}"}}]})
            }else{
                assert!(headers.starts_with("GET /v1/models "));
                json!({"data":[{"id":"chosen"},{"id":"alpha"},{"id":"chosen"}]})
            }.to_string();
                write!(
                    socket,
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                )
                .unwrap();
            }
        });
        let mut req = Request {
            endpoint,
            key,
            saved: false,
            chat: None,
        };
        assert!(matches!(send(req.clone()),Ok(Reply::Models(ids)) if ids==["alpha","chosen"]));
        req.chat = Some(("chosen".into(), json!({"request":"resize"})));
        assert!(matches!(send(req),Ok(Reply::Plan(v)) if v["steps"][0]["value"]==90));
        worker.join().unwrap();
    }
}
