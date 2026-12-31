//! Short-lived local playtests. A listener owns one immutable Web build and
//! never resolves an incoming URL as a file path or exposes the editor API.
use crate::{
    feedback::{self, Note},
    i18n::tr,
};
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use std::{
    collections::BTreeMap,
    io::{Read, Write},
    net::{IpAddr, Ipv4Addr, Shutdown, TcpListener, TcpStream},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

pub type Files = BTreeMap<String, Vec<u8>>;
const MAX_PEERS: usize = 12;
const MAX_NOTES: usize = 10;
const MAX_HEADER: usize = 12 * 1024;
const MAX_TEXT: usize = 1024;
pub const TIMEOUT: Duration = Duration::from_secs(15 * 60);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Network {
    pub ip: Ipv4Addr,
    mask: Ipv4Addr,
}
impl Network {
    pub fn local() -> Self {
        Self { ip: Ipv4Addr::LOCALHOST, mask: Ipv4Addr::new(255, 0, 0, 0) }
    }
    fn accepts(self, address: IpAddr) -> bool {
        let IpAddr::V4(peer) = address else { return false };
        if self.ip.is_loopback() {
            return peer.is_loopback();
        }
        let mask = u32::from(self.mask);
        self.ip.is_private() && peer.is_private() && (u32::from(self.ip) ^ u32::from(peer)) & mask == 0
    }
}

pub fn networks() -> Vec<Network> {
    let mut entries = Vec::new();
    for adapter in if_addrs::get_if_addrs().unwrap_or_default() {
        let if_addrs::IfAddr::V4(v) = adapter.addr else { continue };
        if !v.ip.is_private() || v.prefixlen == 0 || v.prefixlen >= 31 {
            continue;
        }
        let name = adapter.name.to_lowercase();
        let physical = name.starts_with("en")
            || name.starts_with("eth")
            || name.starts_with("wl")
            || name.contains("wi-fi")
            || name.contains("ethernet");
        entries.push((!physical, v.ip, v.netmask));
    }
    entries.sort_unstable();
    let mut result = Vec::new();
    for (_, ip, mask) in entries {
        if !result.iter().any(|n: &Network| n.ip == ip) {
            result.push(Network { ip, mask });
        }
    }
    result.push(Network::local());
    result
}

#[derive(Default)]
struct State {
    stop: AtomicBool,
    opened: AtomicBool,
    notes: Mutex<Vec<Note>>,
    decode: Mutex<()>,
}

pub struct Server {
    pub url: String,
    state: Arc<State>,
    worker: Option<thread::JoinHandle<()>>,
    until: Instant,
}
impl Server {
    pub fn start(
        network: Network,
        files: Files,
        ttl: Duration,
        clip_portrait: Option<bool>,
    ) -> Result<Self> {
        ensure!(network.ip.is_private() || network == Network::local(), "Invalid playtest address");
        let listener = TcpListener::bind((network.ip, 0)).context(tr(
            "无法开启试玩，请检查网络后重试。",
            "Cannot start the playtest. Check the network and retry.",
        ))?;
        listener.set_nonblocking(true)?;
        let host = listener.local_addr()?.to_string();
        let mut secret = [0u8; 16];
        getrandom::fill(&mut secret).map_err(|e| anyhow::anyhow!("{e}"))?;
        let prefix = format!("/{}/", URL_SAFE_NO_PAD.encode(secret));
        let url = format!("http://{host}{prefix}");
        let state = Arc::new(State::default());
        let until = Instant::now() + ttl;
        let site = Arc::new(Site { files, host, prefix, state: state.clone(), until, clip_portrait });
        let worker = thread::Builder::new().name("Nova playtest".into()).spawn(move || {
            let mut active: Vec<(TcpStream, thread::JoinHandle<()>)> = vec![];
            while !site.state.stop.load(Ordering::Acquire) && Instant::now() < site.until {
                active.retain(|(_, h)| !h.is_finished());
                if active.len() >= MAX_PEERS {
                    thread::park_timeout(Duration::from_millis(12));
                    continue;
                }
                match listener.accept() {
                    Ok((stream, peer)) if network.accepts(peer.ip()) => {
                        let Ok(socket) = stream.try_clone() else { continue };
                        let site = site.clone();
                        if let Ok(task) = thread::Builder::new().spawn(move || {
                            let _ = site.serve(stream);
                        }) {
                            active.push((socket, task));
                        }
                    }
                    Ok(_) => (),
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::park_timeout(Duration::from_millis(30))
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                    Err(_) => break,
                }
            }
            drop(listener);
            site.state.stop.store(true, Ordering::Release);
            for (socket, _) in &active {
                let _ = socket.shutdown(Shutdown::Both);
            }
            for (_, task) in active {
                let _ = task.join();
            }
        })?;
        Ok(Self { url, state, worker: Some(worker), until })
    }
    pub fn remaining(&self) -> u64 {
        if self.state.stop.load(Ordering::Acquire) {
            return 0;
        }
        self.until.saturating_duration_since(Instant::now()).as_secs_f64().ceil() as u64
    }
    pub fn opened(&self) -> bool {
        self.state.opened.load(Ordering::Acquire)
    }
    pub fn notes(&self) -> Vec<Note> {
        self.state.notes.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}
impl Drop for Server {
    fn drop(&mut self) {
        self.close();
    }
}
impl Server {
    pub fn finish(mut self) -> Vec<Note> {
        self.close();
        self.notes()
    }
    fn close(&mut self) {
        self.state.stop.store(true, Ordering::Release);
        if let Some(thread) = self.worker.take() {
            thread.thread().unpark();
            let _ = thread.join();
        }
    }
}

struct Site {
    files: Files,
    clip_portrait: Option<bool>,
    host: String,
    prefix: String,
    state: Arc<State>,
    until: Instant,
}
fn send(stream: &mut TcpStream, status: &str, mime: &str, bytes: &[u8], head: bool) -> std::io::Result<()> {
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Length: {}\r\nContent-Type: {mime}\r\n\
        Connection: close\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\n\
        X-Content-Type-Options: nosniff\r\nCross-Origin-Resource-Policy: same-origin\r\n\
        Content-Security-Policy: frame-ancestors 'none'\r\n\r\n",
        bytes.len()
    )?;
    if !head {
        stream.write_all(bytes)?;
    }
    Ok(())
}
fn empty(stream: &mut TcpStream, status: &str) -> std::io::Result<()> {
    send(stream, status, "text/plain", b"", false)
}
fn header<'a>(headers: &'a [httparse::Header<'a>], name: &str) -> Option<&'a str> {
    let mut items = headers.iter().filter(|h| h.name.eq_ignore_ascii_case(name));
    let first = items.next()?;
    if items.next().is_some() {
        return None;
    }
    std::str::from_utf8(first.value).ok()
}

impl Site {
    fn serve(&self, mut stream: TcpStream) -> std::io::Result<()> {
        stream.set_nonblocking(false)?;
        stream.set_read_timeout(Some(Duration::from_secs(3)))?;
        stream.set_write_timeout(Some(Duration::from_secs(6)))?;
        let start = Instant::now();
        let mut buf = [0u8; MAX_HEADER];
        let mut used = 0;
        while !buf[..used].windows(4).any(|w| w == b"\r\n\r\n") {
            if used >= MAX_HEADER || start.elapsed() > Duration::from_secs(5) {
                return empty(&mut stream, "400 Bad Request");
            }
            let n = stream.read(&mut buf[used..])?;
            if n == 0 {
                return Ok(());
            }
            used += n;
        }
        let mut headers = [httparse::EMPTY_HEADER; 48];
        let mut request = httparse::Request::new(&mut headers);
        let Ok(httparse::Status::Complete(offset)) = request.parse(&buf[..used]) else {
            return empty(&mut stream, "400 Bad Request");
        };
        let path = request.path.unwrap_or("").strip_prefix(&self.prefix);
        if header(request.headers, "host") != Some(self.host.as_str())
            || path.is_none()
            || request.headers.iter().any(|h| h.name.eq_ignore_ascii_case("transfer-encoding"))
            || self.state.stop.load(Ordering::Acquire)
            || Instant::now() >= self.until
        {
            return empty(&mut stream, "404 Not Found");
        }
        let path = path.unwrap();
        match request.method {
            Some("GET" | "HEAD") => {
                let name = if path.is_empty() { "index.html" } else { path };
                let Some(bytes) = self.files.get(name) else { return empty(&mut stream, "404 Not Found") };
                let mime = match name.rsplit('.').next().unwrap_or("") {
                    "html" => "text/html; charset=utf-8",
                    "js" => "text/javascript; charset=utf-8",
                    "css" => "text/css; charset=utf-8",
                    "jpg" | "jpeg" => "image/jpeg",
                    "png" => "image/png",
                    "webp" => "image/webp",
                    _ => return empty(&mut stream, "404 Not Found"),
                };
                send(&mut stream, "200 OK", mime, bytes, request.method == Some("HEAD"))
            }
            Some("POST")
                if matches!(path, "note" | "ready") || path == "clip" && self.clip_portrait.is_some() =>
            {
                if header(request.headers, "origin") != Some(format!("http://{}", self.host).as_str())
                    || header(request.headers, "x-nova-playtest") != Some("1")
                {
                    return empty(&mut stream, "403 Forbidden");
                }
                if path == "ready" {
                    self.state.opened.store(true, Ordering::Release);
                    return empty(&mut stream, "204 No Content");
                }
                let attached = path == "clip";
                let limit = if attached { feedback::MAX_BYTES } else { MAX_TEXT };
                let Some(size) = header(request.headers, "content-length")
                    .and_then(|s| s.parse::<usize>().ok())
                    .filter(|&n| n > 0 && n <= limit)
                else {
                    return empty(&mut stream, "400 Bad Request");
                };
                let mut body = vec![0u8; size];
                let buffered = (used - offset).min(size);
                body[..buffered].copy_from_slice(&buf[offset..offset + buffered]);
                let mut read = buffered;
                while read < size {
                    if start.elapsed() > Duration::from_secs(if attached { 18 } else { 5 }) {
                        return empty(&mut stream, "408 Request Timeout");
                    }
                    let n = stream.read(&mut body[read..])?;
                    if n == 0 {
                        return Ok(());
                    }
                    read += n;
                }
                let note = if attached {
                    // Only one bounded decode at a time. Never hold the UI's
                    // note lock while reading a body or processing images.
                    let Ok(_guard) = self.state.decode.try_lock() else {
                        return empty(&mut stream, "503 Busy");
                    };
                    if self.state.notes.lock().unwrap_or_else(|e| e.into_inner()).len() >= MAX_NOTES {
                        return empty(&mut stream, "429 Too Many Requests");
                    }
                    Note::with_clip(&body, self.clip_portrait.unwrap())
                } else {
                    Note::plain(&body)
                };
                let Ok(note) = note else { return empty(&mut stream, "400 Bad Request") };
                if self.state.stop.load(Ordering::Acquire) || Instant::now() >= self.until {
                    return empty(&mut stream, "410 Gone");
                }
                let status = {
                    let mut notes = self.state.notes.lock().unwrap_or_else(|e| e.into_inner());
                    if notes.last() == Some(&note) {
                        "204 No Content"
                    } else if notes.len() >= MAX_NOTES {
                        "429 Too Many Requests"
                    } else {
                        notes.push(note);
                        "204 No Content"
                    }
                };
                empty(&mut stream, status)
            }
            _ => empty(&mut stream, "405 Method Not Allowed"),
        }
    }
}
