use arboard::Clipboard;
use notify_rust::Notification;

pub struct OsBridge {
    clipboard: Option<Clipboard>,
    clipboard_enabled: bool,
    notifications_enabled: bool,
    last_clipboard: Option<String>,
}

impl OsBridge {
    pub fn new(clipboard_enabled: bool, notifications_enabled: bool) -> Self {
        let (clipboard, last_clipboard) = if clipboard_enabled {
            Self::open_clipboard()
        } else {
            (None, None)
        };

        Self {
            clipboard,
            clipboard_enabled,
            notifications_enabled,
            last_clipboard,
        }
    }

    fn open_clipboard() -> (Option<Clipboard>, Option<String>) {
        match Clipboard::new() {
            Ok(mut cb) => {
                let initial = cb.get_text().ok();
                (Some(cb), initial)
            }
            Err(e) => {
                eprintln!("[braidwork] OS clipboard unavailable ({e}); sync disabled");
                (None, None)
            }
        }
    }

    pub fn set_clipboard_enabled(&mut self, enabled: bool) {
        self.clipboard_enabled = enabled;
        if enabled && self.clipboard.is_none() {
            let (cb, initial) = Self::open_clipboard();
            self.clipboard = cb;
            self.last_clipboard = initial;
        }
    }

    pub fn set_notifications_enabled(&mut self, enabled: bool) {
        self.notifications_enabled = enabled;
    }

    pub fn poll_local_clipboard(&mut self, max_bytes: usize) -> Option<String> {
        if !self.clipboard_enabled {
            return None;
        }
        let cb = self.clipboard.as_mut()?;
        let text = cb.get_text().ok()?;
        if text.is_empty() || text.len() > max_bytes {
            return None;
        }
        if self.last_clipboard.as_deref() == Some(text.as_str()) {
            return None;
        }
        self.last_clipboard = Some(text.clone());
        Some(text)
    }

    pub fn read_clipboard_now(&mut self, max_bytes: usize) -> Option<String> {
        if self.clipboard.is_none() {
            let (cb, initial) = Self::open_clipboard();
            self.clipboard = cb;
            self.last_clipboard = initial;
        }
        let cb = self.clipboard.as_mut()?;
        let text = cb.get_text().ok()?;
        if text.is_empty() || text.len() > max_bytes {
            return None;
        }
        self.last_clipboard = Some(text.clone());
        Some(text)
    }

    pub fn apply_remote_clipboard(&mut self, text: &str) {
        self.last_clipboard = Some(text.to_string());
        if !self.clipboard_enabled {
            return;
        }
        if let Some(cb) = self.clipboard.as_mut() {
            if let Err(e) = cb.set_text(text.to_owned()) {
                eprintln!("[braidwork] failed to set OS clipboard: {e}");
            }
        }
    }

    pub fn show_notification(&self, title: &str, body: &str) {
        if !self.notifications_enabled {
            return;
        }
        if let Err(e) = Notification::new()
            .appname("Braidwork")
            .summary(title)
            .body(body)
            .show()
        {
            eprintln!("[braidwork] desktop notification error: {e}");
        }
    }
}
