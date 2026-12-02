use tauri::{AppHandle, State, WebviewWindow};

use crate::models::{AppError, TaskbarHostStatus, WindowKind};
use crate::state::AppState;

fn unimpl() -> AppError {
    AppError::internal("Desktop commands stub")
}

#[tauri::command]
pub async fn open_window(
    _app: AppHandle,
    _state: State<'_, AppState>,
    _window: WindowKind,
    _focus_event_id: Option<String>,
    _focus_instance_start: Option<String>,
) -> Result<(), AppError> {
    Err(unimpl())
}

#[tauri::command]
pub async fn close_current_window(_window: WebviewWindow) -> Result<(), AppError> {
    Err(unimpl())
}

#[tauri::command]
pub async fn get_taskbar_host_status(_state: State<'_, AppState>) -> Result<TaskbarHostStatus, AppError> {
    Err(unimpl())
}

#[tauri::command]
pub async fn test_toast_notification(_state: State<'_, AppState>) -> Result<(), AppError> {
    Err(unimpl())
}

#[tauri::command]
pub async fn snooze_reminder(
    _app: AppHandle,
    _state: State<'_, AppState>,
    _event_id: String,
    _instance_start: String,
    _minutes: Option<u32>,
) -> Result<(), AppError> {
    Err(unimpl())
}
