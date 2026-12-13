//! HTTP server for the parent's web interface.
//!
//! `GET /` serves the page without a token. Every `/api/*` request needs
//! `Authorization: Bearer <token>`.

use crate::{state, ui};
use std::io::Read;
use std::sync::OnceLock;
use std::time::Duration;
use tiny_http::{Header, Method, Request, Response, Server};

const INDEX_HTML: &str = include_str!("index.html");
const ICON_SVG: &str = include_str!("../icon.svg");
// The icon goes inline: a separate favicon route would be a second public route.
const ICON_PLACEHOLDER: &str = "{{ICON}}";
static PAGE: OnceLock<String> = OnceLock::new();
const MAX_TIMER_MINUTES: u64 = 600;
// 200 characters of UTF-8 take at most 800 bytes; the rest is margin.
const MAX_BODY_BYTES: u64 = 4096;

pub fn spawn(port: u16, token: String) -> Result<(), String> {
    let server = Server::http(("0.0.0.0", port)).map_err(|e| e.to_string())?;
    log::info!("Web interface listens on port {}.", port);
    std::thread::spawn(move || {
        for request in server.incoming_requests() {
            handle(request, &token);
        }
    });
    Ok(())
}

/// The LAN address the parent opens, for example `http://192.168.1.20:8765/`.
pub fn lan_address(port: u16) -> String {
    // connect() on UDP only selects the route; it sends no packets.
    let ip = std::net::UdpSocket::bind("0.0.0.0:0")
        .and_then(|s| s.connect("8.8.8.8:80").map(|_| s))
        .and_then(|s| s.local_addr())
        .map(|a| a.ip().to_string())
        .unwrap_or_else(|_| "127.0.0.1".to_string());
    format!("http://{}:{}/", ip, port)
}

fn handle(mut request: Request, token: &str) {
    let url = request.url().to_string();
    let (path, query) = url.split_once('?').unwrap_or((url.as_str(), ""));
    let method = request.method().clone();

    if path == "/" || path == "/index.html" {
        let response = Response::from_string(page())
            .with_header(header("Content-Type", "text/html; charset=utf-8"))
            .with_header(header("Cache-Control", "no-store"));
        let _ = request.respond(response);
        return;
    }

    if !path.starts_with("/api/") {
        return respond_json(request, 404, r#"{"error":"not found"}"#);
    }

    if !authorized(&request, token) {
        log::warn!("Rejected request from {:?}", request.remote_addr());
        // Slows down token guessing; the server handles one request at a time.
        std::thread::sleep(Duration::from_millis(500));
        return respond_json(request, 401, r#"{"error":"unauthorized"}"#);
    }

    match (method, path) {
        (Method::Get, "/api/status") => {}
        (Method::Post, "/api/lock") => state::lock_now(),
        (Method::Post, "/api/unlock") => state::unlock(),
        (Method::Post, "/api/cancel") => state::cancel_timer(),
        (Method::Post, "/api/colors") => match colors(query) {
            Some((text, background)) => state::set_colors(text, background),
            None => {
                return respond_json(
                    request,
                    400,
                    r#"{"error":"colors must be RRGGBB hex or reset=1"}"#,
                );
            }
        },
        (Method::Post, "/api/message") => match body_text(&mut request) {
            Some(text) => state::set_message(&text),
            None => {
                return respond_json(request, 400, r#"{"error":"body must be UTF-8 text"}"#);
            }
        },
        (Method::Post, "/api/timer") => match minutes(query) {
            Some(m) => state::start_timer(m * 60),
            None => {
                return respond_json(request, 400, r#"{"error":"minutes must be 1..600"}"#);
            }
        },
        (Method::Post, "/api/quit") => {
            respond_json(request, 200, r#"{"ok":true}"#);
            ui::request_quit();
            return;
        }
        _ => return respond_json(request, 404, r#"{"error":"not found"}"#),
    }

    let status = state::tick();
    let remaining = status
        .remaining
        .map_or("null".to_string(), |r| r.to_string());
    let look = state::appearance();
    let body = format!(
        r##"{{"locked":{},"remaining":{},"message":{},"text_color":"#{:06x}","background_color":"#{:06x}"}}"##,
        status.locked,
        remaining,
        json_string(&look.message),
        look.text_color,
        look.background_color
    );
    respond_json(request, 200, &body);
}

/// Reads the request body as UTF-8. Bytes past `MAX_BODY_BYTES` are ignored.
fn body_text(request: &mut Request) -> Option<String> {
    let mut bytes = Vec::new();
    request
        .as_reader()
        .take(MAX_BODY_BYTES)
        .read_to_end(&mut bytes)
        .ok()?;
    String::from_utf8(bytes).ok()
}

fn page() -> &'static str {
    PAGE.get_or_init(|| {
        let uri = format!("data:image/svg+xml,{}", percent_encode(ICON_SVG));
        INDEX_HTML.replace(ICON_PLACEHOLDER, &uri)
    })
}

/// Encodes every byte except unreserved URI characters.
fn percent_encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len() * 2);
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

fn json_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn query_value<'a>(query: &'a str, name: &str) -> Option<&'a str> {
    query.split('&').find_map(|pair| {
        pair.split_once('=')
            .filter(|(key, _)| *key == name)
            .map(|(_, value)| value)
    })
}

/// Parses `text=RRGGBB&background=RRGGBB` (either may be missing) or `reset=1`.
fn colors(query: &str) -> Option<(Option<u32>, Option<u32>)> {
    if query_value(query, "reset") == Some("1") {
        return Some((
            Some(state::DEFAULT_TEXT_COLOR),
            Some(state::DEFAULT_BACKGROUND_COLOR),
        ));
    }
    let parse = |name| -> Result<Option<u32>, ()> {
        match query_value(query, name) {
            None => Ok(None),
            Some(v) if v.len() == 6 && v.bytes().all(|b| b.is_ascii_hexdigit()) => {
                u32::from_str_radix(v, 16).map(Some).map_err(|_| ())
            }
            Some(_) => Err(()),
        }
    };
    let (text, background) = (parse("text").ok()?, parse("background").ok()?);
    (text.is_some() || background.is_some()).then_some((text, background))
}

fn minutes(query: &str) -> Option<u64> {
    query
        .split('&')
        .find_map(|pair| pair.strip_prefix("minutes="))
        .and_then(|v| v.parse::<u64>().ok())
        .filter(|m| (1..=MAX_TIMER_MINUTES).contains(m))
}

fn authorized(request: &Request, token: &str) -> bool {
    request
        .headers()
        .iter()
        .find(|h| h.field.equiv("Authorization"))
        .and_then(|h| h.value.as_str().strip_prefix("Bearer "))
        .is_some_and(|given| constant_time_eq(given.trim().as_bytes(), token.as_bytes()))
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

fn header(name: &str, value: &str) -> Header {
    Header::from_bytes(name.as_bytes(), value.as_bytes()).expect("static header is valid")
}

fn respond_json(request: Request, code: u16, body: &str) {
    let response = Response::from_string(body)
        .with_status_code(code)
        .with_header(header("Content-Type", "application/json"))
        .with_header(header("Cache-Control", "no-store"));
    if let Err(e) = request.respond(response) {
        log::warn!("Cannot send response: {}", e);
    }
}
