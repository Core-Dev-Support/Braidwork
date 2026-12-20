use crate::os_bridge::OsBridge;
use crate::storage::{AppSettings, TrustStatus, TrustStore};
use braidwork_core::pb::{
    ClipboardContent, FileBlock, FileOffer, FileRequest, Heartbeat, Hello, NotificationDismiss,
    NotificationPost,
};
use braidwork_core::transfer::ack::{
    build_completion_ack, build_file_request_batch, is_transfer_complete_ack,
};
use braidwork_core::transfer::chunk::DEFAULT_CHUNK_SIZE;
use braidwork_core::transfer::{BlockWriteResult, FileReceiver, FileSender};
use braidwork_core::{
    fl_clipboard_build, fl_heartbeat_build, fl_transport_conn_close, fl_transport_conn_state,
    fl_transport_connect, fl_transport_free, fl_transport_lan_start, fl_transport_outbox_len,
    fl_transport_poll, fl_transport_port, fl_transport_send, fl_transport_stop, DeviceKeys,
    FlHandle, FlTransEvent, CLIPBOARD_MAX, DEVICE_KEYS_BLOB_LEN, FL_CONN_READY, FL_EV_CLOSED,
    FL_EV_CONNECTED, FL_EV_DISCOVERED, FL_EV_FRAME, FL_EV_INCOMING, FL_EV_NOTICE,
};
use prost::Message;
use std::collections::{HashMap, HashSet, VecDeque};
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const DEFAULT_LAN_PORT: u16 = 42424;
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
const PULSE_FRESH_WINDOW: Duration = Duration::from_secs(35);
const AUTO_CONNECT_COOLDOWN: Duration = Duration::from_secs(10);
const CLIPBOARD_POLL_INTERVAL: Duration = Duration::from_millis(500);
const HISTORY_LIMIT: usize = 40;
const TRAIL_LIMIT: usize = 12;

#[derive(Clone, Debug)]
pub struct PeerDto {
    pub id: String,
    pub name: String,
    pub platform: String,
    pub device_kind: String,
    pub core_version: String,
    pub fingerprint: String,
    pub trust_status: String,
    pub ip: String,
    pub port: u16,
    pub connected: bool,
    pub battery_percent: Option<u8>,
    pub charging: bool,
    pub pulse_ago_secs: Option<u64>,
    pub pulse_fresh: bool,
    pub trail: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct TrustedPeerDto {
    pub id: String,
    pub name: String,
    pub fingerprint: String,
    pub online: bool,
}

#[derive(Clone, Debug)]
pub struct TransferDto {
    pub id: String,
    pub file_name: String,
    pub peer_name: String,
    pub direction: String,
    pub progress: f32,
    pub total_bytes: u64,
    pub speed_bps: u64,
    pub status: String,
}

#[derive(Clone, Debug)]
pub struct ClipboardItemDto {
    pub from: String,
    pub text: String,
    pub time: String,
    pub outgoing: bool,
}

#[derive(Clone, Debug)]
pub struct NotificationDto {
    pub from: String,
    pub app: String,
    pub title: String,
    pub body: String,
    pub android_key: String,
    pub time: String,
}

#[derive(Clone, Debug)]
pub struct ActivityDto {
    pub kind: String,
    pub title: String,
    pub subtitle: String,
    pub time: String,
}

#[derive(Clone, Debug, Default)]
pub struct ShareStatsDto {
    pub clipboard_count: u64,
    pub files_count: u64,
    pub bytes_total: u64,
}

#[derive(Clone, Debug)]
pub struct AppSnapshot {
    pub device_id: String,
    pub fingerprint: String,
    pub name: String,
    pub platform: String,
    pub lan_port: u16,
    pub downloads_dir: String,
    pub core_version: String,
    pub peers: Vec<PeerDto>,
    pub trusted_devices: Vec<TrustedPeerDto>,
    pub transfers: Vec<TransferDto>,
    pub clipboard_history: Vec<ClipboardItemDto>,
    pub notifications: Vec<NotificationDto>,
    pub activity: Vec<ActivityDto>,
    pub stats: ShareStatsDto,
    pub clipboard_sync: bool,
    pub desktop_notifications: bool,
    pub auto_connect_trusted: bool,
    pub problem: String,
}

pub enum UiCommand {
    Connect {
        ip: String,
        port: u16,
    },
    DisconnectPeer {
        id: String,
    },
    TrustPeer {
        id: String,
        fingerprint: String,
    },
    ForgetPeer {
        id: String,
    },
    SendClipboard {
        target: String,
        text: String,
    },
    SendCurrentClipboard {
        target: String,
    },
    SendFile {
        target: String,
        path: String,
    },
    CancelTransfer {
        id: String,
    },
    DismissNotification {
        android_key: String,
    },
    SetDownloadsDir {
        path: String,
    },
    UpdateSettings {
        clipboard_sync: bool,
        desktop_notifications: bool,
        auto_connect_trusted: bool,
    },
}

pub struct DesktopBackend {
    pub snapshot: Arc<Mutex<AppSnapshot>>,
    pub tx: mpsc::Sender<UiCommand>,
}

impl DesktopBackend {
    pub fn start() -> Self {
        let name = default_device_name();
        let default_dl = default_downloads_dir().to_string_lossy().into_owned();
        let settings = AppSettings::load(&default_dl);
        let downloads_dir = PathBuf::from(&settings.downloads_dir);

        let initial = AppSnapshot {
            device_id: "вычисляется".to_string(),
            fingerprint: String::new(),
            name: name.clone(),
            platform: platform_label().to_string(),
            lan_port: 0,
            downloads_dir: settings.downloads_dir.clone(),
            core_version: env!("CARGO_PKG_VERSION").to_string(),
            peers: Vec::new(),
            trusted_devices: Vec::new(),
            transfers: Vec::new(),
            clipboard_history: Vec::new(),
            notifications: Vec::new(),
            activity: Vec::new(),
            stats: ShareStatsDto::default(),
            clipboard_sync: settings.clipboard_sync,
            desktop_notifications: settings.desktop_notifications,
            auto_connect_trusted: settings.auto_connect_trusted,
            problem: String::new(),
        };

        let snapshot = Arc::new(Mutex::new(initial));
        let snapshot_bg = Arc::clone(&snapshot);
        let (tx, rx) = mpsc::channel();

        std::thread::Builder::new()
            .name("bw-desktop-core".to_string())
            .spawn(
                move || match Engine::start(name, downloads_dir, settings, snapshot_bg.clone()) {
                    Ok(mut eng) => eng.run(rx),
                    Err(e) => {
                        if let Ok(mut s) = snapshot_bg.lock() {
                            s.problem = e;
                        }
                    }
                },
            )
            .ok();

        Self { snapshot, tx }
    }
}

struct PeerEntry {
    id: String,
    name: String,
    platform: String,
    device_kind: String,
    core_version: String,
    fingerprint: String,
    ipv4: [u8; 4],
    port: u16,
    conn: u64,
    connected: bool,
    last_seen: Instant,
    battery_percent: Option<u8>,
    charging: bool,
    last_pulse: Option<Instant>,
    last_auto_connect: Option<Instant>,
    trail: VecDeque<String>,
}

impl PeerEntry {
    fn log(&mut self, text: impl Into<String>) {
        let line = format!("{}  {}", clock_now(), text.into());
        self.trail.push_front(line);
        self.trail.truncate(TRAIL_LIMIT);
    }
}

struct IncomingTransfer {
    receiver: FileReceiver,
    file_name: String,
    peer_id: String,
    started_at: Instant,
}

struct OutgoingTransfer {
    sender: FileSender,
    file: File,
    offer_frame: Vec<u8>,
    peer_id: String,
    conn: u64,
    all_sent: bool,
    started_at: Instant,
    last_activity: Instant,
    last_probe: Instant,
    probes: u32,
}

struct Engine {
    handle: FlHandle,
    device_id: String,
    fingerprint: String,
    name: String,
    lan_port: u16,
    downloads_dir: PathBuf,
    snapshot: Arc<Mutex<AppSnapshot>>,
    trust_store: TrustStore,
    settings: AppSettings,
    peers: HashMap<String, PeerEntry>,
    conn_to_peer: HashMap<u64, String>,
    incoming: HashMap<String, IncomingTransfer>,
    completed_incoming: HashSet<String>,
    outgoing: HashMap<String, OutgoingTransfer>,
    finished_transfers: VecDeque<TransferDto>,
    clipboard_history: VecDeque<ClipboardItemDto>,
    notifications: VecDeque<NotificationDto>,
    activity: VecDeque<ActivityDto>,
    stats: ShareStatsDto,
    os_bridge: OsBridge,
    last_heartbeat: Instant,
    last_clipboard_poll: Instant,
    last_publish: Instant,
}

impl Engine {
    fn start(
        name: String,
        downloads_dir: PathBuf,
        settings: AppSettings,
        snapshot: Arc<Mutex<AppSnapshot>>,
    ) -> Result<Self, String> {
        let keys = load_or_create_keys(&keys_path())?;
        let device_id = keys.device_id().as_str().to_string();
        let fingerprint = keys.device_id().fingerprint();
        let keys_blob = keys.export();

        fs::create_dir_all(&downloads_dir)
            .map_err(|e| format!("Не удалось создать папку загрузок: {e}"))?;

        let platform = platform_label().as_bytes();
        let kind = b"laptop";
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
                DEFAULT_LAN_PORT,
                &mut handle,
            )
        };
        if st != 0 {
            return Err(format!("Ошибка запуска транспорта LAN (код {st})"));
        }

        let lan_port = fl_transport_port(handle);
        let now = Instant::now();
        let os_bridge = OsBridge::new(settings.clipboard_sync, settings.desktop_notifications);

        let mut engine = Self {
            handle,
            device_id,
            fingerprint,
            name,
            lan_port,
            downloads_dir,
            snapshot,
            trust_store: TrustStore::load(),
            settings,
            peers: HashMap::new(),
            conn_to_peer: HashMap::new(),
            incoming: HashMap::new(),
            completed_incoming: HashSet::new(),
            outgoing: HashMap::new(),
            finished_transfers: VecDeque::new(),
            clipboard_history: VecDeque::new(),
            notifications: VecDeque::new(),
            activity: VecDeque::new(),
            stats: ShareStatsDto::default(),
            os_bridge,
            last_heartbeat: now,
            last_clipboard_poll: now,
            last_publish: now,
        };
        engine.push_activity(
            "info",
            "Ядро запущено",
            format!("Порт LAN {lan_port} · ожидание устройств"),
        );
        engine.publish_snapshot();
        Ok(engine)
    }

    fn run(&mut self, rx: mpsc::Receiver<UiCommand>) {
        loop {
            let mut dirty = false;
            while let Ok(cmd) = rx.try_recv() {
                self.handle_command(cmd);
                dirty = true;
            }
            if self.poll_transport() {
                dirty = true;
            }
            if self.pump_outgoing() {
                dirty = true;
            }
            self.tick_maintenance();
            if self.poll_local_clipboard() {
                dirty = true;
            }
            if dirty || self.last_publish.elapsed() >= Duration::from_secs(1) {
                self.publish_snapshot();
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn handle_command(&mut self, cmd: UiCommand) {
        match cmd {
            UiCommand::Connect { ip, port } => {
                self.initiate_connect(&ip, port);
            }
            UiCommand::DisconnectPeer { id } => {
                let conn_opt = self.peers.get(&id).map(|p| p.conn).unwrap_or(0);
                if conn_opt != 0 {
                    fl_transport_conn_close(self.handle, conn_opt);
                    let name = self.peer_name(&id);
                    if let Some(p) = self.peers.get_mut(&id) {
                        p.connected = false;
                        p.conn = 0;
                        p.log("Отключено пользователем");
                    }
                    self.conn_to_peer.remove(&conn_opt);
                    self.push_activity("link", "Отключено", name);
                }
            }
            UiCommand::TrustPeer { id, fingerprint } => {
                self.trust_store.trust(&id, &fingerprint);
                let name = self.peer_name(&id);
                if let Some(p) = self.peers.get_mut(&id) {
                    p.log("Устройство сопряжено (в семье)");
                }
                self.push_activity("online", "Устройство сопряжено", name);
            }
            UiCommand::ForgetPeer { id } => {
                self.trust_store.forget(&id);
                let name = self.peer_name(&id);
                if let Some(p) = self.peers.get_mut(&id) {
                    p.log("Удалено из доверенных");
                }
                self.push_activity("info", "Доверие отозвано", name);
            }
            UiCommand::SendClipboard { target, text } => {
                self.send_clipboard_text(&target, text);
            }
            UiCommand::SendCurrentClipboard { target } => {
                if let Some(text) = self.os_bridge.read_clipboard_now(CLIPBOARD_MAX) {
                    self.send_clipboard_text(&target, text);
                } else {
                    self.push_activity(
                        "info",
                        "Буфер пуст",
                        "Нет текста для отправки".to_string(),
                    );
                }
            }
            UiCommand::SendFile { target, path } => {
                if let Err(e) = self.start_send_file(&target, &path) {
                    self.push_activity("error", "Ошибка отправки файла", e);
                }
            }
            UiCommand::CancelTransfer { id } => {
                if let Some(out) = self.outgoing.remove(&id) {
                    let pname = self.peer_name(&out.peer_id);
                    let fname = out.sender.file_name().to_string();
                    self.record_finished_transfer(
                        id,
                        fname.clone(),
                        pname,
                        "out",
                        out.sender.total_size(),
                        "cancelled",
                    );
                    self.push_activity("info", "Передача отменена", fname);
                } else if let Some(inc) = self.incoming.remove(&id) {
                    let pname = self.peer_name(&inc.peer_id);
                    let fname = inc.file_name.clone();
                    let total = inc.receiver.total_size();
                    self.record_finished_transfer(
                        id,
                        fname.clone(),
                        pname,
                        "in",
                        total,
                        "cancelled",
                    );
                    self.push_activity("info", "Приём отменён", fname);
                }
            }
            UiCommand::DismissNotification { android_key } => {
                self.notifications.retain(|n| n.android_key != android_key);
                let frame = encode_frame(
                    KIND_NOTIFICATION_DISMISS as i32,
                    &NotificationDismiss { android_key },
                );
                let conns: Vec<u64> = self.conn_to_peer.keys().copied().collect();
                for c in conns {
                    if self.is_conn_ready(c) {
                        let _ = self.send_raw(c, &frame);
                    }
                }
            }
            UiCommand::SetDownloadsDir { path } => {
                let pb = PathBuf::from(&path);
                if fs::create_dir_all(&pb).is_ok() {
                    self.downloads_dir = pb;
                    self.settings.downloads_dir = path.clone();
                    self.settings.save();
                    self.push_activity("info", "Папка загрузок обновлена", path);
                }
            }
            UiCommand::UpdateSettings {
                clipboard_sync,
                desktop_notifications,
                auto_connect_trusted,
            } => {
                self.settings.clipboard_sync = clipboard_sync;
                self.settings.desktop_notifications = desktop_notifications;
                self.settings.auto_connect_trusted = auto_connect_trusted;
                self.settings.save();
                self.os_bridge.set_clipboard_enabled(clipboard_sync);
                self.os_bridge
                    .set_notifications_enabled(desktop_notifications);
            }
        }
    }

    fn initiate_connect(&mut self, ip: &str, port: u16) {
        if let Some(octets) = parse_ipv4(ip) {
            let mut conn = FlHandle(0);
            let st =
                unsafe { fl_transport_connect(self.handle, octets.as_ptr(), port, &mut conn) };
            if st == 0 {
                self.push_activity("link", "Подключение", format!("Канал к {ip}:{port}"));
            } else {
                self.push_activity(
                    "error",
                    "Не удалось подключиться",
                    format!("{ip}:{port} · код {st}"),
                );
            }
        }
    }

    fn send_clipboard_text(&mut self, target: &str, text: String) {
        if text.is_empty() {
            return;
        }
        let Ok(frame) = build_clipboard_frame(&text) else {
            return;
        };
        let mut sent = 0usize;
        if target.is_empty() || target == "all" {
            let conns: Vec<u64> = self.conn_to_peer.keys().copied().collect();
            for conn in conns {
                if self.is_conn_ready(conn) && self.send_raw(conn, &frame).is_ok() {
                    sent += 1;
                }
            }
        } else if let Some((_, conn)) = self.resolve_ready_target(target) {
            if self.send_raw(conn, &frame).is_ok() {
                sent = 1;
            }
        }
        if sent > 0 {
            self.os_bridge.apply_remote_clipboard(&text);
            self.record_clipboard("Вы", text, true);
            self.push_activity(
                "clipboard",
                "Буфер отправлен",
                format!("Доставлено на {sent} устр."),
            );
        }
    }

    fn resolve_ready_target(&self, target: &str) -> Option<(String, u64)> {
        if let Some(p) = self.peers.get(target) {
            if p.connected && self.is_conn_ready(p.conn) {
                return Some((p.id.clone(), p.conn));
            }
        }
        self.peers
            .values()
            .find(|p| {
                let ip_str = format!("{}.{}.{}.{}", p.ipv4[0], p.ipv4[1], p.ipv4[2], p.ipv4[3]);
                (p.id == target || p.name == target || ip_str == target)
                    && p.connected
                    && self.is_conn_ready(p.conn)
            })
            .map(|p| (p.id.clone(), p.conn))
    }

    fn start_send_file(&mut self, target: &str, path_str: &str) -> Result<(), String> {
        let (peer_id, conn) = if target.is_empty() || target == "all" {
            self.peers
                .values()
                .find(|p| p.connected && self.is_conn_ready(p.conn))
                .map(|p| (p.id.clone(), p.conn))
        } else {
            self.resolve_ready_target(target)
        }
        .ok_or_else(|| "Нет подключённого устройства".to_string())?;

        let path = Path::new(path_str);
        let mut file = File::open(path).map_err(|e| format!("Не удалось открыть файл: {e}"))?;
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("file.bin")
            .to_string();

        let tid_bytes = make_transfer_id();
        let tid_hex = to_hex(&tid_bytes);

        let sender =
            FileSender::from_reader(tid_bytes, file_name.clone(), &mut file, DEFAULT_CHUNK_SIZE)
                .map_err(|e| format!("Ошибка подготовки файла: {e}"))?;
        let offer = sender.build_offer();
        let offer_frame = encode_frame(KIND_FILE_OFFER as i32, &offer);
        self.send_raw(conn, &offer_frame)?;

        let peer_name = self.peer_name(&peer_id);
        if let Some(p) = self.peers.get_mut(&peer_id) {
            p.log(format!("Отправка файла: {file_name}"));
        }
        self.push_activity(
            "file",
            "Отправка файла",
            format!("{file_name} → {peer_name}"),
        );

        let now = Instant::now();
        self.outgoing.insert(
            tid_hex,
            OutgoingTransfer {
                sender,
                file,
                offer_frame,
                peer_id,
                conn,
                all_sent: false,
                started_at: now,
                last_activity: now,
                last_probe: now,
                probes: 0,
            },
        );
        Ok(())
    }

    fn poll_transport(&mut self) -> bool {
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
        if st != 0 || count == 0 {
            return false;
        }

        let now = Instant::now();
        for ev in events.into_iter().take(count) {
            let start = ev.payload_off as usize;
            let end = start + ev.payload_len as usize;
            let payload = &payloads[start..end];

            match ev.event_type {
                FL_EV_DISCOVERED => {
                    let id = decode_device_id(&ev.device_id);
                    let fp = fingerprint_from_id(&id);
                    let (name, platform, kind, core_ver) = Hello::decode(payload)
                        .map(|h| {
                            let n = h
                                .identity
                                .as_ref()
                                .map(|i| i.display_name.clone())
                                .filter(|s| !s.is_empty())
                                .unwrap_or_else(|| short_id(&id));
                            (n, h.platform, h.device_kind, h.core_version)
                        })
                        .unwrap_or_else(|_| {
                            (short_id(&id), String::new(), String::new(), String::new())
                        });

                    let is_new = !self.peers.contains_key(&id);
                    let entry = self.peers.entry(id.clone()).or_insert_with(|| PeerEntry {
                        id: id.clone(),
                        name: name.clone(),
                        platform: platform.clone(),
                        device_kind: kind.clone(),
                        core_version: core_ver.clone(),
                        fingerprint: fp.clone(),
                        ipv4: ev.ipv4,
                        port: ev.port,
                        conn: 0,
                        connected: false,
                        last_seen: now,
                        battery_percent: None,
                        charging: false,
                        last_pulse: None,
                        last_auto_connect: None,
                        trail: VecDeque::new(),
                    });
                    if is_new {
                        entry.log(format!(
                            "Найдено на {}.{}.{}.{}:{}",
                            ev.ipv4[0], ev.ipv4[1], ev.ipv4[2], ev.ipv4[3], ev.port
                        ));
                    }
                    entry.name = name;
                    if !platform.is_empty() {
                        entry.platform = platform;
                    }
                    if !kind.is_empty() {
                        entry.device_kind = kind;
                    }
                    if !core_ver.is_empty() {
                        entry.core_version = core_ver;
                    }
                    entry.fingerprint = fp.clone();
                    entry.ipv4 = ev.ipv4;
                    entry.port = ev.port;
                    entry.last_seen = now;

                    let should_auto = self.settings.auto_connect_trusted
                        && !entry.connected
                        && self.trust_store.status(&id, &fp) == TrustStatus::Trusted
                        && entry
                            .last_auto_connect
                            .is_none_or(|t| now.duration_since(t) >= AUTO_CONNECT_COOLDOWN);
                    if should_auto {
                        entry.last_auto_connect = Some(now);
                        let ip = format!(
                            "{}.{}.{}.{}",
                            ev.ipv4[0], ev.ipv4[1], ev.ipv4[2], ev.ipv4[3]
                        );
                        entry.log("Автоподключение к доверенному");
                        self.initiate_connect(&ip, ev.port);
                    }
                }
                FL_EV_INCOMING => {
                    self.push_activity(
                        "link",
                        "Входящее соединение",
                        format!(
                            "{}.{}.{}.{}:{}",
                            ev.ipv4[0], ev.ipv4[1], ev.ipv4[2], ev.ipv4[3], ev.port
                        ),
                    );
                }
                FL_EV_CONNECTED => {
                    let (peer_id, peer_name) = self
                        .peers
                        .values_mut()
                        .find(|p| p.ipv4 == ev.ipv4)
                        .map(|p| {
                            p.conn = ev.conn;
                            p.connected = true;
                            p.last_seen = now;
                            p.log("Рукопожатие Noise XX пройдено");
                            (p.id.clone(), p.name.clone())
                        })
                        .unwrap_or_else(|| {
                            let ip = format!(
                                "{}.{}.{}.{}",
                                ev.ipv4[0], ev.ipv4[1], ev.ipv4[2], ev.ipv4[3]
                            );
                            (ip.clone(), ip)
                        });
                    self.conn_to_peer.insert(ev.conn, peer_id);
                    self.push_activity("online", "На связи", peer_name);
                    self.send_heartbeat(ev.conn);
                }
                FL_EV_CLOSED => {
                    if let Some(peer_id) = self.conn_to_peer.remove(&ev.conn) {
                        let name = self.peer_name(&peer_id);
                        if let Some(p) = self.peers.get_mut(&peer_id) {
                            if p.conn == ev.conn {
                                p.conn = 0;
                                p.connected = false;
                                p.log("Канал закрыт");
                            }
                        }
                        self.push_activity("link", "Канал закрыт", name);
                    }
                }
                FL_EV_FRAME => {
                    self.handle_frame(ev.conn, ev.kind, payload, now);
                }
                FL_EV_NOTICE if ev.error != 0 => {}
                _ => {}
            }
        }
        true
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
        let peer_name = self.peer_name(&peer_id);

        match kind {
            KIND_HEARTBEAT => {
                if let Ok(hb) = Heartbeat::decode(payload) {
                    if let Some(p) = self.peers.get_mut(&peer_id) {
                        p.last_pulse = Some(now);
                        if hb.battery_percent <= 100 {
                            p.battery_percent = Some(hb.battery_percent as u8);
                            p.charging = hb.charging;
                        }
                    }
                }
            }
            KIND_CLIPBOARD_CONTENT => {
                if let Ok(clip) = ClipboardContent::decode(payload) {
                    let text = String::from_utf8_lossy(&clip.content).into_owned();
                    self.os_bridge.apply_remote_clipboard(&text);
                    self.record_clipboard(&peer_name, text.clone(), false);
                    if let Some(p) = self.peers.get_mut(&peer_id) {
                        p.log("Получен буфер обмена");
                    }
                    self.push_activity("clipboard", "Буфер получен", format!("от {peer_name}"));
                    self.os_bridge
                        .show_notification(&format!("Буфер от {peer_name}"), &text);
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

                if let Ok(receiver) = FileReceiver::from_offer(
                    &offer,
                    part_path,
                    dest_path,
                    Some(state_path),
                    DEFAULT_CHUNK_SIZE,
                ) {
                    let (req, _, _) = build_file_request_batch(
                        receiver.transfer_id(),
                        receiver.plan(),
                        receiver.bitmap(),
                        0,
                        1024,
                        None,
                    );
                    let _ = self.send_raw(conn, &encode_frame(KIND_FILE_REQUEST as i32, &req));
                    if let Some(p) = self.peers.get_mut(&peer_id) {
                        p.log(format!("Приём файла: {safe_name}"));
                    }
                    self.incoming.insert(
                        tid_hex,
                        IncomingTransfer {
                            receiver,
                            file_name: safe_name,
                            peer_id,
                            started_at: now,
                        },
                    );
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
                if let Ok(BlockWriteResult::Complete) = entry.receiver.write_block(&block) {
                    let tid = entry.receiver.transfer_id().to_vec();
                    let fname = entry.file_name.clone();
                    let total = entry.receiver.total_size();
                    if entry.receiver.finish_and_verify().is_ok() {
                        self.stats.files_count += 1;
                        self.stats.bytes_total = self.stats.bytes_total.saturating_add(total);
                        self.record_finished_transfer(
                            tid_hex.clone(),
                            fname.clone(),
                            peer_name.clone(),
                            "in",
                            total,
                            "done",
                        );
                        if let Some(p) = self.peers.get_mut(&peer_id) {
                            p.log(format!("Файл получен: {fname}"));
                        }
                        self.push_activity(
                            "file",
                            "Файл получен",
                            format!("{fname} · от {peer_name}"),
                        );
                        self.os_bridge
                            .show_notification(&format!("Файл получен · {peer_name}"), &fname);
                        self.completed_incoming.insert(tid_hex.clone());
                        self.incoming.remove(&tid_hex);
                        let ack = build_completion_ack(&tid);
                        let _ = self.send_raw(conn, &encode_frame(KIND_FILE_REQUEST as i32, &ack));
                    } else {
                        self.record_finished_transfer(
                            tid_hex.clone(),
                            fname,
                            peer_name,
                            "in",
                            total,
                            "error",
                        );
                        self.incoming.remove(&tid_hex);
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
                    let fname = out.sender.file_name().to_string();
                    let total = out.sender.total_size();
                    let out_pid = out.peer_id.clone();
                    let p_name = self
                        .peers
                        .get(&out_pid)
                        .map(|p| p.name.clone())
                        .unwrap_or_else(|| short_id(&out_pid));
                    self.stats.files_count += 1;
                    self.stats.bytes_total = self.stats.bytes_total.saturating_add(total);
                    self.record_finished_transfer(
                        tid_hex.clone(),
                        fname.clone(),
                        p_name.clone(),
                        "out",
                        total,
                        "done",
                    );
                    if let Some(p) = self.peers.get_mut(&out_pid) {
                        p.log(format!("Файл доставлен: {fname}"));
                    }
                    self.push_activity("file", "Файл доставлен", format!("{fname} → {p_name}"));
                    self.outgoing.remove(&tid_hex);
                } else {
                    let _ = out.sender.handle_request(&req);
                    out.all_sent = false;
                }
            }
            KIND_NOTIFICATION_POST => {
                if let Ok(notif) = NotificationPost::decode(payload) {
                    let title = if notif.title.is_empty() {
                        notif.package_name.clone()
                    } else {
                        notif.title.clone()
                    };
                    let summary = format!("{title} · {peer_name}");
                    self.os_bridge.show_notification(&summary, &notif.body);
                    self.notifications.push_front(NotificationDto {
                        from: peer_name.clone(),
                        app: notif.package_name,
                        title,
                        body: notif.body,
                        android_key: notif.android_key,
                        time: clock_now(),
                    });
                    self.notifications.truncate(HISTORY_LIMIT);
                    self.push_activity("notif", "Уведомление", format!("от {peer_name}"));
                }
            }
            KIND_NOTIFICATION_DISMISS => {
                if let Ok(dismiss) = NotificationDismiss::decode(payload) {
                    self.notifications
                        .retain(|n| n.android_key != dismiss.android_key);
                }
            }
            _ => {}
        }
    }

    fn pump_outgoing(&mut self) -> bool {
        let now = Instant::now();
        let handle = self.handle;
        let mut finished = Vec::new();
        let mut changed = false;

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
                        changed = true;
                        unsafe { fl_transport_outbox_len(handle, out.conn, &mut outbox_len) };
                    }
                    Ok(None) => {
                        out.all_sent = true;
                        break;
                    }
                    Err(_) => {
                        finished.push((
                            tid_hex.clone(),
                            out.sender.file_name().to_string(),
                            out.peer_id.clone(),
                            out.sender.total_size(),
                        ));
                        break;
                    }
                }
            }

            if out.all_sent
                && now.duration_since(out.last_activity) > Duration::from_secs(3)
                && now.duration_since(out.last_probe) > Duration::from_secs(2)
            {
                if out.probes >= 5 {
                    finished.push((
                        tid_hex.clone(),
                        out.sender.file_name().to_string(),
                        out.peer_id.clone(),
                        out.sender.total_size(),
                    ));
                } else {
                    out.probes += 1;
                    out.last_probe = now;
                    let _ = send_raw_handle(handle, out.conn, &out.offer_frame);
                }
            }
        }

        for (tid_hex, fname, pid, total) in finished {
            let pname = self.peer_name(&pid);
            self.record_finished_transfer(tid_hex.clone(), fname, pname, "out", total, "error");
            self.outgoing.remove(&tid_hex);
            changed = true;
        }
        changed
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

    fn poll_local_clipboard(&mut self) -> bool {
        let now = Instant::now();
        if now.duration_since(self.last_clipboard_poll) < CLIPBOARD_POLL_INTERVAL {
            return false;
        }
        self.last_clipboard_poll = now;

        let Some(text) = self.os_bridge.poll_local_clipboard(CLIPBOARD_MAX) else {
            return false;
        };
        let Ok(frame) = build_clipboard_frame(&text) else {
            return false;
        };
        let conns: Vec<u64> = self.conn_to_peer.keys().copied().collect();
        let mut sent = 0usize;
        for conn in conns {
            if self.is_conn_ready(conn) && self.send_raw(conn, &frame).is_ok() {
                sent += 1;
            }
        }
        if sent > 0 {
            self.record_clipboard("Вы", text, true);
            self.push_activity(
                "clipboard",
                "Буфер синхронизирован",
                format!("Отправлено на {sent} устр."),
            );
            return true;
        }
        false
    }

    fn publish_snapshot(&mut self) {
        let now = Instant::now();
        self.last_publish = now;

        let mut peers: Vec<PeerDto> = self
            .peers
            .values()
            .map(|p| {
                let pulse_ago_secs = p.last_pulse.map(|t| now.duration_since(t).as_secs());
                let pulse_fresh = p
                    .last_pulse
                    .is_some_and(|t| now.duration_since(t) < PULSE_FRESH_WINDOW);
                let trust_status = self
                    .trust_store
                    .status(&p.id, &p.fingerprint)
                    .as_str()
                    .to_string();
                PeerDto {
                    id: p.id.clone(),
                    name: p.name.clone(),
                    platform: p.platform.clone(),
                    device_kind: p.device_kind.clone(),
                    core_version: p.core_version.clone(),
                    fingerprint: p.fingerprint.clone(),
                    trust_status,
                    ip: format!("{}.{}.{}.{}", p.ipv4[0], p.ipv4[1], p.ipv4[2], p.ipv4[3]),
                    port: p.port,
                    connected: p.connected,
                    battery_percent: p.battery_percent,
                    charging: p.charging,
                    pulse_ago_secs,
                    pulse_fresh,
                    trail: p.trail.iter().cloned().collect(),
                }
            })
            .collect();
        peers.sort_by(|a, b| {
            b.connected
                .cmp(&a.connected)
                .then_with(|| a.name.cmp(&b.name))
        });

        let mut trusted_devices: Vec<TrustedPeerDto> = self
            .trust_store
            .all()
            .iter()
            .map(|(id, fp)| {
                let live = self.peers.get(id);
                TrustedPeerDto {
                    id: id.clone(),
                    name: live.map(|p| p.name.clone()).unwrap_or_else(|| short_id(id)),
                    fingerprint: fp.clone(),
                    online: live.is_some_and(|p| p.connected),
                }
            })
            .collect();
        trusted_devices.sort_by(|a, b| b.online.cmp(&a.online).then_with(|| a.name.cmp(&b.name)));

        let mut transfers = Vec::new();
        for (tid, out) in &self.outgoing {
            let (sent, total, frac) = out.sender.progress();
            let elapsed = now.duration_since(out.started_at).as_secs_f64().max(0.05);
            let speed_bps = (sent as f64 / elapsed) as u64;
            transfers.push(TransferDto {
                id: tid.clone(),
                file_name: out.sender.file_name().to_string(),
                peer_name: self.peer_name(&out.peer_id),
                direction: "out".to_string(),
                progress: frac,
                total_bytes: total,
                speed_bps,
                status: if out.all_sent { "verifying" } else { "active" }.to_string(),
            });
        }
        for (tid, inc) in &self.incoming {
            let total_chunks = inc.receiver.plan().total_chunks().max(1);
            let got_chunks = inc.receiver.received_chunks_count();
            let frac = (got_chunks as f32 / total_chunks as f32).clamp(0.0, 1.0);
            let got_bytes = (inc.receiver.total_size() as f64 * frac as f64) as u64;
            let elapsed = now.duration_since(inc.started_at).as_secs_f64().max(0.05);
            let speed_bps = (got_bytes as f64 / elapsed) as u64;
            transfers.push(TransferDto {
                id: tid.clone(),
                file_name: inc.file_name.clone(),
                peer_name: self.peer_name(&inc.peer_id),
                direction: "in".to_string(),
                progress: frac,
                total_bytes: inc.receiver.total_size(),
                speed_bps,
                status: "active".to_string(),
            });
        }
        transfers.extend(self.finished_transfers.iter().cloned());

        if let Ok(mut s) = self.snapshot.lock() {
            s.device_id = self.device_id.clone();
            s.fingerprint = self.fingerprint.clone();
            s.name = self.name.clone();
            s.lan_port = self.lan_port;
            s.downloads_dir = self.downloads_dir.to_string_lossy().into_owned();
            s.peers = peers;
            s.trusted_devices = trusted_devices;
            s.transfers = transfers;
            s.clipboard_history = self.clipboard_history.iter().cloned().collect();
            s.notifications = self.notifications.iter().cloned().collect();
            s.activity = self.activity.iter().cloned().collect();
            s.stats = self.stats.clone();
            s.clipboard_sync = self.settings.clipboard_sync;
            s.desktop_notifications = self.settings.desktop_notifications;
            s.auto_connect_trusted = self.settings.auto_connect_trusted;
        }
    }

    fn record_clipboard(&mut self, from: &str, text: String, outgoing: bool) {
        self.stats.clipboard_count += 1;
        self.stats.bytes_total = self.stats.bytes_total.saturating_add(text.len() as u64);
        self.clipboard_history.push_front(ClipboardItemDto {
            from: from.to_string(),
            text,
            time: clock_now(),
            outgoing,
        });
        self.clipboard_history.truncate(HISTORY_LIMIT);
    }

    fn record_finished_transfer(
        &mut self,
        id: String,
        file_name: String,
        peer_name: String,
        direction: &str,
        total_bytes: u64,
        status: &str,
    ) {
        self.finished_transfers.push_front(TransferDto {
            id,
            file_name,
            peer_name,
            direction: direction.to_string(),
            progress: if status == "done" { 1.0 } else { 0.0 },
            total_bytes,
            speed_bps: 0,
            status: status.to_string(),
        });
        self.finished_transfers.truncate(20);
    }

    fn push_activity(&mut self, kind: &str, title: &str, subtitle: String) {
        self.activity.push_front(ActivityDto {
            kind: kind.to_string(),
            title: title.to_string(),
            subtitle,
            time: clock_now(),
        });
        self.activity.truncate(20);
    }

    fn peer_name(&self, peer_id: &str) -> String {
        self.peers
            .get(peer_id)
            .map(|p| p.name.clone())
            .unwrap_or_else(|| short_id(peer_id))
    }

    fn is_conn_ready(&self, conn: u64) -> bool {
        is_conn_ready_handle(self.handle, conn)
    }

    fn send_raw(&self, conn: u64, frame: &[u8]) -> Result<(), String> {
        send_raw_handle(self.handle, conn, frame)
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

impl Drop for Engine {
    fn drop(&mut self) {
        fl_transport_stop(self.handle);
        fl_transport_free(self.handle);
    }
}

fn platform_label() -> &'static str {
    if cfg!(target_os = "windows") {
        "Windows"
    } else if cfg!(target_os = "linux") {
        "Linux"
    } else {
        "Desktop"
    }
}

fn default_device_name() -> String {
    std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_else(|_| "Braidwork Desktop".to_string())
}

pub fn data_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Ok(appdata) = std::env::var("APPDATA") {
            return PathBuf::from(appdata).join("Braidwork");
        }
    }
    if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
        return PathBuf::from(xdg).join("braidwork");
    }
    if let Ok(home) = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")) {
        return PathBuf::from(home)
            .join(".local")
            .join("share")
            .join("braidwork");
    }
    PathBuf::from(".braidwork")
}

fn default_downloads_dir() -> PathBuf {
    if let Ok(home) = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")) {
        return PathBuf::from(home).join("Downloads").join("Braidwork");
    }
    data_dir().join("Downloads")
}

fn keys_path() -> PathBuf {
    data_dir().join("device.keys")
}

fn load_or_create_keys(path: &Path) -> Result<DeviceKeys, String> {
    if path.exists() {
        let blob = fs::read(path).map_err(|e| format!("Не удалось прочитать ключи: {e}"))?;
        if blob.len() == DEVICE_KEYS_BLOB_LEN {
            return DeviceKeys::import(&blob).map_err(|e| format!("Повреждённый файл ключей: {e}"));
        }
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Не удалось создать папку ключей: {e}"))?;
    }
    let keys = DeviceKeys::generate();
    fs::write(path, keys.export()).map_err(|e| format!("Не удалось сохранить ключи: {e}"))?;
    Ok(keys)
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

fn encode_frame<M: Message>(kind: i32, body: &M) -> Vec<u8> {
    let body_bytes = body.encode_to_vec();
    let mut out = Vec::with_capacity(10 + body_bytes.len());
    out.extend_from_slice(&[0x42, 0x57, 1, kind as u8]);
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(body_bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(&body_bytes);
    out
}

fn decode_device_id(words: &[u32; 8]) -> String {
    let mut bytes = [0u8; 32];
    for (i, w) in words.iter().enumerate() {
        bytes[i * 4..(i + 1) * 4].copy_from_slice(&w.to_le_bytes());
    }
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    if let Ok(s) = std::str::from_utf8(&bytes[..end]) {
        if !s.is_empty() && s.is_ascii() {
            return s.to_string();
        }
    }
    to_hex(&bytes)
}

fn fingerprint_from_id(id: &str) -> String {
    let mut out = String::with_capacity(19);
    for (i, c) in id.chars().take(16).enumerate() {
        if i > 0 && i % 4 == 0 {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

fn short_id(id: &str) -> String {
    id.chars().take(8).collect()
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

fn clock_now() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let h = (secs / 3600) % 24;
    let m = (secs / 60) % 60;
    format!("{h:02}:{m:02}")
}
