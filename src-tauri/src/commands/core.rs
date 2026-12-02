use tauri::{AppHandle, State};

use crate::models::{
    AppError, AppSettings, AppSettingsPatch, BootstrapStateDto, CalendarRecord, CreateEventInput,
    CreateTaskInput, DiscardResultDto, EditScope, EventInstance, FtsSearchResult,
    MigrationResultDto, OAuthStatusDto, RsvpStatus, SendUpdates, SyncConflictDto, SyncStatusDto,
    TaskListRecord, TaskRecord, UpdateCalendarInput, UpdateEventInput, UpdateTaskInput,
};
use crate::state::AppState;

fn unimpl() -> AppError {
    AppError::internal("Core commands stub")
}

#[tauri::command]
pub async fn get_bootstrap_state(_app: AppHandle, _state: State<'_, AppState>) -> Result<BootstrapStateDto, AppError> {
    Err(unimpl())
}

#[tauri::command]
pub async fn query_event_instances(
    _state: State<'_, AppState>,
    _range_start: String,
    _range_end: String,
    _calendar_ids: Option<Vec<String>>,
) -> Result<Vec<EventInstance>, AppError> {
    Err(unimpl())
}

#[tauri::command]
pub async fn search_fts(
    _state: State<'_, AppState>,
    _query: String,
    _limit: Option<usize>,
) -> Result<FtsSearchResult, AppError> {
    Err(unimpl())
}

#[tauri::command]
pub async fn create_event(
    _app: AppHandle,
    _state: State<'_, AppState>,
    _input: CreateEventInput,
) -> Result<EventInstance, AppError> {
    Err(unimpl())
}

#[tauri::command]
pub async fn update_event(
    _app: AppHandle,
    _state: State<'_, AppState>,
    _input: UpdateEventInput,
) -> Result<EventInstance, AppError> {
    Err(unimpl())
}

#[tauri::command]
pub async fn delete_event(
    _app: AppHandle,
    _state: State<'_, AppState>,
    _event_id: String,
    _scope: EditScope,
    _instance_start: Option<String>,
    _send_updates: Option<SendUpdates>,
) -> Result<(), AppError> {
    Err(unimpl())
}

#[tauri::command]
pub async fn rsvp_event(
    _app: AppHandle,
    _state: State<'_, AppState>,
    _event_id: String,
    _instance_start: Option<String>,
    _response: RsvpStatus,
    _scope: Option<EditScope>,
) -> Result<EventInstance, AppError> {
    Err(unimpl())
}

#[tauri::command]
pub async fn update_calendar(
    _app: AppHandle,
    _state: State<'_, AppState>,
    _input: UpdateCalendarInput,
) -> Result<CalendarRecord, AppError> {
    Err(unimpl())
}

#[tauri::command]
pub async fn list_task_lists(_state: State<'_, AppState>) -> Result<Vec<TaskListRecord>, AppError> {
    Err(unimpl())
}

#[tauri::command]
pub async fn list_tasks(
    _state: State<'_, AppState>,
    _task_list_id: Option<String>,
    _include_completed: Option<bool>,
) -> Result<Vec<TaskRecord>, AppError> {
    Err(unimpl())
}

#[tauri::command]
pub async fn create_task(
    _app: AppHandle,
    _state: State<'_, AppState>,
    _input: CreateTaskInput,
) -> Result<TaskRecord, AppError> {
    Err(unimpl())
}

#[tauri::command]
pub async fn toggle_task(
    _app: AppHandle,
    _state: State<'_, AppState>,
    _task_id: String,
    _completed: bool,
) -> Result<TaskRecord, AppError> {
    Err(unimpl())
}

#[tauri::command]
pub async fn update_task(
    _app: AppHandle,
    _state: State<'_, AppState>,
    _input: UpdateTaskInput,
) -> Result<TaskRecord, AppError> {
    Err(unimpl())
}

#[tauri::command]
pub async fn delete_task(
    _app: AppHandle,
    _state: State<'_, AppState>,
    _task_id: String,
) -> Result<(), AppError> {
    Err(unimpl())
}

#[tauri::command]
pub async fn get_settings(_state: State<'_, AppState>) -> Result<AppSettings, AppError> {
    Err(unimpl())
}

#[tauri::command]
pub async fn update_settings(
    _app: AppHandle,
    _state: State<'_, AppState>,
    _patch: AppSettingsPatch,
) -> Result<AppSettings, AppError> {
    Err(unimpl())
}

#[tauri::command]
pub async fn oauth_start(
    _app: AppHandle,
    _state: State<'_, AppState>,
    _client_id: Option<String>,
    _client_secret: Option<String>,
) -> Result<OAuthStatusDto, AppError> {
    Err(unimpl())
}

#[tauri::command]
pub async fn oauth_status(_state: State<'_, AppState>) -> Result<OAuthStatusDto, AppError> {
    Err(unimpl())
}

#[tauri::command]
pub async fn oauth_disconnect(
    _app: AppHandle,
    _state: State<'_, AppState>,
) -> Result<OAuthStatusDto, AppError> {
    Err(unimpl())
}

#[tauri::command]
pub async fn sync_now(_state: State<'_, AppState>) -> Result<SyncStatusDto, AppError> {
    Err(unimpl())
}

#[tauri::command]
pub async fn get_sync_status(_state: State<'_, AppState>) -> Result<SyncStatusDto, AppError> {
    Err(unimpl())
}

#[tauri::command]
pub async fn list_conflicts(
    _state: State<'_, AppState>,
    _include_resolved: Option<bool>,
) -> Result<Vec<SyncConflictDto>, AppError> {
    Err(unimpl())
}

#[tauri::command]
pub async fn restore_conflict(
    _app: AppHandle,
    _state: State<'_, AppState>,
    _conflict_id: String,
) -> Result<(), AppError> {
    Err(unimpl())
}

#[tauri::command]
pub async fn dismiss_conflict(
    _app: AppHandle,
    _state: State<'_, AppState>,
    _conflict_id: String,
) -> Result<(), AppError> {
    Err(unimpl())
}

#[tauri::command]
pub async fn migrate_local_to_google(
    _app: AppHandle,
    _state: State<'_, AppState>,
) -> Result<MigrationResultDto, AppError> {
    Err(unimpl())
}

#[tauri::command]
pub async fn discard_local_data(
    _app: AppHandle,
    _state: State<'_, AppState>,
) -> Result<DiscardResultDto, AppError> {
    Err(unimpl())
}
