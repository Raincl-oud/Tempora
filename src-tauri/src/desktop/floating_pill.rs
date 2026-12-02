#![cfg(windows)]

use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::atomic::Ordering;

use tauri::AppHandle;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWM_WINDOW_CORNER_PREFERENCE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::InvalidateRect;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows::Win32::UI::WindowsAndMessaging::{
    CREATESTRUCTW, CS_HREDRAW, CS_VREDRAW, CreateWindowExW, DefWindowProcW, DestroyWindow,
    GWLP_USERDATA, GetCursorPos, GetWindowLongPtrW, GetWindowRect, HWND_TOPMOST, IDC_HAND,
    LoadCursorW, RegisterClassExW, SPI_GETWORKAREA, SW_SHOWNOACTIVATE, SWP_NOACTIVATE,
    SWP_NOSIZE, SWP_NOZORDER, SetWindowLongPtrW, SetWindowPos, ShowWindow, SystemParametersInfoW,
    WM_APP, WM_DPICHANGED, WM_ERASEBKGND, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
    WM_NCCREATE, WM_NCDESTROY, WM_PAINT, WM_POWERBROADCAST, WM_RBUTTONUP, WM_SETTINGCHANGE,
    WNDCLASSEXW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::w;

const WM_MOUSELEAVE: u32 = 0x02A3;

use crate::desktop::d2d_renderer::D2dRenderer;
use crate::desktop::taskbar_widget::{
    WidgetSharedState, handle_power_broadcast, handle_setting_change, paint_widget_hwnd,
    set_host_status, show_native_context_menu, track_mouse_leave,
};
use crate::desktop::windows::toggle_popover;
use crate::models::{TaskbarHostMode, TaskbarHostStatus};

pub const WM_APP_UPDATE_MODEL: u32 = WM_APP + 101;
const PILL_WIDTH_DIP: f64 = 248.0;
const PILL_HEIGHT_DIP: f64 = 42.0;
const PILL_MARGIN_DIP: f64 = 12.0;
const DRAG_THRESHOLD_PX: i32 = 5;

struct PillWindowState {
    app: AppHandle,
    shared: Arc<WidgetSharedState>,
    renderer: RefCell<Option<D2dRenderer>>,
    hovered: bool,
    dragging: bool,
    moved_during_drag: bool,
    drag_start_cursor: POINT,
    drag_start_win: POINT,
}

static PILL_CLASS_REG: std::sync::Once = std::sync::Once::new();

fn ensure_pill_class_registered() {
    PILL_CLASS_REG.call_once(|| unsafe {
        let hinst = GetModuleHandleW(None).ok().map(|m| m.into());
        let cursor = LoadCursorW(None, IDC_HAND).ok().unwrap_or_default();
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(pill_wnd_proc),
            hInstance: hinst.unwrap_or_default(),
            hCursor: cursor,
            lpszClassName: w!("GCalenderFloatingPillWnd"),
            ..Default::default()
        };
        let _ = RegisterClassExW(&wc);
    });
}

pub fn create_floating_pill(
    app: &AppHandle,
    shared: Arc<WidgetSharedState>,
    reason: Option<String>,
) -> Option<HWND> {
    ensure_pill_class_registered();

    let dpi = unsafe { GetDpiForSystem().max(96) };
    let scale = f64::from(dpi) / 96.0;
    let px_w = (PILL_WIDTH_DIP * scale).round() as i32;
    let px_h = (PILL_HEIGHT_DIP * scale).round() as i32;
    let margin = (PILL_MARGIN_DIP * scale).round() as i32;

    let mut work = RECT::default();
    let _ = unsafe {
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some((&mut work as *mut RECT).cast()),
            Default::default(),
        )
    };
    let pos_x = (work.right - px_w - margin).max(work.left + margin);
    let pos_y = (work.bottom - px_h - margin).max(work.top + margin);

    let state = Box::new(PillWindowState {
        app: app.clone(),
        shared: shared.clone(),
        renderer: RefCell::new(D2dRenderer::new().ok()),
        hovered: false,
        dragging: false,
        moved_during_drag: false,
        drag_start_cursor: POINT::default(),
        drag_start_win: POINT::default(),
    });
    let raw_ptr = Box::into_raw(state);

    let hinst = unsafe { GetModuleHandleW(None).ok().map(|m| m.into()) };
    let hwnd = match unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            w!("GCalenderFloatingPillWnd"),
            w!("GCalender"),
            WS_POPUP,
            pos_x,
            pos_y,
            px_w,
            px_h,
            None,
            None,
            hinst,
            Some(raw_ptr.cast()),
        )
    } {
        Ok(h) => h,
        Err(_) => {
            unsafe { drop(Box::from_raw(raw_ptr)) };
            return None;
        }
    };

    unsafe {
        let corner_pref: DWM_WINDOW_CORNER_PREFERENCE = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&corner_pref as *const DWM_WINDOW_CORNER_PREFERENCE).cast(),
            std::mem::size_of_val(&corner_pref) as u32,
        );
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        let _ = SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            pos_x,
            pos_y,
            px_w,
            px_h,
            SWP_NOACTIVATE,
        );
    }

    shared.active_hwnd.store(hwnd.0 as isize, Ordering::SeqCst);
    set_host_status(
        app,
        TaskbarHostStatus {
            mode: TaskbarHostMode::FloatingFallback,
            width: PILL_WIDTH_DIP,
            height: PILL_HEIGHT_DIP,
            dpi,
            reason,
        },
    );
    let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
    Some(hwnd)
}

pub fn destroy_floating_pill(hwnd: HWND, shared: &WidgetSharedState) {
    let raw = hwnd.0 as isize;
    let _ = shared.active_hwnd.compare_exchange(raw, 0, Ordering::SeqCst, Ordering::SeqCst);
    unsafe {
        let _ = DestroyWindow(hwnd);
    }
}

unsafe extern "system" fn pill_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let res = catch_unwind(AssertUnwindSafe(|| unsafe {
        pill_wnd_proc_inner(hwnd, msg, wparam, lparam)
    }));
    match res {
        Ok(lr) => lr,
        Err(_) => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

unsafe fn pill_wnd_proc_inner(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_NCCREATE {
        let cs = unsafe { &*(lparam.0 as *const CREATESTRUCTW) };
        if !cs.lpCreateParams.is_null() {
            unsafe {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
            }
        }
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    }

    let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut PillWindowState };
    if state_ptr.is_null() {
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    }

    if msg == WM_NCDESTROY {
        unsafe {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            drop(Box::from_raw(state_ptr));
        }
        return LRESULT(0);
    }

    let state = unsafe { &mut *state_ptr };

    match msg {
        WM_ERASEBKGND => LRESULT(1),
        WM_APP_UPDATE_MODEL => {
            let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
            LRESULT(0)
        }
        WM_PAINT => {
            paint_widget_hwnd(hwnd, &state.renderer, &state.shared, state.hovered, true);
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            if !state.hovered {
                state.hovered = true;
                track_mouse_leave(hwnd);
            }
            if state.dragging {
                let mut pt = POINT::default();
                if unsafe { GetCursorPos(&mut pt) }.is_ok() {
                    let dx = pt.x - state.drag_start_cursor.x;
                    let dy = pt.y - state.drag_start_cursor.y;
                    if dx.abs() >= DRAG_THRESHOLD_PX || dy.abs() >= DRAG_THRESHOLD_PX {
                        state.moved_during_drag = true;
                    }
                    if state.moved_during_drag {
                        let _ = unsafe {
                            SetWindowPos(
                                hwnd,
                                Some(HWND_TOPMOST),
                                state.drag_start_win.x + dx,
                                state.drag_start_win.y + dy,
                                0,
                                0,
                                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                            )
                        };
                    }
                }
            }
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            state.hovered = false;
            let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let mut cursor = POINT::default();
            let mut win_rect = RECT::default();
            if unsafe { GetCursorPos(&mut cursor) }.is_ok()
                && unsafe { GetWindowRect(hwnd, &mut win_rect) }.is_ok()
            {
                state.dragging = true;
                state.moved_during_drag = false;
                state.drag_start_cursor = cursor;
                state.drag_start_win = POINT {
                    x: win_rect.left,
                    y: win_rect.top,
                };
                unsafe {
                    SetCapture(hwnd);
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let was_drag = state.moved_during_drag;
            if state.dragging {
                state.dragging = false;
                state.moved_during_drag = false;
                let _ = unsafe { ReleaseCapture() };
            }
            if !was_drag {
                let app = state.app.clone();
                toggle_popover(&app);
            }
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            show_native_context_menu(hwnd, &state.app, &state.shared);
            LRESULT(0)
        }
        WM_DPICHANGED => {
            if let Ok(mut renderer_opt) = state.renderer.try_borrow_mut() {
                if let Some(renderer) = renderer_opt.as_mut() {
                    renderer.invalidate_target();
                }
            }
            let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
            LRESULT(0)
        }
        WM_SETTINGCHANGE => {
            handle_setting_change(&state.shared, hwnd);
            LRESULT(0)
        }
        WM_POWERBROADCAST => {
            handle_power_broadcast(&state.app, &state.shared, wparam);
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}
