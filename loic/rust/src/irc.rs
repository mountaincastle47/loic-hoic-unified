use std::collections::HashSet;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::Duration;

use crate::functions::random_string;

#[derive(Debug, Clone)]
pub enum IrcEvent {
    Status(String),
    Controlled(String),
}

pub struct IrcHandle {
    pub stop: Arc<AtomicBool>,
    pub rx: mpsc::Receiver<IrcEvent>,
}

pub fn connect(server: String, port: u16, channel: String) -> IrcHandle {
    let stop = Arc::new(AtomicBool::new(false));
    let (tx, rx) = mpsc::channel();
    let stop_thread = stop.clone();
    thread::spawn(move || {
        let channel = channel.to_ascii_lowercase();
        while !stop_thread.load(Ordering::Relaxed) {
            let _ = tx.send(IrcEvent::Status("Connecting..".into()));
            let addr = format!("{}:{}", server, port);
            let stream = match TcpStream::connect(&addr) {
                Ok(s) => s,
                Err(_) => {
                    let _ = tx.send(IrcEvent::Status("Disconnected.".into()));
                    sleep_stop(&stop_thread, 3000);
                    continue;
                }
            };
            let _ = stream.set_read_timeout(Some(Duration::from_millis(300)));
            let mut writer = match stream.try_clone() {
                Ok(w) => w,
                Err(_) => {
                    sleep_stop(&stop_thread, 1000);
                    continue;
                }
            };
            let nick = format!("LOIC_{}", random_string(6));
            let _ = writer.write_all(
                format!(
                    "NICK {}\r\nUSER {} 0 * :Newfag's remote LOIC\r\n",
                    nick, nick
                )
                .as_bytes(),
            );
            let _ = writer.flush();
            let _ = tx.send(IrcEvent::Status("Connected.".into()));
            let mut reader = stream;
            let mut buf: Vec<u8> = Vec::new();
            let mut joined = false;
            let mut ops: HashSet<String> = HashSet::new();
            let mut temp: Vec<u8> = [0u8; 2048].to_vec();
            'session: while !stop_thread.load(Ordering::Relaxed) {
                match reader.read(&mut temp) {
                    Ok(0) => break 'session,
                    Ok(n) => buf.extend_from_slice(&temp[..n]),
                    Err(e)
                        if e.kind() == std::io::ErrorKind::WouldBlock
                            || e.kind() == std::io::ErrorKind::TimedOut => {}
                    Err(_) => break 'session,
                }
                loop {
                    let pos = match buf.windows(2).position(|w| w == b"\r\n") {
                        Some(p) => p,
                        None => break,
                    };
                    let line = String::from_utf8_lossy(&buf[..pos]).into_owned();
                    buf.drain(..pos + 2);
                    if line.is_empty() {
                        continue;
                    }
                    if let Some(rest) = line.strip_prefix("PING ") {
                        let _ = writer.write_all(format!("PONG {}\r\n", rest).as_bytes());
                        let _ = writer.flush();
                        continue;
                    }
                    let (prefix, rest) = if let Some(stripped) = line.strip_prefix(':') {
                        match stripped.split_once(' ') {
                            Some((p, r)) => (Some(p.to_string()), r),
                            None => (None, stripped),
                        }
                    } else {
                        (None, line.as_str())
                    };
                    let mut it = rest.splitn(2, ' ');
                    let cmd = it.next().unwrap_or("");
                    let params = it.next().unwrap_or("");
                    match cmd {
                        "376" | "422" | "001" => {
                            if !joined {
                                let _ = writer
                                    .write_all(format!("JOIN {}\r\n", channel).as_bytes());
                                let _ = writer.flush();
                                joined = true;
                                let _ = tx.send(IrcEvent::Status("Waiting.".into()));
                            }
                        }
                        "353" => {
                            // :server 353 nick = #chan :@op1 +user nick
                            if let Some(idx) = params.rfind(" :") {
                                let names = &params[idx + 2..];
                                for n in names.split_whitespace() {
                                    if n.starts_with('@')
                                        || n.starts_with('~')
                                        || n.starts_with('&')
                                    {
                                        ops.insert(
                                            n.trim_start_matches(['@', '~', '&']).to_string(),
                                        );
                                    }
                                }
                            }
                        }
                        "PRIVMSG" => {
                            if let Some((target, msg)) = params.split_once(" :") {
                                let target = target.split_whitespace().next().unwrap_or("");
                                if target.eq_ignore_ascii_case(&channel) {
                                    if let Some(text) = msg.strip_prefix("!lazor ") {
                                        if let Some(p) = &prefix {
                                            let n = p.split('!').next().unwrap_or("");
                                            if ops.contains(n) {
                                                let _ = tx.send(IrcEvent::Controlled(format!(
                                                    "{}|{}",
                                                    n, text
                                                )));
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
            let _ = writer.write_all(b"QUIT :\r\n");
            let _ = writer.flush();
            if !stop_thread.load(Ordering::Relaxed) {
                let _ = tx.send(IrcEvent::Status("Disconnected.".into()));
                sleep_stop(&stop_thread, 2000);
            }
        }
    });
    IrcHandle { stop, rx }
}

fn sleep_stop(stop: &AtomicBool, ms: u64) {
    let mut left = ms;
    while left > 0 && !stop.load(Ordering::Relaxed) {
        let step = left.min(50);
        thread::sleep(Duration::from_millis(step));
        left -= step;
    }
}
