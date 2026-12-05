<p align="center">
  <img src="src/assets/app-icon.svg" alt="Desktop Timer clock icon" width="128" height="128">
</p>

# Desktop Timer

A menu bar timer for macOS and Ubuntu with Pomodoro sessions and full-screen reminders to move, stretch, and look around.

## Install

### macOS

Requires macOS 11 or later. The current download supports **Apple Silicon** (M-series Macs).

1. [Download the latest DMG](https://github.com/Khaled2049/desktop-timer/releases/latest).
2. Open it and drag **Desktop Timer** into **Applications**.
3. Launch the app and click its menu bar icon to get started.

Or install from a terminal. Run it again to update:

```sh
curl -fsSL https://raw.githubusercontent.com/Khaled2049/desktop-timer/main/install.sh | sh
```

The app is not notarized. If macOS blocks the downloaded DMG, attempt to open it, then go to **System Settings → Privacy & Security → Open Anyway** if you trust the download. [Apple’s instructions](https://support.apple.com/en-us/102445).

### Ubuntu

Tested on Ubuntu 26.04 with GNOME on Wayland. Install [Rust](https://rustup.rs/) and [Node.js](https://nodejs.org/) 22.12+, then build and install from a checkout. Run it again to update:

```sh
git clone https://github.com/Khaled2049/desktop-timer.git
cd desktop-timer
./install-linux.sh
```

The script installs any missing build packages with `apt`, builds a `.deb`, installs it, and adds the keyboard shortcuts to GNOME. Start **Desktop Timer** from the app grid. Its icon and countdown appear in the top bar.

Or skip the build: download the `.deb` from the [latest release](https://github.com/Khaled2049/desktop-timer/releases/latest) and run `sudo apt install ./Desktop-Timer-*-amd64.deb`. Then add the shortcuts yourself in **Settings -> Keyboard -> Custom Shortcuts**, with commands such as `desktop-timer desktop-timer://toggle`.

To remove it: `sudo apt remove desktop-timer`, then delete the "Desktop Timer" entries in **Settings -> Keyboard -> Custom Shortcuts**.

## Use

- **Control + Space** starts, pauses, or resumes the timer from any app.
- **Control + 1**, **2**, or **3** starts a 5, 15, or 25 minute timer.
- **Control + S** opens the timer settings.
- **Control + 0** resets the timer, and **Control + P** turns Pomodoro mode on or off.
- Choose a preset or set a custom countdown.
- **Pomodoro:** 25-minute focus sessions, 5-minute breaks, and a 15-minute break after four sessions.
- When time runs out, a blurred reminder appears with a short guided break, such as an eye rest or a stretch. Use its button or **Escape** to dismiss it. In Pomodoro mode, the button or **Control + Space** starts the next phase.

Closing settings keeps the timer running. Quit from the menu bar to exit.

**On Ubuntu** the shortcuts use **Control + Alt** instead of Control (for example **Control + Alt + Space**), so they don't take over Save and Print in other apps. GNOME runs them, because Wayland doesn't let apps listen for global keys. Change them in **Settings -> Keyboard -> Custom Shortcuts**. The reminder dims the screen instead of blurring it.

## Automate

**Focus mode** (macOS only). macOS does not let apps switch Focus directly, so Desktop Timer runs two shortcuts if you create them in the Shortcuts app:

- **Desktop Timer Focus On** — add a **Set Focus** action that turns a Focus on.
- **Desktop Timer Focus Off** — add a **Set Focus** action that turns it off.

The first runs when a timer or focus session starts. The second runs when it pauses, ends, or you quit. Breaks leave Focus off.

**Shortcuts and scripts.** The installed app answers `desktop-timer://` links. Use them from an **Open URLs** action in Shortcuts, or from a terminal with `open` (`xdg-open` on Ubuntu):

```sh
open desktop-timer://start       # also: pause, toggle, reset
open desktop-timer://preset/10   # start a timer of 1 to 1440 minutes
open desktop-timer://pomodoro    # or timer, to switch modes; toggle_pomodoro flips it
open desktop-timer://settings
```

## Desk companion

<p align="center">
  <img src="esp32/companion.jpg" alt="ESP32-C3 SuperMini on a breadboard with a lit red LED, a green LED, and two push buttons" width="600">
</p>

An ESP32-C3 SuperMini on your desk shows the timer at a glance and gives it two physical buttons. It works on macOS and Ubuntu.

- **Red** lights during focus and plain timers, **green** during breaks. The lit LED starts bright and dims as time runs out.
- It glows softly when idle, breathes while paused, and blinks when time is up.
- One button starts or pauses the timer. The other starts a fresh Pomodoro cycle.

Plug it in over USB and Desktop Timer finds it within a few seconds. It needs two LEDs, two resistors and two buttons. See [esp32/README.md](esp32/README.md) for parts, wiring and flashing.

## Develop

Install [Node.js](https://nodejs.org/) 22.12+, [Rust](https://rustup.rs/), and Xcode Command Line Tools (`xcode-select --install`) on macOS or [Tauri's Linux packages](https://v2.tauri.app/start/prerequisites/#linux) on Ubuntu, then run:

```sh
npm ci
npm run tauri dev
```

Build a macOS installer:

```sh
APPLE_SIGNING_IDENTITY="-" npm run tauri build -- --bundles dmg
```

Find the DMG in `src-tauri/target/release/bundle/dmg/`. On Ubuntu, `npm run tauri build -- --bundles deb` puts a `.deb` in `src-tauri/target/release/bundle/deb/`. Allow your terminal to control Finder in **Privacy & Security → Automation** if packaging requests it.

Bug reports and pull requests are welcome. If Desktop Timer helps you take better breaks, [give it a ⭐](https://github.com/Khaled2049/desktop-timer)!
