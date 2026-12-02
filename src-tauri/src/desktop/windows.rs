use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};

use crate::models::{AppError, ToastFocusPayload, WindowKind};
use crate::state::AppState;

const POPOVER_W: f64 = 368.0;
const POPOVER_H: f64 = 492.0;
const POPOVER_MARGIN: f64 = 12.0;
const QUICKADD_W: f64 = 540.0;
const QUICKADD_H: f64 = 260.0;
const BLUR_DESTROY_GRACE_MS: u64 = 150;
const TOGGLE_DEBOUNCE_MS: u64 = 280;

static POPOVER_FOCUS_GEN: AtomicU64 = AtomicU64::new(0);
static QUICKADD_FOCUS_GEN: AtomicU64 = AtomicU64::new(0);
static LAST_POPOVER_BLUR_MS: AtomicU64 = AtomicU64::new(0);

fn epoch_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn window_label(kind: WindowKind) -> &'static str {
    match kind {
        WindowKind::Main => "main",
        WindowKind::Popover => "popover",
        WindowKind::Quickadd => "quickadd",
    }
}

pub fn should_open_main_on_startup(args: &[String]) -> bool {
    !args.iter().any(|raw| {
        let cleaned = raw.trim().trim_matches('"');
        cleaned.eq_ignore_ascii_case("--minimized")
            || cleaned.to_ascii_lowercase().starts_with("gcalender://")
    })
}

fn logical_work_area(app: &AppHandle) -> (f64, f64, f64, f64) {
    if let Ok(Some(mon)) = app.primary_monitor() {
        let scale = mon.scale_factor().max(1.0);
        let wa = mon.work_area();
        let x = f64::from(wa.position.x) / scale;
        let y = f64::from(wa.position.y) / scale;
        let w = f64::from(wa.size.width) / scale;
        let h = f64::from(wa.size.height) / scale;
        return (x, y, w, h);
    }
    (0.0, 0.0, 1280.0, 720.0)
}

fn attach_blur_destroy(
    win: &WebviewWindow,
    app: &AppHandle,
    focus_gen: &'static AtomicU64,
    label: &'static str,
    record_blur_ms: bool,
) {
    let app_ev = app.clone();
    win.on_window_event(move |event| {
        if let WindowEvent::Focused(focused) = event {
            if *focused {
                focus_gen.fetch_add(1, Ordering::SeqCst);
            } else {
                let epoch = focus_gen.fetch_add(1, Ordering::SeqCst) + 1;
                let app_task = app_ev.clone();
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(Duration::from_millis(BLUR_DESTROY_GRACE_MS)).await;
                    if focus_gen.load(Ordering::SeqCst) == epoch {
                        if record_blur_ms {
                            LAST_POPOVER_BLUR_MS.store(epoch_millis(), Ordering::SeqCst);
                        }
                        let app_main = app_task.clone();
                        let _ = app_task.run_on_main_thread(move || {
                            if let Some(w) = app_main.get_webview_window(label) {
                                let _ = w.destroy();
                            }
                        });
                    }
                });
            }
        }
    });
}

fn build_or_focus_on_main(
    app: &AppHandle,
    kind: WindowKind,
    focus: Option<ToastFocusPayload>,
) -> Result<(), AppError> {
    let label = window_label(kind);

    if let Some(win) = app.get_webview_window(label) {
        if kind == WindowKind::Popover {
            POPOVER_FOCUS_GEN.fetch_add(1, Ordering::SeqCst);
        } else if kind == WindowKind::Quickadd {
            QUICKADD_FOCUS_GEN.fetch_add(1, Ordering::SeqCst);
        }

        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();

        if let Some(payload) = focus {
            if let Some(state) = app.try_state::<AppState>() {
                if let Ok(mut guard) = state.pending_focus.lock() {
                    *guard = None;
                }
            }
            let _ = app.emit("gcal://toast-focus", &payload);
        }
        return Ok(());
    }

    if let Some(payload) = focus {
        if let Some(state) = app.try_state::<AppState>() {
            if let Ok(mut guard) = state.pending_focus.lock() {
                *guard = Some(payload);
            }
        }
    }

    let (wa_x, wa_y, wa_w, wa_h) = logical_work_area(app);

    match kind {
        WindowKind::Main => {
            WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
                .title("GCalender")
                .inner_size(1200.0, 780.0)
                .min_inner_size(720.0, 560.0)
                .decorations(true)
                .resizable(true)
                .center()
                .visible(true)
                .build()?;
        }
        WindowKind::Popover => {
            POPOVER_FOCUS_GEN.fetch_add(1, Ordering::SeqCst);
            let x = (wa_x + wa_w - POPOVER_W - POPOVER_MARGIN).max(wa_x + POPOVER_MARGIN);
            let y = (wa_y + wa_h - POPOVER_H - POPOVER_MARGIN).max(wa_y + POPOVER_MARGIN);

            let win = WebviewWindowBuilder::new(
                app,
                "popover",
                WebviewUrl::App("popover.html".into()),
            )
            .title("GCalender")
            .inner_size(POPOVER_W, POPOVER_H)
            .position(x, y)
            .decorations(false)
            .resizable(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .focused(true)
            .visible(true)
            .build()?;

            attach_blur_destroy(&win, app, &POPOVER_FOCUS_GEN, "popover", true);
        }
        WindowKind::Quickadd => {
            QUICKADD_FOCUS_GEN.fetch_add(1, Ordering::SeqCst);
            let x = (wa_x + (wa_w - QUICKADD_W) * 0.5).max(wa_x);
            let y = (wa_y + (wa_h - QUICKADD_H) * 0.28).max(wa_y);

            let win = WebviewWindowBuilder::new(
                app,
                "quickadd",
                WebviewUrl::App("quickadd.html".into()),
            )
            .title("GCalender Quick-Add")
            .inner_size(QUICKADD_W, QUICKADD_H)
            .position(x, y)
            .decorations(false)
            .resizable(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .focused(true)
            .visible(true)
            .build()?;

            attach_blur_destroy(&win, app, &QUICKADD_FOCUS_GEN, "quickadd", false);
        }
    }

    Ok(())
}

pub fn request_open_window(
    app: &AppHandle,
    kind: WindowKind,
    focus: Option<ToastFocusPayload>,
) {
    let app_clone = app.clone();
    let _ = app.run_on_main_thread(move || {
        let _ = build_or_focus_on_main(&app_clone, kind, focus);
    });
}

pub async fn open_window_async(
    app: &AppHandle,
    kind: WindowKind,
    focus: Option<ToastFocusPayload>,
) -> Result<(), AppError> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    let app_clone = app.clone();
    app.run_on_main_thread(move || {
        let res = build_or_focus_on_main(&app_clone, kind, focus);
        let _ = tx.send(res);
    })?;
    rx.await
        .map_err(|_| AppError::desktop("Main thread window builder dropped"))?
}

pub fn toggle_popover(app: &AppHandle) {
    let app_clone = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(win) = app_clone.get_webview_window("popover") {
            POPOVER_FOCUS_GEN.fetch_add(1, Ordering::SeqCst);
            let _ = win.destroy();
            return;
        }
        let elapsed = epoch_millis().saturating_sub(LAST_POPOVER_BLUR_MS.load(Ordering::SeqCst));
        if elapsed < TOGGLE_DEBOUNCE_MS {
            return;
        }
        let _ = build_or_focus_on_main(&app_clone, WindowKind::Popover, None);
    });
}

pub fn toggle_quickadd(app: &AppHandle) {
    let app_clone = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(win) = app_clone.get_webview_window("quickadd") {
            QUICKADD_FOCUS_GEN.fetch_add(1, Ordering::SeqCst);
            let _ = win.destroy();
            return;
        }
        let _ = build_or_focus_on_main(&app_clone, WindowKind::Quickadd, None);
    });
}

pub fn destroy_window(win: &WebviewWindow) -> Result<(), AppError> {
    match win.label() {
        "popover" => {
            POPOVER_FOCUS_GEN.fetch_add(1, Ordering::SeqCst);
        }
        "quickadd" => {
            QUICKADD_FOCUS_GEN.fetch_add(1, Ordering::SeqCst);
        }
        _ => {}
    }
    win.destroy().map_err(AppError::from)
}
