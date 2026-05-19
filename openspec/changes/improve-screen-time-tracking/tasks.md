## 1. Dependencies

- [x] 1.1 Add `user-idle2 = "0.6.2"` to `[dependencies]` in [src-tauri/Cargo.toml](src-tauri/Cargo.toml)
- [x] 1.2 Add `objc2 = "0.5"`, `objc2-foundation = "0.2"`, `objc2-app-kit = "0.2"` under `[target.'cfg(target_os = "macos")'.dependencies]` in [src-tauri/Cargo.toml](src-tauri/Cargo.toml)
- [x] 1.3 Run `cargo fetch` in `src-tauri/` and confirm the build compiles with new deps

## 2. Deadline-based Timer Core

- [x] 2.1 Define constants `BREAK_INTERVAL: Duration` (20 min) and `IDLE_RESET_THRESHOLD: Duration` (5 min) and `TICK_INTERVAL: Duration` (10 s) at the top of [src-tauri/src/lib.rs](src-tauri/src/lib.rs)
- [x] 2.2 Define `enum OsEvent { Suspend, Resume, Lock, Unlock }` in [src-tauri/src/lib.rs](src-tauri/src/lib.rs)
- [x] 2.3 Replace the body of `start_break_timer` with a tick loop: store `next_break_at: Instant`, sleep `TICK_INTERVAL`, compare to `Instant::now()`
- [x] 2.4 Add `mpsc::Receiver<OsEvent>` parameter to `start_break_timer` and drain it each tick; handle `Suspend`/`Lock` by setting `paused_at = Some(Instant::now())`, handle `Resume`/`Unlock` by extending `next_break_at` by elapsed pause time and clearing `paused_at`

## 3. Idle Detection

- [x] 3.1 In the tick loop, call `user_idle2::UserIdle::get_time()` each tick when not paused
- [x] 3.2 If `idle_secs >= IDLE_RESET_THRESHOLD`: set `next_break_at = Instant::now() + BREAK_INTERVAL` and `continue` (skip deadline check this tick)
- [x] 3.3 Track `consecutive_idle_failures: u32`; on `Err` increment it; if ≥ 3, set `idle_disabled = true` and log a warning; skip idle check when `idle_disabled`

## 4. macOS OS Event Thread

- [x] 4.1 Create `#[cfg(target_os = "macos")]` function `start_os_event_listener(tx: mpsc::Sender<OsEvent>)` in [src-tauri/src/lib.rs](src-tauri/src/lib.rs) (or a new `src-tauri/src/os_events.rs` module)
- [x] 4.2 Subscribe to `NSWorkspaceWillSleepNotification` and `NSWorkspaceDidWakeNotification` via `objc2_app_kit::NSWorkspace::sharedWorkspace().notificationCenter()` — send `OsEvent::Suspend` and `OsEvent::Resume` respectively
- [x] 4.3 Subscribe to `com.apple.screenIsLocked` and `com.apple.screenIsUnlocked` via `objc2_foundation::NSDistributedNotificationCenter::defaultCenter()` — send `OsEvent::Lock` and `OsEvent::Unlock` respectively
- [x] 4.4 Spawn the OS event listener thread from `run()` before `start_break_timer`; pass `tx` to the listener and `rx` to the timer; add a no-op `rx` stub on non-macOS targets so the code compiles cross-platform

## 5. Wiring & Smoke Test

- [x] 5.1 Update `run()` in [src-tauri/src/lib.rs](src-tauri/src/lib.rs) to create the `mpsc::channel`, spawn the OS event thread (macOS), and pass `rx` to `start_break_timer`
- [x] 5.2 Build the app (`cargo tauri dev`) and verify it starts without panics
- [x] 5.2a Fix: remove `.maximizable(false)` and `.minimizable(false)` from the break window builder — on macOS, tao calls `standardWindowButton_` to disable those buttons, which returns nil when `.decorations(false)` is set (no title bar = no buttons), causing a null-pointer panic on window creation
- [x] 5.2b Fix: upgrade tauri 2.2→2.11 / tao 0.31→0.35 — fixes a null-pointer panic in tao's `sendEvent:` override when `keyWindow` is nil (Accessory-policy app with no visible window) triggered on screen unlock; also update `objc2`/`objc2-foundation`/`objc2-app-kit`/`block2` to their matching 0.6/0.3/0.3/0.6 versions and replace the removed `NSOperation`+`block2` features with `NSRunLoop`
- [x] 5.2c Fix: call `ww.maximize()` after `set_focus()` instead of using `.maximized(true)` in the builder — in tao 0.35, `is_zoomed()` for a borderless window with no screen yet falls back to `NSWindow.isZoomed()` which incorrectly returns true, making the builder-time maximize a no-op; calling it post-focus ensures the window is on a screen and the check works correctly
- [x] 5.3 Manually verified idle reset
- [x] 5.4 Manually verified suspend rebase
- [x] 5.5 Manually verified lock rebase (also surfaced and fixed the `sendEvent:` crash)
