## Why

The break timer in [src-tauri/src/lib.rs](src-tauri/src/lib.rs#L47-L52) uses a naive `thread::sleep(20min)` loop, so idle time, system suspend, and screen lock all count as screen use. Users get break prompts after periods when they were never at the keyboard.

## What Changes

- Replace `start_break_timer`'s sleep loop with a deadline-based 10-second tick loop
- Add idle detection: if the user is inactive for ≥5 minutes, reset the break deadline (reset semantics — treat idle time as a natural break, matching [stretchly's approach](https://github.com/hovancik/stretchly/blob/trunk/app/utils/naturalBreaksManager.js))
- Add macOS suspend/wake and screen-lock/unlock event handling: pause the timer on suspend/lock, rebase the deadline on resume/unlock
- Add `user-idle2`, `objc2`, `objc2-foundation`, `objc2-app-kit`, and `block2` as dependencies

## Capabilities

### New Capabilities

- `smart-break-timer`: Deadline-based timer that tracks only real screen use time — skipping idle periods and system suspend/lock

### Modified Capabilities

<!-- none -->

## Impact

- **[src-tauri/src/lib.rs](src-tauri/src/lib.rs)**: `start_break_timer` replaced entirely; new `OsEvent` enum and OS event thread added (macOS only)
- **[src-tauri/Cargo.toml](src-tauri/Cargo.toml)**: Five new dependencies added
- **No frontend changes**: break triggering interface (`open_break`, `timer_done` command) unchanged
- **No Tauri capabilities/permissions**: all new code uses OS-level APIs, not webview-exposed commands
