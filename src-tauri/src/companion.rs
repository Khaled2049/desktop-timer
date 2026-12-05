// Sends timer state to an optional ESP32 over USB serial and runs the
// actions its buttons send back. See esp32/README.md for the protocol.
use crate::timer::Snapshot;
use serialport::{SerialPort, SerialPortType};
use std::{
    collections::HashSet,
    io::{BufRead, BufReader, ErrorKind, Write},
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};

const BAUD: u32 = 115_200;
const HELLO_REPLY: &str = "companion";
// Waits long enough for a board that reboots when its port opens.
const HANDSHAKE: Duration = Duration::from_secs(4);
const HEARTBEAT: Duration = Duration::from_secs(1);
const RESCAN: Duration = Duration::from_secs(2);
// USB-serial chips found on ESP32 boards: Silicon Labs, WCH, FTDI, Espressif.
const VENDOR_IDS: [u16; 4] = [0x10c4, 0x1a86, 0x0403, 0x303a];

static LATEST: OnceLock<Mutex<String>> = OnceLock::new();

pub fn state_line(snapshot: &Snapshot) -> String {
    format!(
        "{} {} {} {}\n",
        snapshot.status, snapshot.phase, snapshot.remaining_seconds, snapshot.duration_seconds
    )
}

// Maps a line from the board to a timer action id.
pub fn board_action(line: &str) -> Option<&'static str> {
    match line.trim() {
        "toggle" => Some("toggle"),
        "reset" => Some("reset"),
        "pomodoro" => Some("start_pomodoro"),
        _ => None,
    }
}

// Called on every tick; the worker sends it when it changes or as a heartbeat.
pub fn update(snapshot: &Snapshot) {
    if let Some(latest) = LATEST.get() {
        if let Ok(mut latest) = latest.lock() {
            *latest = state_line(snapshot);
        }
    }
}

pub fn start(on_action: impl Fn(&'static str) + Send + 'static) {
    if LATEST.set(Mutex::new(String::new())).is_err() {
        return;
    }
    std::thread::spawn(move || {
        // Ports that did not answer the handshake, skipped until unplugged.
        let mut ignored = HashSet::new();
        loop {
            if let Some((name, port)) = find_board(&mut ignored) {
                println!("Companion connected on {name}");
                serve(port, &on_action);
                println!("Companion disconnected from {name}");
            }
            std::thread::sleep(RESCAN);
        }
    });
}

fn candidate_ports() -> Vec<String> {
    let Ok(ports) = serialport::available_ports() else {
        return Vec::new();
    };
    ports
        .into_iter()
        .filter(|port| {
            matches!(&port.port_type, SerialPortType::UsbPort(usb) if VENDOR_IDS.contains(&usb.vid))
        })
        // macOS lists each device twice; the tty.* side blocks on open.
        .filter(|port| !port.port_name.starts_with("/dev/tty."))
        .map(|port| port.port_name)
        .collect()
}

fn find_board(ignored: &mut HashSet<String>) -> Option<(String, Box<dyn SerialPort>)> {
    let candidates = candidate_ports();
    ignored.retain(|name| candidates.contains(name));
    for name in candidates {
        if ignored.contains(&name) {
            continue;
        }
        match handshake(&name) {
            Some(port) => return Some((name, port)),
            None => {
                ignored.insert(name);
            }
        }
    }
    None
}

// Only talks to boards running the companion sketch, not any USB-serial device.
fn handshake(name: &str) -> Option<Box<dyn SerialPort>> {
    let mut port = serialport::new(name, BAUD)
        .timeout(Duration::from_millis(200))
        .open()
        .ok()?;
    // Boards reset when RTS is set and DTR is not, so release RTS first.
    let _ = port.write_request_to_send(false);
    let _ = port.write_data_terminal_ready(false);
    let mut reader = BufReader::new(port.try_clone().ok()?);
    let deadline = Instant::now() + HANDSHAKE;
    let mut line = String::new();
    while Instant::now() < deadline {
        port.write_all(b"hello\n").ok()?;
        match reader.read_line(&mut line) {
            Ok(_) if line.trim() == HELLO_REPLY => return Some(port),
            Ok(_) if line.ends_with('\n') => line.clear(),
            Ok(_) => {}
            Err(error) if error.kind() == ErrorKind::TimedOut => {}
            Err(_) => return None,
        }
    }
    None
}

// Runs until the board is unplugged or stops answering.
fn serve(mut port: Box<dyn SerialPort>, on_action: &impl Fn(&'static str)) {
    let Ok(reader) = port.try_clone() else {
        return;
    };
    let mut reader = BufReader::new(reader);
    let mut sent = String::new();
    let mut last_sent = Instant::now() - HEARTBEAT;
    let mut line = String::new();
    loop {
        let latest = LATEST
            .get()
            .and_then(|latest| latest.lock().ok().map(|latest| latest.clone()))
            .unwrap_or_default();
        if !latest.is_empty() && (latest != sent || last_sent.elapsed() >= HEARTBEAT) {
            if port.write_all(latest.as_bytes()).is_err() {
                return;
            }
            sent = latest;
            last_sent = Instant::now();
        }
        // The read timeout also paces this loop.
        match reader.read_line(&mut line) {
            Ok(0) => return,
            Ok(_) => {
                if line.ends_with('\n') {
                    match board_action(&line) {
                        Some(action) => {
                            println!("Companion button: {} -> {action}", line.trim());
                            on_action(action);
                        }
                        None => println!("Companion sent unknown line: {:?}", line.trim()),
                    }
                    line.clear();
                }
            }
            Err(error) if error.kind() == ErrorKind::TimedOut => {}
            Err(_) => return,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_state_and_parses_board_actions() {
        let snapshot = Snapshot {
            duration_seconds: 1500,
            remaining_seconds: 1234,
            status: "running",
            mode: "pomodoro",
            phase: "focus",
            completed_sessions: 0,
            finished_count: 0,
            next_phase: "short_break",
        };
        assert_eq!(state_line(&snapshot), "running focus 1234 1500\n");
        assert_eq!(board_action("toggle\r\n"), Some("toggle"));
        assert_eq!(board_action("reset\n"), Some("reset"));
        assert_eq!(board_action("pomodoro\n"), Some("start_pomodoro"));
        assert_eq!(board_action("companion\n"), None);
    }
}
