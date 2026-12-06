//! Serve the repo so the gallery can load its files: `pixelfx serve [port]` (port of tools/serve.mjs),
//! then open http://localhost:8080/gallery/

use super::fxlib::{js_number, normalize, root};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;

fn content_type(file: &str) -> &'static str {
    let ext = Path::new(file).extension().and_then(|e| e.to_str()).unwrap_or("");
    match ext {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json",
        "png" => "image/png",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        "woff2" => "font/woff2",
        "md" => "text/plain; charset=utf-8",
        "mp4" => "video/mp4",
        "wasm" => "application/wasm",
        _ => "application/octet-stream",
    }
}

/// `decodeURIComponent` (None: malformed).
fn decode(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let h = std::str::from_utf8(b.get(i + 1..i + 3)?).ok()?;
            out.push(u8::from_str_radix(h, 16).ok()?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// The pathname of a request target as `new URL(target, "http://x").pathname` gives it: dot segments resolved.
fn pathname(target: &str) -> String {
    let p = target.split(['?', '#']).next().unwrap_or("");
    let p = if p.starts_with('/') { p.to_string() } else { format!("/{p}") };
    let p = p.replace('\\', "/");
    let mut segs: Vec<&str> = Vec::new();
    let parts: Vec<&str> = p[1..].split('/').collect();
    for (i, s) in parts.iter().enumerate() {
        let last = i == parts.len() - 1;
        match s.to_ascii_lowercase().as_str() {
            "." | "%2e" => {
                if last {
                    segs.push("");
                }
            }
            ".." | ".%2e" | "%2e." | "%2e%2e" => {
                segs.pop();
                if last {
                    segs.push("");
                }
            }
            _ => segs.push(s),
        }
    }
    format!("/{}", segs.join("/"))
}

fn respond(s: &mut TcpStream, status: &str, headers: &[(&str, &str)], body: &[u8]) {
    let mut head = format!("HTTP/1.1 {status}\r\n");
    for (k, v) in headers {
        head.push_str(&format!("{k}: {v}\r\n"));
    }
    head.push_str(&format!("content-length: {}\r\nconnection: close\r\n\r\n", body.len()));
    let _ = s.write_all(head.as_bytes());
    let _ = s.write_all(body);
}

fn handle(mut s: TcpStream, root: &str) {
    let mut reader = BufReader::new(match s.try_clone() {
        Ok(c) => c,
        Err(_) => return,
    });
    let mut line = String::new();
    if reader.read_line(&mut line).is_err() {
        return;
    }
    let mut it = line.split_whitespace();
    let (method, target) = (it.next().unwrap_or(""), it.next().unwrap_or("/"));
    let mut content_len = 0usize;
    loop {
        let mut h = String::new();
        if reader.read_line(&mut h).unwrap_or(0) == 0 || h.trim().is_empty() {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            if k.trim().eq_ignore_ascii_case("content-length") {
                content_len = v.trim().parse().unwrap_or(0);
            }
        }
    }
    let _ = reader.by_ref().take(content_len as u64).read_to_end(&mut Vec::new());
    let head_only = method == "HEAD";
    let mut send = |status: &str, headers: &[(&str, &str)], body: &[u8]| respond(&mut s, status, headers, if head_only { &[] } else { body });
    let Some(mut path) = decode(&pathname(target)) else {
        return send("400 Bad Request", &[], b"");
    };
    if path == "/" {
        return send("302 Found", &[("location", "/gallery/")], b"");
    }
    if path.ends_with('/') {
        path.push_str("index.html");
    }
    let file = normalize(&format!("{root}/{path}"));
    if !file.starts_with(&format!("{root}/")) {
        return send("403 Forbidden", &[], b"");
    }
    match std::fs::read(&file) {
        Ok(body) => send("200 OK", &[("content-type", content_type(&file)), ("cache-control", "no-store")], &body),
        Err(_) => send("404 Not Found", &[], b"not found"),
    }
}

pub fn run(args: &[String]) -> i32 {
    let port = args.first().map_or(8080.0, |s| js_number(s));
    let root = root();
    let p = if port.is_finite() && (0.0..65536.0).contains(&port) { port as u16 } else { panic!("RangeError: options.port should be >= 0 and < 65536. Received {}.", pixelfx::core::js::num_to_string(port)) };
    let listener = TcpListener::bind(("::", p)).or_else(|_| TcpListener::bind(("0.0.0.0", p))).unwrap_or_else(|e| panic!("Error: listen: {e}"));
    println!("gallery: http://localhost:{}/gallery/", pixelfx::core::js::num_to_string(port));
    let _ = std::io::stdout().flush();
    for conn in listener.incoming().flatten() {
        let root = root.clone();
        std::thread::spawn(move || handle(conn, &root));
    }
    0
}
