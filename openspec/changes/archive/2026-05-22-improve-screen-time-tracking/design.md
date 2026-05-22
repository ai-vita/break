## Context

The app's entire backend timer is a single function in [src-tauri/src/lib.rs](src-tauri/src/lib.rs#L47-L52):

```rust
fn start_break_timer(app_handle: tauri::AppHandle) {
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(20 * 60));
        open_break(&app_handle);
    });
}
```

No async runtime. No shared state. One thread, one sleep. The redesign must keep this simplicity while adding three layers of awareness: idle time, suspend/resume, and lock/unlock.

Industry reference: [Focust's IdleMonitor](https://github.com/pilgrimlyieu/Focust/blob/main/src-tauri/src/monitors/idle.rs) (Tauri app using `user-idle2`) and [stretchly's break planner](https://github.com/hovancik/stretchly/blob/trunk/app/main.js#L454-L488) validate this approach at production scale.

## Goals / Non-Goals

**Goals:**
- Only count time the user is actively at the keyboard
- Rebase break deadline after suspend/wake and lock/unlock
- Treat long idle periods as natural breaks (reset semantics)
- Stay threaded — no tokio, no async executor
- macOS suspend/lock events in this change; Linux/Windows OS events deferred

**Non-Goals:**
- Windows suspend/lock/unlock events (`WM_POWERBROADCAST`, `WTSRegisterSessionNotification`)
- Linux suspend/lock events via `zbus`/`logind`
- Display-sleep detection separate from system suspend
- Configurable thresholds (hardcoded defaults for now)

## Decisions

### D1: Deadline-based tick loop over `thread::sleep(20min)`

Store `next_break_at: Instant`, tick every 10 seconds, compare to `Instant::now()`.

**Why**: A sleep loop has no way to rebase after suspend. An `Instant`-based deadline makes rebasing trivial: `next_break_at += elapsed_while_paused`. Focust and stretchly both use this pattern.

**10-second interval**: adequate resolution for a 20-minute cycle (0.8% jitter max), far cheaper than 1-second polling. Focust uses the same interval.

**Alternatives considered**: `tokio::time::interval` — rejected because it pulls in an async runtime for no benefit here.

### D2: `user-idle2` for idle detection

Single call: `UserIdle::get_time()?.as_seconds()`. No feature flags; platform backend selected at compile time.

**Backends** ([crates.io](https://crates.io/crates/user-idle2), v0.6.2):
| Platform | Backend |
|---|---|
| macOS | IOKit `CGEventSourceSecondsSinceLastEventType` — no permission prompt |
| Windows | `GetLastInputInfo` |
| Linux X11 | `XScreenSaverQueryInfo` |
| Linux Wayland | `org.gnome.Mutter.IdleMonitor` DBus (GNOME), `org.kde.ScreenSaver` DBus (KDE) |

Self-disable after 3 consecutive failures (Focust pattern) — graceful degradation on unsupported Wayland compositors.

**Alternatives considered**: `user-idle` (older, no Wayland backends), direct IOKit FFI (unnecessary).

### D3: Reset semantics for idle, not pause

When `idle_time >= IDLE_RESET_THRESHOLD` (5 min): set `next_break_at = Instant::now() + BREAK_INTERVAL`.

**Why**: Matches stretchly's [naturalBreaksManager](https://github.com/hovancik/stretchly/blob/trunk/app/utils/naturalBreaksManager.js#L36-L64) and this app's identical use case. If you were idle for 7 minutes, you just took a break — the clock starts fresh. Pause semantics ("resume from where you were") would fire a break 5 minutes after returning from a 7-minute coffee break, which is wrong.

### D4: `mpsc::channel` for OS events, separate thread

A dedicated macOS notification thread subscribes to `NSWorkspaceWillSleepNotification`, `NSWorkspaceDidWakeNotification` (via [`objc2-app-kit`](https://crates.io/crates/objc2-app-kit)), and `com.apple.screenIsLocked`/`com.apple.screenIsUnlocked` (via `NSDistributedNotificationCenter`). It sends `OsEvent` variants over a `std::sync::mpsc::Sender`. The tick loop drains the receiver each iteration.

**Why a channel over shared `AtomicBool`**: cleaner ownership, naturally handles multiple event types, no polling of shared memory.

### D5: macOS-first for OS events

`#[cfg(target_os = "macos")]` gates the event thread. On other platforms, the timer runs without suspend/lock awareness — idle detection still covers most cases.

**Why**: The app already has `macos-private-api` in Cargo.toml, signaling macOS as the primary target. Windows message-pump code (`SetWindowSubclass`, `WTSRegisterSessionNotification`) adds ~100 lines of `unsafe`. Linux `zbus`/`logind` adds a heavyweight async dep. Both deferred.

## Risks / Trade-offs

**[macOS only for OS events]** → Linux/Windows users won't get suspend/lock correction. Mitigated by idle detection, which handles most real-world "walked away" scenarios anyway.

**[Wayland sway/wlroots idle gap]** → `user-idle2` returns `Err` on compositors without Mutter/KDE DBus. Mitigated by self-disable pattern — timer runs as if idle detection is off, no crash.

**[`objc2` API surface]** → The `objc2` ecosystem is actively evolving. Pin to `objc2 = "0.6"`, `objc2-foundation = "0.3"`, `objc2-app-kit = "0.3"`, `block2 = "0.6"` in Cargo.toml. The notification subscription pattern needed here is stable and well-documented.

**[Instant monotonicity on Windows]** → `std::time::Instant` on Windows is backed by `QueryPerformanceCounter`, which **does** advance during system sleep. Without OS event handling on Windows, a 2-hour suspend would cause an immediate break on wake. Acceptable for now given macOS-first scope.

## Open Questions

- Should the idle threshold (5 min) and break interval (20 min) be exposed as constants in a dedicated `config.rs` or stay inline? Given the app has no settings UI, inline constants in the timer module are fine for now.
