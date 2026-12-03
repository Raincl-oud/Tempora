use std::collections::HashMap;
use std::time::Duration;

use chrono::{DateTime, NaiveDate, Utc};
use chrono_tz::Tz;
use serde_json::json;
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_opener::OpenerExt;
use uuid::Uuid;

use crate::db::{NewSyncQueueOp, SyncQueueAction, SyncQueueEntity};
use crate::google::auth::{
    clear_oauth_tokens, load_oauth_status, load_oauth_tokens, run_loopback_pkce_flow,
    save_client_credentials, KeyringStore,
};
use crate::google::calendar_api::{CalendarApiClient, GOOGLE_CALENDAR_API_BASE};
use crate::google::migrate::{
    discard_local_data as run_discard_local, handle_post_signin_demo_and_migration,
    migrate_local_to_google as run_migrate_local,
};
use crate::google::sync_worker::{
    dismiss_conflict as run_dismiss_conflict, refresh_sync_status_counts,
    restore_conflict as run_restore_conflict, upsert_remote_calendars_preserving_prefs,
};
use crate::google::tasks_api::{TasksApiClient, GOOGLE_TASKS_API_BASE};
use crate::models::{
    normalize_transparency, normalize_visibility, AccessRole, AppError, AppSettings,
    AppSettingsPatch, Attendee, BootstrapStateDto, CalendarRecord, CreateEventInput,
    CreateTaskInput, DataChangedPayload, DiscardResultDto, EditScope, EventInstance, EventRecord,
    EventStatus, FtsSearchResult, MigrationResultDto, OAuthConnectionState, OAuthStatusDto,
    Provenance, RsvpStatus, SendUpdates, SyncConflictDto, SyncStatusDto, TaskListRecord,
    TaskRecord, TaskStatus, UpdateCalendarInput, UpdateEventInput, UpdateTaskInput,
};
use crate::recurrence::{
    build_event_instance, expand_events, plan_event_delete, plan_event_rsvp, plan_event_update,
    validate_reminders,
};
use crate::state::{AppState, DesktopSignal, SyncSignal};

fn now_utc_iso() -> String {
    Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

fn emit_data_changed(app: &AppHandle, scopes: &[&str], reason: &str) {
    let _ = app.emit(
        "gcal://data-changed",
        DataChangedPayload {
            scopes: scopes.iter().map(|s| (*s).to_string()).collect(),
            reason: reason.to_string(),
        },
    );
}

fn emit_sync_status(app: &AppHandle, state: &AppState) -> SyncStatusDto {
    let dto = refresh_sync_status_counts(&state.db, &state.sync_status);
    let _ = app.emit("gcal://sync-status", &dto);
    dto
}

fn parse_bound_utc(raw: &str, is_end: bool) -> Result<DateTime<Utc>, AppError> {
    if let Ok(dt) = DateTime::parse_from_rfc3339(raw) {
        return Ok(dt.with_timezone(&Utc));
    }
    if let Ok(date) = NaiveDate::parse_from_str(raw.get(..10).unwrap_or(raw), "%Y-%m-%d") {
        let naive = if is_end {
            date.and_hms_opt(23, 59, 59)
        } else {
            date.and_hms_opt(0, 0, 0)
        }
        .ok_or_else(|| AppError::validation("Invalid date bound"))?;
        return Ok(naive.and_utc());
    }
    Err(AppError::validation(format!("Invalid range timestamp: {raw}")))
}

#[tauri::command]
pub async fn get_bootstrap_state(
    _app: AppHandle,
    state: State<'_, AppState>,
) -> Result<BootstrapStateDto, AppError> {
    let settings = state.db.get_settings()?;
    let calendars = state.db.list_calendars()?;
    let task_lists = state.db.list_task_lists()?;
    let is_demo_mode = state.db.is_demo_mode()?;

    let oauth = state
        .oauth_status
        .read()
        .map_err(|_| AppError::internal("OAuth lock poisoned"))?
        .clone();
    let sync = refresh_sync_status_counts(&state.db, &state.sync_status);
    let taskbar_host = state
        .taskbar_status
        .read()
        .map_err(|_| AppError::internal("Taskbar lock poisoned"))?
        .clone();
    let pending_migration = state
        .pending_migration
        .lock()
        .map_err(|_| AppError::internal("Migration lock poisoned"))?
        .clone();
    let pending_focus = state
        .pending_focus
        .lock()
        .map_err(|_| AppError::internal("Focus lock poisoned"))?
        .take();

    let _ = state.sync_tx.send(SyncSignal::PullNow {
        reason: "window_open".to_string(),
    });

    Ok(BootstrapStateDto {
        settings,
        calendars,
        task_lists,
        oauth,
        sync,
        taskbar_host,
        pending_migration,
        pending_focus,
        is_demo_mode,
        local_time_zone: (*state.local_tz).clone(),
    })
}

#[tauri::command]
pub async fn query_event_instances(
    state: State<'_, AppState>,
    range_start: String,
    range_end: String,
    calendar_ids: Option<Vec<String>>,
) -> Result<Vec<EventInstance>, AppError> {
    let start_dt = parse_bound_utc(&range_start, false)?;
    let end_dt = parse_bound_utc(&range_end, true)?;

    let calendars = state.db.list_calendars()?;
    let cal_map: HashMap<String, CalendarRecord> =
        calendars.iter().map(|c| (c.id.clone(), c.clone())).collect();

    let effective_ids: Vec<String> = match calendar_ids {
        Some(ids) => ids,
        None => calendars
            .into_iter()
            .filter(|c| c.is_selected)
            .map(|c| c.id)
            .collect(),
    };

    let (masters, exceptions) =
        state
            .db
            .list_events_for_expansion(start_dt, end_dt, Some(&effective_ids))?;
    let local_tz: Tz = state.local_tz.parse().unwrap_or(chrono_tz::UTC);
    Ok(expand_events(
        &masters,
        &exceptions,
        &cal_map,
        start_dt,
        end_dt,
        local_tz,
    ))
}

#[tauri::command]
pub async fn search_fts(
    state: State<'_, AppState>,
    query: String,
    limit: Option<usize>,
) -> Result<FtsSearchResult, AppError> {
    state.db.search_fts(&query, limit.unwrap_or(25))
}

#[tauri::command]
pub async fn create_event(
    app: AppHandle,
    state: State<'_, AppState>,
    input: CreateEventInput,
) -> Result<EventInstance, AppError> {
    let cal = state
        .db
        .get_calendar(&input.calendar_id)?
        .ok_or_else(|| AppError::not_found("Target calendar not found"))?;
    if matches!(
        cal.access_role,
        AccessRole::Reader | AccessRole::FreeBusyReader
    ) {
        return Err(AppError::forbidden(
            "Cannot create events on a read-only calendar",
        ));
    }

    let validated_overrides = match &input.reminders_overrides {
        Some(rules) => validate_reminders(rules)?,
        None => Vec::new(),
    };

    let rrule = input.rrule.as_deref().and_then(|raw| {
        let stripped = raw.trim().strip_prefix("RRULE:").unwrap_or(raw.trim());
        if stripped.is_empty() {
            None
        } else {
            Some(stripped.to_string())
        }
    });

    // Newly created items in Demo mode are tagged `local` so Google sign-in offers migration instead of wiping them.
    let provenance = if cal.provenance == Provenance::Google {
        Provenance::Google
    } else {
        Provenance::Local
    };
    let now = now_utc_iso();
    let id = format!("local_{}", Uuid::new_v4().simple());
    let create_meet = input.create_meet.unwrap_or(false);

    let attendees: Vec<Attendee> = input
        .attendees
        .unwrap_or_default()
        .into_iter()
        .map(|a| Attendee {
            email: a.email,
            display_name: a.display_name,
            response_status: RsvpStatus::NeedsAction,
            organizer: false,
            is_self: false,
            optional: a.optional.unwrap_or(false),
        })
        .collect();

    let ev = EventRecord {
        id: id.clone(),
        calendar_id: cal.id.clone(),
        ical_uid: None,
        summary: input.summary,
        description: input.description.unwrap_or_default(),
        location: input.location.unwrap_or_default(),
        start_at: input.start_at,
        end_at: input.end_at,
        start_tz: input.start_tz,
        end_tz: input.end_tz,
        is_all_day: input.is_all_day,
        color_id: input.color_id,
        status: EventStatus::Confirmed,
        visibility: normalize_visibility(input.visibility.as_deref()),
        transparency: normalize_transparency(input.transparency.as_deref()),
        rrule,
        exdate: Vec::new(),
        rdate: Vec::new(),
        recurring_event_id: None,
        original_start_time: None,
        use_default_reminders: input.use_default_reminders,
        reminders_overrides: validated_overrides,
        organizer_email: None,
        organizer_display_name: None,
        is_organizer: true,
        guests_can_modify: false,
        self_rsvp: RsvpStatus::Accepted,
        attendees,
        conference_url: None,
        conference_data_json: None,
        pending_meet: create_meet,
        pending_send_updates: input.send_updates,
        provenance,
        etag: None,
        updated_at: now,
        deleted_at: None,
    };

    state.db.upsert_event(&ev)?;

    if provenance == Provenance::Google {
        state.db.enqueue_sync_ops(&[NewSyncQueueOp {
            txn_group_id: Uuid::new_v4().to_string(),
            step_index: 0,
            entity_type: SyncQueueEntity::Event,
            entity_id: id.clone(),
            action: SyncQueueAction::Create,
            payload_json: json!({
                "calendarId": cal.id,
                "event": ev,
                "createMeet": create_meet,
                "sendUpdates": input.send_updates.map(|s| s.as_str()),
            })
            .to_string(),
        }])?;
        emit_sync_status(&app, &state);
        let _ = state.sync_tx.send(SyncSignal::PushNow);
    }

    emit_data_changed(&app, &["events"], "create_event");
    let _ = state.desktop_tx.send(DesktopSignal::RefreshTaskbarAndReminders);

    let is_recurring = ev.rrule.is_some();
    Ok(build_event_instance(&ev, Some(&cal), is_recurring, false))
}

#[tauri::command]
pub async fn update_event(
    app: AppHandle,
    state: State<'_, AppState>,
    input: UpdateEventInput,
) -> Result<EventInstance, AppError> {
    let target = state
        .db
        .get_event(&input.event_id)?
        .ok_or_else(|| AppError::not_found("Event not found"))?;
    if let Some(cal) = state.db.get_calendar(&target.calendar_id)? {
        if matches!(
            cal.access_role,
            AccessRole::Reader | AccessRole::FreeBusyReader
        ) {
            return Err(AppError::forbidden(
                "Cannot modify events on a read-only calendar",
            ));
        }
    }
    if let Some(dest_cal_id) = &input.calendar_id {
        let dest_cal = state
            .db
            .get_calendar(dest_cal_id)?
            .ok_or_else(|| AppError::not_found("Destination calendar not found"))?;
        if matches!(
            dest_cal.access_role,
            AccessRole::Reader | AccessRole::FreeBusyReader
        ) {
            return Err(AppError::forbidden(
                "Cannot move events to a read-only calendar",
            ));
        }
    }
    let maybe_master = match &target.recurring_event_id {
        Some(mid) => state.db.get_event(mid)?,
        None => None,
    };
    let master_id = target
        .recurring_event_id
        .as_deref()
        .unwrap_or(&target.id);
    let all_exceptions = state.db.list_exceptions_for_master(master_id)?;

    let plan = plan_event_update(
        &target,
        maybe_master.as_ref(),
        &all_exceptions,
        &input,
        &now_utc_iso(),
    )?;
    state.db.apply_split_plan(&plan)?;

    emit_data_changed(&app, &["events"], "update_event");
    let _ = state.desktop_tx.send(DesktopSignal::RefreshTaskbarAndReminders);
    if !plan.queue_ops.is_empty() {
        emit_sync_status(&app, &state);
        let _ = state.sync_tx.send(SyncSignal::PushNow);
    }

    let updated = state
        .db
        .get_event(&plan.resulting_event_id)?
        .ok_or_else(|| AppError::internal("Updated event missing after save"))?;
    let cal = state.db.get_calendar(&updated.calendar_id)?;
    let is_recurring = updated.rrule.is_some() || updated.recurring_event_id.is_some();
    let is_exception = updated.recurring_event_id.is_some();
    Ok(build_event_instance(
        &updated,
        cal.as_ref(),
        is_recurring,
        is_exception,
    ))
}

#[tauri::command]
pub async fn delete_event(
    app: AppHandle,
    state: State<'_, AppState>,
    event_id: String,
    scope: EditScope,
    instance_start: Option<String>,
    send_updates: Option<SendUpdates>,
) -> Result<(), AppError> {
    let target = state
        .db
        .get_event(&event_id)?
        .ok_or_else(|| AppError::not_found("Event not found"))?;
    if let Some(cal) = state.db.get_calendar(&target.calendar_id)? {
        if matches!(
            cal.access_role,
            AccessRole::Reader | AccessRole::FreeBusyReader
        ) {
            return Err(AppError::forbidden(
                "Cannot delete events on a read-only calendar",
            ));
        }
    }
    let maybe_master = match &target.recurring_event_id {
        Some(mid) => state.db.get_event(mid)?,
        None => None,
    };
    let master_id = target
        .recurring_event_id
        .as_deref()
        .unwrap_or(&target.id);
    let all_exceptions = state.db.list_exceptions_for_master(master_id)?;

    let plan = plan_event_delete(
        &target,
        maybe_master.as_ref(),
        &all_exceptions,
        scope,
        instance_start.as_deref(),
        send_updates,
        &now_utc_iso(),
    )?;
    state.db.apply_split_plan(&plan)?;

    // If deleting an unsynced local_* Google event entirely (including single non-recurring passed any scope), clean up its pending ops.
    let effective_all =
        scope == EditScope::All || (target.rrule.is_none() && target.recurring_event_id.is_none());
    if target.id.starts_with("local_") && effective_all {
        state
            .db
            .delete_sync_txn_groups_for_entity(SyncQueueEntity::Event, &target.id)?;
    }

    emit_data_changed(&app, &["events"], "delete_event");
    let _ = state.desktop_tx.send(DesktopSignal::RefreshTaskbarAndReminders);
    if !plan.queue_ops.is_empty() {
        emit_sync_status(&app, &state);
        let _ = state.sync_tx.send(SyncSignal::PushNow);
    } else {
        emit_sync_status(&app, &state);
    }

    Ok(())
}

#[tauri::command]
pub async fn rsvp_event(
    app: AppHandle,
    state: State<'_, AppState>,
    event_id: String,
    instance_start: Option<String>,
    response: RsvpStatus,
    scope: Option<EditScope>,
) -> Result<EventInstance, AppError> {
    let target = state
        .db
        .get_event(&event_id)?
        .ok_or_else(|| AppError::not_found("Event not found"))?;
    let maybe_master = match &target.recurring_event_id {
        Some(mid) => state.db.get_event(mid)?,
        None => None,
    };

    let plan = plan_event_rsvp(
        &target,
        maybe_master.as_ref(),
        instance_start.as_deref(),
        response,
        scope.unwrap_or(EditScope::All),
        &now_utc_iso(),
    )?;
    state.db.apply_split_plan(&plan)?;

    emit_data_changed(&app, &["events"], "rsvp_event");
    let _ = state.desktop_tx.send(DesktopSignal::RefreshTaskbarAndReminders);
    if !plan.queue_ops.is_empty() {
        emit_sync_status(&app, &state);
        let _ = state.sync_tx.send(SyncSignal::PushNow);
    }

    let updated = state
        .db
        .get_event(&plan.resulting_event_id)?
        .ok_or_else(|| AppError::internal("RSVP event missing"))?;
    let cal = state.db.get_calendar(&updated.calendar_id)?;
    let is_recurring = updated.rrule.is_some() || updated.recurring_event_id.is_some();
    let is_exception = updated.recurring_event_id.is_some();
    Ok(build_event_instance(
        &updated,
        cal.as_ref(),
        is_recurring,
        is_exception,
    ))
}

#[tauri::command]
pub async fn update_calendar(
    app: AppHandle,
    state: State<'_, AppState>,
    input: UpdateCalendarInput,
) -> Result<CalendarRecord, AppError> {
    let mut cal = state
        .db
        .get_calendar(&input.calendar_id)?
        .ok_or_else(|| AppError::not_found("Calendar not found"))?;
    let was_selected = cal.is_selected;
    let mut default_reminders_changed = false;

    if let Some(sel) = input.is_selected {
        cal.is_selected = sel;
    }
    if let Some(rules) = input.default_reminders {
        cal.default_reminders = validate_reminders(&rules)?;
        default_reminders_changed = true;
    }
    if let Some(all_day_rules) = input.all_day_default_reminders {
        cal.all_day_default_reminders = validate_reminders(&all_day_rules)?;
    }
    cal.updated_at = now_utc_iso();
    state.db.upsert_calendar(&cal)?;

    if cal.provenance == Provenance::Google && default_reminders_changed {
        state.db.enqueue_sync_ops(&[NewSyncQueueOp {
            txn_group_id: Uuid::new_v4().to_string(),
            step_index: 0,
            entity_type: SyncQueueEntity::Calendar,
            entity_id: cal.id.clone(),
            action: SyncQueueAction::Patch,
            payload_json: json!({
                "defaultReminders": cal.default_reminders,
            })
            .to_string(),
        }])?;
        emit_sync_status(&app, &state);
        let _ = state.sync_tx.send(SyncSignal::PushNow);
    }

    // Lazy-sync when a previously unchecked Google calendar without syncToken is checked on.
    if cal.provenance == Provenance::Google && !was_selected && cal.is_selected && !cal.has_sync_token
    {
        let _ = state.sync_tx.send(SyncSignal::SyncCalendar(cal.id.clone()));
    }

    emit_data_changed(&app, &["calendars", "events"], "update_calendar");
    let _ = state.desktop_tx.send(DesktopSignal::RefreshTaskbarAndReminders);
    Ok(cal)
}

#[tauri::command]
pub async fn list_task_lists(state: State<'_, AppState>) -> Result<Vec<TaskListRecord>, AppError> {
    state.db.list_task_lists()
}

#[tauri::command]
pub async fn list_tasks(
    state: State<'_, AppState>,
    task_list_id: Option<String>,
    include_completed: Option<bool>,
) -> Result<Vec<TaskRecord>, AppError> {
    state
        .db
        .list_tasks(task_list_id.as_deref(), include_completed.unwrap_or(true))
}

#[tauri::command]
pub async fn create_task(
    app: AppHandle,
    state: State<'_, AppState>,
    input: CreateTaskInput,
) -> Result<TaskRecord, AppError> {
    let title = input.title.trim().to_string();
    if title.is_empty() {
        return Err(AppError::validation("Task title cannot be empty"));
    }
    let lists = state.db.list_task_lists()?;
    let tl = lists
        .into_iter()
        .find(|l| l.id == input.task_list_id)
        .ok_or_else(|| AppError::not_found("Task list not found"))?;

    let provenance = if tl.provenance == Provenance::Google {
        Provenance::Google
    } else {
        Provenance::Local
    };
    let now = now_utc_iso();
    let task = TaskRecord {
        id: format!("local_{}", Uuid::new_v4().simple()),
        task_list_id: tl.id,
        title,
        notes: input.notes.unwrap_or_default(),
        due_date: input.due_date,
        status: TaskStatus::NeedsAction,
        completed_at: None,
        position: now.clone(),
        parent_task_id: None,
        provenance,
        updated_at: now,
        etag: None,
        deleted_at: None,
    };

    state.db.upsert_task(&task)?;

    if provenance == Provenance::Google {
        state.db.enqueue_sync_ops(&[NewSyncQueueOp {
            txn_group_id: Uuid::new_v4().to_string(),
            step_index: 0,
            entity_type: SyncQueueEntity::Task,
            entity_id: task.id.clone(),
            action: SyncQueueAction::Create,
            payload_json: json!({
                "taskListId": task.task_list_id,
                "task": task,
            })
            .to_string(),
        }])?;
        emit_sync_status(&app, &state);
        let _ = state.sync_tx.send(SyncSignal::PushNow);
    }

    emit_data_changed(&app, &["tasks"], "create_task");
    let _ = state.desktop_tx.send(DesktopSignal::RefreshTaskbarAndReminders);
    Ok(task)
}

#[tauri::command]
pub async fn toggle_task(
    app: AppHandle,
    state: State<'_, AppState>,
    task_id: String,
    completed: bool,
) -> Result<TaskRecord, AppError> {
    let mut task = state
        .db
        .get_task(&task_id)?
        .ok_or_else(|| AppError::not_found("Task not found"))?;
    let now = now_utc_iso();
    task.status = if completed {
        TaskStatus::Completed
    } else {
        TaskStatus::NeedsAction
    };
    task.completed_at = if completed { Some(now.clone()) } else { None };
    task.updated_at = now;
    state.db.upsert_task(&task)?;

    if task.provenance == Provenance::Google {
        state.db.enqueue_sync_ops(&[NewSyncQueueOp {
            txn_group_id: Uuid::new_v4().to_string(),
            step_index: 0,
            entity_type: SyncQueueEntity::Task,
            entity_id: task.id.clone(),
            action: SyncQueueAction::Patch,
            payload_json: json!({
                "taskListId": task.task_list_id,
                "task": task,
            })
            .to_string(),
        }])?;
        emit_sync_status(&app, &state);
        let _ = state.sync_tx.send(SyncSignal::PushNow);
    }

    emit_data_changed(&app, &["tasks"], "toggle_task");
    let _ = state.desktop_tx.send(DesktopSignal::RefreshTaskbarAndReminders);
    Ok(task)
}

#[tauri::command]
pub async fn update_task(
    app: AppHandle,
    state: State<'_, AppState>,
    input: UpdateTaskInput,
) -> Result<TaskRecord, AppError> {
    let mut task = state
        .db
        .get_task(&input.task_id)?
        .ok_or_else(|| AppError::not_found("Task not found"))?;
    let now = now_utc_iso();

    if let Some(title) = input.title {
        let trimmed = title.trim().to_string();
        if trimmed.is_empty() {
            return Err(AppError::validation("Task title cannot be empty"));
        }
        task.title = trimmed;
    }
    if let Some(notes) = input.notes {
        task.notes = notes;
    }
    if input.clear_due_date == Some(true) {
        task.due_date = None;
    } else if let Some(due) = input.due_date {
        task.due_date = Some(due);
    }
    if let Some(status) = input.status {
        task.status = status;
        task.completed_at = if status == TaskStatus::Completed {
            Some(now.clone())
        } else {
            None
        };
    }
    task.updated_at = now;
    state.db.upsert_task(&task)?;

    if task.provenance == Provenance::Google {
        state.db.enqueue_sync_ops(&[NewSyncQueueOp {
            txn_group_id: Uuid::new_v4().to_string(),
            step_index: 0,
            entity_type: SyncQueueEntity::Task,
            entity_id: task.id.clone(),
            action: SyncQueueAction::Patch,
            payload_json: json!({
                "taskListId": task.task_list_id,
                "task": task,
            })
            .to_string(),
        }])?;
        emit_sync_status(&app, &state);
        let _ = state.sync_tx.send(SyncSignal::PushNow);
    }

    emit_data_changed(&app, &["tasks"], "update_task");
    let _ = state.desktop_tx.send(DesktopSignal::RefreshTaskbarAndReminders);
    Ok(task)
}

#[tauri::command]
pub async fn delete_task(
    app: AppHandle,
    state: State<'_, AppState>,
    task_id: String,
) -> Result<(), AppError> {
    let task = state
        .db
        .get_task(&task_id)?
        .ok_or_else(|| AppError::not_found("Task not found"))?;
    state.db.soft_delete_task(&task_id, &now_utc_iso())?;

    if task.provenance == Provenance::Google {
        if task.id.starts_with("local_") {
            state
                .db
                .delete_sync_ops_for_entity(SyncQueueEntity::Task, &task.id)?;
        } else {
            state.db.enqueue_sync_ops(&[NewSyncQueueOp {
                txn_group_id: Uuid::new_v4().to_string(),
                step_index: 0,
                entity_type: SyncQueueEntity::Task,
                entity_id: task.id.clone(),
                action: SyncQueueAction::Delete,
                payload_json: json!({
                    "taskListId": task.task_list_id,
                })
                .to_string(),
            }])?;
            let _ = state.sync_tx.send(SyncSignal::PushNow);
        }
        emit_sync_status(&app, &state);
    }

    emit_data_changed(&app, &["tasks"], "delete_task");
    let _ = state.desktop_tx.send(DesktopSignal::RefreshTaskbarAndReminders);
    Ok(())
}

#[tauri::command]
pub async fn get_settings(state: State<'_, AppState>) -> Result<AppSettings, AppError> {
    state.db.get_settings()
}

#[tauri::command]
pub async fn update_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    patch: AppSettingsPatch,
) -> Result<AppSettings, AppError> {
    let taskbar_toggled = patch.taskbar_widget_enabled;
    let mut settings = state.db.get_settings()?;
    settings.apply_patch(patch);
    state.db.save_settings(&settings)?;

    let _ = app.emit("gcal://settings-changed", &settings);
    let _ = state
        .desktop_tx
        .send(DesktopSignal::SettingsChanged(settings.clone()));
    if let Some(enabled) = taskbar_toggled {
        let _ = state
            .desktop_tx
            .send(DesktopSignal::TaskbarEnabledChanged(enabled));
    }
    Ok(settings)
}

#[tauri::command]
pub async fn oauth_start(
    app: AppHandle,
    state: State<'_, AppState>,
    client_id: Option<String>,
    client_secret: Option<String>,
) -> Result<OAuthStatusDto, AppError> {
    let store = KeyringStore;
    if let (Some(cid), Some(csec)) = (client_id, client_secret) {
        if !cid.trim().is_empty() && !csec.trim().is_empty() {
            save_client_credentials(&store, &cid, &csec)?;
        }
    }

    let mut connecting = load_oauth_status(&store)?;
    connecting.state = OAuthConnectionState::Connecting;
    {
        let mut guard = state
            .oauth_status
            .write()
            .map_err(|_| AppError::internal("OAuth lock poisoned"))?;
        *guard = connecting.clone();
    }
    let _ = app.emit("gcal://oauth-state", &connecting);

    let http = reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new());

    let flow_res = run_loopback_pkce_flow(&http, &store, |auth_url| {
        app.opener()
            .open_url(auth_url, None::<&str>)
            .map_err(|e| AppError::desktop(format!("Failed to open browser: {e}")))
    })
    .await;

    let oauth_dto = match flow_res {
        Ok(dto) => dto,
        Err(err) => {
            let mut failed = load_oauth_status(&store).unwrap_or(connecting);
            failed.last_error = Some(err.message.clone());
            if let Ok(mut guard) = state.oauth_status.write() {
                *guard = failed.clone();
            }
            let _ = app.emit("gcal://oauth-state", &failed);
            return Err(err);
        }
    };

    // Fetch Google calendarList & taskLists so we can wipe Demo safely and prompt for local migration.
    if let Ok(Some(tokens)) = load_oauth_tokens(&store) {
        let cal_api = CalendarApiClient::new(http.clone(), GOOGLE_CALENDAR_API_BASE);
        let tasks_api = TasksApiClient::new(http.clone(), GOOGLE_TASKS_API_BASE);

        let remote_cals = cal_api.list_calendar_list(&tokens.access_token).await.ok();
        let remote_tls = tasks_api.list_task_lists(&tokens.access_token).await.ok();

        let primary_cal_name = remote_cals
            .as_ref()
            .and_then(|cals| cals.iter().find(|c| c.is_primary).or_else(|| cals.first()))
            .map(|c| c.summary.clone())
            .unwrap_or_else(|| "Primary Calendar".to_string());
        let default_tl_name = remote_tls
            .as_ref()
            .and_then(|tls| tls.iter().find(|t| t.is_default).or_else(|| tls.first()))
            .map(|t| t.title.clone())
            .unwrap_or_else(|| "My Tasks".to_string());

        if let Some(prompt) =
            handle_post_signin_demo_and_migration(&state.db, &primary_cal_name, &default_tl_name)?
        {
            *state
                .pending_migration
                .lock()
                .map_err(|_| AppError::internal("Migration lock poisoned"))? = Some(prompt.clone());
            let _ = app.emit("gcal://migration-prompt", &prompt);
        }

        if let Some(cals) = remote_cals {
            let _ = upsert_remote_calendars_preserving_prefs(&state.db, cals);
        }
        if let Some(tls) = remote_tls {
            for tl in tls {
                let _ = state.db.upsert_task_list(&tl);
            }
        }
    }

    {
        let mut guard = state
            .oauth_status
            .write()
            .map_err(|_| AppError::internal("OAuth lock poisoned"))?;
        *guard = oauth_dto.clone();
    }
    let _ = app.emit("gcal://oauth-state", &oauth_dto);
    emit_data_changed(&app, &["all"], "oauth_connected");
    let _ = state.sync_tx.send(SyncSignal::PullNow {
        reason: "oauth".to_string(),
    });
    let _ = state.desktop_tx.send(DesktopSignal::RefreshTaskbarAndReminders);

    Ok(oauth_dto)
}

#[tauri::command]
pub async fn oauth_status(state: State<'_, AppState>) -> Result<OAuthStatusDto, AppError> {
    let store = KeyringStore;
    let status = load_oauth_status(&store)?;
    if let Ok(mut guard) = state.oauth_status.write() {
        *guard = status.clone();
    }
    Ok(status)
}

#[tauri::command]
pub async fn oauth_disconnect(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<OAuthStatusDto, AppError> {
    let store = KeyringStore;
    clear_oauth_tokens(&store)?;
    let status = load_oauth_status(&store)?;
    {
        let mut guard = state
            .oauth_status
            .write()
            .map_err(|_| AppError::internal("OAuth lock poisoned"))?;
        *guard = status.clone();
    }
    if let Ok(mut mig) = state.pending_migration.lock() {
        *mig = None;
    }
    let _ = app.emit("gcal://oauth-state", &status);
    let _ = state.sync_tx.send(SyncSignal::Disconnect);
    Ok(status)
}

#[tauri::command]
pub async fn sync_now(state: State<'_, AppState>) -> Result<SyncStatusDto, AppError> {
    let _ = state.sync_tx.send(SyncSignal::PullNow {
        reason: "manual".to_string(),
    });
    Ok(refresh_sync_status_counts(&state.db, &state.sync_status))
}

#[tauri::command]
pub async fn get_sync_status(state: State<'_, AppState>) -> Result<SyncStatusDto, AppError> {
    Ok(refresh_sync_status_counts(&state.db, &state.sync_status))
}

#[tauri::command]
pub async fn list_conflicts(
    state: State<'_, AppState>,
    include_resolved: Option<bool>,
) -> Result<Vec<SyncConflictDto>, AppError> {
    state.db.list_conflicts(include_resolved.unwrap_or(false))
}

#[tauri::command]
pub async fn restore_conflict(
    app: AppHandle,
    state: State<'_, AppState>,
    conflict_id: String,
) -> Result<(), AppError> {
    run_restore_conflict(&state.db, &conflict_id)?;
    emit_sync_status(&app, &state);
    emit_data_changed(&app, &["all"], "restore_conflict");
    let _ = state.sync_tx.send(SyncSignal::PushNow);
    let _ = state.desktop_tx.send(DesktopSignal::RefreshTaskbarAndReminders);
    Ok(())
}

#[tauri::command]
pub async fn dismiss_conflict(
    app: AppHandle,
    state: State<'_, AppState>,
    conflict_id: String,
) -> Result<(), AppError> {
    run_dismiss_conflict(&state.db, &conflict_id)?;
    emit_sync_status(&app, &state);
    Ok(())
}

#[tauri::command]
pub async fn migrate_local_to_google(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<MigrationResultDto, AppError> {
    let result = run_migrate_local(&state.db)?;
    *state
        .pending_migration
        .lock()
        .map_err(|_| AppError::internal("Migration lock poisoned"))? = None;

    emit_sync_status(&app, &state);
    emit_data_changed(&app, &["all"], "migrate_local_to_google");
    let _ = state.sync_tx.send(SyncSignal::PushNow);
    let _ = state.desktop_tx.send(DesktopSignal::RefreshTaskbarAndReminders);
    Ok(result)
}

#[tauri::command]
pub async fn discard_local_data(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<DiscardResultDto, AppError> {
    let result = run_discard_local(&state.db)?;
    *state
        .pending_migration
        .lock()
        .map_err(|_| AppError::internal("Migration lock poisoned"))? = None;

    emit_sync_status(&app, &state);
    emit_data_changed(&app, &["all"], "discard_local_data");
    let _ = state.desktop_tx.send(DesktopSignal::RefreshTaskbarAndReminders);
    Ok(result)
}
