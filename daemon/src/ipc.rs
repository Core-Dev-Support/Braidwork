use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc;

pub enum IpcCommand {
    Ping,
    Status,
    Devices,
    Connect { ip: String, port: u16 },
    SendText { target: String, text: String },
    SendFile { target: String, path: String },
}

pub struct IpcRequest {
    pub cmd: IpcCommand,
    pub reply: mpsc::Sender<String>,
}

pub fn spawn_ipc_server(
    ipc_port: u16,
    tx: mpsc::Sender<IpcRequest>,
) -> std::io::Result<std::thread::JoinHandle<()>> {
    let listener = TcpListener::bind(("127.0.0.1", ipc_port))?;
    let handle = std::thread::Builder::new()
        .name("bw-ipc".to_string())
        .spawn(move || {
            for stream in listener.incoming().flatten() {
                let tx_clone = tx.clone();
                std::thread::spawn(move || {
                    handle_client(stream, tx_clone);
                });
            }
        })?;
    Ok(handle)
}

fn handle_client(mut stream: TcpStream, tx: mpsc::Sender<IpcRequest>) {
    let mut reader = BufReader::new(match stream.try_clone() {
        Ok(s) => s,
        Err(_) => return,
    });
    let mut line = String::new();
    if reader.read_line(&mut line).is_err() {
        return;
    }
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return;
    }

    let cmd = match parse_command(trimmed) {
        Ok(c) => c,
        Err(msg) => {
            let _ = writeln!(stream, "ERR {msg}");
            return;
        }
    };

    let (reply_tx, reply_rx) = mpsc::channel();
    if tx
        .send(IpcRequest {
            cmd,
            reply: reply_tx,
        })
        .is_err()
    {
        let _ = writeln!(stream, "ERR daemon stopped");
        return;
    }

    match reply_rx.recv_timeout(std::time::Duration::from_secs(30)) {
        Ok(resp) => {
            let _ = writeln!(stream, "{resp}");
        }
        Err(_) => {
            let _ = writeln!(stream, "ERR timeout waiting for daemon");
        }
    }
}

fn parse_command(line: &str) -> Result<IpcCommand, &'static str> {
    let mut parts = line.splitn(3, ' ');
    let op = parts.next().unwrap_or("");
    match op {
        "PING" => Ok(IpcCommand::Ping),
        "STATUS" => Ok(IpcCommand::Status),
        "DEVICES" => Ok(IpcCommand::Devices),
        "CONNECT" => {
            let ip = parts
                .next()
                .ok_or("usage: CONNECT <ip> [port]")?
                .to_string();
            let port = parts
                .next()
                .and_then(|p| p.parse::<u16>().ok())
                .unwrap_or(42424);
            Ok(IpcCommand::Connect { ip, port })
        }
        "SEND_TEXT" => {
            let target = parts
                .next()
                .ok_or("usage: SEND_TEXT <peer_or_ip> <text>")?
                .to_string();
            let text = parts
                .next()
                .ok_or("usage: SEND_TEXT <peer_or_ip> <text>")?
                .to_string();
            Ok(IpcCommand::SendText { target, text })
        }
        "SEND_FILE" => {
            let target = parts
                .next()
                .ok_or("usage: SEND_FILE <peer_or_ip> <path>")?
                .to_string();
            let path = parts
                .next()
                .ok_or("usage: SEND_FILE <peer_or_ip> <path>")?
                .to_string();
            Ok(IpcCommand::SendFile { target, path })
        }
        _ => Err("unknown command"),
    }
}

pub fn send_ipc_command(ipc_port: u16, command_line: &str) -> Result<String, String> {
    let mut stream = TcpStream::connect(("127.0.0.1", ipc_port))
        .map_err(|e| format!("failed to connect to daemon on 127.0.0.1:{ipc_port}: {e}"))?;
    writeln!(stream, "{command_line}").map_err(|e| format!("write error: {e}"))?;
    stream.flush().map_err(|e| format!("flush error: {e}"))?;

    let mut resp = String::new();
    let mut reader = BufReader::new(stream);
    let mut buf = String::new();
    while reader.read_line(&mut buf).unwrap_or(0) > 0 {
        resp.push_str(&buf);
        buf.clear();
    }
    Ok(resp.trim_end().to_string())
}
