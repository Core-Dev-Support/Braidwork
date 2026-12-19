use arboard::Clipboard;
use notify_rust::Notification;

pub struct OsBridge {
    clipboard: Option<Clipboard>,
    notifications_enabled: bool,
    last_clipboard: Option<String>,
}

impl OsBridge {
    pub fn new(clipboard_enabled: bool, notifications_enabled: bool) -> Self {
        let (clipboard, last_clipboard) = if clipboard_enabled {
            match Clipboard::new() {
                Ok(mut cb) => {
                    let initial = cb.get_text().ok();
                    (Some(cb), initial)
                }
                Err(e) => {
                    eprintln!(
                        "[braidworkd] OS clipboard unavailable ({e}); clipboard sync disabled"
                    );
                    (None, None)
                }
            }
        } else {
            (None, None)
        };

        Self {
            clipboard,
            notifications_enabled,
            last_clipboard,
        }
    }

    pub fn poll_local_clipboard(&mut self, max_bytes: usize) -> Option<String> {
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

    pub fn apply_remote_clipboard(&mut self, text: &str) {
        self.last_clipboard = Some(text.to_string());
        if let Some(cb) = self.clipboard.as_mut() {
            if let Err(e) = cb.set_text(text.to_owned()) {
                eprintln!("[braidworkd] failed to set OS clipboard: {e}");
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
            eprintln!("[braidworkd] desktop notification error: {e}");
        }
    }
}
