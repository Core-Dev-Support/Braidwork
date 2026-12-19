use crate::config;
use crate::ipc::{IpcCommand, IpcRequest};
use crate::os_bridge::OsBridge;
use braidwork_core::pb::{
    ClipboardContent, FileBlock, FileOffer, FileRequest, Hello, NotificationDismiss,
    NotificationPost,
};
use braidwork_core::transfer::ack::{
    build_completion_ack, build_file_request_batch, is_transfer_complete_ack,
};
use braidwork_core::transfer::chunk::DEFAULT_CHUNK_SIZE;
use braidwork_core::transfer::{BlockWriteResult, FileReceiver, FileSender};
use braidwork_core::{
    fl_clipboard_build, fl_heartbeat_build, fl_transport_conn_state, fl_transport_connect,
    fl_transport_free, fl_transport_lan_start, fl_transport_outbox_len, fl_transport_poll,
    fl_transport_port, fl_transport_send, fl_transport_stop, DeviceKeys, FlHandle, FlTransEvent,
    CLIPBOARD_MAX, DEVICE_KEYS_BLOB_LEN, FL_CONN_READY, FL_EV_CLOSED, FL_EV_CONNECTED,
    FL_EV_DISCOVERED, FL_EV_FRAME, FL_EV_INCOMING, FL_EV_NOTICE,
};
use prost::Message;
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const KIND_HEARTBEAT: u32 = 16;
const KIND_CLIPBOARD_CONTENT: u32 = 34;
const KIND_FILE_OFFER: u32 = 35;
const KIND_FILE_BLOCK: u32 = 36;
const KIND_FILE_REQUEST: u32 = 37;
const KIND_NOTIFICATION_POST: u32 = 48;
const KIND_NOTIFICATION_DISMISS: u32 = 49;

const OUTBOX_HIGH_WATER: usize = 512 * 1024;
const HEARTBEAT_INTERVAL: Duration = Duration::from_secs(5);
const PEER_STALE_TIMEOUT: Duration = Duration::from_secs(35);
const CLIPBOARD_POLL_INTERVAL: Duration = Duration::from_millis(500);

#[derive(Clone, Debug)]
struct PeerEntry {
    id_hex: String,
    name: String,
    platform: String,
    ipv4: [u8; 4],
    port: u16,
    conn: u64,
    connected: bool,
    last_seen: Instant,
}

struct IncomingTransfer {
    receiver: FileReceiver,
    file_name: String,
    peer_id: String,
}

struct OutgoingTransfer {
    sender: FileSender,
    file: File,
    offer_frame: Vec<u8>,
    peer_id: String,
    conn: u64,
    all_sent: bool,
    last_activity: Instant,
    last_probe: Instant,
    probes: u32,
}

pub struct DaemonEngine {
    handle: FlHandle,
    device_id_hex: String,
    name: String,
    lan_port: u16,
    downloads_dir: PathBuf,
    peers: HashMap<String, PeerEntry>,
    conn_to_peer: HashMap<u64, String>,
    incoming: HashMap<String, IncomingTransfer>,
    completed_incoming: HashSet<String>,
    outgoing: HashMap<String, OutgoingTransfer>,
    last_heartbeat: Instant,
    os_bridge: OsBridge,
    last_clipboard_poll: Instant,
}

impl DaemonEngine {
    pub fn start(
        name: String,
        requested_port: u16,
        clipboard_sync: bool,
        desktop_notifications: bool,
    ) -> Result<Self, String> {
        let keys = load_or_create_keys(&config::keys_path())?;
        let device_id_hex = to_hex(keys.device_id().as_bytes());
        let keys_blob = keys.export();

        let downloads_dir = config::downloads_dir();
        fs::create_dir_all(&downloads_dir)
            .map_err(|e| format!("failed to create downloads dir: {e}"))?;

        let platform = config::platform_label().as_bytes();
        let kind = b"desktop";
        let mut handle = FlHandle(0);
        let st = unsafe {
            fl_transport_lan_start(
                keys_blob.as_ptr(),
                keys_blob.len(),
                name.as_ptr(),
                name.len(),
                platform.as_ptr(),
                platform.len(),
                kind.as_ptr(),
                kind.len(),
                requested_port,
                &mut handle,
            )
        };
        if st != 0 {
            return Err(format!("fl_transport_lan_start failed with status {st}"));
        }

        let lan_port = fl_transport_port(handle);

        println!(
            "[braidworkd] started '{}' (id={}, platform={}, lan_port={}, downloads={})",
            name,
            &device_id_hex[..12],
            config::platform_label(),
            lan_port,
            downloads_dir.display()
        );

        Ok(Self {
            handle,
            device_id_hex,
            name,
            lan_port,
            downloads_dir,
            peers: HashMap::new(),
            conn_to_peer: HashMap::new(),
            incoming: HashMap::new(),
            completed_incoming: HashSet::new(),
            outgoing: HashMap::new(),
            last_heartbeat: Instant::now(),
            os_bridge: OsBridge::new(clipboard_sync, desktop_notifications),
            last_clipboard_poll: Instant::now(),
        })
    }

    pub fn run(&mut self, ipc_rx: mpsc::Receiver<IpcRequest>) {
        loop {
            while let Ok(req) = ipc_rx.try_recv() {
                let resp = self.handle_ipc(req.cmd);
                let _ = req.reply.send(resp);
            }

            self.poll_transport();
            self.pump_outgoing();
            self.tick_maintenance();
            self.poll_local_clipboard();

            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn handle_ipc(&mut self, cmd: IpcCommand) -> String {
        match cmd {
            IpcCommand::Ping => "OK braidworkd".to_string(),
            IpcCommand::Status => format!(
                "{{\"device_id\":\"{}\",\"name\":\"{}\",\"platform\":\"{}\",\"lan_port\":{},\"peers\":{},\"incoming\":{},\"outgoing\":{},\"downloads_dir\":\"{}\"}}",
                self.device_id_hex,
                escape_json(&self.name),
                config::platform_label(),
                self.lan_port,
                self.peers.len(),
                self.incoming.len(),
                self.outgoing.len(),
                escape_json(&self.downloads_dir.to_string_lossy())
            ),
            IpcCommand::Devices => {
                if self.peers.is_empty() {
                    return "no devices discovered".to_string();
                }
                let mut lines = Vec::new();
                for p in self.peers.values() {
                    lines.push(format!(
                        "{} | {} | {}.{}.{}.{}:{} | {} | {}",
                        p.id_hex,
                        p.name,
                        p.ipv4[0],
                        p.ipv4[1],
                        p.ipv4[2],
                        p.ipv4[3],
                        p.port,
                        if p.connected { "connected" } else { "discovered" },
                        p.platform
                    ));
                }
                lines.join("\n")
            }
            IpcCommand::Connect { ip, port } => match parse_ipv4(&ip) {
                Some(octets) => match self.connect_ip(octets, port) {
                    Ok(conn) => format!("OK connecting conn={conn} to {ip}:{port}"),
                    Err(e) => format!("ERR {e}"),
                },
                None => format!("ERR invalid IPv4: {ip}"),
            },
            IpcCommand::SendText { target, text } => {
                let Some((peer_id, conn)) = self.resolve_ready_target(&target) else {
                    return format!("ERR no ready connection for '{target}'");
                };
                let frame = match build_clipboard_frame(&text) {
                    Ok(f) => f,
                    Err(e) => return format!("ERR {e}"),
                };
                match self.send_raw(conn, &frame) {
                    Ok(()) => format!("OK sent {} bytes to {peer_id} (conn={conn})", text.len()),
                    Err(e) => format!("ERR {e}"),
                }
            }
            IpcCommand::SendFile { target, path } => match self.start_send_file(&target, &path) {
                Ok(tid_hex) => format!("OK started transfer {tid_hex} for '{path}'"),
                Err(e) => format!("ERR {e}"),
            },
        }
    }

    fn connect_ip(&mut self, ip: [u8; 4], port: u16) -> Result<u64, String> {
        let mut conn = FlHandle(0);
        let st = unsafe { fl_transport_connect(self.handle, ip.as_ptr(), port, &mut conn) };
        if st != 0 {
            return Err(format!("fl_transport_connect failed with status {st}"));
        }
        Ok(conn.0)
    }

    fn resolve_ready_target(&self, target: &str) -> Option<(String, u64)> {
        if let Some(p) = self.peers.get(target) {
            if p.connected && self.is_conn_ready(p.conn) {
                return Some((p.id_hex.clone(), p.conn));
            }
        }
        for p in self.peers.values() {
            let ip_str = format!("{}.{}.{}.{}", p.ipv4[0], p.ipv4[1], p.ipv4[2], p.ipv4[3]);
            if (p.id_hex.starts_with(target) || p.name == target || ip_str == target)
                && p.connected
                && self.is_conn_ready(p.conn)
            {
                return Some((p.id_hex.clone(), p.conn));
            }
        }
        None
    }

    fn is_conn_ready(&self, conn: u64) -> bool {
        is_conn_ready_handle(self.handle, conn)
    }

    fn send_raw(&self, conn: u64, frame: &[u8]) -> Result<(), String> {
        send_raw_handle(self.handle, conn, frame)
    }

    fn start_send_file(&mut self, target: &str, path_str: &str) -> Result<String, String> {
        let (peer_id, conn) = self
            .resolve_ready_target(target)
            .ok_or_else(|| format!("no ready connection for '{target}'"))?;

        let path = Path::new(path_str);
        let mut file = File::open(path).map_err(|e| format!("cannot open '{}': {e}", path_str))?;
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("file.bin")
            .to_string();

        let tid_bytes = make_transfer_id();
        let tid_hex = to_hex(&tid_bytes);

        let sender =
            FileSender::from_reader(tid_bytes, file_name.clone(), &mut file, DEFAULT_CHUNK_SIZE)
                .map_err(|e| format!("FileSender init error: {e}"))?;
        let offer = sender.build_offer();
        let offer_frame = encode_frame(KIND_FILE_OFFER as i32, &offer);

        self.send_raw(conn, &offer_frame)?;
        println!(
            "[braidworkd] -> FileOffer '{}' ({} bytes, {} chunks) to {}",
            file_name,
            sender.plan().total_size(),
            sender.plan().total_chunks(),
            &peer_id[..12.min(peer_id.len())]
        );

        let now = Instant::now();
        self.outgoing.insert(
            tid_hex.clone(),
            OutgoingTransfer {
                sender,
                file,
                offer_frame,
                peer_id,
                conn,
                all_sent: false,
                last_activity: now,
                last_probe: now,
                probes: 0,
            },
        );
        Ok(tid_hex)
    }

    fn poll_transport(&mut self) {
        let mut events = vec![FlTransEvent::default(); 64];
        let mut payloads = vec![0u8; 1024 * 1024];
        let mut count = 0usize;
        let mut used = 0usize;
        let st = unsafe {
            fl_transport_poll(
                self.handle,
                events.as_mut_ptr(),
                events.len(),
                payloads.as_mut_ptr(),
                payloads.len(),
                &mut count,
                &mut used,
            )
        };
        if st != 0 {
            return;
        }

        let now = Instant::now();
        for ev in events.into_iter().take(count) {
            let start = ev.payload_off as usize;
            let end = start + ev.payload_len as usize;
            let payload = &payloads[start..end];

            match ev.event_type {
                FL_EV_DISCOVERED => {
                    let mut id_bytes = [0u8; 32];
                    for (i, word) in ev.device_id.iter().enumerate() {
                        id_bytes[i * 4..(i + 1) * 4].copy_from_slice(&word.to_le_bytes());
                    }
                    let id_hex = to_hex(&id_bytes);
                    let (name, platform) = Hello::decode(payload)
                        .map(|h| {
                            let n = h
                                .identity
                                .as_ref()
                                .map(|i| i.display_name.clone())
                                .filter(|s| !s.is_empty())
                                .unwrap_or_else(|| id_hex[..8].to_string());
                            (n, h.platform)
                        })
                        .unwrap_or_else(|_| (id_hex[..8].to_string(), String::new()));

                    let entry = self
                        .peers
                        .entry(id_hex.clone())
                        .or_insert_with(|| PeerEntry {
                            id_hex: id_hex.clone(),
                            name: name.clone(),
                            platform: platform.clone(),
                            ipv4: ev.ipv4,
                            port: ev.port,
                            conn: 0,
                            connected: false,
                            last_seen: now,
                        });
                    entry.name = name;
                    if !platform.is_empty() {
                        entry.platform = platform;
                    }
                    entry.ipv4 = ev.ipv4;
                    entry.port = ev.port;
                    entry.last_seen = now;
                }
                FL_EV_INCOMING => {
                    println!(
                        "[braidworkd] incoming conn={} from {}.{}.{}.{}:{}",
                        ev.conn, ev.ipv4[0], ev.ipv4[1], ev.ipv4[2], ev.ipv4[3], ev.port
                    );
                }
                FL_EV_CONNECTED => {
                    let peer_id = self
                        .peers
                        .values_mut()
                        .find(|p| p.ipv4 == ev.ipv4)
                        .map(|p| {
                            p.conn = ev.conn;
                            p.connected = true;
                            p.last_seen = now;
                            p.id_hex.clone()
                        })
                        .unwrap_or_else(|| {
                            format!(
                                "{}.{}.{}.{}",
                                ev.ipv4[0], ev.ipv4[1], ev.ipv4[2], ev.ipv4[3]
                            )
                        });
                    self.conn_to_peer.insert(ev.conn, peer_id.clone());
                    println!(
                        "[braidworkd] connected conn={} peer={}",
                        ev.conn,
                        &peer_id[..12.min(peer_id.len())]
                    );
                    self.send_heartbeat(ev.conn);
                }
                FL_EV_CLOSED => {
                    if let Some(peer_id) = self.conn_to_peer.remove(&ev.conn) {
                        if let Some(p) = self.peers.get_mut(&peer_id) {
                            if p.conn == ev.conn {
                                p.conn = 0;
                                p.connected = false;
                            }
                        }
                    }
                }
                FL_EV_FRAME => {
                    self.handle_frame(ev.conn, ev.kind, payload, now);
                }
                FL_EV_NOTICE if ev.error != 0 => {
                    eprintln!("[braidworkd] notice err={}", ev.error);
                }
                _ => {}
            }
        }
    }

    fn handle_frame(&mut self, conn: u64, kind: u32, payload: &[u8], now: Instant) {
        let peer_id = self
            .conn_to_peer
            .get(&conn)
            .cloned()
            .unwrap_or_else(|| format!("conn-{conn}"));
        if let Some(p) = self.peers.get_mut(&peer_id) {
            p.last_seen = now;
        }

        match kind {
            KIND_HEARTBEAT => {}
            KIND_CLIPBOARD_CONTENT => {
                if let Ok(clip) = ClipboardContent::decode(payload) {
                    let text = String::from_utf8_lossy(&clip.content);
                    println!("[braidworkd] <- Clipboard from {}: {}", peer_id, text);
                    self.os_bridge.apply_remote_clipboard(&text);
                }
            }
            KIND_FILE_OFFER => {
                let Ok(offer) = FileOffer::decode(payload) else {
                    return;
                };
                let tid_hex = to_hex(&offer.transfer_id);
                if self.completed_incoming.contains(&tid_hex) {
                    let ack = build_completion_ack(&offer.transfer_id);
                    let _ = self.send_raw(conn, &encode_frame(KIND_FILE_REQUEST as i32, &ack));
                    return;
                }

                let safe_name = sanitize_filename(&offer.file_name);
                let part_path = self.downloads_dir.join(format!(".bw_{tid_hex}.part"));
                let state_path = self.downloads_dir.join(format!(".bw_{tid_hex}.state"));
                let dest_path = unique_dest_path(&self.downloads_dir, &safe_name);

                match FileReceiver::from_offer(
                    &offer,
                    part_path,
                    dest_path,
                    Some(state_path),
                    DEFAULT_CHUNK_SIZE,
                ) {
                    Ok(receiver) => {
                        let (req, _, _) = build_file_request_batch(
                            receiver.transfer_id(),
                            receiver.plan(),
                            receiver.bitmap(),
                            0,
                            1024,
                            None,
                        );
                        let _ = self.send_raw(conn, &encode_frame(KIND_FILE_REQUEST as i32, &req));
                        println!(
                            "[braidworkd] <- FileOffer '{}' ({} bytes) from {}",
                            safe_name, offer.total_size, peer_id
                        );
                        self.incoming.insert(
                            tid_hex,
                            IncomingTransfer {
                                receiver,
                                file_name: safe_name,
                                peer_id,
                            },
                        );
                    }
                    Err(e) => {
                        eprintln!(
                            "[braidworkd] FileReceiver init failed for '{}': {e}",
                            safe_name
                        );
                    }
                }
            }
            KIND_FILE_BLOCK => {
                let Ok(block) = FileBlock::decode(payload) else {
                    return;
                };
                let tid_hex = to_hex(&block.transfer_id);
                let Some(entry) = self.incoming.get_mut(&tid_hex) else {
                    return;
                };
                let peer_name = self
                    .peers
                    .get(&peer_id)
                    .map(|p| p.name.clone())
                    .unwrap_or_else(|| peer_id.clone());
                match entry.receiver.write_block(&block) {
                    Ok(BlockWriteResult::Complete) => {
                        let tid = entry.receiver.transfer_id().to_vec();
                        let fname = entry.file_name.clone();
                        match entry.receiver.finish_and_verify() {
                            Ok(final_path) => {
                                println!(
                                    "[braidworkd] <- File '{}' verified (BLAKE3) -> {}",
                                    fname,
                                    final_path.display()
                                );
                                self.os_bridge.show_notification(
                                    &format!("Файл получен · {peer_name}"),
                                    &fname,
                                );
                                self.completed_incoming.insert(tid_hex.clone());
                                self.incoming.remove(&tid_hex);
                                let ack = build_completion_ack(&tid);
                                let _ = self
                                    .send_raw(conn, &encode_frame(KIND_FILE_REQUEST as i32, &ack));
                            }
                            Err(e) => {
                                eprintln!("[braidworkd] verification failed for '{}': {e}", fname);
                                self.incoming.remove(&tid_hex);
                            }
                        }
                    }
                    Ok(_) => {}
                    Err(e) => {
                        eprintln!(
                            "[braidworkd] write_block failed from {}: {e}",
                            entry.peer_id
                        );
                    }
                }
            }
            KIND_FILE_REQUEST => {
                let Ok(req) = FileRequest::decode(payload) else {
                    return;
                };
                let tid_hex = to_hex(&req.transfer_id);
                let Some(out) = self.outgoing.get_mut(&tid_hex) else {
                    return;
                };
                out.last_activity = now;
                out.last_probe = now;
                if is_transfer_complete_ack(&req) {
                    println!(
                        "[braidworkd] -> Transfer '{}' completed (Positive ACK)",
                        out.sender.file_name()
                    );
                    self.outgoing.remove(&tid_hex);
                } else {
                    let _ = out.sender.handle_request(&req);
                    out.all_sent = false;
                }
            }
            KIND_NOTIFICATION_POST => {
                if let Ok(notif) = NotificationPost::decode(payload) {
                    let peer_name = self
                        .peers
                        .get(&peer_id)
                        .map(|p| p.name.as_str())
                        .unwrap_or(&peer_id);
                    let summary = if notif.title.is_empty() {
                        format!("{} · {}", notif.package_name, peer_name)
                    } else {
                        format!("{} · {}", notif.title, peer_name)
                    };
                    println!(
                        "[braidworkd] <- Notification from {} ({}): {} — {}",
                        peer_id, notif.package_name, notif.title, notif.body
                    );
                    self.os_bridge.show_notification(&summary, &notif.body);
                }
            }
            KIND_NOTIFICATION_DISMISS => {
                if let Ok(dismiss) = NotificationDismiss::decode(payload) {
                    println!(
                        "[braidworkd] <- Notification dismissed from {}: {}",
                        peer_id, dismiss.android_key
                    );
                }
            }
            _ => {}
        }
    }

    fn pump_outgoing(&mut self) {
        let now = Instant::now();
        let handle = self.handle;
        let mut finished = Vec::new();

        for (tid_hex, out) in &mut self.outgoing {
            if !is_conn_ready_handle(handle, out.conn) {
                if let Some(p) = self.peers.get(&out.peer_id) {
                    if p.connected && is_conn_ready_handle(handle, p.conn) {
                        out.conn = p.conn;
                        let _ = send_raw_handle(handle, out.conn, &out.offer_frame);
                    }
                }
                continue;
            }

            let mut outbox_len = 0usize;
            unsafe { fl_transport_outbox_len(handle, out.conn, &mut outbox_len) };
            while outbox_len < OUTBOX_HIGH_WATER {
                match out.sender.next_block(&mut out.file) {
                    Ok(Some(block)) => {
                        let frame = encode_frame(KIND_FILE_BLOCK as i32, &block);
                        if send_raw_handle(handle, out.conn, &frame).is_err() {
                            break;
                        }
                        out.last_activity = now;
                        out.last_probe = now;
                        unsafe { fl_transport_outbox_len(handle, out.conn, &mut outbox_len) };
                    }
                    Ok(None) => {
                        out.all_sent = true;
                        break;
                    }
                    Err(e) => {
                        eprintln!("[braidworkd] read block error: {e}");
                        finished.push(tid_hex.clone());
                        break;
                    }
                }
            }

            if out.all_sent
                && now.duration_since(out.last_activity) > Duration::from_secs(3)
                && now.duration_since(out.last_probe) > Duration::from_secs(2)
            {
                if out.probes >= 5 {
                    eprintln!(
                        "[braidworkd] transfer '{}' timed out waiting for Positive ACK",
                        out.sender.file_name()
                    );
                    finished.push(tid_hex.clone());
                } else {
                    out.probes += 1;
                    out.last_probe = now;
                    let _ = send_raw_handle(handle, out.conn, &out.offer_frame);
                }
            }
        }

        for tid_hex in finished {
            self.outgoing.remove(&tid_hex);
        }
    }

    fn tick_maintenance(&mut self) {
        let now = Instant::now();
        if now.duration_since(self.last_heartbeat) >= HEARTBEAT_INTERVAL {
            self.last_heartbeat = now;
            let conns: Vec<u64> = self.conn_to_peer.keys().copied().collect();
            for c in conns {
                if self.is_conn_ready(c) {
                    self.send_heartbeat(c);
                }
            }
            self.peers
                .retain(|_, p| p.connected || now.duration_since(p.last_seen) < PEER_STALE_TIMEOUT);
        }
    }

    fn poll_local_clipboard(&mut self) {
        let now = Instant::now();
        if now.duration_since(self.last_clipboard_poll) < CLIPBOARD_POLL_INTERVAL {
            return;
        }
        self.last_clipboard_poll = now;

        let Some(text) = self.os_bridge.poll_local_clipboard(CLIPBOARD_MAX) else {
            return;
        };
        let Ok(frame) = build_clipboard_frame(&text) else {
            return;
        };
        let conns: Vec<u64> = self.conn_to_peer.keys().copied().collect();
        let mut sent = 0usize;
        for conn in conns {
            if self.is_conn_ready(conn) && self.send_raw(conn, &frame).is_ok() {
                sent += 1;
            }
        }
        if sent > 0 {
            println!(
                "[braidworkd] -> Clipboard ({} bytes) broadcast to {} peer(s)",
                text.len(),
                sent
            );
        }
    }

    fn send_heartbeat(&self, conn: u64) {
        let mut buf = [0u8; 128];
        let mut len = 0usize;
        let unix_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        let st =
            unsafe { fl_heartbeat_build(unix_ms, u32::MAX, false, buf.as_mut_ptr(), &mut len) };
        if st == 0 {
            let _ = self.send_raw(conn, &buf[..len]);
        }
    }
}

impl Drop for DaemonEngine {
    fn drop(&mut self) {
        fl_transport_stop(self.handle);
        fl_transport_free(self.handle);
    }
}

fn build_clipboard_frame(text: &str) -> Result<Vec<u8>, String> {
    let mut buf = vec![0u8; CLIPBOARD_MAX + 512];
    let mut len = 0usize;
    let mime = b"text/plain";
    let st = unsafe {
        fl_clipboard_build(
            text.as_ptr(),
            text.len(),
            mime.as_ptr(),
            mime.len(),
            buf.as_mut_ptr(),
            &mut len,
        )
    };
    if st != 0 {
        return Err(format!("fl_clipboard_build failed: {st}"));
    }
    buf.truncate(len);
    Ok(buf)
}

fn is_conn_ready_handle(handle: FlHandle, conn: u64) -> bool {
    conn != 0 && fl_transport_conn_state(handle, conn) == FL_CONN_READY
}

fn send_raw_handle(handle: FlHandle, conn: u64, frame: &[u8]) -> Result<(), String> {
    let st = unsafe { fl_transport_send(handle, conn, frame.as_ptr(), frame.len()) };
    if st != 0 {
        Err(format!("fl_transport_send failed with status {st}"))
    } else {
        Ok(())
    }
}

fn load_or_create_keys(path: &Path) -> Result<DeviceKeys, String> {
    if path.exists() {
        let blob = fs::read(path).map_err(|e| format!("failed to read keys: {e}"))?;
        if blob.len() == DEVICE_KEYS_BLOB_LEN {
            return DeviceKeys::import(&blob).map_err(|e| format!("invalid keys file: {e}"));
        }
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("failed to create keys dir: {e}"))?;
    }
    let keys = DeviceKeys::generate();
    fs::write(path, keys.export()).map_err(|e| format!("failed to write keys: {e}"))?;
    Ok(keys)
}

fn encode_frame<M: Message>(kind: i32, body: &M) -> Vec<u8> {
    let body_bytes = body.encode_to_vec();
    let mut out = Vec::with_capacity(10 + body_bytes.len());
    out.extend_from_slice(&[0x42, 0x57, 1, kind as u8]);
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(body_bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(&body_bytes);
    out
}

fn make_transfer_id() -> Vec<u8> {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    nanos.to_le_bytes().to_vec()
}

fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn parse_ipv4(s: &str) -> Option<[u8; 4]> {
    let parts: Vec<&str> = s.split('.').collect();
    if parts.len() != 4 {
        return None;
    }
    Some([
        parts[0].parse().ok()?,
        parts[1].parse().ok()?,
        parts[2].parse().ok()?,
        parts[3].parse().ok()?,
    ])
}

fn sanitize_filename(name: &str) -> String {
    let base = Path::new(name)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("file.bin");
    let cleaned: String = base
        .chars()
        .map(|c| {
            if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                '_'
            } else {
                c
            }
        })
        .collect();
    if cleaned.is_empty() {
        "file.bin".to_string()
    } else {
        cleaned
    }
}

fn unique_dest_path(dir: &Path, name: &str) -> PathBuf {
    let candidate = dir.join(name);
    if !candidate.exists() {
        return candidate;
    }
    let path = Path::new(name);
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("file");
    let ext = path.extension().and_then(|s| s.to_str());
    for i in 1..1000 {
        let next_name = match ext {
            Some(e) => format!("{stem} ({i}).{e}"),
            None => format!("{stem} ({i})"),
        };
        let p = dir.join(next_name);
        if !p.exists() {
            return p;
        }
    }
    dir.join(format!("{stem}_dup"))
}

fn escape_json(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}
