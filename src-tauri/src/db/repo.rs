use std::collections::HashMap;

use chrono::{DateTime, Duration, Utc};
use rusqlite::{params, OptionalExtension, Row, TransactionBehavior};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::db::{sanitize_fts_query, Db};
use crate::models::{
    AccessRole, AppError, AppSettings, Attendee, CalendarRecord, ConflictEntityType,
    ConflictStatus, EventRecord, EventStatus, FtsSearchResult, MigrationResultDto, Provenance,
    ReminderRule, RsvpStatus, SendUpdates, SnoozedReminderRecord, SyncConflictDto, TaskListRecord,
    TaskRecord, TaskStatus,
};
use crate::recurrence::{build_event_instance, SplitPlan};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncQueueEntity {
    Calendar,
    Event,
    TaskList,
    Task,
}

impl SyncQueueEntity {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Calendar => "calendar",
            Self::Event => "event",
            Self::TaskList => "task_list",
            Self::Task => "task",
        }
    }

    pub fn from_db(s: &str) -> Self {
        match s {
            "calendar" => Self::Calendar,
            "task_list" => Self::TaskList,
            "task" => Self::Task,
            _ => Self::Event,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncQueueAction {
    Create,
    Update,
    Patch,
    Delete,
    Rsvp,
    ReparentException,
}

impl SyncQueueAction {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Create => "create",
            Self::Update => "update",
            Self::Patch => "patch",
            Self::Delete => "delete",
            Self::Rsvp => "rsvp",
            Self::ReparentException => "reparent_exception",
        }
    }

    pub fn from_db(s: &str) -> Self {
        match s {
            "create" => Self::Create,
            "update" => Self::Update,
            "patch" => Self::Patch,
            "delete" => Self::Delete,
            "rsvp" => Self::Rsvp,
            _ => Self::ReparentException,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncQueueStatus {
    Pending,
    InFlight,
    Failed,
    Blocked,
}

impl SyncQueueStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::InFlight => "in_flight",
            Self::Failed => "failed",
            Self::Blocked => "blocked",
        }
    }

    pub fn from_db(s: &str) -> Self {
        match s {
            "in_flight" => Self::InFlight,
            "failed" => Self::Failed,
            "blocked" => Self::Blocked,
            _ => Self::Pending,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewSyncQueueOp {
    pub txn_group_id: String,
    pub step_index: i32,
    pub entity_type: SyncQueueEntity,
    pub entity_id: String,
    pub action: SyncQueueAction,
    pub payload_json: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncQueueOp {
    pub id: String,
    pub txn_group_id: String,
    pub step_index: i32,
    pub entity_type: SyncQueueEntity,
    pub entity_id: String,
    pub action: SyncQueueAction,
    pub payload_json: String,
    pub status: SyncQueueStatus,
    pub retry_count: u32,
    pub retry_after: Option<String>,
    pub last_error: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

fn now_utc_iso() -> String {
    Utc::now().format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string()
}

fn map_calendar_row(row: &Row<'_>) -> rusqlite::Result<CalendarRecord> {
    let default_json: String = row.get("default_reminders_json")?;
    let all_day_json: String = row.get("all_day_default_reminders_json")?;
    let sync_token: Option<String> = row.get("sync_token")?;
    let access_role_str: String = row.get("access_role")?;
    let provenance_str: String = row.get("provenance")?;

    let default_reminders: Vec<ReminderRule> = serde_json::from_str(&default_json).unwrap_or_default();
    let all_day_default_reminders: Vec<ReminderRule> =
        serde_json::from_str(&all_day_json).unwrap_or_default();

    Ok(CalendarRecord {
        id: row.get("id")?,
        summary: row.get("summary")?,
        description: row.get("description")?,
        time_zone: row.get("time_zone")?,
        color_id: row.get("color_id")?,
        background_color: row.get("background_color")?,
        foreground_color: row.get("foreground_color")?,
        access_role: AccessRole::from_db(&access_role_str),
        is_primary: row.get::<_, i64>("is_primary")? != 0,
        is_selected: row.get::<_, i64>("is_selected")? != 0,
        default_reminders,
        all_day_default_reminders,
        provenance: Provenance::from_db(&provenance_str),
        has_sync_token: sync_token.as_ref().is_some_and(|s| !s.is_empty()),
        updated_at: row.get("updated_at")?,
        sync_token,
        etag: row.get("etag")?,
        deleted_at: row.get("deleted_at")?,
    })
}

fn map_event_row(row: &Row<'_>) -> rusqlite::Result<EventRecord> {
    let status_str: String = row.get("status")?;
    let exdate_json: String = row.get("exdate_json")?;
    let rdate_json: String = row.get("rdate_json")?;
    let overrides_json: String = row.get("reminders_overrides_json")?;
    let self_rsvp_str: String = row.get("self_rsvp")?;
    let attendees_json: String = row.get("attendees_json")?;
    let pending_send_str: Option<String> = row.get("pending_send_updates")?;
    let provenance_str: String = row.get("provenance")?;

    Ok(EventRecord {
        id: row.get("id")?,
        calendar_id: row.get("calendar_id")?,
        ical_uid: row.get("ical_uid")?,
        summary: row.get("summary")?,
        description: row.get("description")?,
        location: row.get("location")?,
        start_at: row.get("start_at")?,
        end_at: row.get("end_at")?,
        start_tz: row.get("start_tz")?,
        end_tz: row.get("end_tz")?,
        is_all_day: row.get::<_, i64>("is_all_day")? != 0,
        color_id: row.get("color_id")?,
        status: EventStatus::from_db(&status_str),
        visibility: row.get("visibility")?,
        transparency: row.get("transparency")?,
        rrule: row.get("rrule")?,
        exdate: serde_json::from_str(&exdate_json).unwrap_or_default(),
        rdate: serde_json::from_str(&rdate_json).unwrap_or_default(),
        recurring_event_id: row.get("recurring_event_id")?,
        original_start_time: row.get("original_start_time")?,
        use_default_reminders: row.get::<_, i64>("use_default_reminders")? != 0,
        reminders_overrides: serde_json::from_str(&overrides_json).unwrap_or_default(),
        organizer_email: row.get("organizer_email")?,
        organizer_display_name: row.get("organizer_display_name")?,
        is_organizer: row.get::<_, i64>("is_organizer")? != 0,
        guests_can_modify: row.get::<_, i64>("guests_can_modify")? != 0,
        self_rsvp: RsvpStatus::from_db(&self_rsvp_str),
        attendees: serde_json::from_str::<Vec<Attendee>>(&attendees_json).unwrap_or_default(),
        conference_url: row.get("conference_url")?,
        conference_data_json: row.get("conference_data_json")?,
        pending_meet: row.get::<_, i64>("pending_meet")? != 0,
        pending_send_updates: pending_send_str.as_deref().and_then(SendUpdates::from_db),
        provenance: Provenance::from_db(&provenance_str),
        etag: row.get("etag")?,
        updated_at: row.get("updated_at")?,
        deleted_at: row.get("deleted_at")?,
    })
}

fn map_task_list_row(row: &Row<'_>) -> rusqlite::Result<TaskListRecord> {
    let provenance_str: String = row.get("provenance")?;
    Ok(TaskListRecord {
        id: row.get("id")?,
        title: row.get("title")?,
        is_default: row.get::<_, i64>("is_default")? != 0,
        provenance: Provenance::from_db(&provenance_str),
        updated_at: row.get("updated_at")?,
        etag: row.get("etag")?,
        deleted_at: row.get("deleted_at")?,
    })
}

fn map_task_row(row: &Row<'_>) -> rusqlite::Result<TaskRecord> {
    let status_str: String = row.get("status")?;
    let provenance_str: String = row.get("provenance")?;
    Ok(TaskRecord {
        id: row.get("id")?,
        task_list_id: row.get("task_list_id")?,
        title: row.get("title")?,
        notes: row.get("notes")?,
        due_date: row.get("due_date")?,
        status: TaskStatus::from_db(&status_str),
        completed_at: row.get("completed_at")?,
        position: row.get("position")?,
        parent_task_id: row.get("parent_task_id")?,
        provenance: Provenance::from_db(&provenance_str),
        updated_at: row.get("updated_at")?,
        etag: row.get("etag")?,
        deleted_at: row.get("deleted_at")?,
    })
}

fn map_sync_queue_row(row: &Row<'_>) -> rusqlite::Result<SyncQueueOp> {
    let entity_type: String = row.get("entity_type")?;
    let action: String = row.get("action")?;
    let status: String = row.get("status")?;
    Ok(SyncQueueOp {
        id: row.get("id")?,
        txn_group_id: row.get("txn_group_id")?,
        step_index: row.get("step_index")?,
        entity_type: SyncQueueEntity::from_db(&entity_type),
        entity_id: row.get("entity_id")?,
        action: SyncQueueAction::from_db(&action),
        payload_json: row.get("payload_json")?,
        status: SyncQueueStatus::from_db(&status),
        retry_count: row.get::<_, i64>("retry_count")?.max(0) as u32,
        retry_after: row.get("retry_after")?,
        last_error: row.get("last_error")?,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
    })
}

fn map_conflict_row(row: &Row<'_>) -> rusqlite::Result<SyncConflictDto> {
    let entity_str: String = row.get("entity_type")?;
    let status_str: String = row.get("status")?;
    let entity_type = match entity_str.as_str() {
        "calendar" => ConflictEntityType::Calendar,
        "task" => ConflictEntityType::Task,
        _ => ConflictEntityType::Event,
    };
    let status = match status_str.as_str() {
        "restored" => ConflictStatus::Restored,
        "dismissed" => ConflictStatus::Dismissed,
        _ => ConflictStatus::Open,
    };
    Ok(SyncConflictDto {
        id: row.get("id")?,
        entity_type,
        entity_id: row.get("entity_id")?,
        summary: row.get("summary")?,
        local_snapshot_json: row.get("local_snapshot_json")?,
        remote_snapshot_json: row.get("remote_snapshot_json")?,
        reason: row.get("reason")?,
        status,
        created_at: row.get("created_at")?,
        expires_at: row.get("expires_at")?,
    })
}

fn replace_json_id(val: &mut serde_json::Value, old_id: &str, new_id: &str) -> bool {
    let mut changed = false;
    match val {
        serde_json::Value::String(s) => {
            if s == old_id {
                *s = new_id.to_string();
                changed = true;
            }
        }
        serde_json::Value::Array(arr) => {
            for item in arr {
                if replace_json_id(item, old_id, new_id) {
                    changed = true;
                }
            }
        }
        serde_json::Value::Object(map) => {
            for v in map.values_mut() {
                if replace_json_id(v, old_id, new_id) {
                    changed = true;
                }
            }
        }
        _ => {}
    }
    changed
}

impl Db {
    fn lock_conn(&self) -> Result<std::sync::MutexGuard<'_, rusqlite::Connection>, AppError> {
        self.conn.lock().map_err(|_| AppError::db("DB mutex poisoned"))
    }

    // -------------------------------------------------------------------------
    // Settings
    // -------------------------------------------------------------------------

    pub fn get_setting_raw(&self, key: &str) -> Result<Option<String>, AppError> {
        let conn = self.lock_conn()?;
        let val = conn
            .query_row(
                "SELECT value_json FROM settings WHERE key = ?1",
                params![key],
                |row| row.get(0),
            )
            .optional()?;
        Ok(val)
    }

    pub fn set_setting_raw(&self, key: &str, value_json: &str) -> Result<(), AppError> {
        let conn = self.lock_conn()?;
        conn.execute(
            "INSERT INTO settings (key, value_json, updated_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json, updated_at = excluded.updated_at",
            params![key, value_json, now_utc_iso()],
        )?;
        Ok(())
    }

    pub fn get_settings(&self) -> Result<AppSettings, AppError> {
        match self.get_setting_raw("app_settings")? {
            Some(raw) => Ok(serde_json::from_str(&raw)?),
            None => Ok(AppSettings::default()),
        }
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<(), AppError> {
        let raw = serde_json::to_string(settings)?;
        self.set_setting_raw("app_settings", &raw)
    }

    // -------------------------------------------------------------------------
    // Calendars
    // -------------------------------------------------------------------------

    pub fn list_calendars(&self) -> Result<Vec<CalendarRecord>, AppError> {
        let conn = self.lock_conn()?;
        let mut stmt = conn.prepare(
            "SELECT * FROM calendars WHERE deleted_at IS NULL ORDER BY is_primary DESC, summary COLLATE NOCASE ASC",
        )?;
        let rows = stmt.query_map([], map_calendar_row)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn get_calendar(&self, id: &str) -> Result<Option<CalendarRecord>, AppError> {
        let conn = self.lock_conn()?;
        let cal = conn
            .query_row(
                "SELECT * FROM calendars WHERE id = ?1 AND deleted_at IS NULL",
                params![id],
                map_calendar_row,
            )
            .optional()?;
        Ok(cal)
    }

    pub fn upsert_calendar(&self, cal: &CalendarRecord) -> Result<(), AppError> {
        let conn = self.lock_conn()?;
        let default_json = serde_json::to_string(&cal.default_reminders)?;
        let all_day_json = serde_json::to_string(&cal.all_day_default_reminders)?;
        conn.execute(
            "INSERT INTO calendars (
                id, summary, description, time_zone, color_id, background_color, foreground_color,
                access_role, is_primary, is_selected, default_reminders_json, all_day_default_reminders_json,
                sync_token, etag, provenance, updated_at, deleted_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)
             ON CONFLICT(id) DO UPDATE SET
                summary = excluded.summary,
                description = excluded.description,
                time_zone = excluded.time_zone,
                color_id = excluded.color_id,
                background_color = excluded.background_color,
                foreground_color = excluded.foreground_color,
                access_role = excluded.access_role,
                is_primary = excluded.is_primary,
                is_selected = excluded.is_selected,
                default_reminders_json = excluded.default_reminders_json,
                all_day_default_reminders_json = excluded.all_day_default_reminders_json,
                sync_token = excluded.sync_token,
                etag = excluded.etag,
                provenance = excluded.provenance,
                updated_at = excluded.updated_at,
                deleted_at = excluded.deleted_at",
            params![
                cal.id,
                cal.summary,
                cal.description,
                cal.time_zone,
                cal.color_id,
                cal.background_color,
                cal.foreground_color,
                cal.access_role.as_str(),
                i64::from(cal.is_primary),
                i64::from(cal.is_selected),
                default_json,
                all_day_json,
                cal.sync_token,
                cal.etag,
                cal.provenance.as_str(),
                cal.updated_at,
                cal.deleted_at,
            ],
        )?;
        Ok(())
    }

    pub fn set_calendar_sync_token(&self, calendar_id: &str, sync_token: Option<&str>) -> Result<(), AppError> {
        let conn = self.lock_conn()?;
        conn.execute(
            "UPDATE calendars SET sync_token = ?2, updated_at = ?3 WHERE id = ?1",
            params![calendar_id, sync_token, now_utc_iso()],
        )?;
        Ok(())
    }

    // -------------------------------------------------------------------------
    // Events
    // -------------------------------------------------------------------------

    pub fn get_event(&self, id: &str) -> Result<Option<EventRecord>, AppError> {
        let conn = self.lock_conn()?;
        let ev = conn
            .query_row(
                "SELECT * FROM events WHERE id = ?1 AND deleted_at IS NULL",
                params![id],
                map_event_row,
            )
            .optional()?;
        Ok(ev)
    }

    pub fn get_event_including_deleted(&self, id: &str) -> Result<Option<EventRecord>, AppError> {
        let conn = self.lock_conn()?;
        let ev = conn
            .query_row("SELECT * FROM events WHERE id = ?1", params![id], map_event_row)
            .optional()?;
        Ok(ev)
    }

    pub fn upsert_event(&self, ev: &EventRecord) -> Result<(), AppError> {
        let conn = self.lock_conn()?;
        upsert_event_conn(&conn, ev)
    }

    pub fn apply_split_plan(&self, plan: &SplitPlan) -> Result<(), AppError> {
        let mut conn = self.lock_conn()?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let now = now_utc_iso();
        for ev in &plan.upsert_events {
            upsert_event_conn(&tx, ev)?;
        }
        for id in &plan.soft_delete_event_ids {
            tx.execute(
                "UPDATE events SET status = 'cancelled', deleted_at = ?2, updated_at = ?2 WHERE id = ?1",
                params![id, now],
            )?;
        }
        for op in &plan.queue_ops {
            insert_sync_op_conn(&tx, op, &now)?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn soft_delete_event(&self, event_id: &str, deleted_at: &str) -> Result<(), AppError> {
        let conn = self.lock_conn()?;
        conn.execute(
            "UPDATE events SET status = 'cancelled', deleted_at = ?2, updated_at = ?2 WHERE id = ?1",
            params![event_id, deleted_at],
        )?;
        Ok(())
    }

    pub fn list_exceptions_for_master(&self, master_id: &str) -> Result<Vec<EventRecord>, AppError> {
        let conn = self.lock_conn()?;
        let mut stmt = conn.prepare(
            "SELECT * FROM events WHERE recurring_event_id = ?1 AND deleted_at IS NULL ORDER BY original_start_time ASC",
        )?;
        let rows = stmt.query_map(params![master_id], map_event_row)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn get_exception_by_original_start(
        &self,
        master_id: &str,
        original_start: &str,
    ) -> Result<Option<EventRecord>, AppError> {
        let conn = self.lock_conn()?;
        let ev = conn
            .query_row(
                "SELECT * FROM events WHERE recurring_event_id = ?1 AND original_start_time = ?2 LIMIT 1",
                params![master_id, original_start],
                map_event_row,
            )
            .optional()?;
        Ok(ev)
    }

    pub fn list_events_for_expansion(
        &self,
        range_start: DateTime<Utc>,
        range_end: DateTime<Utc>,
        calendar_ids: Option<&[String]>,
    ) -> Result<(Vec<EventRecord>, Vec<EventRecord>), AppError> {
        if let Some(ids) = calendar_ids {
            if ids.is_empty() {
                return Ok((Vec::new(), Vec::new()));
            }
        }

        // Pad by +-2 days so local-midnight all-day events and timezone boundary events are never clipped in SQL.
        let padded_start_dt = range_start - Duration::days(2);
        let padded_end_dt = range_end + Duration::days(2);
        let padded_start_rfc = padded_start_dt.format("%Y-%m-%dT%H:%M:%SZ").to_string();
        let padded_end_rfc = padded_end_dt.format("%Y-%m-%dT%H:%M:%SZ").to_string();
        let padded_start_ymd = padded_start_dt.format("%Y-%m-%d").to_string();
        let padded_end_ymd = padded_end_dt.format("%Y-%m-%d").to_string();

        let conn = self.lock_conn()?;
        let (cal_clause, cal_params): (String, Vec<String>) = match calendar_ids {
            Some(ids) => {
                let placeholders: Vec<String> = ids
                    .iter()
                    .enumerate()
                    .map(|(i, _)| format!("?{}", i + 5))
                    .collect();
                (
                    format!(" AND e.calendar_id IN ({})", placeholders.join(",")),
                    ids.to_vec(),
                )
            }
            None => (String::new(), Vec::new()),
        };

        let masters_sql = format!(
            "SELECT e.* FROM events e
             JOIN calendars c ON c.id = e.calendar_id
             WHERE c.deleted_at IS NULL
               AND e.deleted_at IS NULL
               AND e.recurring_event_id IS NULL
               AND (
                   (e.rrule IS NOT NULL AND (
                       (e.is_all_day = 0 AND e.start_at <= ?2) OR
                       (e.is_all_day = 1 AND e.start_at <= ?4)
                   ))
                   OR
                   (e.rrule IS NULL AND (
                       (e.is_all_day = 0 AND e.end_at >= ?1 AND e.start_at <= ?2) OR
                       (e.is_all_day = 1 AND e.end_at >= ?3 AND e.start_at <= ?4)
                   ))
               ){cal_clause}
             ORDER BY e.start_at ASC"
        );

        let exc_sql = format!(
            "SELECT e.* FROM events e
             JOIN calendars c ON c.id = e.calendar_id
             WHERE c.deleted_at IS NULL
               AND e.recurring_event_id IS NOT NULL
               AND (
                   (e.end_at >= ?3 AND e.start_at <= ?2)
                   OR (e.original_start_time IS NOT NULL AND e.original_start_time >= ?3 AND e.original_start_time <= ?2)
               ){cal_clause}
             ORDER BY e.start_at ASC"
        );

        let mut all_params: Vec<rusqlite::types::Value> = vec![
            padded_start_rfc.into(),
            padded_end_rfc.into(),
            padded_start_ymd.into(),
            padded_end_ymd.into(),
        ];
        for id in cal_params {
            all_params.push(id.into());
        }
        let param_refs: Vec<&dyn rusqlite::ToSql> = all_params.iter().map(|v| v as &dyn rusqlite::ToSql).collect();

        let mut masters = Vec::new();
        {
            let mut stmt = conn.prepare(&masters_sql)?;
            let rows = stmt.query_map(param_refs.as_slice(), map_event_row)?;
            for row in rows {
                masters.push(row?);
            }
        }

        let mut exceptions = Vec::new();
        {
            let mut stmt = conn.prepare(&exc_sql)?;
            let rows = stmt.query_map(param_refs.as_slice(), map_event_row)?;
            for row in rows {
                exceptions.push(row?);
            }
        }

        Ok((masters, exceptions))
    }

    // -------------------------------------------------------------------------
    // Reminders & Snoozes
    // -------------------------------------------------------------------------

    pub fn is_reminder_fired(
        &self,
        event_id: &str,
        instance_start: &str,
        reminder_minutes: u32,
    ) -> Result<bool, AppError> {
        let conn = self.lock_conn()?;
        let exists: Option<i64> = conn
            .query_row(
                "SELECT 1 FROM fired_reminders WHERE event_id = ?1 AND instance_start = ?2 AND reminder_minutes = ?3",
                params![event_id, instance_start, i64::from(reminder_minutes)],
                |r| r.get(0),
            )
            .optional()?;
        Ok(exists.is_some())
    }

    pub fn mark_reminder_fired(
        &self,
        event_id: &str,
        instance_start: &str,
        reminder_minutes: u32,
        fired_at: &str,
    ) -> Result<(), AppError> {
        let conn = self.lock_conn()?;
        conn.execute(
            "INSERT OR IGNORE INTO fired_reminders (event_id, instance_start, reminder_minutes, fired_at)
             VALUES (?1, ?2, ?3, ?4)",
            params![event_id, instance_start, i64::from(reminder_minutes), fired_at],
        )?;
        Ok(())
    }

    pub fn insert_snoozed_reminder(
        &self,
        event_id: &str,
        instance_start: &str,
        fire_at: &str,
    ) -> Result<String, AppError> {
        let conn = self.lock_conn()?;
        let id = format!("snooze_{}", Uuid::new_v4().simple());
        conn.execute(
            "INSERT INTO snoozed_reminders (id, event_id, instance_start, fire_at, fired, created_at)
             VALUES (?1, ?2, ?3, ?4, 0, ?5)",
            params![id, event_id, instance_start, fire_at, now_utc_iso()],
        )?;
        Ok(id)
    }

    pub fn list_due_snoozed_reminders(
        &self,
        now_utc: &str,
    ) -> Result<Vec<SnoozedReminderRecord>, AppError> {
        let conn = self.lock_conn()?;
        let mut stmt = conn.prepare(
            "SELECT id, event_id, instance_start, fire_at, fired, created_at
             FROM snoozed_reminders
             WHERE fired = 0 AND fire_at <= ?1
             ORDER BY fire_at ASC",
        )?;
        let rows = stmt.query_map(params![now_utc], |row| {
            Ok(SnoozedReminderRecord {
                id: row.get(0)?,
                event_id: row.get(1)?,
                instance_start: row.get(2)?,
                fire_at: row.get(3)?,
                fired: row.get::<_, i64>(4)? != 0,
                created_at: row.get(5)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn mark_snoozed_fired(&self, id: &str) -> Result<(), AppError> {
        let conn = self.lock_conn()?;
        conn.execute(
            "UPDATE snoozed_reminders SET fired = 1 WHERE id = ?1",
            params![id],
        )?;
        Ok(())
    }

    // -------------------------------------------------------------------------
    // Task Lists & Tasks
    // -------------------------------------------------------------------------

    pub fn list_task_lists(&self) -> Result<Vec<TaskListRecord>, AppError> {
        let conn = self.lock_conn()?;
        let mut stmt = conn.prepare(
            "SELECT * FROM task_lists WHERE deleted_at IS NULL ORDER BY is_default DESC, title COLLATE NOCASE ASC",
        )?;
        let rows = stmt.query_map([], map_task_list_row)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn upsert_task_list(&self, tl: &TaskListRecord) -> Result<(), AppError> {
        let conn = self.lock_conn()?;
        conn.execute(
            "INSERT INTO task_lists (id, title, is_default, etag, provenance, updated_at, deleted_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(id) DO UPDATE SET
                title = excluded.title,
                is_default = excluded.is_default,
                etag = excluded.etag,
                provenance = excluded.provenance,
                updated_at = excluded.updated_at,
                deleted_at = excluded.deleted_at",
            params![
                tl.id,
                tl.title,
                i64::from(tl.is_default),
                tl.etag,
                tl.provenance.as_str(),
                tl.updated_at,
                tl.deleted_at,
            ],
        )?;
        Ok(())
    }

    pub fn list_tasks(
        &self,
        task_list_id: Option<&str>,
        include_completed: bool,
    ) -> Result<Vec<TaskRecord>, AppError> {
        let conn = self.lock_conn()?;
        let mut sql = String::from("SELECT * FROM tasks WHERE deleted_at IS NULL");
        let mut params_vec: Vec<rusqlite::types::Value> = Vec::new();
        if let Some(tl) = task_list_id {
            params_vec.push(tl.to_string().into());
            sql.push_str(&format!(" AND task_list_id = ?{}", params_vec.len()));
        }
        if !include_completed {
            sql.push_str(" AND status = 'needsAction'");
        }
        sql.push_str(" ORDER BY CASE WHEN due_date IS NULL THEN 1 ELSE 0 END, due_date ASC, position ASC, updated_at DESC");

        let refs: Vec<&dyn rusqlite::ToSql> =
            params_vec.iter().map(|v| v as &dyn rusqlite::ToSql).collect();
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map(refs.as_slice(), map_task_row)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn get_task(&self, id: &str) -> Result<Option<TaskRecord>, AppError> {
        let conn = self.lock_conn()?;
        let t = conn
            .query_row(
                "SELECT * FROM tasks WHERE id = ?1 AND deleted_at IS NULL",
                params![id],
                map_task_row,
            )
            .optional()?;
        Ok(t)
    }

    pub fn get_task_including_deleted(&self, id: &str) -> Result<Option<TaskRecord>, AppError> {
        let conn = self.lock_conn()?;
        let t = conn
            .query_row("SELECT * FROM tasks WHERE id = ?1", params![id], map_task_row)
            .optional()?;
        Ok(t)
    }

    pub fn upsert_task(&self, task: &TaskRecord) -> Result<(), AppError> {
        let conn = self.lock_conn()?;
        upsert_task_conn(&conn, task)
    }

    pub fn migrate_local_atomically(
        &self,
        target_cal_id: Option<&str>,
        target_tl_id: Option<&str>,
        events: &[EventRecord],
        tasks: &[TaskRecord],
        queue_ops: &[NewSyncQueueOp],
    ) -> Result<MigrationResultDto, AppError> {
        let mut conn = self.lock_conn()?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let now = now_utc_iso();

        if !events.is_empty() && target_cal_id.is_none() {
            return Err(AppError::not_found(
                "No connected Google calendar found for migration",
            ));
        }
        if !tasks.is_empty() && target_tl_id.is_none() {
            return Err(AppError::not_found(
                "No connected Google task list found for migration",
            ));
        }

        for ev in events {
            upsert_event_conn(&tx, ev)?;
        }
        for task in tasks {
            upsert_task_conn(&tx, task)?;
        }
        for op in queue_ops {
            insert_sync_op_conn(&tx, op, &now)?;
        }

        tx.execute("DELETE FROM calendars WHERE provenance = 'local'", [])?;
        tx.execute("DELETE FROM task_lists WHERE provenance = 'local'", [])?;
        tx.commit()?;

        Ok(MigrationResultDto {
            migrated_events: events.len(),
            migrated_tasks: tasks.len(),
        })
    }

    pub fn soft_delete_task(&self, task_id: &str, deleted_at: &str) -> Result<(), AppError> {
        let conn = self.lock_conn()?;
        conn.execute(
            "UPDATE tasks SET deleted_at = ?2, updated_at = ?2 WHERE id = ?1",
            params![task_id, deleted_at],
        )?;
        Ok(())
    }

    pub fn list_tasks_due_on_or_before(&self, date_ymd: &str) -> Result<Vec<TaskRecord>, AppError> {
        let conn = self.lock_conn()?;
        let mut stmt = conn.prepare(
            "SELECT * FROM tasks
             WHERE deleted_at IS NULL
               AND status = 'needsAction'
               AND due_date IS NOT NULL
               AND due_date <= ?1
             ORDER BY due_date ASC, position ASC",
        )?;
        let rows = stmt.query_map(params![date_ymd], map_task_row)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    // -------------------------------------------------------------------------
    // Sync Queue & Conflicts
    // -------------------------------------------------------------------------

    pub fn enqueue_sync_ops(&self, ops: &[NewSyncQueueOp]) -> Result<(), AppError> {
        if ops.is_empty() {
            return Ok(());
        }
        let mut conn = self.lock_conn()?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let now = now_utc_iso();
        for op in ops {
            let id = format!("sq_{}", Uuid::new_v4().simple());
            tx.execute(
                "INSERT INTO sync_queue (
                    id, txn_group_id, step_index, entity_type, entity_id,
                    action, payload_json, status, retry_count, retry_after,
                    last_error, created_at, updated_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'pending', 0, NULL, NULL, ?8, ?8)",
                params![
                    id,
                    op.txn_group_id,
                    op.step_index,
                    op.entity_type.as_str(),
                    op.entity_id,
                    op.action.as_str(),
                    op.payload_json,
                    now,
                ],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn list_pending_sync_ops(&self) -> Result<Vec<SyncQueueOp>, AppError> {
        let conn = self.lock_conn()?;
        let mut stmt = conn.prepare(
            "SELECT * FROM sync_queue
             WHERE status IN ('pending', 'failed', 'in_flight')
               AND txn_group_id NOT IN (
                   SELECT txn_group_id FROM sync_queue WHERE status = 'blocked'
               )
             ORDER BY (
                 SELECT MIN(sq2.rowid) FROM sync_queue sq2
                 WHERE sq2.txn_group_id = sync_queue.txn_group_id
             ) ASC, step_index ASC",
        )?;
        let rows = stmt.query_map([], map_sync_queue_row)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn count_pending_sync_ops(&self) -> Result<usize, AppError> {
        let conn = self.lock_conn()?;
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM sync_queue WHERE status IN ('pending', 'in_flight', 'failed')",
            [],
            |r| r.get(0),
        )?;
        Ok(count.max(0) as usize)
    }

    pub fn mark_sync_op_in_flight(&self, op_id: &str) -> Result<(), AppError> {
        let conn = self.lock_conn()?;
        conn.execute(
            "UPDATE sync_queue SET status = 'in_flight', updated_at = ?2 WHERE id = ?1",
            params![op_id, now_utc_iso()],
        )?;
        Ok(())
    }

    pub fn delete_sync_op(&self, op_id: &str) -> Result<(), AppError> {
        let conn = self.lock_conn()?;
        conn.execute("DELETE FROM sync_queue WHERE id = ?1", params![op_id])?;
        Ok(())
    }

    pub fn mark_sync_op_retry(
        &self,
        op_id: &str,
        retry_count: u32,
        retry_after: &str,
        last_error: &str,
        blocked: bool,
    ) -> Result<(), AppError> {
        let mut conn = self.lock_conn()?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let now = now_utc_iso();
        let status = if blocked { "blocked" } else { "failed" };
        tx.execute(
            "UPDATE sync_queue
             SET status = ?2, retry_count = ?3, retry_after = ?4, last_error = ?5, updated_at = ?6
             WHERE id = ?1",
            params![
                op_id,
                status,
                i64::from(retry_count),
                retry_after,
                last_error,
                now
            ],
        )?;
        if blocked {
            tx.execute(
                "UPDATE sync_queue
                 SET status = 'blocked', last_error = ?2, updated_at = ?3
                 WHERE txn_group_id = (SELECT txn_group_id FROM sync_queue WHERE id = ?1)
                   AND id != ?1
                   AND status != 'blocked'",
                params![op_id, last_error, now],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn has_pending_queue_for_entity(
        &self,
        entity_type: SyncQueueEntity,
        entity_id: &str,
    ) -> Result<bool, AppError> {
        let conn = self.lock_conn()?;
        let exists: Option<i64> = conn
            .query_row(
                "SELECT 1 FROM sync_queue WHERE entity_type = ?1 AND entity_id = ?2 LIMIT 1",
                params![entity_type.as_str(), entity_id],
                |r| r.get(0),
            )
            .optional()?;
        Ok(exists.is_some())
    }

    pub fn delete_sync_ops_for_entity(
        &self,
        entity_type: SyncQueueEntity,
        entity_id: &str,
    ) -> Result<(), AppError> {
        let conn = self.lock_conn()?;
        conn.execute(
            "DELETE FROM sync_queue WHERE entity_type = ?1 AND entity_id = ?2",
            params![entity_type.as_str(), entity_id],
        )?;
        Ok(())
    }

    pub fn delete_sync_txn_groups_for_entity(
        &self,
        entity_type: SyncQueueEntity,
        entity_id: &str,
    ) -> Result<(), AppError> {
        let conn = self.lock_conn()?;
        conn.execute(
            "DELETE FROM sync_queue
             WHERE txn_group_id IN (
                 SELECT DISTINCT txn_group_id FROM sync_queue
                 WHERE entity_type = ?1 AND entity_id = ?2
             )",
            params![entity_type.as_str(), entity_id],
        )?;
        Ok(())
    }

    pub fn insert_conflict(
        &self,
        entity_type: ConflictEntityType,
        entity_id: &str,
        summary: &str,
        local_snapshot_json: &str,
        remote_snapshot_json: &str,
        reason: &str,
        now: DateTime<Utc>,
    ) -> Result<SyncConflictDto, AppError> {
        let conn = self.lock_conn()?;
        let id = format!("conflict_{}", Uuid::new_v4().simple());
        let created_at = now.format("%Y-%m-%dT%H:%M:%SZ").to_string();
        let expires_at = (now + Duration::days(30)).format("%Y-%m-%dT%H:%M:%SZ").to_string();
        let entity_str = match entity_type {
            ConflictEntityType::Calendar => "calendar",
            ConflictEntityType::Event => "event",
            ConflictEntityType::Task => "task",
        };
        conn.execute(
            "INSERT INTO sync_conflicts (
                id, entity_type, entity_id, summary, local_snapshot_json,
                remote_snapshot_json, reason, status, created_at, expires_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'open', ?8, ?9)",
            params![
                id,
                entity_str,
                entity_id,
                summary,
                local_snapshot_json,
                remote_snapshot_json,
                reason,
                created_at,
                expires_at,
            ],
        )?;
        Ok(SyncConflictDto {
            id,
            entity_type,
            entity_id: entity_id.to_string(),
            summary: summary.to_string(),
            local_snapshot_json: local_snapshot_json.to_string(),
            remote_snapshot_json: remote_snapshot_json.to_string(),
            reason: reason.to_string(),
            status: ConflictStatus::Open,
            created_at,
            expires_at,
        })
    }

    pub fn list_conflicts(&self, include_resolved: bool) -> Result<Vec<SyncConflictDto>, AppError> {
        let conn = self.lock_conn()?;
        let sql = if include_resolved {
            "SELECT * FROM sync_conflicts ORDER BY created_at DESC"
        } else {
            "SELECT * FROM sync_conflicts WHERE status = 'open' ORDER BY created_at DESC"
        };
        let mut stmt = conn.prepare(sql)?;
        let rows = stmt.query_map([], map_conflict_row)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn get_conflict(&self, conflict_id: &str) -> Result<Option<SyncConflictDto>, AppError> {
        let conn = self.lock_conn()?;
        let row = conn
            .query_row(
                "SELECT * FROM sync_conflicts WHERE id = ?1",
                params![conflict_id],
                map_conflict_row,
            )
            .optional()?;
        Ok(row)
    }

    pub fn update_conflict_status(
        &self,
        conflict_id: &str,
        status: ConflictStatus,
    ) -> Result<(), AppError> {
        let conn = self.lock_conn()?;
        let status_str = match status {
            ConflictStatus::Open => "open",
            ConflictStatus::Restored => "restored",
            ConflictStatus::Dismissed => "dismissed",
        };
        let affected = conn.execute(
            "UPDATE sync_conflicts SET status = ?2 WHERE id = ?1",
            params![conflict_id, status_str],
        )?;
        if affected == 0 {
            return Err(AppError::not_found("Conflict not found"));
        }
        Ok(())
    }

    pub fn count_open_conflicts(&self) -> Result<usize, AppError> {
        let conn = self.lock_conn()?;
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM sync_conflicts WHERE status = 'open'",
            [],
            |r| r.get(0),
        )?;
        Ok(count.max(0) as usize)
    }

    pub fn prune_expired_conflicts(&self, now_iso: &str) -> Result<usize, AppError> {
        let conn = self.lock_conn()?;
        let count = conn.execute(
            "DELETE FROM sync_conflicts WHERE expires_at < ?1",
            params![now_iso],
        )?;
        Ok(count)
    }

    // -------------------------------------------------------------------------
    // Atomic ID Remapping
    // -------------------------------------------------------------------------

    pub fn remap_event_id(&self, old_id: &str, new_id: &str) -> Result<(), AppError> {
        if old_id == new_id {
            return Ok(());
        }
        let mut conn = self.lock_conn()?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute_batch("PRAGMA defer_foreign_keys = ON;")?;

        tx.execute(
            "UPDATE events SET id = ?2 WHERE id = ?1",
            params![old_id, new_id],
        )?;
        tx.execute(
            "UPDATE events SET recurring_event_id = ?2 WHERE recurring_event_id = ?1",
            params![old_id, new_id],
        )?;
        tx.execute(
            "UPDATE OR IGNORE fired_reminders SET event_id = ?2 WHERE event_id = ?1",
            params![old_id, new_id],
        )?;
        tx.execute(
            "DELETE FROM fired_reminders WHERE event_id = ?1",
            params![old_id],
        )?;
        tx.execute(
            "UPDATE snoozed_reminders SET event_id = ?2 WHERE event_id = ?1",
            params![old_id, new_id],
        )?;
        tx.execute(
            "UPDATE sync_queue SET entity_id = ?2 WHERE entity_type = 'event' AND entity_id = ?1",
            params![old_id, new_id],
        )?;

        let queue_rows: Vec<(String, String)> = {
            let mut stmt = tx.prepare("SELECT id, payload_json FROM sync_queue")?;
            let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
            let mut list = Vec::new();
            for row in rows {
                list.push(row?);
            }
            list
        };
        for (qid, payload_raw) in queue_rows {
            if payload_raw.contains(old_id) {
                if let Ok(mut json) = serde_json::from_str::<serde_json::Value>(&payload_raw) {
                    if replace_json_id(&mut json, old_id, new_id) {
                        let updated = serde_json::to_string(&json)?;
                        tx.execute(
                            "UPDATE sync_queue SET payload_json = ?2 WHERE id = ?1",
                            params![qid, updated],
                        )?;
                    }
                }
            }
        }

        tx.execute(
            "UPDATE sync_conflicts SET entity_id = ?2 WHERE entity_type = 'event' AND entity_id = ?1",
            params![old_id, new_id],
        )?;

        tx.commit()?;
        Ok(())
    }

    pub fn remap_task_id(&self, old_id: &str, new_id: &str) -> Result<(), AppError> {
        if old_id == new_id {
            return Ok(());
        }
        let mut conn = self.lock_conn()?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute_batch("PRAGMA defer_foreign_keys = ON;")?;

        tx.execute(
            "UPDATE tasks SET id = ?2 WHERE id = ?1",
            params![old_id, new_id],
        )?;
        tx.execute(
            "UPDATE tasks SET parent_task_id = ?2 WHERE parent_task_id = ?1",
            params![old_id, new_id],
        )?;
        tx.execute(
            "UPDATE sync_queue SET entity_id = ?2 WHERE entity_type = 'task' AND entity_id = ?1",
            params![old_id, new_id],
        )?;

        let queue_rows: Vec<(String, String)> = {
            let mut stmt = tx.prepare("SELECT id, payload_json FROM sync_queue WHERE entity_type = 'task'")?;
            let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
            let mut list = Vec::new();
            for row in rows {
                list.push(row?);
            }
            list
        };
        for (qid, payload_raw) in queue_rows {
            if payload_raw.contains(old_id) {
                if let Ok(mut json) = serde_json::from_str::<serde_json::Value>(&payload_raw) {
                    if replace_json_id(&mut json, old_id, new_id) {
                        let updated = serde_json::to_string(&json)?;
                        tx.execute(
                            "UPDATE sync_queue SET payload_json = ?2 WHERE id = ?1",
                            params![qid, updated],
                        )?;
                    }
                }
            }
        }

        tx.execute(
            "UPDATE sync_conflicts SET entity_id = ?2 WHERE entity_type = 'task' AND entity_id = ?1",
            params![old_id, new_id],
        )?;

        tx.commit()?;
        Ok(())
    }

    // -------------------------------------------------------------------------
    // Demo & Local Provenance Helpers
    // -------------------------------------------------------------------------

    pub fn is_demo_mode(&self) -> Result<bool, AppError> {
        let conn = self.lock_conn()?;
        let has_google: Option<i64> = conn
            .query_row(
                "SELECT 1 FROM calendars WHERE provenance = 'google' AND deleted_at IS NULL LIMIT 1",
                [],
                |r| r.get(0),
            )
            .optional()?;
        if has_google.is_some() {
            return Ok(false);
        }
        let has_demo: Option<i64> = conn
            .query_row(
                "SELECT 1 FROM calendars WHERE provenance = 'demo' AND deleted_at IS NULL LIMIT 1",
                [],
                |r| r.get(0),
            )
            .optional()?;
        Ok(has_demo.is_some())
    }

    pub fn delete_all_demo_data(&self) -> Result<(), AppError> {
        let mut conn = self.lock_conn()?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let now = now_utc_iso();

        // Preserve any user-created `local` events/tasks that were added inside a Demo calendar/list
        // before deleting Demo containers (which would otherwise ON DELETE CASCADE them).
        let local_events_in_demo: i64 = tx.query_row(
            "SELECT COUNT(*) FROM events e
             JOIN calendars c ON c.id = e.calendar_id
             WHERE e.provenance = 'local' AND c.provenance = 'demo'",
            [],
            |r| r.get(0),
        )?;
        if local_events_in_demo > 0 {
            tx.execute(
                "INSERT OR IGNORE INTO calendars (
                    id, summary, description, time_zone, color_id, background_color, foreground_color,
                    access_role, is_primary, is_selected, default_reminders_json, all_day_default_reminders_json,
                    sync_token, etag, provenance, updated_at, deleted_at
                 ) VALUES (
                    'local_cal_migrating', 'Lokal', '', 'UTC', NULL, '#1A73E8', '#FFFFFF',
                    'owner', 0, 1, '[]', '[]', NULL, NULL, 'local', ?1, NULL
                 )",
                params![now],
            )?;
            tx.execute(
                "UPDATE events SET calendar_id = 'local_cal_migrating'
                 WHERE provenance = 'local'
                   AND calendar_id IN (SELECT id FROM calendars WHERE provenance = 'demo')",
                [],
            )?;
        }

        let local_tasks_in_demo: i64 = tx.query_row(
            "SELECT COUNT(*) FROM tasks t
             JOIN task_lists tl ON tl.id = t.task_list_id
             WHERE t.provenance = 'local' AND tl.provenance = 'demo'",
            [],
            |r| r.get(0),
        )?;
        if local_tasks_in_demo > 0 {
            tx.execute(
                "INSERT OR IGNORE INTO task_lists (id, title, is_default, etag, provenance, updated_at, deleted_at)
                 VALUES ('local_tl_migrating', 'Lokal', 0, NULL, 'local', ?1, NULL)",
                params![now],
            )?;
            tx.execute(
                "UPDATE tasks SET task_list_id = 'local_tl_migrating'
                 WHERE provenance = 'local'
                   AND task_list_id IN (SELECT id FROM task_lists WHERE provenance = 'demo')",
                [],
            )?;
        }

        tx.execute(
            "DELETE FROM fired_reminders WHERE event_id IN (SELECT id FROM events WHERE provenance = 'demo')",
            [],
        )?;
        tx.execute(
            "DELETE FROM snoozed_reminders WHERE event_id IN (SELECT id FROM events WHERE provenance = 'demo')",
            [],
        )?;
        tx.execute("DELETE FROM events WHERE provenance = 'demo'", [])?;
        tx.execute("DELETE FROM calendars WHERE provenance = 'demo'", [])?;
        tx.execute("DELETE FROM tasks WHERE provenance = 'demo'", [])?;
        tx.execute("DELETE FROM task_lists WHERE provenance = 'demo'", [])?;
        tx.execute(
            "INSERT INTO settings (key, value_json, updated_at)
             VALUES ('demo_wiped', 'true', ?1)
             ON CONFLICT(key) DO UPDATE SET value_json = 'true', updated_at = excluded.updated_at",
            params![now],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn count_local_items(&self) -> Result<(usize, usize), AppError> {
        let conn = self.lock_conn()?;
        let events: i64 = conn.query_row(
            "SELECT COUNT(*) FROM events WHERE provenance = 'local' AND deleted_at IS NULL",
            [],
            |r| r.get(0),
        )?;
        let tasks: i64 = conn.query_row(
            "SELECT COUNT(*) FROM tasks WHERE provenance = 'local' AND deleted_at IS NULL",
            [],
            |r| r.get(0),
        )?;
        Ok((events.max(0) as usize, tasks.max(0) as usize))
    }

    pub fn list_local_events_for_migration(&self) -> Result<Vec<EventRecord>, AppError> {
        let conn = self.lock_conn()?;
        let mut stmt = conn.prepare(
            "SELECT * FROM events
             WHERE provenance = 'local' AND deleted_at IS NULL
             ORDER BY CASE WHEN recurring_event_id IS NULL THEN 0 ELSE 1 END, start_at ASC",
        )?;
        let rows = stmt.query_map([], map_event_row)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn list_local_tasks_for_migration(&self) -> Result<Vec<TaskRecord>, AppError> {
        let conn = self.lock_conn()?;
        let mut stmt = conn.prepare(
            "SELECT * FROM tasks WHERE provenance = 'local' AND deleted_at IS NULL ORDER BY position ASC",
        )?;
        let rows = stmt.query_map([], map_task_row)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn discard_all_local_data(&self) -> Result<(usize, usize), AppError> {
        let mut conn = self.lock_conn()?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute(
            "DELETE FROM fired_reminders WHERE event_id IN (SELECT id FROM events WHERE provenance = 'local')",
            [],
        )?;
        tx.execute(
            "DELETE FROM snoozed_reminders WHERE event_id IN (SELECT id FROM events WHERE provenance = 'local')",
            [],
        )?;
        tx.execute(
            "DELETE FROM sync_queue WHERE entity_id IN (SELECT id FROM events WHERE provenance = 'local')
             OR entity_id IN (SELECT id FROM tasks WHERE provenance = 'local')",
            [],
        )?;
        let discarded_events = tx.execute(
            "DELETE FROM events WHERE provenance = 'local'",
            [],
        )?;
        let discarded_tasks = tx.execute(
            "DELETE FROM tasks WHERE provenance = 'local'",
            [],
        )?;
        tx.execute("DELETE FROM calendars WHERE provenance = 'local'", [])?;
        tx.execute("DELETE FROM task_lists WHERE provenance = 'local'", [])?;
        tx.commit()?;
        Ok((discarded_events, discarded_tasks))
    }

    // -------------------------------------------------------------------------
    // FTS5 Search
    // -------------------------------------------------------------------------

    pub fn search_fts(&self, query: &str, limit: usize) -> Result<FtsSearchResult, AppError> {
        let Some(sanitized) = sanitize_fts_query(query) else {
            return Ok(FtsSearchResult {
                events: Vec::new(),
                tasks: Vec::new(),
            });
        };
        let lim = limit.clamp(1, 100) as i64;
        let calendars: HashMap<String, CalendarRecord> = self
            .list_calendars()?
            .into_iter()
            .map(|c| (c.id.clone(), c))
            .collect();

        let conn = self.lock_conn()?;
        let mut event_records = Vec::new();
        {
            let mut stmt = conn.prepare(
                "SELECT e.* FROM events e
                 JOIN events_fts f ON f.rowid = e.rowid
                 JOIN calendars c ON c.id = e.calendar_id
                 WHERE events_fts MATCH ?1
                   AND e.deleted_at IS NULL
                   AND e.status != 'cancelled'
                   AND c.deleted_at IS NULL
                 ORDER BY bm25(events_fts), e.start_at ASC
                 LIMIT ?2",
            )?;
            let rows = stmt.query_map(params![&sanitized, lim], map_event_row)?;
            for row in rows {
                event_records.push(row?);
            }
        }

        let mut tasks = Vec::new();
        {
            let mut stmt = conn.prepare(
                "SELECT t.* FROM tasks t
                 JOIN tasks_fts f ON f.rowid = t.rowid
                 JOIN task_lists tl ON tl.id = t.task_list_id
                 WHERE tasks_fts MATCH ?1
                   AND t.deleted_at IS NULL
                   AND tl.deleted_at IS NULL
                 ORDER BY bm25(tasks_fts), t.updated_at DESC
                 LIMIT ?2",
            )?;
            let rows = stmt.query_map(params![&sanitized, lim], map_task_row)?;
            for row in rows {
                tasks.push(row?);
            }
        }

        let events = event_records
            .into_iter()
            .map(|ev| {
                let cal = calendars.get(&ev.calendar_id);
                let is_recurring = ev.rrule.is_some() || ev.recurring_event_id.is_some();
                let is_exception = ev.recurring_event_id.is_some();
                build_event_instance(&ev, cal, is_recurring, is_exception)
            })
            .collect();

        Ok(FtsSearchResult { events, tasks })
    }
}

fn insert_sync_op_conn(
    conn: &rusqlite::Connection,
    op: &NewSyncQueueOp,
    now: &str,
) -> Result<(), AppError> {
    let id = format!("sq_{}", Uuid::new_v4().simple());
    conn.execute(
        "INSERT INTO sync_queue (
            id, txn_group_id, step_index, entity_type, entity_id,
            action, payload_json, status, retry_count, retry_after,
            last_error, created_at, updated_at
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'pending', 0, NULL, NULL, ?8, ?8)",
        params![
            id,
            op.txn_group_id,
            op.step_index,
            op.entity_type.as_str(),
            op.entity_id,
            op.action.as_str(),
            op.payload_json,
            now,
        ],
    )?;
    Ok(())
}

fn upsert_task_conn(conn: &rusqlite::Connection, task: &TaskRecord) -> Result<(), AppError> {
    conn.execute(
        "INSERT INTO tasks (
            id, task_list_id, title, notes, due_date, status, completed_at,
            position, parent_task_id, etag, provenance, updated_at, deleted_at
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
         ON CONFLICT(id) DO UPDATE SET
            task_list_id = excluded.task_list_id,
            title = excluded.title,
            notes = excluded.notes,
            due_date = excluded.due_date,
            status = excluded.status,
            completed_at = excluded.completed_at,
            position = excluded.position,
            parent_task_id = excluded.parent_task_id,
            etag = excluded.etag,
            provenance = excluded.provenance,
            updated_at = excluded.updated_at,
            deleted_at = excluded.deleted_at",
        params![
            task.id,
            task.task_list_id,
            task.title,
            task.notes,
            task.due_date,
            task.status.as_str(),
            task.completed_at,
            task.position,
            task.parent_task_id,
            task.etag,
            task.provenance.as_str(),
            task.updated_at,
            task.deleted_at,
        ],
    )?;
    Ok(())
}

fn upsert_event_conn(conn: &rusqlite::Connection, ev: &EventRecord) -> Result<(), AppError> {
    let exdate_json = serde_json::to_string(&ev.exdate)?;
    let rdate_json = serde_json::to_string(&ev.rdate)?;
    let overrides_json = serde_json::to_string(&ev.reminders_overrides)?;
    let attendees_json = serde_json::to_string(&ev.attendees)?;
    let pending_send_str = ev.pending_send_updates.map(|s| s.as_str().to_string());

    conn.execute(
        "INSERT INTO events (
            id, calendar_id, ical_uid, summary, description, location,
            start_at, end_at, start_tz, end_tz, is_all_day, color_id,
            status, visibility, transparency, rrule, exdate_json, rdate_json,
            recurring_event_id, original_start_time, use_default_reminders, reminders_overrides_json,
            organizer_email, organizer_display_name, is_organizer, guests_can_modify,
            self_rsvp, attendees_json, conference_url, conference_data_json,
            pending_meet, pending_send_updates, provenance, etag, updated_at, deleted_at
         ) VALUES (
            ?1, ?2, ?3, ?4, ?5, ?6,
            ?7, ?8, ?9, ?10, ?11, ?12,
            ?13, ?14, ?15, ?16, ?17, ?18,
            ?19, ?20, ?21, ?22,
            ?23, ?24, ?25, ?26,
            ?27, ?28, ?29, ?30,
            ?31, ?32, ?33, ?34, ?35, ?36
         )
         ON CONFLICT(id) DO UPDATE SET
            calendar_id = excluded.calendar_id,
            ical_uid = excluded.ical_uid,
            summary = excluded.summary,
            description = excluded.description,
            location = excluded.location,
            start_at = excluded.start_at,
            end_at = excluded.end_at,
            start_tz = excluded.start_tz,
            end_tz = excluded.end_tz,
            is_all_day = excluded.is_all_day,
            color_id = excluded.color_id,
            status = excluded.status,
            visibility = excluded.visibility,
            transparency = excluded.transparency,
            rrule = excluded.rrule,
            exdate_json = excluded.exdate_json,
            rdate_json = excluded.rdate_json,
            recurring_event_id = excluded.recurring_event_id,
            original_start_time = excluded.original_start_time,
            use_default_reminders = excluded.use_default_reminders,
            reminders_overrides_json = excluded.reminders_overrides_json,
            organizer_email = excluded.organizer_email,
            organizer_display_name = excluded.organizer_display_name,
            is_organizer = excluded.is_organizer,
            guests_can_modify = excluded.guests_can_modify,
            self_rsvp = excluded.self_rsvp,
            attendees_json = excluded.attendees_json,
            conference_url = excluded.conference_url,
            conference_data_json = excluded.conference_data_json,
            pending_meet = excluded.pending_meet,
            pending_send_updates = excluded.pending_send_updates,
            provenance = excluded.provenance,
            etag = excluded.etag,
            updated_at = excluded.updated_at,
            deleted_at = excluded.deleted_at",
        params![
            ev.id,
            ev.calendar_id,
            ev.ical_uid,
            ev.summary,
            ev.description,
            ev.location,
            ev.start_at,
            ev.end_at,
            ev.start_tz,
            ev.end_tz,
            i64::from(ev.is_all_day),
            ev.color_id,
            ev.status.as_str(),
            ev.visibility,
            ev.transparency,
            ev.rrule,
            exdate_json,
            rdate_json,
            ev.recurring_event_id,
            ev.original_start_time,
            i64::from(ev.use_default_reminders),
            overrides_json,
            ev.organizer_email,
            ev.organizer_display_name,
            i64::from(ev.is_organizer),
            i64::from(ev.guests_can_modify),
            ev.self_rsvp.as_str(),
            attendees_json,
            ev.conference_url,
            ev.conference_data_json,
            i64::from(ev.pending_meet),
            pending_send_str,
            ev.provenance.as_str(),
            ev.etag,
            ev.updated_at,
            ev.deleted_at,
        ],
    )?;
    Ok(())
}
