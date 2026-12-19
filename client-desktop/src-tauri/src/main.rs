#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod backend;
mod os_bridge;

use backend::{AppSnapshot, DesktopBackend, UiCommand};
use tauri::State;

#[tauri::command]
fn get_snapshot(state: State<'_, DesktopBackend>) -> AppSnapshot {
    state
        .snapshot
        .lock()
        .map(|s| s.clone())
        .unwrap_or_else(|e| e.into_inner().clone())
}

#[tauri::command]
fn connect_peer(state: State<'_, DesktopBackend>, ip: String, port: u16) -> Result<(), String> {
    state
        .tx
        .send(UiCommand::Connect { ip, port })
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn send_clipboard(
    state: State<'_, DesktopBackend>,
    target: String,
    text: String,
) -> Result<(), String> {
    state
        .tx
        .send(UiCommand::SendClipboard { target, text })
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn pick_and_send_file(
    state: State<'_, DesktopBackend>,
    target: String,
) -> Result<bool, String> {
    let tx = state.tx.clone();
    let picked = tauri::async_runtime::spawn_blocking(|| rfd::FileDialog::new().pick_file())
        .await
        .map_err(|e| e.to_string())?;
    let Some(path) = picked else {
        return Ok(false);
    };
    tx.send(UiCommand::SendFile {
        target,
        path: path.to_string_lossy().into_owned(),
    })
    .map_err(|e| e.to_string())?;
    Ok(true)
}

#[tauri::command]
fn send_file_path(
    state: State<'_, DesktopBackend>,
    target: String,
    path: String,
) -> Result<(), String> {
    state
        .tx
        .send(UiCommand::SendFile { target, path })
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn set_settings(
    state: State<'_, DesktopBackend>,
    clipboard_sync: bool,
    desktop_notifications: bool,
) -> Result<(), String> {
    state
        .tx
        .send(UiCommand::UpdateSettings {
            clipboard_sync,
            desktop_notifications,
        })
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn open_downloads_folder(state: State<'_, DesktopBackend>) -> Result<(), String> {
    let dir = &state.downloads_dir;
    #[cfg(target_os = "windows")]
    let mut cmd = {
        let mut c = std::process::Command::new("explorer");
        c.arg(dir);
        c
    };
    #[cfg(not(target_os = "windows"))]
    let mut cmd = {
        let mut c = std::process::Command::new("xdg-open");
        c.arg(dir);
        c
    };
    cmd.spawn().map_err(|e| e.to_string())?;
    Ok(())
}

fn main() {
    let backend = DesktopBackend::start();
    tauri::Builder::default()
        .manage(backend)
        .invoke_handler(tauri::generate_handler![
            get_snapshot,
            connect_peer,
            send_clipboard,
            pick_and_send_file,
            send_file_path,
            set_settings,
            open_downloads_folder,
        ])
        .run(tauri::generate_context!())
        .expect("failed to run Braidwork desktop");
}
