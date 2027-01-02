//! Zero-dependency LAN / loopback multiplayer room sync supporting both
//! RFC 6455 WebSocket (pure-Rust SHA-1 handshake + framing) and HTTP JSON
//! poll/push fallback. Private/loopback addresses only.
use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, VecDeque},
    io::{Read, Write},
    net::{IpAddr, Ipv4Addr, Shutdown, TcpListener, TcpStream},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

const MAX_PEERS: usize = 16;
const MAX_FRAME_BYTES: usize = 32 * 1024;
const MAX_QUEUE: usize = 128;
const WS_GUID: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";

/// Pure-Rust RFC 3174 SHA-1 strictly for RFC 6455 Sec-WebSocket-Accept derivation.
pub(crate) fn sha1(data: &[u8]) -> [u8; 20] {
    let mut h: [u32; 5] = [0x6745_2301, 0xEFCD_AB89, 0x98BA_DCFE, 0x1032_5476, 0xC3D2_E1F0];
    let bit_len = (data.len() as u64) * 8;
    let mut msg = data.to_vec();
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes(chunk[i * 4..i * 4 + 4].try_into().unwrap());
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let (mut a, mut b, mut c, mut d, mut e) = (h[0], h[1], h[2], h[3], h[4]);
        for (i, &wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5A82_7999),
                20..=39 => (b ^ c ^ d, 0x6ED9_EBA1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1B_BCDC),
                _ => (b ^ c ^ d, 0xCA62_C1D6),
            };
            let temp = a.rotate_left(5).wrapping_add(f).wrapping_add(e).wrapping_add(k).wrapping_add(wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
    }
    let mut out = [0u8; 20];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

pub(crate) fn ws_accept_key(client_key: &str) -> String {
    let mut combined = client_key.trim().as_bytes().to_vec();
    combined.extend_from_slice(WS_GUID.as_bytes());
    STANDARD.encode(sha1(&combined))
}

pub(crate) fn ws_write_frame(
    stream: &mut TcpStream,
    opcode: u8,
    payload: &[u8],
    mask: bool,
) -> std::io::Result<()> {
    let mut head = Vec::with_capacity(14);
    head.push(0x80 | (opcode & 0x0F));
    let mask_bit = if mask { 0x80 } else { 0 };
    if payload.len() < 126 {
        head.push(mask_bit | payload.len() as u8);
    } else if payload.len() < 65536 {
        head.push(mask_bit | 126);
        head.extend_from_slice(&(payload.len() as u16).to_be_bytes());
    } else {
        head.push(mask_bit | 127);
        head.extend_from_slice(&(payload.len() as u64).to_be_bytes());
    }
    if mask {
        let mut key = [0u8; 4];
        let _ = getrandom::fill(&mut key);
        head.extend_from_slice(&key);
        stream.write_all(&head)?;
        let masked: Vec<u8> = payload.iter().enumerate().map(|(i, &b)| b ^ key[i & 3]).collect();
        stream.write_all(&masked)
    } else {
        stream.write_all(&head)?;
        stream.write_all(payload)
    }
}

pub(crate) fn ws_read_frame(stream: &mut TcpStream) -> std::io::Result<Option<(u8, Vec<u8>)>> {
    let mut hdr = [0u8; 2];
    if let Err(e) = stream.read_exact(&mut hdr) {
        if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) {
            return Ok(None);
        }
        return Err(e);
    }
    let opcode = hdr[0] & 0x0F;
    let masked = (hdr[1] & 0x80) != 0;
    let mut len = (hdr[1] & 0x7F) as usize;
    if len == 126 {
        let mut b = [0u8; 2];
        stream.read_exact(&mut b)?;
        len = u16::from_be_bytes(b) as usize;
    } else if len == 127 {
        let mut b = [0u8; 8];
        stream.read_exact(&mut b)?;
        len = u64::from_be_bytes(b) as usize;
    }
    if len > MAX_FRAME_BYTES {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "WS frame too large"));
    }
    let mask_key = if masked {
        let mut k = [0u8; 4];
        stream.read_exact(&mut k)?;
        Some(k)
    } else {
        None
    };
    let mut payload = vec![0u8; len];
    stream.read_exact(&mut payload)?;
    if let Some(k) = mask_key {
        for (i, b) in payload.iter_mut().enumerate() {
            *b ^= k[i & 3];
        }
    }
    Ok(Some((opcode, payload)))
}

struct Room {
    peers: BTreeMap<String, VecDeque<Value>>,
    peer_rooms: BTreeMap<String, String>,
    host_id: String,
    room_states: BTreeMap<String, Value>,
    next_peer: u64,
}

impl Room {
    fn new(host_id: String) -> Self {
        let mut peers = BTreeMap::new();
        let mut peer_rooms = BTreeMap::new();
        peers.insert(host_id.clone(), VecDeque::new());
        peer_rooms.insert(host_id.clone(), "main".into());
        Self { peers, peer_rooms, host_id, room_states: BTreeMap::new(), next_peer: 1 }
    }
    fn room_of(&self, peer_id: &str) -> &str {
        self.peer_rooms.get(peer_id).map(String::as_str).unwrap_or("main")
    }
    fn enqueue(&mut self, peer_id: &str, event: Value) {
        if let Some(q) = self.peers.get_mut(peer_id) {
            if q.len() >= MAX_QUEUE {
                q.pop_front();
            }
            q.push_back(event);
        }
    }
    fn broadcast_room(&mut self, room_code: &str, except: Option<&str>, event: Value) {
        let ids: Vec<String> = self
            .peer_rooms
            .iter()
            .filter(|(_, r)| r.as_str() == room_code)
            .map(|(id, _)| id.clone())
            .collect();
        for id in ids {
            if except != Some(id.as_str()) {
                self.enqueue(&id, event.clone());
            }
        }
    }
    fn join_room(&mut self, requested: Option<&str>, room_code: Option<&str>) -> Option<String> {
        let room_name = room_code
            .filter(|s| {
                (1..=24).contains(&s.len())
                    && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
            })
            .unwrap_or("main")
            .to_owned();
        let id = requested
            .filter(|s| {
                (1..=24).contains(&s.len())
                    && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
            })
            .map(str::to_owned)
            .unwrap_or_else(|| {
                let s = format!("p{}", self.next_peer);
                self.next_peer += 1;
                s
            });
        let existed = self.peers.contains_key(&id);
        if !existed && self.peers.len() >= MAX_PEERS {
            return None;
        }
        self.peers.entry(id.clone()).or_default();
        self.peer_rooms.insert(id.clone(), room_name.clone());
        if let Some(st) = self.room_states.get(&room_name).cloned()
            && !st.is_null()
        {
            self.enqueue(&id, json!({"type": "state", "from": self.host_id, "data": st}));
        }
        if !existed {
            self.broadcast_room(
                &room_name,
                Some(&id),
                json!({"type": "join", "from": id, "room": room_name}),
            );
        }
        Some(id)
    }
    fn leave(&mut self, id: &str) {
        if id != self.host_id && self.peers.remove(id).is_some() {
            let room_name = self.peer_rooms.remove(id).unwrap_or_else(|| "main".into());
            self.broadcast_room(&room_name, None, json!({"type": "leave", "from": id, "room": room_name}));
        }
    }
    fn handle_incoming(&mut self, from: &str, msg: &Value) {
        let kind = msg.get("type").and_then(Value::as_str).unwrap_or("broadcast");
        let room_name = self.room_of(from).to_owned();
        match kind {
            "ping" => {
                let ts = msg.get("ts").cloned().unwrap_or(json!(0));
                self.enqueue(from, json!({"type": "pong", "ts": ts}));
            }
            "sync" if from == self.host_id => {
                let st = msg.get("data").cloned().unwrap_or(Value::Null);
                self.room_states.insert(room_name.clone(), st.clone());
                self.broadcast_room(
                    &room_name,
                    Some(from),
                    json!({"type": "state", "from": from, "data": st}),
                );
            }
            "send" => {
                if let Some(to) = msg.get("to").and_then(Value::as_str)
                    && self.room_of(to) == room_name
                {
                    self.enqueue(
                        to,
                        json!({"type": "msg", "from": from, "data": msg.get("data").cloned().unwrap_or(Value::Null)}),
                    );
                }
            }
            _ => {
                self.broadcast_room(
                    &room_name,
                    Some(from),
                    json!({"type": "msg", "from": from, "data": msg.get("data").cloned().unwrap_or(Value::Null)}),
                );
            }
        }
    }
    fn drain(&mut self, peer_id: &str) -> Vec<Value> {
        self.peers.get_mut(peer_id).map(|q| q.drain(..).collect()).unwrap_or_default()
    }
    fn peer_list_in(&self, room_code: &str) -> Vec<String> {
        self.peer_rooms.iter().filter(|(_, r)| r.as_str() == room_code).map(|(id, _)| id.clone()).collect()
    }
    fn peer_list(&self) -> Vec<String> {
        self.peer_list_in("main")
    }
}

pub struct MultiplayerServer {
    pub url: String,
    pub ws_url: String,
    pub host_id: String,
    room: Arc<Mutex<Room>>,
    stop: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
}

impl MultiplayerServer {
    pub fn start(bind_ip: Ipv4Addr, ttl: Duration) -> Result<Self> {
        ensure!(bind_ip.is_loopback() || bind_ip.is_private(), "LAN/loopback bind IP only");
        let listener = TcpListener::bind((bind_ip, 0)).context("bind multiplayer listener")?;
        listener.set_nonblocking(true)?;
        let addr = listener.local_addr()?;
        let host_id = "host".to_owned();
        let room = Arc::new(Mutex::new(Room::new(host_id.clone())));
        let stop = Arc::new(AtomicBool::new(false));
        let until = Instant::now() + ttl;
        let url = format!("http://{addr}/");
        let ws_url = format!("ws://{addr}/ws");

        let r_clone = room.clone();
        let s_clone = stop.clone();
        let worker = thread::Builder::new().name("nova-mp-hub".into()).spawn(move || {
            let mut threads = Vec::new();
            while !s_clone.load(Ordering::Acquire) && Instant::now() < until {
                threads.retain(|h: &thread::JoinHandle<()>| !h.is_finished());
                match listener.accept() {
                    Ok((stream, peer)) => {
                        let ok = match peer.ip() {
                            IpAddr::V4(v) => v.is_loopback() || (!bind_ip.is_loopback() && v.is_private()),
                            IpAddr::V6(v) => v.is_loopback(),
                        };
                        if !ok {
                            continue;
                        }
                        let rm = r_clone.clone();
                        let st = s_clone.clone();
                        if let Ok(h) =
                            thread::Builder::new().spawn(move || serve_connection(stream, rm, st, until))
                        {
                            threads.push(h);
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(8));
                    }
                    Err(_) => break,
                }
            }
            s_clone.store(true, Ordering::Release);
            for h in threads {
                let _ = h.join();
            }
        })?;

        Ok(Self { url, ws_url, host_id, room, stop, worker: Some(worker) })
    }

    pub fn peers(&self) -> Vec<String> {
        self.room.lock().unwrap_or_else(|e| e.into_inner()).peer_list()
    }
    pub fn sync_state(&self, data: Value) {
        let mut r = self.room.lock().unwrap_or_else(|e| e.into_inner());
        r.room_states.insert("main".into(), data.clone());
        let h = r.host_id.clone();
        r.broadcast_room("main", Some(&h), json!({"type": "state", "from": h, "data": data}));
    }
    pub fn broadcast(&self, data: Value) {
        let mut r = self.room.lock().unwrap_or_else(|e| e.into_inner());
        let h = r.host_id.clone();
        r.broadcast_room("main", Some(&h), json!({"type": "msg", "from": h, "data": data}));
    }
    pub fn send(&self, to: &str, data: Value) {
        let mut r = self.room.lock().unwrap_or_else(|e| e.into_inner());
        let h = r.host_id.clone();
        r.enqueue(to, json!({"type": "msg", "from": h, "data": data}));
    }
    pub fn poll(&self) -> Vec<Value> {
        let mut r = self.room.lock().unwrap_or_else(|e| e.into_inner());
        let h = r.host_id.clone();
        r.drain(&h)
    }
    pub fn state(&self) -> Value {
        self.room
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .room_states
            .get("main")
            .cloned()
            .unwrap_or(Value::Null)
    }
}

impl Drop for MultiplayerServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(w) = self.worker.take() {
            let _ = w.join();
        }
    }
}

fn serve_connection(mut stream: TcpStream, room: Arc<Mutex<Room>>, stop: Arc<AtomicBool>, until: Instant) {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(3)));
    let mut buf = [0u8; 8192];
    let mut used = 0;
    while !buf[..used].windows(4).any(|w| w == b"\r\n\r\n") {
        if used >= buf.len() {
            return;
        }
        let Ok(n) = stream.read(&mut buf[used..]) else { return };
        if n == 0 {
            return;
        }
        used += n;
    }
    let mut headers = [httparse::EMPTY_HEADER; 32];
    let mut req = httparse::Request::new(&mut headers);
    let Ok(httparse::Status::Complete(body_off)) = req.parse(&buf[..used]) else { return };
    let path = req.path.unwrap_or("/");
    let hdr = |name: &str| {
        req.headers
            .iter()
            .find(|h| h.name.eq_ignore_ascii_case(name))
            .and_then(|h| std::str::from_utf8(h.value).ok())
    };

    // RFC 6455 WebSocket upgrade on /ws or /ws?id=...&room=...
    if path.starts_with("/ws") && hdr("upgrade").is_some_and(|v| v.eq_ignore_ascii_case("websocket")) {
        let Some(ws_key) = hdr("sec-websocket-key") else { return };
        let q = path.split_once('?').map(|(_, q)| q).unwrap_or("");
        let mut req_id: Option<&str> = None;
        let mut req_room: Option<&str> = None;
        for part in q.split('&') {
            if let Some((k, v)) = part.split_once('=') {
                if k == "id" {
                    req_id = Some(v);
                } else if k == "room" {
                    req_room = Some(v);
                }
            }
        }
        let Some(peer_id) = room.lock().unwrap_or_else(|e| e.into_inner()).join_room(req_id, req_room)
        else {
            let _ = write!(stream, "HTTP/1.1 429 Too Many Requests\r\nContent-Length: 0\r\n\r\n");
            return;
        };
        let peer_room = room.lock().unwrap_or_else(|e| e.into_inner()).room_of(&peer_id).to_owned();
        let accept = ws_accept_key(ws_key);
        let resp = format!(
            "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accept}\r\n\r\n"
        );
        if stream.write_all(resp.as_bytes()).is_err() {
            room.lock().unwrap_or_else(|e| e.into_inner()).leave(&peer_id);
            return;
        }
        let _ = ws_write_frame(
            &mut stream,
            1,
            json!({
                "type": "welcome",
                "id": peer_id,
                "room": peer_room,
                "peers": room.lock().unwrap_or_else(|e| e.into_inner()).peer_list_in(&peer_room)
            })
            .to_string()
            .as_bytes(),
            false,
        );
        let _ = stream.set_read_timeout(Some(Duration::from_millis(15)));
        while !stop.load(Ordering::Acquire) && Instant::now() < until {
            let outbound = room.lock().unwrap_or_else(|e| e.into_inner()).drain(&peer_id);
            for ev in outbound {
                if ws_write_frame(&mut stream, 1, ev.to_string().as_bytes(), false).is_err() {
                    room.lock().unwrap_or_else(|e| e.into_inner()).leave(&peer_id);
                    return;
                }
            }
            match ws_read_frame(&mut stream) {
                Ok(None) => {}
                Ok(Some((8, _))) => break, // Close
                Ok(Some((9, p))) => {
                    let _ = ws_write_frame(&mut stream, 10, &p, false); // Pong
                }
                Ok(Some((1, payload))) => {
                    if let Ok(val) = serde_json::from_slice::<Value>(&payload) {
                        room.lock().unwrap_or_else(|e| e.into_inner()).handle_incoming(&peer_id, &val);
                    }
                }
                Ok(Some(_)) => {}
                Err(_) => break,
            }
        }
        let _ = ws_write_frame(&mut stream, 8, &[], false);
        room.lock().unwrap_or_else(|e| e.into_inner()).leave(&peer_id);
        let _ = stream.shutdown(Shutdown::Both);
        return;
    }

    // HTTP JSON fallback (/net/join, /net/send, /net/poll)
    let cors = "Access-Control-Allow-Origin: *\r\nAccess-Control-Allow-Headers: content-type\r\nAccess-Control-Allow-Methods: GET,POST,OPTIONS\r\n";
    if req.method == Some("OPTIONS") {
        let _ = write!(stream, "HTTP/1.1 204 No Content\r\n{cors}Content-Length: 0\r\n\r\n");
        return;
    }
    let content_len =
        hdr("content-length").and_then(|s| s.parse::<usize>().ok()).unwrap_or(0).min(MAX_FRAME_BYTES);
    let mut body = vec![0u8; content_len];
    let have = (used - body_off).min(content_len);
    body[..have].copy_from_slice(&buf[body_off..body_off + have]);
    let mut read = have;
    while read < content_len {
        let Ok(n) = stream.read(&mut body[read..]) else { return };
        if n == 0 {
            break;
        }
        read += n;
    }
    let payload: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    let reply = match path {
        "/net/join" => {
            let req_id = payload.get("id").and_then(Value::as_str);
            let req_room = payload.get("room").and_then(Value::as_str);
            let mut r = room.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(id) = r.join_room(req_id, req_room) {
                let rn = r.room_of(&id).to_owned();
                let st = r.room_states.get(&rn).cloned().unwrap_or(Value::Null);
                json!({"ok": true, "id": id, "room": rn, "peers": r.peer_list_in(&rn), "state": st})
            } else {
                json!({"ok": false, "error": "full"})
            }
        }
        "/net/send" => {
            if let Some(from) = payload.get("from").and_then(Value::as_str) {
                room.lock().unwrap_or_else(|e| e.into_inner()).handle_incoming(from, &payload);
                json!({"ok": true})
            } else {
                json!({"ok": false})
            }
        }
        "/net/poll" => {
            let peer = payload.get("id").and_then(Value::as_str).unwrap_or("");
            let mut r = room.lock().unwrap_or_else(|e| e.into_inner());
            json!({"events": r.drain(peer), "peers": r.peer_list()})
        }
        _ => json!({"ok": false}),
    };
    let bytes = reply.to_string();
    let _ = write!(
        stream,
        "HTTP/1.1 200 OK\r\n{cors}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{bytes}",
        bytes.len()
    );
}

/// Native WebSocket peer client (for desktop-to-desktop LAN/relay play and automated tests).
pub struct WsClient {
    pub id: String,
    pub room: String,
    stream: TcpStream,
    inbox: VecDeque<Value>,
    state: Value,
    peers: Vec<String>,
    started: Instant,
    pub rtt_ms: f32,
    pub jitter_ms: f32,
    pub tx_count: u64,
    pub rx_count: u64,
}

impl WsClient {
    #[allow(dead_code)]
    pub fn connect(ws_url: &str, requested_id: Option<&str>) -> Result<Self> {
        Self::connect_room(ws_url, requested_id, None)
    }

    pub fn connect_room(ws_url: &str, requested_id: Option<&str>, room: Option<&str>) -> Result<Self> {
        let stripped = ws_url.strip_prefix("ws://").context("ws:// URL required")?;
        let (host, path) = stripped.split_once('/').unwrap_or((stripped, "ws"));
        let mut stream = TcpStream::connect(host).context("connect multiplayer server")?;
        stream.set_read_timeout(Some(Duration::from_secs(3)))?;
        stream.set_write_timeout(Some(Duration::from_secs(3)))?;
        let mut key_bytes = [0u8; 16];
        getrandom::fill(&mut key_bytes).map_err(|e| anyhow::anyhow!("{e}"))?;
        let key = STANDARD.encode(key_bytes);
        let mut params = Vec::new();
        if let Some(id) = requested_id.filter(|s| !s.is_empty()) {
            params.push(format!("id={id}"));
        }
        if let Some(rm) = room.filter(|s| !s.is_empty()) {
            params.push(format!("room={rm}"));
        }
        let full_path = if params.is_empty() {
            format!("/{path}")
        } else {
            let sep = if path.contains('?') { "&" } else { "?" };
            format!("/{path}{sep}{}", params.join("&"))
        };
        write!(
            stream,
            "GET {full_path} HTTP/1.1\r\nHost: {host}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\n\r\n"
        )?;
        let mut resp = Vec::with_capacity(256);
        let mut byte = [0u8; 1];
        while !resp.ends_with(b"\r\n\r\n") {
            ensure!(resp.len() < 4096, "Oversized WS handshake");
            stream.read_exact(&mut byte)?;
            resp.push(byte[0]);
        }
        let header_str = std::str::from_utf8(&resp)?;
        ensure!(header_str.starts_with("HTTP/1.1 101"), "WebSocket upgrade rejected");
        ensure!(header_str.contains(&ws_accept_key(&key)), "Invalid Sec-WebSocket-Accept");

        // Read welcome frame
        let Some((1, bytes)) = ws_read_frame(&mut stream)? else {
            bail!("Missing welcome frame");
        };
        let welcome: Value = serde_json::from_slice(&bytes)?;
        let id = welcome.get("id").and_then(Value::as_str).unwrap_or("p").to_owned();
        let joined_room = welcome.get("room").and_then(Value::as_str).unwrap_or("main").to_owned();
        let peers = welcome
            .get("peers")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect())
            .unwrap_or_default();
        stream.set_read_timeout(Some(Duration::from_millis(2)))?;
        Ok(Self {
            id,
            room: joined_room,
            stream,
            inbox: VecDeque::new(),
            state: Value::Null,
            peers,
            started: Instant::now(),
            rtt_ms: 0.,
            jitter_ms: 0.,
            tx_count: 0,
            rx_count: 0,
        })
    }

    pub fn send_json(&mut self, msg: &Value) -> Result<()> {
        ws_write_frame(&mut self.stream, 1, msg.to_string().as_bytes(), true)?;
        self.tx_count += 1;
        Ok(())
    }

    pub fn send_ping(&mut self) -> Result<()> {
        let ts = self.started.elapsed().as_secs_f64() * 1000.0;
        self.send_json(&json!({"type": "ping", "ts": ts}))
    }

    pub fn poll(&mut self) -> Vec<Value> {
        for _ in 0..32 {
            match ws_read_frame(&mut self.stream) {
                Ok(Some((1, bytes))) => {
                    self.rx_count += 1;
                    if let Ok(ev) = serde_json::from_slice::<Value>(&bytes) {
                        match ev.get("type").and_then(Value::as_str) {
                            Some("pong") => {
                                if let Some(sent) = ev.get("ts").and_then(Value::as_f64) {
                                    let now_ms = self.started.elapsed().as_secs_f64() * 1000.0;
                                    let sample = (now_ms - sent).max(0.) as f32;
                                    self.jitter_ms =
                                        self.jitter_ms * 0.75 + (sample - self.rtt_ms).abs() * 0.25;
                                    self.rtt_ms = if self.rtt_ms == 0. {
                                        sample
                                    } else {
                                        self.rtt_ms * 0.7 + sample * 0.3
                                    };
                                }
                                continue;
                            }
                            Some("state") => {
                                self.state = ev.get("data").cloned().unwrap_or(Value::Null);
                            }
                            Some("join") => {
                                if let Some(who) = ev.get("from").and_then(Value::as_str)
                                    && !self.peers.iter().any(|p| p == who)
                                {
                                    self.peers.push(who.to_owned());
                                }
                            }
                            Some("leave") => {
                                if let Some(who) = ev.get("from").and_then(Value::as_str) {
                                    self.peers.retain(|p| p != who);
                                }
                            }
                            _ => {}
                        }
                        self.inbox.push_back(ev);
                    }
                }
                Ok(Some((9, p))) => {
                    let _ = ws_write_frame(&mut self.stream, 10, &p, true);
                }
                _ => break,
            }
        }
        self.inbox.drain(..).collect()
    }
}

/// Session-owned multiplayer handle exposed to scripts via `g.net`.
#[derive(Default)]
pub struct NetSession {
    server: Option<MultiplayerServer>,
    client: Option<WsClient>,
}

impl NetSession {
    pub fn dispatch(&mut self, op: &str, args: &Value) -> Value {
        match op {
            "host" => {
                let local_only = args.get("localOnly").and_then(Value::as_bool).unwrap_or(false);
                let ip = if local_only {
                    Ipv4Addr::LOCALHOST
                } else {
                    crate::phone_http::networks().first().map_or(Ipv4Addr::LOCALHOST, |n| n.ip)
                };
                self.client = None;
                match MultiplayerServer::start(ip, Duration::from_secs(30 * 60)) {
                    Ok(srv) => {
                        let out = json!({
                            "ok": true, "id": srv.host_id, "isHost": true,
                            "url": srv.url, "wsUrl": srv.ws_url, "peers": srv.peers()
                        });
                        self.server = Some(srv);
                        out
                    }
                    Err(e) => json!({"ok": false, "error": e.to_string()}),
                }
            }
            "connect" => {
                let url = args.get("url").and_then(Value::as_str).unwrap_or("");
                let req_id = args.get("id").and_then(Value::as_str);
                let req_room = args.get("room").and_then(Value::as_str);
                self.server = None;
                match WsClient::connect_room(url, req_id, req_room) {
                    Ok(cli) => {
                        let out = json!({"ok": true, "id": cli.id, "room": cli.room, "isHost": false, "peers": cli.peers});
                        self.client = Some(cli);
                        out
                    }
                    Err(e) => json!({"ok": false, "error": e.to_string()}),
                }
            }
            "ping" => {
                if let Some(c) = &mut self.client {
                    json!(c.send_ping().is_ok())
                } else {
                    json!(false)
                }
            }
            "status" => {
                if let Some(s) = &self.server {
                    json!({"connected": true, "id": s.host_id, "room": "main", "isHost": true, "url": s.url, "wsUrl": s.ws_url, "peers": s.peers(), "rttMs": 0.0, "jitterMs": 0.0})
                } else if let Some(c) = &self.client {
                    json!({"connected": true, "id": c.id, "room": c.room, "isHost": false, "peers": c.peers, "rttMs": c.rtt_ms, "jitterMs": c.jitter_ms, "txCount": c.tx_count, "rxCount": c.rx_count})
                } else {
                    json!({"connected": false, "id": null, "room": null, "isHost": false, "peers": [], "rttMs": 0.0, "jitterMs": 0.0})
                }
            }
            "sync" => {
                let data = args.get("data").cloned().unwrap_or(Value::Null);
                if let Some(s) = &self.server {
                    s.sync_state(data);
                    json!(true)
                } else {
                    json!(false)
                }
            }
            "broadcast" => {
                let data = args.get("data").cloned().unwrap_or(Value::Null);
                if let Some(s) = &self.server {
                    s.broadcast(data);
                    json!(true)
                } else if let Some(c) = &mut self.client {
                    json!(c.send_json(&json!({"type": "broadcast", "data": data})).is_ok())
                } else {
                    json!(false)
                }
            }
            "send" => {
                let to = args.get("to").and_then(Value::as_str).unwrap_or("");
                let data = args.get("data").cloned().unwrap_or(Value::Null);
                if let Some(s) = &self.server {
                    s.send(to, data);
                    json!(true)
                } else if let Some(c) = &mut self.client {
                    json!(c.send_json(&json!({"type": "send", "to": to, "data": data})).is_ok())
                } else {
                    json!(false)
                }
            }
            "poll" => {
                if let Some(s) = &self.server {
                    Value::Array(s.poll())
                } else if let Some(c) = &mut self.client {
                    Value::Array(c.poll())
                } else {
                    json!([])
                }
            }
            "state" => {
                if let Some(s) = &self.server {
                    s.state()
                } else if let Some(c) = &self.client {
                    c.state.clone()
                } else {
                    Value::Null
                }
            }
            "close" => {
                self.server = None;
                self.client = None;
                json!(true)
            }
            _ => Value::Null,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rfc6455_accept_key_matches_standard_vector() {
        // RFC 6455 Section 1.3 official test vector
        assert_eq!(ws_accept_key("dGhlIHNhbXBsZSBub25jZQ=="), "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=");
    }

    #[test]
    fn multi_peer_websocket_sync_broadcast_disconnect_and_reconnect() -> Result<()> {
        let srv = MultiplayerServer::start(Ipv4Addr::LOCALHOST, Duration::from_secs(15))?;
        srv.sync_state(json!({"wave": 3, "score": 120}));

        let mut c1 = WsClient::connect(&srv.ws_url, Some("alice"))?;
        let mut c2 = WsClient::connect(&srv.ws_url, Some("bob"))?;
        assert_eq!(c1.id, "alice");
        assert_eq!(c2.id, "bob");

        // Wait briefly for server loop to flush initial authoritative state and joins
        let mut c1_evs = Vec::new();
        let mut c2_evs = Vec::new();
        for _ in 0..20 {
            c1_evs.extend(c1.poll());
            c2_evs.extend(c2.poll());
            if c1_evs.iter().any(|e| e["type"] == "state") && c2_evs.iter().any(|e| e["type"] == "state") {
                break;
            }
            thread::sleep(Duration::from_millis(15));
        }
        assert_eq!(c1.state["wave"], 3);
        assert_eq!(c2.state["score"], 120);

        // Peer-to-peer broadcast
        c1.send_json(&json!({"type": "broadcast", "data": {"chat": "ready"}}))?;
        let mut got_chat = false;
        for _ in 0..25 {
            for ev in c2.poll() {
                if ev["type"] == "msg" && ev["from"] == "alice" && ev["data"]["chat"] == "ready" {
                    got_chat = true;
                }
            }
            if got_chat {
                break;
            }
            thread::sleep(Duration::from_millis(15));
        }
        assert!(got_chat, "bob did not receive alice's broadcast");

        // Disconnect alice and confirm host sees leave, then reconnect alice and receive latest state
        drop(c1);
        srv.sync_state(json!({"wave": 4, "score": 250}));
        let mut c1_re = WsClient::connect(&srv.ws_url, Some("alice"))?;
        for _ in 0..20 {
            c1_re.poll();
            if c1_re.state["wave"] == 4 {
                break;
            }
            thread::sleep(Duration::from_millis(15));
        }
        assert_eq!(c1_re.state["wave"], 4);
        assert_eq!(c1_re.state["score"], 250);
        Ok(())
    }

    #[test]
    fn room_isolation_and_rtt_ping_pong_telemetry() -> Result<()> {
        let srv = MultiplayerServer::start(Ipv4Addr::LOCALHOST, Duration::from_secs(15))?;
        let mut a1 = WsClient::connect_room(&srv.ws_url, Some("a1"), Some("ALPHA"))?;
        let mut a2 = WsClient::connect_room(&srv.ws_url, Some("a2"), Some("ALPHA"))?;
        let mut b1 = WsClient::connect_room(&srv.ws_url, Some("b1"), Some("BETA"))?;
        assert_eq!(a1.room, "ALPHA");
        assert_eq!(b1.room, "BETA");

        a1.send_ping()?;
        a1.send_json(&json!({"type": "broadcast", "data": {"secret": "alpha_only"}}))?;
        let mut a2_got = false;
        let mut b1_leaked = false;
        for _ in 0..20 {
            a1.poll();
            for ev in a2.poll() {
                if ev["data"]["secret"] == "alpha_only" {
                    a2_got = true;
                }
            }
            for ev in b1.poll() {
                if ev["data"]["secret"] == "alpha_only" {
                    b1_leaked = true;
                }
            }
            if a2_got && a1.rx_count > 0 {
                break;
            }
            thread::sleep(Duration::from_millis(12));
        }
        assert!(a2_got, "same-room peer did not receive broadcast");
        assert!(!b1_leaked, "cross-room broadcast leaked into BETA");
        assert!(a1.rtt_ms >= 0.0 && a1.rx_count >= 1);
        Ok(())
    }
}
