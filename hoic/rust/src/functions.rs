use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static RNG_STATE: AtomicU64 = AtomicU64::new(0);

fn next_u64() -> u64 {
    let mut s = RNG_STATE.load(Ordering::Relaxed);
    if s == 0 {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9E3779B97F4A7C15);
        let addr = &s as *const u64 as u64;
        s = now ^ addr.rotate_left(17) ^ 0xA0761D6478BD642F;
        if s == 0 {
            s = 0x9E3779B97F4A7C15;
        }
    }
    s ^= s << 13;
    s ^= s >> 7;
    s ^= s << 17;
    RNG_STATE.store(s, Ordering::Relaxed);
    s
}

pub fn random_u64() -> u64 {
    next_u64()
}

pub fn random_int(min: i32, max: i32) -> i32 {
    if max <= min {
        return min;
    }
    let range = (max - min) as u64;
    min + (next_u64() % range) as i32
}

pub fn random_string(length: usize) -> String {
    const CHARS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ";
    let mut out = String::with_capacity(length);
    for _ in 0..length {
        let idx = (next_u64() % 26) as usize;
        out.push(CHARS[idx] as char);
    }
    out
}

pub fn random_user_agent() -> String {
    let nt = ["6.0", "6.1", "6.2", "6.3", "10.0"];
    let ntv = nt[(next_u64() % nt.len() as u64) as usize];
    let rv = 36 + (next_u64() % 11);
    if next_u64() % 2 == 0 {
        format!(
            "Mozilla/5.0 (Windows NT {}; WOW64; rv:{}.0) Gecko/20100101 Firefox/{}.0",
            ntv, rv, rv
        )
    } else {
        format!(
            "Mozilla/5.0 (Windows NT {}; rv:{}.0) Gecko/20100101 Firefox/{}.0",
            ntv, rv, rv
        )
    }
}

pub fn random_http_header(
    method: &str,
    subsite: &str,
    host: &str,
    subsite_random: bool,
    gzip: bool,
    keep_alive: u32,
    extra_headers: &[String],
) -> Vec<u8> {
    let mut s = String::with_capacity(256);
    s.push_str(&format!(
        "{} {}{} HTTP/1.1\r\nHost: {}\r\nUser-Agent: {}\r\nAccept: */*\r\n",
        method,
        subsite,
        if subsite_random { random_string(6) } else { String::new() },
        host,
        random_user_agent()
    ));
    if gzip {
        s.push_str("Accept-Encoding: gzip, deflate\r\n");
    }
    if keep_alive > 0 {
        s.push_str(&format!(
            "Keep-Alive: {}\r\nConnection: keep-alive\r\n",
            keep_alive
        ));
    }
    for h in extra_headers {
        s.push_str(h.trim_end_matches(['\r', '\n']));
        s.push_str("\r\n");
    }
    s.push_str("\r\n");
    s.into_bytes()
}

pub fn parse_int_range(s: &str, min: i32, max: i32) -> Option<i32> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    let v: i32 = t.parse().ok()?;
    if v >= min && v <= max {
        Some(v)
    } else {
        None
    }
}

pub fn percent_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 3);
    for b in s.as_bytes() {
        let c = *b as char;
        if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '~') {
            out.push(c);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

pub fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hi = (bytes[i + 1] as char).to_digit(16);
            let lo = (bytes[i + 2] as char).to_digit(16);
            if let (Some(h), Some(l)) = (hi, lo) {
                out.push(((h << 4) | l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}
