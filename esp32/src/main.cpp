// Desktop Timer companion for the ESP32-C3 SuperMini: two LEDs and two buttons.
// Red lights during focus, green during breaks. The lit LED dims as time
// drains, breathes while paused, and blinks when time is up.
#include <Arduino.h>
#include <math.h>

const uint8_t RED_PIN = 5;
const uint8_t GREEN_PIN = 6;
// Each button goes from its pin to GND.
const uint8_t TOGGLE_BUTTON_PIN = 7;    // start or pause
const uint8_t POMODORO_BUTTON_PIN = 10; // start Pomodoro, or restart it

// The LED never dims below this while running, so it stays visible.
const float MIN_LEVEL = 0.15;
const uint32_t STALE_MS = 3000;  // No message for this long: the app is gone.
const uint32_t DEBOUNCE_MS = 30;

const uint32_t PWM_FREQ = 5000;
const uint8_t PWM_BITS = 10;
const uint32_t PWM_MAX = (1 << PWM_BITS) - 1;
const uint8_t RED_CH = 0, GREEN_CH = 1;

struct State {
  char status[12] = "";
  char phase[16] = "";
  uint32_t remaining = 0;
  uint32_t duration = 0;
  uint32_t receivedAt = 0;
  bool valid = false;
};

State state;
char lineBuffer[64];
uint8_t lineLength = 0;
float fadeLevel = 0;  // Fades out when the app stops talking.

#if ESP_ARDUINO_VERSION_MAJOR >= 3
void pwmAttach(uint8_t pin, uint8_t channel) { ledcAttachChannel(pin, PWM_FREQ, PWM_BITS, channel); }
void pwmWrite(uint8_t pin, uint8_t, uint32_t duty) { ledcWrite(pin, duty); }
#else
void pwmAttach(uint8_t pin, uint8_t channel) {
  ledcSetup(channel, PWM_FREQ, PWM_BITS);
  ledcAttachPin(pin, channel);
}
void pwmWrite(uint8_t, uint8_t channel, uint32_t duty) { ledcWrite(channel, duty); }
#endif

// Takes a perceived brightness from 0 to 1, so fades look even to the eye.
uint32_t duty(float level) {
  level = constrain(level, 0.0f, 1.0f);
  return (uint32_t)(powf(level, 2.2f) * PWM_MAX + 0.5f);
}

void setLeds(float red, float green) {
  pwmWrite(RED_PIN, RED_CH, duty(red));
  pwmWrite(GREEN_PIN, GREEN_CH, duty(green));
}

// Lines look like "running focus 1234 1500".
void handleLine(char *line) {
  if (strcmp(line, "hello") == 0) {
    Serial.println("companion");
    return;
  }
  // Wiring check: 1 is released, 0 is pressed (pulled to GND).
  if (strcmp(line, "pins") == 0) {
    Serial.printf("pins %u=%d %u=%d 8=%d 9=%d\n", TOGGLE_BUTTON_PIN, digitalRead(TOGGLE_BUTTON_PIN),
                  POMODORO_BUTTON_PIN, digitalRead(POMODORO_BUTTON_PIN), digitalRead(8), digitalRead(9));
    return;
  }
  State next;
  unsigned long remaining, duration;
  if (sscanf(line, "%11s %15s %lu %lu", next.status, next.phase, &remaining, &duration) == 4) {
    next.remaining = remaining;
    next.duration = duration;
    next.receivedAt = millis();
    next.valid = true;
    state = next;
  }
}

void readSerial() {
  while (Serial.available()) {
    char c = Serial.read();
    if (c == '\r') continue;
    if (c == '\n') {
      lineBuffer[lineLength] = '\0';
      handleLine(lineBuffer);
      lineLength = 0;
    } else if (lineLength < sizeof(lineBuffer) - 1) {
      lineBuffer[lineLength++] = c;
    }
  }
}

bool appConnected() { return state.valid && millis() - state.receivedAt < STALE_MS; }

struct Button {
  uint8_t pin;
  const char *message;  // Sent to the app on each press.
  bool pressed;
  bool lastReading;
  uint32_t changedAt;
};

Button buttons[] = {
  {TOGGLE_BUTTON_PIN, "toggle"},
  {POMODORO_BUTTON_PIN, "pomodoro"},
};

void readButtons() {
  uint32_t now = millis();
  for (Button &button : buttons) {
    bool reading = digitalRead(button.pin) == LOW;
    if (reading != button.lastReading) {
      button.lastReading = reading;
      button.changedAt = now;
    }
    // Waits for the contacts to settle so one press is not read as several.
    if (now - button.changedAt < DEBOUNCE_MS || reading == button.pressed) continue;
    button.pressed = reading;
    // Writing with no app listening can stall the C3's USB serial.
    if (button.pressed && appConnected()) Serial.println(button.message);
  }
}

void render() {
  uint32_t now = millis();
  fadeLevel += ((appConnected() ? 1.0f : 0.0f) - fadeLevel) * 0.05f;
  if (!state.valid) {
    setLeds(0, 0);
    return;
  }

  bool running = strcmp(state.status, "running") == 0;
  bool paused = strcmp(state.status, "paused") == 0;
  bool finished = strcmp(state.status, "finished") == 0;

  // Counts down between messages so the dimming is smooth, not stepped.
  float remaining = state.remaining;
  if (running) remaining -= (now - state.receivedAt) / 1000.0f;
  float fraction = state.duration ? constrain(remaining / state.duration, 0.0f, 1.0f) : 0;

  float t = now / 1000.0f;
  float level;
  if (running) {
    level = MIN_LEVEL + (1 - MIN_LEVEL) * fraction;
  } else if (paused) {
    level = 0.05f + 0.95f * (0.5f - 0.5f * cosf(t * 2 * PI / 3));  // 3 second breath
  } else if (finished) {
    level = fmodf(t, 1.0f) < 0.5f ? 1 : 0;
  } else {
    level = 0.5f;  // idle: a steady glow, bright enough to see in daylight
  }
  level *= fadeLevel;

  bool onBreak = strcmp(state.phase, "focus") != 0;
  setLeds(onBreak ? 0 : level, onBreak ? level : 0);
}

void setup() {
  Serial.begin(115200);
  pwmAttach(RED_PIN, RED_CH);
  pwmAttach(GREEN_PIN, GREEN_CH);
  setLeds(0, 0);
  for (Button &button : buttons) pinMode(button.pin, INPUT_PULLUP);
}

void loop() {
  readSerial();
  readButtons();
  render();
  delay(10);
}
