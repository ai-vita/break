mod tray;

use std::sync::mpsc;
use std::time::{Duration, Instant};
use tauri::{menu::MenuBuilder, Manager, WebviewUrl, WebviewWindowBuilder};

const BREAK_INTERVAL: Duration = Duration::from_secs(20 * 60);
const IDLE_RESET_THRESHOLD: Duration = Duration::from_secs(5 * 60);
const TICK_INTERVAL: Duration = Duration::from_secs(10);

#[derive(Clone, Copy)]
enum OsEvent {
    Suspend,
    Resume,
    Lock,
    Unlock,
}

#[tauri::command]
fn timer_done(app: tauri::AppHandle) {
    if let Some(break_window) = app.get_webview_window("break") {
        break_window.hide().unwrap();
    }
}

fn open_break(app: &tauri::AppHandle) {
    if let Some(break_window) = app.get_webview_window("break") {
        break_window.show().unwrap();
        break_window.set_focus().unwrap();
        break_window.navigate(break_window.url().unwrap()).unwrap();
        return;
    }

    let ww = WebviewWindowBuilder::new(app, "break", WebviewUrl::App("/break".into()))
        .title("Break")
        .inner_size(1200.0, 800.0)
        .center()
        .decorations(false)
        .shadow(false)
        .hidden_title(true)
        .always_on_top(true)
        .closable(false)
        .transparent(true)
        .disable_drag_drop_handler()
        .incognito(true)
        .visible_on_all_workspaces(true)
        .resizable(false)
        .devtools(false)
        .build()
        .unwrap();

    ww.set_focus().unwrap();
    ww.maximize().unwrap();
}

fn break_timer_loop(app_handle: tauri::AppHandle, rx: mpsc::Receiver<OsEvent>) {
    let mut next_break_at = Instant::now() + BREAK_INTERVAL;
    let mut paused_at: Option<Instant> = None;
    let mut consecutive_idle_failures: u32 = 0;
    let mut idle_disabled = false;

    loop {
        std::thread::sleep(TICK_INTERVAL);

        for event in rx.try_iter() {
            match event {
                OsEvent::Suspend | OsEvent::Lock => {
                    if paused_at.is_none() {
                        paused_at = Some(Instant::now());
                    }
                }
                OsEvent::Resume | OsEvent::Unlock => {
                    if let Some(paused) = paused_at.take() {
                        next_break_at += paused.elapsed();
                    }
                }
            }
        }

        if paused_at.is_some() {
            continue;
        }

        if !idle_disabled {
            match user_idle2::UserIdle::get_time() {
                Ok(idle) => {
                    consecutive_idle_failures = 0;
                    if Duration::from_secs(idle.as_seconds()) >= IDLE_RESET_THRESHOLD {
                        next_break_at = Instant::now() + BREAK_INTERVAL;
                        continue;
                    }
                }
                Err(_) => {
                    consecutive_idle_failures += 1;
                    if consecutive_idle_failures >= 3 {
                        idle_disabled = true;
                        eprintln!("break: idle detection disabled after 3 consecutive failures");
                    }
                }
            }
        }

        if Instant::now() >= next_break_at {
            open_break(&app_handle);
            next_break_at = Instant::now() + BREAK_INTERVAL;
        }
    }
}

fn start_break_timer(app_handle: tauri::AppHandle, rx: mpsc::Receiver<OsEvent>) {
    std::thread::spawn(move || break_timer_loop(app_handle, rx));
}

#[cfg(target_os = "macos")]
unsafe fn os_event_listener_loop(tx: mpsc::Sender<OsEvent>) {
    use std::ptr::NonNull;

    use block2::RcBlock;
    use objc2_app_kit::NSWorkspace;
    use objc2_foundation::{NSDistributedNotificationCenter, NSNotification, NSNotificationCenter, NSString};

    let subscribe = |nc: &NSNotificationCenter, name: &str, event: OsEvent| {
        let tx = tx.clone();
        let name = NSString::from_str(name);
        let _ = nc.addObserverForName_object_queue_usingBlock(
            Some(&*name),
            None,
            None,
            &*RcBlock::new(move |_: NonNull<NSNotification>| {
                let _ = tx.send(event);
            }),
        );
    };

    let workspace = NSWorkspace::sharedWorkspace();
    let workspace_nc = workspace.notificationCenter();
    let distributed_nc = NSDistributedNotificationCenter::defaultCenter();

    subscribe(&workspace_nc, "NSWorkspaceWillSleepNotification", OsEvent::Suspend);
    subscribe(&workspace_nc, "NSWorkspaceDidWakeNotification", OsEvent::Resume);
    subscribe(&distributed_nc, "com.apple.screenIsLocked", OsEvent::Lock);
    subscribe(&distributed_nc, "com.apple.screenIsUnlocked", OsEvent::Unlock);

    objc2_foundation::NSRunLoop::currentRunLoop().run();
}

#[cfg(target_os = "macos")]
fn start_os_event_listener(tx: mpsc::Sender<OsEvent>) {
    std::thread::spawn(move || unsafe { os_event_listener_loop(tx) });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            let _menu = MenuBuilder::new(app).copy().build()?;

            tray::create(app.app_handle())
                .unwrap()
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "break" => open_break(&app),
                    "quit" => {
                        app.exit(0);
                    }
                    _ => unreachable!(),
                });

            let (tx, rx) = mpsc::channel::<OsEvent>();

            #[cfg(target_os = "macos")]
            start_os_event_listener(tx);

            #[cfg(not(target_os = "macos"))]
            drop(tx);

            let app_handle = app.handle();
            start_break_timer(app_handle.clone(), rx);

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![timer_done])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
