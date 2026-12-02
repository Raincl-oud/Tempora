use chrono::Utc;
use serde_json::json;
use uuid::Uuid;

use crate::db::{Db, NewSyncQueueOp, SyncQueueAction, SyncQueueEntity};
use crate::models::{
    AppError, DiscardResultDto, MigrationPromptDto, MigrationResultDto, Provenance,
};

pub fn handle_post_signin_demo_and_migration(
    db: &Db,
    target_calendar_name: &str,
    target_task_list_name: &str,
) -> Result<Option<MigrationPromptDto>, AppError> {
    db.delete_all_demo_data()?;
    let (local_events_count, local_tasks_count) = db.count_local_items()?;
    if local_events_count == 0 && local_tasks_count == 0 {
        return Ok(None);
    }
    Ok(Some(MigrationPromptDto {
        local_events_count,
        local_tasks_count,
        target_calendar_name: target_calendar_name.to_string(),
        target_task_list_name: target_task_list_name.to_string(),
    }))
}

pub fn migrate_local_to_google(db: &Db) -> Result<MigrationResultDto, AppError> {
    let calendars = db.list_calendars()?;
    let target_cal = calendars
        .iter()
        .find(|c| c.provenance == Provenance::Google && c.is_primary)
        .or_else(|| calendars.iter().find(|c| c.provenance == Provenance::Google))
        .ok_or_else(|| AppError::not_found("No connected Google calendar found for migration"))?
        .clone();

    let task_lists = db.list_task_lists()?;
    let target_tl = task_lists
        .iter()
        .find(|tl| tl.provenance == Provenance::Google && tl.is_default)
        .or_else(|| task_lists.iter().find(|tl| tl.provenance == Provenance::Google))
        .ok_or_else(|| AppError::not_found("No connected Google task list found for migration"))?
        .clone();

    let local_events = db.list_local_events_for_migration()?;
    let local_tasks = db.list_local_tasks_for_migration()?;
    let now_iso = Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();

    let mut queue_ops = Vec::new();
    let event_txn_group = Uuid::new_v4().to_string();
    let mut step_index = 0i32;

    // `list_local_events_for_migration` already orders masters/singles before exceptions!
    for mut ev in local_events.iter().cloned() {
        ev.calendar_id = target_cal.id.clone();
        ev.provenance = Provenance::Google;
        ev.updated_at = now_iso.clone();
        db.upsert_event(&ev)?;

        let action = if ev.recurring_event_id.is_some() {
            SyncQueueAction::ReparentException
        } else {
            SyncQueueAction::Create
        };
        queue_ops.push(NewSyncQueueOp {
            txn_group_id: event_txn_group.clone(),
            step_index,
            entity_type: SyncQueueEntity::Event,
            entity_id: ev.id.clone(),
            action,
            payload_json: json!({
                "calendarId": target_cal.id,
                "masterId": ev.recurring_event_id,
                "originalStartTime": ev.original_start_time,
                "event": ev,
                "createMeet": ev.pending_meet,
                "sendUpdates": ev.pending_send_updates.map(|s| s.as_str()),
            })
            .to_string(),
        });
        step_index += 1;
    }

    for mut task in local_tasks.iter().cloned() {
        task.task_list_id = target_tl.id.clone();
        task.provenance = Provenance::Google;
        task.updated_at = now_iso.clone();
        db.upsert_task(&task)?;

        queue_ops.push(NewSyncQueueOp {
            txn_group_id: Uuid::new_v4().to_string(),
            step_index: 0,
            entity_type: SyncQueueEntity::Task,
            entity_id: task.id.clone(),
            action: SyncQueueAction::Create,
            payload_json: json!({
                "taskListId": target_tl.id,
                "task": task,
            })
            .to_string(),
        });
    }

    db.enqueue_sync_ops(&queue_ops)?;

    // Remove now-empty local calendars and task lists cleanly.
    {
        let conn = db.conn.lock().map_err(|_| AppError::db("DB lock poisoned"))?;
        conn.execute("DELETE FROM calendars WHERE provenance = 'local'", [])?;
        conn.execute("DELETE FROM task_lists WHERE provenance = 'local'", [])?;
    }

    Ok(MigrationResultDto {
        migrated_events: local_events.len(),
        migrated_tasks: local_tasks.len(),
    })
}

pub fn discard_local_data(db: &Db) -> Result<DiscardResultDto, AppError> {
    let (discarded_events, discarded_tasks) = db.discard_all_local_data()?;
    Ok(DiscardResultDto {
        discarded_events,
        discarded_tasks,
    })
}
