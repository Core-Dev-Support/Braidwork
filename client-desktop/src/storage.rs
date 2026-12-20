use crate::backend::data_dir;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrustStatus {
    Untrusted,
    Trusted,
    Changed,
}

impl TrustStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Untrusted => "untrusted",
            Self::Trusted => "trusted",
            Self::Changed => "changed",
        }
    }
}

pub struct TrustStore {
    path: PathBuf,
    entries: HashMap<String, String>,
}

impl TrustStore {
    pub fn load() -> Self {
        let path = data_dir().join("trust.txt");
        let mut entries = HashMap::new();
        if let Ok(text) = fs::read_to_string(&path) {
            for line in text.lines() {
                if let Some((id, fp)) = line.split_once('=') {
                    let id = id.trim();
                    let fp = fp.trim();
                    if !id.is_empty() && !fp.is_empty() {
                        entries.insert(id.to_string(), fp.to_string());
                    }
                }
            }
        }
        Self { path, entries }
    }

    pub fn save(&self) {
        if let Some(parent) = self.path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let mut lines: Vec<String> = self
            .entries
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect();
        lines.sort();
        let _ = fs::write(&self.path, lines.join("\n"));
    }

    pub fn status(&self, device_id: &str, fingerprint: &str) -> TrustStatus {
        match self.entries.get(device_id) {
            None => TrustStatus::Untrusted,
            Some(saved) if saved == fingerprint => TrustStatus::Trusted,
            Some(_) => TrustStatus::Changed,
        }
    }

    pub fn trust(&mut self, device_id: &str, fingerprint: &str) {
        if device_id.is_empty() || fingerprint.is_empty() {
            return;
        }
        self.entries
            .insert(device_id.to_string(), fingerprint.to_string());
        self.save();
    }

    pub fn forget(&mut self, device_id: &str) {
        if self.entries.remove(device_id).is_some() {
            self.save();
        }
    }

    pub fn all(&self) -> &HashMap<String, String> {
        &self.entries
    }
}

#[derive(Clone, Debug)]
pub struct AppSettings {
    pub clipboard_sync: bool,
    pub desktop_notifications: bool,
    pub auto_connect_trusted: bool,
    pub downloads_dir: String,
}

impl AppSettings {
    pub fn load(default_downloads: &str) -> Self {
        let mut s = Self {
            clipboard_sync: true,
            desktop_notifications: true,
            auto_connect_trusted: true,
            downloads_dir: default_downloads.to_string(),
        };
        let path = settings_path();
        if let Ok(text) = fs::read_to_string(path) {
            for line in text.lines() {
                if let Some((k, v)) = line.split_once('=') {
                    let v = v.trim();
                    match k.trim() {
                        "clipboard_sync" => s.clipboard_sync = v != "false",
                        "desktop_notifications" => s.desktop_notifications = v != "false",
                        "auto_connect_trusted" => s.auto_connect_trusted = v != "false",
                        "downloads_dir" if !v.is_empty() => s.downloads_dir = v.to_string(),
                        _ => {}
                    }
                }
            }
        }
        s
    }

    pub fn save(&self) {
        let path = settings_path();
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let body = format!(
            "clipboard_sync={}\ndesktop_notifications={}\nauto_connect_trusted={}\ndownloads_dir={}\n",
            self.clipboard_sync,
            self.desktop_notifications,
            self.auto_connect_trusted,
            self.downloads_dir
        );
        let _ = fs::write(path, body);
    }
}

fn settings_path() -> PathBuf {
    data_dir().join("settings.ini")
}

#[cfg(target_os = "windows")]
pub fn is_autostart_enabled() -> bool {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    std::process::Command::new("reg")
        .args([
            "query",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
            "/v",
            "Braidwork",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

#[cfg(target_os = "windows")]
pub fn set_autostart(enabled: bool) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    if enabled {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let quoted = format!("\"{}\"", exe.to_string_lossy());
        let st = std::process::Command::new("reg")
            .args([
                "add",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                "/v",
                "Braidwork",
                "/t",
                "REG_SZ",
                "/d",
                &quoted,
                "/f",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| e.to_string())?;
        if st.status.success() {
            Ok(())
        } else {
            Err("Не удалось записать автозапуск в реестр".to_string())
        }
    } else {
        let _ = std::process::Command::new("reg")
            .args([
                "delete",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                "/v",
                "Braidwork",
                "/f",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
        Ok(())
    }
}

#[cfg(not(target_os = "windows"))]
pub fn is_autostart_enabled() -> bool {
    linux_autostart_path().exists()
}

#[cfg(not(target_os = "windows"))]
pub fn set_autostart(enabled: bool) -> Result<(), String> {
    let path = linux_autostart_path();
    if enabled {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let body = format!(
            "[Desktop Entry]\nType=Application\nName=Braidwork\nExec=\"{}\"\nX-GNOME-Autostart-enabled=true\n",
            exe.to_string_lossy()
        );
        fs::write(path, body).map_err(|e| e.to_string())
    } else {
        let _ = fs::remove_file(path);
        Ok(())
    }
}

#[cfg(not(target_os = "windows"))]
fn linux_autostart_path() -> PathBuf {
    let base = std::env::var("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
            PathBuf::from(home).join(".config")
        });
    base.join("autostart").join("braidwork.desktop")
}
