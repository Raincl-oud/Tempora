use chrono::{DateTime, Duration, LocalResult, NaiveDate, NaiveTime, TimeZone, Utc};
use chrono_tz::Tz;
use std::collections::HashSet;

use crate::models::{
    AppError, CalendarRecord, EventRecord, EventStatus, ReminderMethod, ReminderRule, RsvpStatus,
};

pub const MAX_REMINDER_MINUTES: u32 = 40_320;
pub const MAX_REMINDERS_PER_ENTITY: usize = 5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PopupTrigger {
    pub reminder_minutes: u32,
    pub fire_at: DateTime<Utc>,
}

pub fn resolve_effective_reminders(
    event: &EventRecord,
    calendar: Option<&CalendarRecord>,
) -> Vec<ReminderRule> {
    if event.status == EventStatus::Cancelled || event.self_rsvp == RsvpStatus::Declined {
        return Vec::new();
    }

    if event.use_default_reminders {
        return match calendar {
            Some(cal) => {
                if event.is_all_day {
                    cal.all_day_default_reminders.clone()
                } else {
                    cal.default_reminders.clone()
                }
            }
            None => Vec::new(),
        };
    }

    // Critical Google Calendar invariant: empty overrides stays completely silent (never inject fallback).
    event.reminders_overrides.clone()
}

pub fn validate_reminders(rules: &[ReminderRule]) -> Result<Vec<ReminderRule>, AppError> {
    if rules.len() > MAX_REMINDERS_PER_ENTITY {
        return Err(AppError::validation("Max 5 reminders allowed"));
    }
    let mut seen = HashSet::new();
    let mut out = Vec::with_capacity(rules.len());
    for r in rules {
        if r.minutes > MAX_REMINDER_MINUTES {
            return Err(AppError::validation(
                "Max reminder offset is 40320 minutes (4 weeks)",
            ));
        }
        if seen.insert((r.method, r.minutes)) {
            out.push(r.clone());
        }
    }
    Ok(out)
}

fn parse_instance_base_start_utc(
    is_all_day: bool,
    instance_start: &str,
    local_tz: Tz,
) -> Option<DateTime<Utc>> {
    if is_all_day || instance_start.len() == 10 {
        let ymd = instance_start.get(..10)?;
        let date = NaiveDate::parse_from_str(ymd, "%Y-%m-%d").ok()?;
        let midnight = date.and_time(NaiveTime::from_hms_opt(0, 0, 0)?);
        let utc_dt = match local_tz.from_local_datetime(&midnight) {
            LocalResult::Single(dt) => dt.with_timezone(&Utc),
            LocalResult::Ambiguous(early, _) => early.with_timezone(&Utc),
            LocalResult::None => midnight.and_utc(),
        };
        Some(utc_dt)
    } else {
        DateTime::parse_from_rfc3339(instance_start)
            .ok()
            .map(|dt| dt.with_timezone(&Utc))
    }
}

pub fn resolve_popup_triggers(
    event: &EventRecord,
    calendar: Option<&CalendarRecord>,
    instance_start: &str,
    local_tz: Tz,
) -> Vec<PopupTrigger> {
    let Some(base_start) = parse_instance_base_start_utc(event.is_all_day, instance_start, local_tz) else {
        return Vec::new();
    };

    let mut triggers: Vec<PopupTrigger> = resolve_effective_reminders(event, calendar)
        .into_iter()
        .filter(|r| r.method == ReminderMethod::Popup)
        .map(|r| PopupTrigger {
            reminder_minutes: r.minutes,
            fire_at: base_start - Duration::minutes(i64::from(r.minutes)),
        })
        .collect();

    triggers.sort_by(|a, b| {
        a.fire_at
            .cmp(&b.fire_at)
            .then_with(|| b.reminder_minutes.cmp(&a.reminder_minutes))
    });
    triggers
}
