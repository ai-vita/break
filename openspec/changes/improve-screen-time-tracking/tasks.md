## 1. Dependencies

- [ ] 1.1 Add `user-idle2 = "0.6.2"` to `[dependencies]` in [src-tauri/Cargo.toml](src-tauri/Cargo.toml)
- [ ] 1.2 Add `objc2 = "0.5"`, `objc2-foundation = "0.2"`, `objc2-app-kit = "0.2"` under `[target.'cfg(target_os = "macos")'.dependencies]` in [src-tauri/Cargo.toml](src-tauri/Cargo.toml)
- [ ] 1.3 Run `cargo fetch` in `src-tauri/` and confirm the build compiles with new deps

## 2. Deadline-based Timer Core

- [ ] 2.1 Define constants `BREAK_INTERVAL: Duration` (20 min) and `IDLE_RESET_THRESHOLD: Duration` (5 min) and `TICK_INTERVAL: Duration` (10 s) at the top of [src-tauri/src/lib.rs](src-tauri/src/lib.rs)
- [ ] 2.2 Define `enum OsEvent { Suspend, Resume, Lock, Unlock }` in [src-tauri/src/lib.rs](src-tauri/src/lib.rs)
- [ ] 2.3 Replace the body of `start_break_timer` with a tick loop: store `next_break_at: Instant`, sleep `TICK_INTERVAL`, compare to `Instant::now()`
- [ ] 2.4 Add `mpsc::Receiver<OsEvent>` parameter to `start_break_timer` and drain it each tick; handle `Suspend`/`Lock` by setting `paused_at = Some(Instant::now())`, handle `Resume`/`Unlock` by extending `next_break_at` by elapsed pause time and clearing `paused_at`

## 3. Idle Detection

- [ ] 3.1 In the tick loop, call `user_idle2::UserIdle::get_time()` each tick when not paused
- [ ] 3.2 If `idle_secs >= IDLE_RESET_THRESHOLD`: set `next_break_at = Instant::now() + BREAK_INTERVAL` and `continue` (skip deadline check this tick)
- [ ] 3.3 Track `consecutive_idle_failures: u32`; on `Err` increment it; if ≥ 3, set `idle_disabled = true` and log a warning; skip idle check when `idle_disabled`

## 4. macOS OS Event Thread

- [ ] 4.1 Create `#[cfg(target_os = "macos")]` function `start_os_event_listener(tx: mpsc::Sender<OsEvent>)` in [src-tauri/src/lib.rs](src-tauri/src/lib.rs) (or a new `src-tauri/src/os_events.rs` module)
- [ ] 4.2 Subscribe to `NSWorkspaceWillSleepNotification` and `NSWorkspaceDidWakeNotification` via `objc2_app_kit::NSWorkspace::sharedWorkspace().notificationCenter()` — send `OsEvent::Suspend` and `OsEvent::Resume` respectively
- [ ] 4.3 Subscribe to `com.apple.screenIsLocked` and `com.apple.screenIsUnlocked` via `objc2_foundation::NSDistributedNotificationCenter::defaultCenter()` — send `OsEvent::Lock` and `OsEvent::Unlock` respectively
- [ ] 4.4 Spawn the OS event listener thread from `run()` before `start_break_timer`; pass `tx` to the listener and `rx` to the timer; add a no-op `rx` stub on non-macOS targets so the code compiles cross-platform

## 5. Wiring & Smoke Test

- [ ] 5.1 Update `run()` in [src-tauri/src/lib.rs](src-tauri/src/lib.rs) to create the `mpsc::channel`, spawn the OS event thread (macOS), and pass `rx` to `start_break_timer`
- [ ] 5.2 Build the app (`cargo tauri dev`) and verify it starts without panics
- [ ] 5.3 Manually verify idle reset: leave keyboard/mouse untouched for 5+ minutes, confirm in logs/debug output that `next_break_at` is reset
- [ ] 5.4 Manually verify suspend rebase: sleep the Mac, wake it, confirm no immediate break fires and the countdown continues from where it left off
- [ ] 5.5 Manually verify lock rebase: lock screen (`Cmd+Ctrl+Q`), unlock, confirm no immediate break fires
