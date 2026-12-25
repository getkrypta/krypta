//! Helpers shared by the integration tests: a tiny HTTP server on 127.0.0.1
//! and a scripted prompt. Each test binary uses a subset, hence the allow.
#![allow(dead_code)]

use std::collections::VecDeque;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;

use krypta_cli::prompt::Prompt;

/// Reads one full HTTP request (headers and body) from the stream.
fn read_request(stream: &mut TcpStream) -> String {
    let mut request = Vec::new();
    let mut buf = [0u8; 4096];
    loop {
        let n = stream.read(&mut buf).unwrap();
        request.extend_from_slice(&buf[..n]);
        let text = String::from_utf8_lossy(&request);
        if let Some(end) = text.find("\r\n\r\n") {
            let length = text[..end]
                .lines()
                .find_map(|l| {
                    l.to_ascii_lowercase()
                        .strip_prefix("content-length:")
                        .map(|v| v.trim().parse::<usize>().unwrap())
                })
                .unwrap_or(0);
            if request.len() >= end + 4 + length {
                break;
            }
        }
        if n == 0 {
            break;
        }
    }
    String::from_utf8_lossy(&request).into_owned()
}

/// Serves one canned HTTP response, then hands back the raw request it read.
pub fn mock(response: String) -> (String, mpsc::Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let request = read_request(&mut stream);
        stream.write_all(response.as_bytes()).unwrap();
        let _ = tx.send(request);
    });
    (origin, rx)
}

/// Every request seen by a `serve` server, in order.
pub type Requests = Arc<Mutex<Vec<String>>>;

/// Serves any number of requests; `handler` gets the raw request and returns
/// the whole response. The thread ends with the test process.
pub fn serve(handler: impl Fn(&str) -> String + Send + 'static) -> (String, Requests) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let seen: Requests = Arc::default();
    let log = Arc::clone(&seen);
    thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { break };
            let request = read_request(&mut stream);
            let response = handler(&request);
            // Logged before replying: once the reply is written the command
            // can finish and the test read the log, so logging after it
            // raced the assertion.
            log.lock().unwrap().push(request);
            let _ = stream.write_all(response.as_bytes());
        }
    });
    (origin, seen)
}

pub fn http(status: &str, headers: &str, body: &str) -> String {
    format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n{headers}\r\n{body}",
        body.len()
    )
}

/// Answers the prompts from a script and remembers what was asked.
#[derive(Default)]
pub struct Scripted {
    lines: VecDeque<String>,
    secrets: VecDeque<String>,
    pub asked: Vec<String>,
}

impl Scripted {
    pub fn new(lines: &[&str], secrets: &[&str]) -> Self {
        Scripted {
            lines: lines.iter().map(|s| s.to_string()).collect(),
            secrets: secrets.iter().map(|s| s.to_string()).collect(),
            asked: Vec::new(),
        }
    }
}

impl Prompt for Scripted {
    fn line(&mut self, label: &str) -> std::io::Result<String> {
        self.asked.push(label.to_string());
        self.lines
            .pop_front()
            .ok_or_else(|| std::io::Error::other("script ran out"))
    }

    fn secret(&mut self, label: &str) -> std::io::Result<String> {
        self.asked.push(label.to_string());
        self.secrets
            .pop_front()
            .ok_or_else(|| std::io::Error::other("script ran out"))
    }
}

/// A signed-in account for the import tests: a fresh account key, stored with
/// a session for `origin`, and the config pointing at it. No Argon2 is paid,
/// because importing never derives a key.
pub mod import_fixture {
    use std::path::Path;

    use krypta_cli::config::{Config, save_config};
    use krypta_cli::store::{MemoryStore, SecretStore, Session};
    use krypta_core::{SecretKey, generate_account_key};
    use serde_json::{Value, json};

    pub const EMAIL: &str = "test@example.com";
    pub const TOKEN: &str = "tok-9f8e7d6c-secret-session";
    pub const NEW_ID: &str = "0b9d7c1e-3f2a-4d5b-8c6e-7a1f2e3d4c5b";

    pub fn signed_in(origin: &str, store: &MemoryStore, dir: &Path) -> SecretKey {
        let key = generate_account_key();
        store
            .save(&Session {
                server: origin.to_string(),
                account: EMAIL.to_string(),
                session_token: TOKEN.to_string(),
                account_key: key.to_base64(),
            })
            .unwrap();
        save_config(
            dir,
            &Config {
                server: origin.to_string(),
                account: Some(EMAIL.to_string()),
            },
        )
        .unwrap();
        key
    }

    pub fn envelope(data: Value) -> String {
        json!({"success": true, "data": data, "error": null}).to_string()
    }

    /// The three families `form-example.md` names, with the styles it uses.
    pub fn catalogue() -> String {
        json!({"fonts": [
            {"id": "fraunces", "family": "Fraunces", "category": "serif",
             "variants": ["regular", "italic", "700"]},
            {"id": "inter", "family": "Inter", "category": "sans-serif",
             "variants": ["regular", "500", "700"]},
            {"id": "lora", "family": "Lora", "category": "serif",
             "variants": ["regular", "italic", "700"]},
        ]})
        .to_string()
    }

    pub fn body_of(request: &str) -> Value {
        let body = request.split("\r\n\r\n").nth(1).unwrap_or_default();
        serde_json::from_str(body).unwrap_or(Value::Null)
    }
}
