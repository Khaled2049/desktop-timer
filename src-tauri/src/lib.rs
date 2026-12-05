mod break_reminder;
mod companion;
mod focus_mode;
mod timer;
mod tray_icon;

use std::{
    sync::Mutex,
    time::{Duration, SystemTime},
};
use tauri::{
    Emitter, Manager,
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem},
    tray::TrayIconBuilder,
};
use tauri_plugin_deep_link::DeepLinkExt;
use timer::{Snapshot, Timer};

#[tauri::command]
fn get_timer(state: tauri::State<'_, Mutex<Timer>>) -> Result<Snapshot, String> {
    Ok(state
        .lock()
        .map_err(|_| "Timer unavailable")?
        .snapshot(SystemTime::now()))
}

#[tauri::command]
fn timer_action(
    action: String,
    seconds: Option<u64>,
    state: tauri::State<'_, Mutex<Timer>>,
) -> Result<(), String> {
    state
        .lock()
        .map_err(|_| "Timer unavailable")?
        .action(&action, seconds, SystemTime::now())
}

fn show_window(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

// Runs a tray menu item id; global shortcuts reuse the same ids.
fn run_action(app: &tauri::AppHandle, id: &str) {
    if id == "quit" {
        focus_mode::turn_off_now();
        app.exit(0);
        return;
    }
    if id == "settings" {
        show_window(app);
        return;
    }
    let state = app.state::<Mutex<Timer>>();
    if let Ok(mut timer) = state.lock() {
        let now = SystemTime::now();
        if let Some(minutes) = id
            .strip_prefix("preset_")
            .and_then(|s| s.parse::<u64>().ok())
        {
            let _ = timer.action("set_duration", Some(minutes * 60), now);
            let _ = timer.action("start", None, now);
        } else if id == "start_pomodoro" {
            // Starts a fresh Pomodoro cycle, restarting one already in progress.
            let _ = timer.action("pomodoro", None, now);
            let _ = timer.action("start", None, now);
        } else {
            let _ = timer.action(id, None, now);
        }
    };
}

// Maps desktop-timer:// URLs such as start, pause, or preset/5 to an action id.
fn url_action(host: &str, path: &str) -> Option<String> {
    match host {
        "start" | "pause" | "toggle" | "reset" | "pomodoro" | "timer" | "toggle_pomodoro"
        | "settings" => {
            Some(host.into())
        }
        "preset" => path
            .trim_matches('/')
            .parse::<u64>()
            .ok()
            .filter(|minutes| (1..=1440).contains(minutes))
            .map(|minutes| format!("preset_{minutes}")),
        _ => None,
    }
}

// Menu labels for the keyboard shortcuts. On Linux, GNOME runs them (see
// install-linux.sh) with Control + Alt, so they don't take over Control + S
// or Control + P in other apps.
#[cfg(not(target_os = "linux"))]
mod keys {
    pub const TOGGLE: &str = "Ctrl+Space";
    pub const POMODORO: &str = "Ctrl+P";
    pub const RESET: &str = "Ctrl+0";
    pub const FIVE: &str = "Ctrl+1";
    pub const FIFTEEN: &str = "Ctrl+2";
    pub const TWENTY_FIVE: &str = "Ctrl+3";
    pub const SETTINGS: &str = "Ctrl+S";
}
#[cfg(target_os = "linux")]
mod keys {
    pub const TOGGLE: &str = "Ctrl+Alt+Space";
    pub const POMODORO: &str = "Ctrl+Alt+P";
    pub const RESET: &str = "Ctrl+Alt+0";
    pub const FIVE: &str = "Ctrl+Alt+1";
    pub const FIFTEEN: &str = "Ctrl+Alt+2";
    pub const TWENTY_FIVE: &str = "Ctrl+Alt+3";
    pub const SETTINGS: &str = "Ctrl+Alt+S";
}

fn open_urls(app: &tauri::AppHandle, urls: &[tauri::Url]) {
    for url in urls {
        if let Some(action) = url_action(url.host_str().unwrap_or_default(), url.path()) {
            run_action(app, &action);
        }
    }
}

fn play_finished_sound() {
    #[cfg(target_os = "macos")]
    let command = ("/usr/bin/afplay", "/System/Library/Sounds/Glass.aiff");
    #[cfg(target_os = "linux")]
    let command = ("canberra-gtk-play", "--id=complete");
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    std::thread::spawn(move || {
        // A missing player only means no sound.
        let _ = std::process::Command::new(command.0)
            .arg(command.1)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
    });
}

#[cfg(not(target_os = "linux"))]
fn register_shortcuts(app: &mut tauri::App) -> tauri::Result<()> {
    use std::sync::atomic::{AtomicBool, Ordering};
    use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

    let shortcuts = [
        (Shortcut::new(Some(Modifiers::CONTROL), Code::Space), "toggle"),
        (Shortcut::new(Some(Modifiers::CONTROL), Code::Digit1), "preset_5"),
        (Shortcut::new(Some(Modifiers::CONTROL), Code::Digit2), "preset_15"),
        (Shortcut::new(Some(Modifiers::CONTROL), Code::Digit3), "preset_25"),
        (Shortcut::new(Some(Modifiers::CONTROL), Code::KeyS), "settings"),
        (Shortcut::new(Some(Modifiers::CONTROL), Code::Digit0), "reset"),
        (Shortcut::new(Some(Modifiers::CONTROL), Code::KeyP), "toggle_pomodoro"),
    ];
    // Tracks held keys so key repeat does not fire an action twice.
    let shortcuts_down: [AtomicBool; 7] = std::array::from_fn(|_| AtomicBool::new(false));
    app.handle().plugin(
        tauri_plugin_global_shortcut::Builder::new()
            .with_handler(move |app, pressed_shortcut, event| {
                let Some(index) = shortcuts
                    .iter()
                    .position(|(shortcut, _)| shortcut == pressed_shortcut)
                else {
                    return;
                };
                match event.state() {
                    ShortcutState::Pressed => {
                        if !shortcuts_down[index].swap(true, Ordering::Relaxed) {
                            run_action(app, shortcuts[index].1);
                        }
                    }
                    ShortcutState::Released => {
                        shortcuts_down[index].store(false, Ordering::Relaxed);
                    }
                }
            })
            .build(),
    )?;
    for (shortcut, action) in shortcuts {
        if let Err(error) = app.global_shortcut().register(shortcut) {
            eprintln!("Could not register shortcut for {action}: {error}");
        }
    }
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();
    // Linux starts a new process for each desktop-timer:// link, and for each
    // GNOME shortcut. This hands the link to the running app and exits.
    #[cfg(target_os = "linux")]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|_app, _args, _cwd| {}));
    builder
        .manage(Mutex::new(Timer::default()))
        .plugin(tauri_plugin_deep_link::init())
        .invoke_handler(tauri::generate_handler![get_timer, timer_action, break_reminder::dismiss_break])
        .setup(|app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            // Wayland gives apps no global shortcuts; GNOME's own shortcuts open
            // desktop-timer:// links instead.
            #[cfg(not(target_os = "linux"))]
            register_shortcuts(app)?;

            // Installed packages register the scheme; this covers `tauri dev`.
            #[cfg(all(target_os = "linux", debug_assertions))]
            if let Err(error) = app.deep_link().register_all() {
                eprintln!("Could not register desktop-timer:// links: {error}");
            }
            let handle = app.handle().clone();
            app.deep_link().on_open_url(move |event| open_urls(&handle, &event.urls()));
            // A link can also be what started the app.
            if let Ok(Some(urls)) = app.deep_link().get_current() {
                open_urls(app.handle(), &urls);
            }

            let toggle = MenuItem::with_id(app, "toggle", "Start", true, Some(keys::TOGGLE))?;
            let pomodoro_mode = CheckMenuItem::with_id(app, "toggle_pomodoro", "Pomodoro mode", true, false, Some(keys::POMODORO))?;
            let reset = MenuItem::with_id(app, "reset", "Reset", true, Some(keys::RESET))?;
            let five = MenuItem::with_id(app, "preset_5", "Start 5 minutes", true, Some(keys::FIVE))?;
            let fifteen =
                MenuItem::with_id(app, "preset_15", "Start 15 minutes", true, Some(keys::FIFTEEN))?;
            let twenty_five =
                MenuItem::with_id(app, "preset_25", "Start 25 minutes", true, Some(keys::TWENTY_FIVE))?;
            let settings =
                MenuItem::with_id(app, "settings", "Timer settings…", true, Some(keys::SETTINGS))?;
            let quit = MenuItem::with_id(app, "quit", "Quit Desktop Timer", true, None::<&str>)?;
            let separator = PredefinedMenuItem::separator(app)?;
            let separator2 = PredefinedMenuItem::separator(app)?;
            let menu = Menu::with_items(
                app,
                &[
                    &toggle,
                    &reset,
                    &pomodoro_mode,
                    &separator,
                    &five,
                    &fifteen,
                    &twenty_five,
                    &separator2,
                    &settings,
                    &quit,
                ],
            )?;
            let tray = TrayIconBuilder::with_id("timer");
            // macOS draws a system symbol; other platforms need an image or show nothing.
            #[cfg(not(target_os = "macos"))]
            let tray = match app.default_window_icon() {
                Some(icon) => tray.icon(icon.clone()),
                None => tray,
            };
            let tray = tray
                .title("25:00")
                .tooltip("Desktop Timer")
                .menu(&menu)
                .show_menu_on_left_click(true)
                .on_menu_event(|app, event| run_action(app, event.id.as_ref()))
                .build(app)?;
            if let Err(error) = tray_icon::update(&tray, "clock") {
                eprintln!("Could not set menu bar icon: {error}");
            }

            let handle = app.handle().clone();
            companion::start(move |action| run_action(&handle, action));

            let handle = app.handle().clone();
            std::thread::spawn(move || {
                let mut previous: Option<Snapshot> = None;
                loop {
                    let app = handle.clone();
                    let toggle = toggle.clone();
                    let pomodoro_mode = pomodoro_mode.clone();
                    // Wait for each UI update so queued ticks cannot pile up during sleep.
                    let (done_tx, done_rx) = std::sync::mpsc::channel();
                    let previous_snapshot = previous.clone();
                    if handle
                        .run_on_main_thread(move || {
                            let state = app.state::<Mutex<Timer>>();
                            let (snapshot, finished) = match state.lock() {
                                Ok(mut timer) => {
                                    let now = SystemTime::now();
                                    let finished = timer.tick(now);
                                    (timer.snapshot(now), finished)
                                }
                                Err(_) => return,
                            };
                            if previous_snapshot.as_ref().is_some_and(|previous| previous.status == "finished")
                                && snapshot.status != "finished"
                            {
                                if let Err(error) = break_reminder::dismiss_break(app.clone()) {
                                    eprintln!("Could not dismiss break reminder: {error}");
                                }
                            }
                            // Focus stays on while a timer or focus session runs, not during breaks.
                            focus_mode::set(snapshot.status == "running" && snapshot.phase == "focus");
                            companion::update(&snapshot);
                            if previous_snapshot.as_ref() != Some(&snapshot) {
                                let title = format!(
                                    "{:02}:{:02}",
                                    snapshot.remaining_seconds / 60,
                                    snapshot.remaining_seconds % 60
                                );
                                if let Some(tray) = app.tray_by_id("timer") {
                                    if let Err(error) = tray.set_title(Some(&title)) {
                                        eprintln!("Tray update failed: {error}");
                                    }
                                    if previous_snapshot.as_ref().is_none_or(|previous| previous.status != snapshot.status || previous.phase != snapshot.phase || previous.mode != snapshot.mode) {
                                        let symbol = match snapshot.status {
                                            "paused" => "pause.circle",
                                            "finished" => "checkmark.circle",
                                            _ if snapshot.mode == "pomodoro" && snapshot.phase != "focus" => "cup.and.saucer",
                                            _ => "clock",
                                        };
                                        if let Err(error) = tray_icon::update(&tray, symbol) {
                                            eprintln!("Tray icon update failed: {error}");
                                        }
                                    }
                                }
                                let label = match snapshot.status {
                                    "running" => "Pause",
                                    "paused" => "Resume",
                                    "finished" => "Start again",
                                    _ => "Start",
                                };
                                let label = if snapshot.mode == "pomodoro" && snapshot.status == "finished" {
                                    match snapshot.next_phase {
                                        "short_break" => "Start short break",
                                        "long_break" => "Start long break",
                                        _ => "Start focus",
                                    }
                                } else { label };
                                let _ = pomodoro_mode.set_checked(snapshot.mode == "pomodoro");
                                let _ = toggle.set_text(label);
                                let _ = app.emit("timer-updated", &snapshot);
                            }
                            if finished {
                                if let Err(error) = break_reminder::show_break(&app) {
                                    eprintln!("Could not show break reminder: {error}");
                                    show_window(&app);
                                    let _ = app.emit("break-reminder-error", "Could not open the break reminder. Time to move and look around.");
                                }
                                play_finished_sound();
                            }
                            let _ = done_tx.send(snapshot);
                        })
                        .is_err()
                    {
                        break;
                    }
                    match done_rx.recv() {
                        Ok(snapshot) => previous = Some(snapshot),
                        Err(_) => break,
                    }
                    std::thread::sleep(Duration::from_millis(250));
                }
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running Desktop Timer");
}

#[cfg(test)]
mod tests {
    use super::url_action;

    #[test]
    fn urls_map_to_timer_actions() {
        assert_eq!(url_action("start", "").as_deref(), Some("start"));
        assert_eq!(url_action("pomodoro", "/").as_deref(), Some("pomodoro"));
        assert_eq!(url_action("toggle_pomodoro", "").as_deref(), Some("toggle_pomodoro"));
        assert_eq!(url_action("preset", "/5").as_deref(), Some("preset_5"));
        assert_eq!(url_action("preset", "/0"), None);
        assert_eq!(url_action("preset", "/abc"), None);
        assert_eq!(url_action("quit", ""), None);
    }
}
