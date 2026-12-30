use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

const MAX_BODY: usize = 2 * 1024 * 1024;

pub fn fetch(url: &str) -> Result<String, String> {
    let url = url.trim();
    let rest = url
        .strip_prefix("http://")
        .ok_or_else(|| "only http:// URLs are supported".to_string())?;
    let (host_port, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    let (host, port) = match host_port.rsplit_once(':') {
        Some((h, p)) => (h, p.parse::<u16>().map_err(|_| "bad port".to_string())?),
        None => (host_port, 80),
    };
    if host.is_empty() {
        return Err("empty host".into());
    }
    let addr = format!("{}:{}", host, port);
    let mut stream = TcpStream::connect(&addr).map_err(|e| e.to_string())?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));
    let req = format!(
        "GET {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: Mozilla/4.0 (compatible; MSIE 6.0; Windows NT 5.0)\r\nAccept: */*\r\nConnection: close\r\n\r\n",
        path, host
    );
    stream.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
    let mut raw: Vec<u8> = Vec::new();
    let mut buf = [0u8; 4096];
    loop {
        match stream.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                raw.extend_from_slice(&buf[..n]);
                if raw.len() > MAX_BODY {
                    raw.truncate(MAX_BODY);
                    break;
                }
                if raw.windows(4).any(|w| w == b"\r\n\r\n") && raw.len() > 64 * 1024 {
                    // Keep reading until close for redirect responses, but cap size.
                }
            }
            Err(_) => break,
        }
    }
    let text = String::from_utf8_lossy(&raw).into_owned();
    if let Some(pos) = text.find("\r\n\r\n") {
        Ok(text[pos + 4..].to_string())
    } else {
        Ok(text)
    }
}

/// Extracts `@key=value@` command pairs from a string, mirroring the
/// Overlord direct-command format.
pub fn extract_direct_commands(s: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'@' {
            // Find key=value between this '@' and the next '@'.
            if let Some(end_rel) = s[i + 1..].find('@') {
                let segment = &s[i + 1..i + 1 + end_rel];
                if let Some((k, v)) = segment.split_once('=') {
                    let key = k.trim();
                    if !key.is_empty() && !key.contains('@') && !key.contains('=') {
                        out.push((key.to_string(), v.trim().to_string()));
                        i = i + 1 + end_rel + 1;
                        continue;
                    }
                }
            }
        }
        i += 1;
    }
    out
}

fn strip_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for c in s.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out
}

/// Parses a `[LOIC] ... [/LOIC]` block body of `key: value` lines.
fn parse_block(body: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let cleaned = strip_tags(body);
    for line in cleaned.split(['\n', '\r']) {
        let line = line.trim().trim_matches('@').trim();
        if line.is_empty() {
            continue;
        }
        if let Some((k, v)) = line.split_once(':') {
            let key = k.trim().trim_matches('@').trim();
            let val = v.trim().trim_matches('@').trim();
            if !key.is_empty() && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                out.push((key.to_string(), val.to_string()));
            }
        }
    }
    out
}

fn find_links(body: &str) -> Vec<String> {
    let mut links = Vec::new();
    let mut rest = body;
    while let Some(pos) = rest.find("LOIC:") {
        let after = rest[pos + 5..].trim_start();
        if let Some(end) = after.find(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '<')) {
            links.push(after[..end].to_string());
            rest = &after[end..];
        } else {
            links.push(after.trim().to_string());
            break;
        }
    }
    // <a class="LO tar" href="..."> links
    let mut search = body;
    while let Some(pos) = search.find("class=\"LO ") {
        let after = &search[pos..];
        if let Some(href_pos) = after.find("href=\"") {
            let after_href = &after[href_pos + 6..];
            if let Some(end) = after_href.find('"') {
                let url = after_href[..end].to_string();
                if !url.is_empty() {
                    links.push(url);
                }
                search = &after_href[end..];
                continue;
            }
        }
        break;
    }
    links
}

/// Resolve an Overlord URL to command pairs. Handles direct `@k=v@` URLs,
/// redirect-style bodies containing LOIC links, and `[LOIC]` blocks.
pub fn resolve_commands(url: &str) -> Result<Vec<(String, String)>, String> {
    let direct = extract_direct_commands(url);
    if !direct.is_empty() {
        return Ok(direct);
    }
    let body = fetch(url)?;
    resolve_from_body(&body, 0)
}

fn resolve_from_body(body: &str, depth: usize) -> Result<Vec<(String, String)>, String> {
    // 1. [LOIC] ... [/LOIC] block
    if let Some(start) = body.find("[LOIC]") {
        if let Some(end_rel) = body[start..].find("[/LOIC]") {
            let block = &body[start + 6..start + end_rel];
            let cmds = parse_block(block);
            if !cmds.is_empty() {
                return Ok(cmds);
            }
        }
    }
    // 2. Embedded LOIC links
    for link in find_links(body) {
        if depth < 2 {
            let direct = extract_direct_commands(&link);
            if !direct.is_empty() {
                return Ok(direct);
            }
            if link.starts_with("http") {
                if let Ok(fetched) = fetch(&link) {
                    if let Ok(cmds) = resolve_from_body(&fetched, depth + 1) {
                        return Ok(cmds);
                    }
                }
            }
        }
    }
    Err("no commands found".into())
}
