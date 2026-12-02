use std::path::Path;
use std::sync::{Arc, Mutex};
use rusqlite::Connection;

use crate::models::{
    AppError, AppSettings, CalendarRecord, EventRecord, FtsSearchResult,
    SnoozedReminderRecord, TaskRecord,
};

#[derive(Clone)]
pub struct Db {
    pub conn: Arc<Mutex<Connection>>,
}

impl Db {
    pub fn open(path: &Path) -> Result<Self, AppError> {
        let conn = Connection::open(path)?;
        Ok(Self { conn: Arc::new(Mutex::new(conn)) })
    }

    pub fn open_in_memory() -> Result<Self, AppError> {
        let conn = Connection::open_in_memory()?;
        Ok(Self { conn: Arc::new(Mutex::new(conn)) })
    }

    pub fn ensure_demo_seed_if_empty(&self, _now: chrono::DateTime<chrono::Utc>) -> Result<bool, AppError> {
        Ok(false)
    }

    pub fn get_settings(&self) -> Result<AppSettings, AppError> {
        Ok(AppSettings::default())
    }

    pub fn save_settings(&self, _settings: &AppSettings) -> Result<(), AppError> {
        Ok(())
    }

    pub fn get_setting_raw(&self, _key: &str) -> Result<Option<String>, AppError> {
        Ok(None)
    }

    pub fn set_setting_raw(&self, _key: &str, _value_json: &str) -> Result<(), AppError> {
        Ok(())
    }

    pub fn list_calendars(&self) -> Result<Vec<CalendarRecord>, AppError> {
        Ok(Vec::new())
    }

    pub fn get_calendar(&self, _id: &str) -> Result<Option<CalendarRecord>, AppError> {
        Ok(None)
    }

    pub fn get_event(&self, _id: &str) -> Result<Option<EventRecord>, AppError> {
        Ok(None)
    }

    pub fn list_events_for_expansion(
        &self,
        _range_start: chrono::DateTime<chrono::Utc>,
        _range_end: chrono::DateTime<chrono::Utc>,
        _calendar_ids: Option<&[String]>,
    ) -> Result<(Vec<EventRecord>, Vec<EventRecord>), AppError> {
        Ok((Vec::new(), Vec::new()))
    }

    pub fn is_reminder_fired(
        &self,
        _event_id: &str,
        _instance_start: &str,
        _reminder_minutes: u32,
    ) -> Result<bool, AppError> {
        Ok(false)
    }

    pub fn mark_reminder_fired(
        &self,
        _event_id: &str,
        _instance_start: &str,
        _reminder_minutes: u32,
        _fired_at: &str,
    ) -> Result<(), AppError> {
        Ok(())
    }

    pub fn insert_snoozed_reminder(
        &self,
        _event_id: &str,
        _instance_start: &str,
        _fire_at: &str,
    ) -> Result<String, AppError> {
        Ok(String::new())
    }

    pub fn list_due_snoozed_reminders(&self, _now_utc: &str) -> Result<Vec<SnoozedReminderRecord>, AppError> {
        Ok(Vec::new())
    }

    pub fn mark_snoozed_fired(&self, _id: &str) -> Result<(), AppError> {
        Ok(())
    }

    pub fn list_tasks_due_on_or_before(&self, _date_ymd: &str) -> Result<Vec<TaskRecord>, AppError> {
        Ok(Vec::new())
    }

    pub fn remap_event_id(&self, _old_id: &str, _new_id: &str) -> Result<(), AppError> {
        Ok(())
    }

    pub fn remap_task_id(&self, _old_id: &str, _new_id: &str) -> Result<(), AppError> {
        Ok(())
    }

    pub fn search_fts(&self, _query: &str, _limit: usize) -> Result<FtsSearchResult, AppError> {
        Ok(FtsSearchResult {
            events: Vec::new(),
            tasks: Vec::new(),
        })
    }
}
