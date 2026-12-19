mod config;
mod engine;
mod ipc;
mod os_bridge;

use crate::engine::DaemonEngine;
use std::sync::mpsc;

fn print_usage() {
    eprintln!(
        "Usage (no arguments defaults to 'run'):
  braidworkd run [--name <NAME>] [--lan-port <PORT>] [--ipc-port <PORT>] [--no-clipboard] [--no-notifications]
  braidworkd status [--ipc-port <PORT>]
  braidworkd devices [--ipc-port <PORT>]
  braidworkd connect <IP> [PORT] [--ipc-port <PORT>]
  braidworkd send-text <PEER_OR_IP> <TEXT> [--ipc-port <PORT>]
  braidworkd send-file <PEER_OR_IP> <PATH> [--ipc-port <PORT>]"
    );
}

fn wait_before_exit(launched_directly: bool) {
    if launched_directly {
        eprintln!("Press Enter to exit...");
        let mut line = String::new();
        let _ = std::io::stdin().read_line(&mut line);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let launched_directly = args.is_empty();

    let mut ipc_port = config::DEFAULT_IPC_PORT;
    let mut lan_port = config::DEFAULT_LAN_PORT;
    let mut name = config::default_device_name();
    let mut no_clipboard = false;
    let mut no_notifications = false;
    let mut positional = Vec::new();

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--ipc-port" => {
                i += 1;
                ipc_port = args.get(i).and_then(|s| s.parse().ok()).unwrap_or(ipc_port);
            }
            "--lan-port" => {
                i += 1;
                lan_port = args.get(i).and_then(|s| s.parse().ok()).unwrap_or(lan_port);
            }
            "--name" => {
                i += 1;
                if let Some(n) = args.get(i) {
                    name = n.clone();
                }
            }
            "--no-clipboard" => {
                no_clipboard = true;
            }
            "--no-notifications" => {
                no_notifications = true;
            }
            "--help" | "-h" => {
                print_usage();
                return;
            }
            other => positional.push(other.to_string()),
        }
        i += 1;
    }

    let cmd = positional.first().map_or("run", String::as_str);

    match cmd {
        "run" => {
            let (tx, rx) = mpsc::channel();
            if let Err(e) = ipc::spawn_ipc_server(ipc_port, tx) {
                eprintln!("[braidworkd] failed to bind IPC on 127.0.0.1:{ipc_port}: {e}");
                wait_before_exit(launched_directly);
                std::process::exit(1);
            }
            println!("[braidworkd] IPC listening on 127.0.0.1:{ipc_port}");
            match DaemonEngine::start(name, lan_port, !no_clipboard, !no_notifications) {
                Ok(mut eng) => {
                    println!(
                        "[braidworkd] running. Connect from the Braidwork app on your phone, or press Ctrl+C to stop."
                    );
                    eng.run(rx);
                }
                Err(e) => {
                    eprintln!("[braidworkd] failed to start engine: {e}");
                    wait_before_exit(launched_directly);
                    std::process::exit(1);
                }
            }
        }
        "status" => run_ipc(ipc_port, "STATUS"),
        "devices" => run_ipc(ipc_port, "DEVICES"),
        "connect" => {
            let Some(ip) = positional.get(1) else {
                print_usage();
                std::process::exit(1);
            };
            let port = positional.get(2).map(|s| s.as_str()).unwrap_or("42424");
            run_ipc(ipc_port, &format!("CONNECT {ip} {port}"));
        }
        "send-text" => {
            if positional.len() < 3 {
                print_usage();
                std::process::exit(1);
            }
            let target = &positional[1];
            let text = positional[2..].join(" ");
            run_ipc(ipc_port, &format!("SEND_TEXT {target} {text}"));
        }
        "send-file" => {
            if positional.len() < 3 {
                print_usage();
                std::process::exit(1);
            }
            let target = &positional[1];
            let path = positional[2..].join(" ");
            run_ipc(ipc_port, &format!("SEND_FILE {target} {path}"));
        }
        _ => {
            print_usage();
            std::process::exit(1);
        }
    }
}

fn run_ipc(ipc_port: u16, line: &str) {
    match ipc::send_ipc_command(ipc_port, line) {
        Ok(resp) => println!("{resp}"),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
}
