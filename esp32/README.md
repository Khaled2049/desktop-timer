# Desktop Timer companion

An ESP32-C3 SuperMini that sits on your desk, plugged in over USB, showing what Desktop Timer is doing.

![ESP32-C3 SuperMini on a breadboard with a lit red LED, a green LED, and two push buttons](companion.jpg)

- **Red** lights during focus sessions and plain timers. **Green** lights during breaks.
- While running, the lit LED starts bright and dims as time drains.
- It breathes slowly while paused, glows softly when idle, and blinks when time is up.
- The **start/pause** button works like Control + Space (Control + Alt + Space on Ubuntu).
- The **Pomodoro** button starts a fresh Pomodoro cycle, or restarts the one in progress.
- When Desktop Timer quits or the computer sleeps, the LEDs fade out within a few seconds.

## Parts

- ESP32-C3 SuperMini
- 1 red LED, 1 green LED, and 2 resistors, 220 to 330 ohm
- 2 push buttons
- Breadboard and jumper wires

## Wiring

| Part | Wiring |
|---|---|
| Red LED | GPIO 5 -> resistor -> long leg; short leg -> GND |
| Green LED | GPIO 6 -> resistor -> long leg; short leg -> GND |
| Start/pause button | GPIO 7 on one side, GND on the other |
| Pomodoro button | GPIO 10 on one side, GND on the other |

The buttons use the chip's internal pull-ups, so they need no resistors. Use a GND pin for the LEDs and the buttons, never 5V.

Leave GPIO 2, 8 and 9 alone: they control how the board boots. Don't use 18 and 19 either, because they carry USB.

To check the button wiring, open a serial monitor and type `pins`. Each pin reads 1 when released and 0 when pressed.

## Flash

With [PlatformIO](https://platformio.org/) installed and the SuperMini plugged in:

```sh
cd esp32
pio run --target upload
```

If the upload can't find the board, hold BOOT, tap RESET, release BOOT, and try again.

In the Arduino IDE instead: copy `src/main.cpp` to `esp32-companion/esp32-companion.ino`, choose the **ESP32C3 Dev Module** board, set **USB CDC On Boot** to **Enabled**, and upload.

Then open Desktop Timer. It finds the board by itself, and the red LED glows softly within a few seconds. Press the start/pause button and it turns bright.

If the LEDs stay dark:

- Check that Desktop Timer is running. The LEDs only light while the app is connected.
- Close any serial monitor. Only one program can use the port at a time.
- On Linux, check that you're in the `dialout` group (see below).
- Test the LEDs without the app: in a serial monitor, send `running focus 1500 1500` for red or `running short_break 300 300` for green. Send it again every second or two, or the LED fades out.

### Linux

The board shows up as `/dev/ttyACM0`. Your user needs to be in the `dialout` group to open it:

```sh
sudo usermod -aG dialout "$USER"   # then log out and back in
```

## Protocol

Plain text lines at 115200 baud, so you can test from a serial monitor.

App to board, sent when the state changes and at least once a second:

```
<status> <phase> <remaining seconds> <duration seconds>
running focus 1234 1500
```

`status` is `idle`, `running`, `paused` or `finished`. `phase` is `focus`, `short_break` or `long_break`.

Board to app: `toggle` (start or pause), `pomodoro` (start a fresh Pomodoro cycle) or `reset`.

The app finds the board by its USB-serial chip (Silicon Labs, WCH, FTDI or Espressif) and sends `hello`. It only uses a port that answers `companion`, so other USB-serial devices are left alone.
