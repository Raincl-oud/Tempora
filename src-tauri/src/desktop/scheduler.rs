use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration as StdDuration, Instant};

use chrono::{DateTime, Duration, NaiveTime, Timelike, Utc};
use chrono_tz::Tz;
use tauri::{AppHandle, Manager};
use tokio::sync::mpsc::UnboundedReceiver;

use crate::desktop::autostart::sync_autostart;
use crate::desktop::next_event::compute_taskbar_model;
use crate::desktop::shortcuts::sync_global_shortcut;
use crate::desktop::taskbar_widget::{
    WidgetSharedState, notify_widget_redraw, recreate_taskbar_if_docked, set_taskbar_enabled,
    update_widget_model,
};
use crate::desktop::toast_winrt::dispatch_toast_xml;
use crate::desktop::toast_xml::{
    build_event_toast_xml, build_event_toast_xml_for_record, build_tasks_digest_toast_xml,
};
use crate::desktop::tray::{rebuild_tray_menu, update_tray_tooltip};
use crate::desktop::windows::request_open_window;
use crate::i18n::strings_for;
use crate::models::{
    AppError, AppSettings, CalendarRecord, EventInstance, EventStatus, Language, RsvpStatus,
    TimeFormat,
};
use crate::recurrence::{expand_events, resolve_popup_triggers};
use crate::state::{AppState, DesktopSignal, SyncSignal};

const TICK_INTERVAL_SECS: u64 = 15;
const OS_WAKE_DRIFT_SECS: i64 = 45;
const NORMAL_FIRE_LOOKBACK_SECS: i64 = 90;
const OS_WAKE_CATCHUP_HOURS: i64 = 2;

pub fn spawn_desktop_loop(
    app: AppHandle,
    mut rx: UnboundedReceiver<DesktopSignal>,
    shared: Arc<WidgetSharedState>,
) {
    tauri::async_runtime::spawn(async move {
        let mut last_utc = Utc::now();
        let mut last_instant = Instant::now();
        let mut last_lang = *shared.lang.read().unwrap_or_else(|e| e.into_inner());
        let mut last_placement = *shared.placement.read().unwrap_or_else(|e| e.into_inner());
        let mut last_shortcut = app
            .try_state::<AppState>()
            .and_then(|s| s.db.get_settings().ok())
            .map(|cfg| cfg.quick_add_shortcut)
            .unwrap_or_else(|| "Ctrl+Alt+N".to_string());

        // Initial evaluation right after startup
        let _ = run_tick(&app, &shared, Duration::seconds(NORMAL_FIRE_LOOKBACK_SECS));

        loop {
            let sleep = tokio::time::sleep(StdDuration::from_secs(TICK_INTERVAL_SECS));
            tokio::pin!(sleep);

            tokio::select! {
                _ = &mut sleep => {}
                _ = shared.wake_notify.notified() => {}
                maybe_sig = rx.recv() => {
                    let Some(sig) = maybe_sig else {
                        break;
                    };
                    handle_desktop_signal(
                        &app,
                        &shared,
                        sig,
                        &mut last_lang,
                        &mut last_placement,
                        &mut last_shortcut,
                    );
                    while let Ok(next_sig) = rx.try_recv() {
                        handle_desktop_signal(
                            &app,
                            &shared,
                            next_sig,
                            &mut last_lang,
                            &mut last_placement,
                            &mut last_shortcut,
                        );
                    }
                }
            }

            let now_utc = Utc::now();
            let wall_elapsed = (now_utc - last_utc).num_seconds();
            let mono_elapsed = last_instant.elapsed().as_secs() as i64;
            let drift = wall_elapsed - mono_elapsed;
            last_utc = now_utc;
            last_instant = Instant::now();

            let lookback = if drift > OS_WAKE_DRIFT_SECS {
                if let Some(state) = app.try_state::<AppState>() {
                    let _ = state.sync_tx.send(SyncSignal::PullNow {
                        reason: "os_wake".to_string(),
                    });
                }
                Duration::hours(OS_WAKE_CATCHUP_HOURS)
            } else {
                Duration::seconds(NORMAL_FIRE_LOOKBACK_SECS)
            };

            let _ = run_tick(&app, &shared, lookback);
        }
    });
}

fn handle_desktop_signal(
    app: &AppHandle,
    shared: &Arc<WidgetSharedState>,
    sig: DesktopSignal,
    last_lang: &mut Language,
    last_placement: &mut crate::models::TaskbarPlacement,
    last_shortcut: &mut String,
) {
    match sig {
        DesktopSignal::RefreshTaskbarAndReminders => {
            shared.wake_notify.notify_one();
        }
        DesktopSignal::SettingsChanged(settings) => {
            if let Ok(mut g) = shared.theme_mode.write() {
                *g = settings.theme;
            }
            if let Ok(mut g) = shared.lang.write() {
                *g = settings.language;
            }
            if let Ok(mut g) = shared.placement.write() {
                *g = settings.taskbar_placement;
            }
            if let Ok(mut g) = shared.quick_add_shortcut.write() {
                *g = settings.quick_add_shortcut.clone();
            }

            let lang_changed = *last_lang != settings.language;
            let shortcut_changed = *last_shortcut != settings.quick_add_shortcut;
            if lang_changed {
                *last_lang = settings.language;
            }
            if shortcut_changed {
                *last_shortcut = settings.quick_add_shortcut.clone();
                sync_global_shortcut(app, &settings.quick_add_shortcut);
            }
            if lang_changed || shortcut_changed {
                rebuild_tray_menu(app, settings.language, &settings.quick_add_shortcut);
            }
            if *last_placement != settings.taskbar_placement {
                *last_placement = settings.taskbar_placement;
                recreate_taskbar_if_docked(app);
            }
            sync_autostart(app, settings.autostart);
            notify_widget_redraw(shared);
        }
        DesktopSignal::OpenWindow { kind, focus } => {
            request_open_window(app, kind, focus);
        }
        DesktopSignal::TriggerTestToast => {
            let lang = *last_lang;
            let _ = send_test_toast(app, lang);
        }
        DesktopSignal::TaskbarEnabledChanged(enabled) => {
            set_taskbar_enabled(app, shared, enabled);
        }
    }
}

pub fn send_test_toast(app: &AppHandle, lang: Language) -> Result<(), AppError> {
    let now = Utc::now();
    let settings = app
        .try_state::<AppState>()
        .and_then(|s| s.db.get_settings().ok())
        .unwrap_or_default();

    let (default_title, default_subtitle) = match lang {
        Language::Id => (
            "Tes Notifikasi GCalender",
            "Pengingat desktop aktif & tombol aksi berfungsi",
        ),
        Language::En => (
            "GCalender Test Notification",
            "Desktop reminders are active & action buttons work",
        ),
    };

    let mut target_id = "demo_evt_meet_sync".to_string();
    let mut target_start = now.format("%Y-%m-%dT%H:%M:%SZ").to_string();
    let mut title = default_title.to_string();
    let mut subtitle = default_subtitle.to_string();
    let mut meeting_url: Option<String> = None;

    if let Some(state) = app.try_state::<AppState>() {
        let local_tz: Tz = state.local_tz.parse().unwrap_or(chrono_tz::UTC);
        if let Ok(calendars) = state.db.list_calendars() {
            let cal_map: HashMap<String, CalendarRecord> =
                calendars.iter().map(|c| (c.id.clone(), c.clone())).collect();
            let selected_ids: Vec<String> = calendars
                .iter()
                .filter(|c| c.is_selected)
                .map(|c| c.id.clone())
                .collect();
            let range_start = now - Duration::hours(1);
            let range_end = now + Duration::days(7);
            if let Ok((masters, exceptions)) =
                state
                    .db
                    .list_events_for_expansion(range_start, range_end, Some(&selected_ids))
            {
                let instances = expand_events(
                    &masters,
                    &exceptions,
                    &cal_map,
                    range_start,
                    range_end,
                    local_tz,
                );
                let active: Vec<&EventInstance> = instances
                    .iter()
                    .filter(|i| {
                        i.status != EventStatus::Cancelled && i.self_rsvp != RsvpStatus::Declined
                    })
                    .collect();
                if let Some(chosen) = active
                    .iter()
                    .copied()
                    .find(|i| i.meeting_url.is_some())
                    .or_else(|| active.first().copied())
                {
                    target_id = chosen.event_id.clone();
                    target_start = chosen.start_at.clone();
                    if !chosen.summary.trim().is_empty() {
                        title = format!("{default_title}: {}", chosen.summary.trim());
                    }
                    subtitle = format_event_subtitle(chosen, 10, local_tz, &settings);
                    meeting_url = chosen.meeting_url.clone();
                } else if let Ok(Some(demo)) = state.db.get_event("demo_evt_meet_sync") {
                    target_id = demo.id;
                    target_start = demo.start_at;
                    meeting_url = crate::recurrence::extract_meeting_url(
                        demo.conference_url.as_deref(),
                        demo.conference_data_json.as_deref(),
                        &demo.location,
                        &demo.description,
                    )
                    .0;
                }
            }
        }
    }

    let xml = build_event_toast_xml(
        &target_id,
        &target_start,
        &title,
        &subtitle,
        meeting_url.as_deref(),
        settings.snooze_minutes,
        lang,
    );
    dispatch_toast_xml(&xml, Some("gcal_test_toast"), Some("reminders"))
}

fn format_local_hhmm(dt: DateTime<Utc>, local_tz: Tz, time_format: TimeFormat) -> String {
    let local = dt.with_timezone(&local_tz);
    let h = local.hour();
    let m = local.minute();
    match time_format {
        TimeFormat::H24 => format!("{h:02}:{m:02}"),
        TimeFormat::H12 => {
            let period = if h >= 12 { "PM" } else { "AM" };
            let h12 = if h.is_multiple_of(12) { 12 } else { h % 12 };
            format!("{h12}:{m:02} {period}")
        }
    }
}

fn format_event_subtitle(
    inst: &EventInstance,
    reminder_minutes: u32,
    local_tz: Tz,
    settings: &AppSettings,
) -> String {
    let s = strings_for(settings.language);
    let prefix = if reminder_minutes == 0 {
        s.toast_now.to_string()
    } else {
        s.toast_in_minutes_fmt
            .replace("{n}", &reminder_minutes.to_string())
    };
    if inst.is_all_day {
        if inst.location.trim().is_empty() {
            prefix
        } else {
            format!("{prefix} · {}", inst.location.trim())
        }
    } else if let (Ok(st), Ok(en)) = (
        DateTime::parse_from_rfc3339(&inst.start_at),
        DateTime::parse_from_rfc3339(&inst.end_at),
    ) {
        let range = format!(
            "{} - {}",
            format_local_hhmm(st.with_timezone(&Utc), local_tz, settings.time_format),
            format_local_hhmm(en.with_timezone(&Utc), local_tz, settings.time_format),
        );
        if inst.location.trim().is_empty() {
            format!("{prefix} · {range}")
        } else {
            format!("{prefix} · {range} · {}", inst.location.trim())
        }
    } else {
        prefix
    }
}

fn instance_has_not_ended(inst: &EventInstance, now: DateTime<Utc>, local_tz: Tz) -> bool {
    if inst.is_all_day {
        if let Some(end_ymd) = inst.end_at.get(..10) {
            if let Ok(end_date) = chrono::NaiveDate::parse_from_str(end_ymd, "%Y-%m-%d") {
                return now.with_timezone(&local_tz).date_naive() < end_date;
            }
        }
        return true;
    }
    DateTime::parse_from_rfc3339(&inst.end_at)
        .map(|dt| dt.with_timezone(&Utc) > now)
        .unwrap_or(true)
}

fn run_tick(
    app: &AppHandle,
    shared: &Arc<WidgetSharedState>,
    lookback: Duration,
) -> Result<(), AppError> {
    let Some(state) = app.try_state::<AppState>() else {
        return Ok(());
    };
    let now = Utc::now();
    let settings = state.db.get_settings()?;
    let local_tz: Tz = state.local_tz.parse().unwrap_or(chrono_tz::UTC);
    let calendars = state.db.list_calendars()?;
    let cal_map: HashMap<String, CalendarRecord> =
        calendars.iter().map(|c| (c.id.clone(), c.clone())).collect();
    let selected_ids: Vec<String> = calendars
        .iter()
        .filter(|c| c.is_selected)
        .map(|c| c.id.clone())
        .collect();

    let range_start = now - Duration::hours(24);
    // Cover Google Calendar's max 4-week (40,320m) reminder offset plus 1 day TZ margin.
    let range_end = now + Duration::days(29);
    let (masters, exceptions) =
        state
            .db
            .list_events_for_expansion(range_start, range_end, Some(&selected_ids))?;
    let instances = expand_events(
        &masters,
        &exceptions,
        &cal_map,
        range_start,
        range_end,
        local_tz,
    );

    // 1. Update Taskbar Widget / Floating Pill & Tray Tooltip
    let model = compute_taskbar_model(
        now,
        local_tz,
        &instances,
        settings.language,
        settings.time_format,
    );
    update_tray_tooltip(app, &model.tooltip);
    update_widget_model(shared, model);

    // 2. Evaluate Event Popup Reminders
    let window_start = now - lookback;
    let window_end = now + Duration::seconds(10);
    let now_iso = now.format("%Y-%m-%dT%H:%M:%SZ").to_string();

    let mut event_cache = HashMap::new();
    for ev in masters.into_iter().chain(exceptions.into_iter()) {
        event_cache.insert(ev.id.clone(), ev);
    }

    for inst in &instances {
        if inst.status == EventStatus::Cancelled || inst.self_rsvp == RsvpStatus::Declined {
            continue;
        }
        if !instance_has_not_ended(inst, now, local_tz) {
            continue;
        }
        let Some(ev_record) = event_cache.get(&inst.event_id) else {
            continue;
        };
        let cal = cal_map.get(&inst.calendar_id);
        let triggers = resolve_popup_triggers(ev_record, cal, &inst.start_at, local_tz);

        for trig in triggers {
            if trig.fire_at < window_start || trig.fire_at > window_end {
                continue;
            }
            if state
                .db
                .is_reminder_fired(&inst.event_id, &inst.start_at, trig.reminder_minutes)?
            {
                continue;
            }
            let title = if inst.summary.trim().is_empty() {
                match settings.language {
                    Language::Id => "(Tanpa judul)",
                    Language::En => "(Untitled)",
                }
            } else {
                inst.summary.trim()
            };
            let subtitle = format_event_subtitle(inst, trig.reminder_minutes, local_tz, &settings);
            let xml = build_event_toast_xml(
                &inst.event_id,
                &inst.start_at,
                title,
                &subtitle,
                inst.meeting_url.as_deref(),
                settings.snooze_minutes,
                settings.language,
            );
            let tag = format!("{}_{}_{}", inst.event_id, inst.start_at, trig.reminder_minutes);
            if dispatch_toast_xml(&xml, Some(&tag), Some("reminders")).is_ok() {
                let _ = state.db.mark_reminder_fired(
                    &inst.event_id,
                    &inst.start_at,
                    trig.reminder_minutes,
                    &now_iso,
                );
            }
        }
    }

    // 3. Evaluate Due Snoozed Reminders
    let due_snoozes = state.db.list_due_snoozed_reminders(&now_iso)?;
    for snooze in due_snoozes {
        if let Some(ev) = state.db.get_event(&snooze.event_id)? {
            if ev.status != EventStatus::Cancelled && ev.self_rsvp != RsvpStatus::Declined {
                let title = if ev.summary.trim().is_empty() {
                    "GCalender"
                } else {
                    ev.summary.trim()
                };
                let subtitle = strings_for(settings.language).toast_now;
                let xml = build_event_toast_xml_for_record(
                    &ev,
                    &snooze.instance_start,
                    title,
                    subtitle,
                    settings.snooze_minutes,
                    settings.language,
                );
                let _ = dispatch_toast_xml(&xml, Some(&snooze.id), Some("reminders"));
            }
        }
        let _ = state.db.mark_snoozed_fired(&snooze.id);
    }

    // 4. Daily Google Tasks Digest (once per local YYYY-MM-DD)
    if settings.daily_tasks_reminder_enabled {
        let target_time = NaiveTime::parse_from_str(settings.daily_tasks_reminder_time.trim(), "%H:%M")
            .unwrap_or_else(|_| NaiveTime::from_hms_opt(8, 0, 0).expect("valid 08:00"));
        let local_now = now.with_timezone(&local_tz);
        if local_now.time() >= target_time {
            let today_ymd = local_now.date_naive().format("%Y-%m-%d").to_string();
            let last_date = state
                .db
                .get_setting_raw("last_task_digest_date")?
                .map(|raw| serde_json::from_str::<String>(&raw).unwrap_or(raw));
            if last_date.as_deref() != Some(today_ymd.as_str()) {
                let due_tasks = state.db.list_tasks_due_on_or_before(&today_ymd)?;
                if !due_tasks.is_empty() {
                    let xml = build_tasks_digest_toast_xml(due_tasks.len(), settings.language);
                    let _ = dispatch_toast_xml(
                        &xml,
                        Some(&format!("tasks_{today_ymd}")),
                        Some("tasks"),
                    );
                }
                let encoded = serde_json::to_string(&today_ymd)?;
                let _ = state.db.set_setting_raw("last_task_digest_date", &encoded);
            }
        }
    }

    Ok(())
}
