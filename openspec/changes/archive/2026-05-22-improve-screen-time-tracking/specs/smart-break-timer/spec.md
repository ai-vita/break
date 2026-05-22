## ADDED Requirements

### Requirement: Timer uses deadline-based scheduling
The system SHALL maintain a `next_break_at` deadline rather than sleeping for a fixed duration, so the remaining time can be inspected and corrected at any point.

#### Scenario: Break fires at deadline
- **WHEN** the current time reaches or passes `next_break_at`
- **THEN** the break window is opened and `next_break_at` is reset to `now + BREAK_INTERVAL`

#### Scenario: Timer ticks every 10 seconds
- **WHEN** the timer is running
- **THEN** the deadline is checked at most every 10 seconds, not every second

### Requirement: Idle time resets the break deadline
The system SHALL reset `next_break_at` to `now + BREAK_INTERVAL` when the user has been idle for at least `IDLE_RESET_THRESHOLD` (5 minutes), treating the idle period as a natural break.

#### Scenario: Long idle resets deadline
- **WHEN** `UserIdle::get_time()` returns a duration ≥ `IDLE_RESET_THRESHOLD`
- **THEN** `next_break_at` is set to `Instant::now() + BREAK_INTERVAL` and no break is shown

#### Scenario: Short idle does not reset deadline
- **WHEN** `UserIdle::get_time()` returns a duration < `IDLE_RESET_THRESHOLD`
- **THEN** `next_break_at` is unchanged and deadline evaluation continues normally

#### Scenario: Idle detection failure degrades gracefully
- **WHEN** `UserIdle::get_time()` returns an error 3 or more consecutive times
- **THEN** idle detection is disabled for the session and the timer continues without it

### Requirement: System suspend pauses the timer on macOS
The system SHALL pause deadline advancement when the OS suspends and rebase `next_break_at` on resume, so time spent asleep does not count toward the next break.

#### Scenario: Suspend pauses the timer
- **WHEN** `NSWorkspaceWillSleepNotification` is received
- **THEN** the timer enters a paused state and records `paused_at`

#### Scenario: Resume rebases the deadline
- **WHEN** `NSWorkspaceDidWakeNotification` is received and the timer is paused
- **THEN** `next_break_at` is extended by the elapsed pause duration and the timer resumes

### Requirement: Screen lock pauses the timer on macOS
The system SHALL pause deadline advancement when the screen is locked and rebase `next_break_at` on unlock, so time spent locked does not count toward the next break.

#### Scenario: Lock pauses the timer
- **WHEN** the `com.apple.screenIsLocked` distributed notification is received
- **THEN** the timer enters a paused state and records `paused_at`

#### Scenario: Unlock rebases the deadline
- **WHEN** the `com.apple.screenIsUnlocked` distributed notification is received and the timer is paused
- **THEN** `next_break_at` is extended by the elapsed pause duration and the timer resumes

### Requirement: Break window interface is unchanged
The system SHALL continue to use `open_break()` to trigger break windows and the `timer_done` Tauri command to dismiss them, with no changes to the frontend interface.

#### Scenario: Break opens as before
- **WHEN** the deadline is reached
- **THEN** `open_break(&app_handle)` is called, identical to the previous behavior

#### Scenario: Timer done dismisses window
- **WHEN** the frontend invokes the `timer_done` command
- **THEN** the break window is hidden, unchanged from current behavior
