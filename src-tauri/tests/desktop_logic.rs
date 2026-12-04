use std::collections::{HashMap, HashSet};

use chrono::{TimeZone, Utc};
use chrono_tz::Asia::Jakarta;
use gcalender_lib::desktop::next_event::compute_taskbar_model;
use gcalender_lib::desktop::scheduler::{
    format_event_subtitle, format_snooze_subtitle, is_daily_digest_due, select_due_reminders,
};
use gcalender_lib::desktop::toast_xml::{
    build_event_toast_xml, build_event_toast_xml_for_record, build_tasks_digest_toast_xml,
    escape_xml, parse_toast_uri, resolve_toast_primary_action,
};
use gcalender_lib::desktop::windows::{
    clamp_popover_bounds, clamp_quickadd_bounds, should_open_main_on_startup,
};
use gcalender_lib::google::calendar_api::ApiError;
use gcalender_lib::google::sync_worker::api_error_to_app_error;
use gcalender_lib::models::{
    AppErrorCode, AppSettings, CalendarRecord, EventInstance, EventRecord, EventStatus, Language,
    MeetingProvider, Provenance, ReminderMethod, ReminderRule, RsvpStatus, TimeFormat,
    ToastDeepLinkAction,
};
use gcalender_lib::recurrence::{build_event_instance, expand_events, extract_meeting_url};

fn timed_instance(
    id: &str,
    summary: &str,
    start_at: &str,
    end_at: &str,
    color_hex: &str,
) -> EventInstance {
    EventInstance {
        instance_key: format!("{id}::{start_at}"),
        event_id: id.to_string(),
        master_event_id: None,
        calendar_id: "cal_1".to_string(),
        summary: summary.to_string(),
        description: String::new(),
        location: String::new(),
        start_at: start_at.to_string(),
        end_at: end_at.to_string(),
        start_tz: "Asia/Jakarta".to_string(),
        end_tz: "Asia/Jakarta".to_string(),
        is_all_day: false,
        color_id: None,
        effective_color_hex: color_hex.to_string(),
        status: EventStatus::Confirmed,
        visibility: "default".to_string(),
        transparency: "opaque".to_string(),
        rrule: None,
        is_recurring: false,
        is_exception: false,
        original_start_time: None,
        use_default_reminders: true,
        reminders_overrides: vec![],
        effective_reminders: vec![],
        organizer_email: None,
        organizer_display_name: None,
        is_organizer: true,
        guests_can_modify: false,
        can_edit_schedule: true,
        self_rsvp: RsvpStatus::Accepted,
        attendees: vec![],
        meeting_url: None,
        meeting_provider: None,
        pending_meet: false,
        pending_send_updates: None,
        provenance: Provenance::Local,
        updated_at: "2026-12-02T00:00:00Z".to_string(),
    }
}

fn all_day_instance(id: &str, summary: &str, start_ymd: &str, end_ymd: &str) -> EventInstance {
    let mut ev = timed_instance(id, summary, start_ymd, end_ymd, "#F6BF26");
    ev.is_all_day = true;
    ev
}

#[test]
fn upcoming_soon_under_15m_preempts_live_event_in_both_languages() {
    // 2026-12-02 09:50 Asia/Jakarta == 02:50 UTC
    let now = Utc.with_ymd_and_hms(2026, 12, 2, 2, 50, 0).unwrap();

    // Live: 09:00 - 10:15 WIB (02:00 - 03:15 UTC)
    let live = timed_instance(
        "evt_live",
        "Design Sync",
        "2026-12-02T02:00:00Z",
        "2026-12-02T03:15:00Z",
        "#3F51B5",
    );
    // UpcomingSoon: 10:00 - 10:30 WIB (03:00 - 03:30 UTC), starts in 10 minutes (< 15m)
    let soon = timed_instance(
        "evt_soon",
        "Client Call",
        "2026-12-02T03:00:00Z",
        "2026-12-02T03:30:00Z",
        "#F4511E",
    );

    let model_id = compute_taskbar_model(
        now,
        Jakarta,
        &[live.clone(), soon.clone()],
        Language::Id,
        TimeFormat::H24,
    );
    assert_eq!(model_id.primary_text, "Client Call · 10 mnt");
    assert!(model_id.is_urgent);
    assert!(!model_id.is_live);
    assert_eq!(model_id.target_event_id.as_deref(), Some("evt_soon"));
    assert_eq!(model_id.accent_hex, "#F4511E");

    let model_en = compute_taskbar_model(
        now,
        Jakarta,
        &[live, soon],
        Language::En,
        TimeFormat::H24,
    );
    assert_eq!(model_en.primary_text, "Client Call · in 10m");
    assert!(model_en.is_urgent);
    assert!(!model_en.is_live);
}

#[test]
fn live_event_displays_remaining_minutes_when_next_is_15m_or_more_away() {
    // 2026-12-02 09:42 Asia/Jakarta == 02:42 UTC
    let now = Utc.with_ymd_and_hms(2026, 12, 2, 2, 42, 0).unwrap();

    // Live: 09:00 - 10:00 WIB (02:00 - 03:00 UTC) -> 18m remaining
    let live = timed_instance(
        "evt_live",
        "Standup",
        "2026-12-02T02:00:00Z",
        "2026-12-02T03:00:00Z",
        "#0B8043",
    );
    // Exactly 18m away (>= 15m), so must NOT preempt Live
    let later = timed_instance(
        "evt_later",
        "Review",
        "2026-12-02T03:00:00Z",
        "2026-12-02T03:30:00Z",
        "#1A73E8",
    );

    let model_id = compute_taskbar_model(
        now,
        Jakarta,
        &[later.clone(), live.clone()],
        Language::Id,
        TimeFormat::H24,
    );
    assert_eq!(model_id.primary_text, "Live: Standup · sisa 18 mnt");
    assert!(model_id.is_live);
    assert!(!model_id.is_urgent);
    assert_eq!(model_id.target_event_id.as_deref(), Some("evt_live"));

    let model_en = compute_taskbar_model(
        now,
        Jakarta,
        &[later, live],
        Language::En,
        TimeFormat::H24,
    );
    assert_eq!(model_en.primary_text, "Live: Standup · 18m left");
    assert!(model_en.is_live);
    let _ = MeetingProvider::Meet;
}

#[test]
fn all_day_never_overshadows_timed_and_shows_in_tooltip_only() {
    // 2026-12-02 10:00 Asia/Jakarta == 03:00 UTC
    let now = Utc.with_ymd_and_hms(2026, 12, 2, 3, 0, 0).unwrap();

    let all_day = all_day_instance("evt_ad", "Hari Batik Nasional", "2026-12-02", "2026-12-03");
    let afternoon = timed_instance(
        "evt_pm",
        "Sprint Planning",
        "2026-12-02T07:00:00Z", // 14:00 WIB
        "2026-12-02T08:00:00Z",
        "#1A73E8",
    );

    let model_with_timed = compute_taskbar_model(
        now,
        Jakarta,
        &[all_day.clone(), afternoon],
        Language::Id,
        TimeFormat::H24,
    );
    assert_eq!(model_with_timed.primary_text, "14:00 · Sprint Planning");
    assert!(model_with_timed.tooltip.contains("Hari Batik Nasional"));

    let model_12h = compute_taskbar_model(
        now,
        Jakarta,
        &[all_day.clone()],
        Language::En,
        TimeFormat::H12,
    );
    assert_eq!(model_12h.primary_text, "Free today");
    assert!(model_12h.tooltip.contains("Hari Batik Nasional"));
    assert_eq!(model_12h.target_event_id, None);

    let model_free_id = compute_taskbar_model(
        now,
        Jakarta,
        &[all_day],
        Language::Id,
        TimeFormat::H24,
    );
    assert_eq!(model_free_id.primary_text, "Kosong hari ini");
    assert!(model_free_id.tooltip.contains("Hari Batik Nasional"));
}

#[test]
fn next_today_first_tomorrow_tie_break_and_declined_cancelled_filtering() {
    // 2026-12-02 10:00 WIB == 03:00 UTC
    let now = Utc.with_ymd_and_hms(2026, 12, 2, 3, 0, 0).unwrap();

    let mut cancelled = timed_instance(
        "evt_can",
        "Cancelled Sync",
        "2026-12-02T03:05:00Z",
        "2026-12-02T03:30:00Z",
        "#1A73E8",
    );
    cancelled.status = EventStatus::Cancelled;

    let mut declined = timed_instance(
        "evt_dec",
        "Declined Sync",
        "2026-12-02T03:05:00Z",
        "2026-12-02T03:30:00Z",
        "#1A73E8",
    );
    declined.self_rsvp = RsvpStatus::Declined;

    let tomorrow = timed_instance(
        "evt_tmr",
        "Review",
        "2026-12-03T02:00:00Z", // 09:00 WIB tomorrow
        "2026-12-03T03:00:00Z",
        "#33B679",
    );

    let model_tmr_id = compute_taskbar_model(
        now,
        Jakarta,
        &[cancelled.clone(), declined.clone(), tomorrow.clone()],
        Language::Id,
        TimeFormat::H24,
    );
    assert_eq!(model_tmr_id.primary_text, "Besok 09:00 · Review");

    let model_tmr_en = compute_taskbar_model(
        now,
        Jakarta,
        &[tomorrow],
        Language::En,
        TimeFormat::H12,
    );
    assert_eq!(model_tmr_en.primary_text, "Tomorrow 9:00 AM · Review");

    // Live tie-break: earliest start wins; if tied start, shortest duration wins
    let live_long = timed_instance(
        "evt_long",
        "Workshop",
        "2026-12-02T02:30:00Z",
        "2026-12-02T05:00:00Z",
        "#1A73E8",
    );
    let live_short = timed_instance(
        "evt_short",
        "Quick Checkin",
        "2026-12-02T02:30:00Z",
        "2026-12-02T03:15:00Z",
        "#D50000",
    );
    let model_tie = compute_taskbar_model(
        now,
        Jakarta,
        &[live_long, live_short],
        Language::En,
        TimeFormat::H24,
    );
    assert_eq!(model_tie.primary_text, "Live: Quick Checkin · 15m left");
    assert_eq!(model_tie.target_event_id.as_deref(), Some("evt_short"));
}

#[test]
fn toast_xml_escapes_entities_includes_join_only_with_meeting_url_and_roundtrips_uris() {
    let (meet_url, _) = extract_meeting_url(
        None,
        None,
        "",
        "Join here: https://meet.google.com/abc-defg-hij",
    );
    assert_eq!(
        meet_url.as_deref(),
        Some("https://meet.google.com/abc-defg-hij")
    );

    let xml_with_meet = build_event_toast_xml(
        "evt&1<2>",
        "2026-12-02T09:00:00+07:00",
        "Design & Sync <Q4> \"Final\"",
        "10:00 – 11:00 · Room 'A'",
        meet_url.as_deref(),
        Some(MeetingProvider::Meet),
        "Room 'A'",
        5,
        Language::Id,
    );

    assert!(xml_with_meet.contains("activationType=\"protocol\""));
    assert!(xml_with_meet.contains("scenario=\"reminder\""));
    assert!(xml_with_meet.contains("Design &amp; Sync &lt;Q4&gt; &quot;Final&quot;"));
    assert!(xml_with_meet.contains("Room &apos;A&apos;"));
    assert!(xml_with_meet.contains("content=\"Join Meet\""));
    assert!(xml_with_meet.contains("content=\"Tunda 5 mnt\""));
    assert!(xml_with_meet.contains("gcalender://toast?action=join&amp;event=evt%261%3C2%3E"));

    let xml_no_meet = build_event_toast_xml(
        "evt_plain",
        "2026-12-02T02:00:00Z",
        "Lunch Break",
        "12:00",
        None,
        None,
        "",
        10,
        Language::En,
    );
    assert!(xml_no_meet.contains("content=\"Go to Event\""));
    assert!(xml_no_meet.contains("action=open&amp;event=evt_plain"));
    assert!(!xml_no_meet.contains("action=join"));
    assert!(xml_no_meet.contains("content=\"Snooze 10m\""));

    let tasks_xml = build_tasks_digest_toast_xml(3, Language::Id);
    assert!(tasks_xml.contains("gcalender://toast?action=open_tasks"));
    assert!(tasks_xml.contains("3 tugas belum selesai hari ini"));

    // Roundtrip URI parser
    let parsed_open = parse_toast_uri(
        "gcalender://toast?action=open&event=evt%261%3C2%3E&start=2026-12-02T09%3A00%3A00%2B07%3A00",
    );
    assert_eq!(
        parsed_open,
        Some(ToastDeepLinkAction::Open {
            event_id: "evt&1<2>".to_string(),
            instance_start: "2026-12-02T09:00:00+07:00".to_string(),
        })
    );

    let parsed_snooze = parse_toast_uri(
        "\"gcalender://toast?action=snooze&event=evt_1&start=2026-12-02T02:00:00Z&mins=15\"",
    );
    assert_eq!(
        parsed_snooze,
        Some(ToastDeepLinkAction::Snooze {
            event_id: "evt_1".to_string(),
            instance_start: "2026-12-02T02:00:00Z".to_string(),
            minutes: Some(15),
        })
    );

    assert_eq!(
        parse_toast_uri("gcalender://toast?action=open_tasks"),
        Some(ToastDeepLinkAction::OpenTasks)
    );
    assert_eq!(parse_toast_uri("https://example.com"), None);
    assert_eq!(parse_toast_uri("gcalender://toast?action=unknown"), None);
    assert_eq!(escape_xml("<&>\"'"), "&lt;&amp;&gt;&quot;&apos;");
}

#[test]
fn boundary_15m_preemption_empty_summary_and_all_day_exclusive_end() {
    // 2026-12-02 10:00 WIB == 03:00 UTC
    let now = Utc.with_ymd_and_hms(2026, 12, 2, 3, 0, 0).unwrap();

    // Ended all-day yesterday (end_at = 2026-12-02 exclusive) must NOT appear in today's tooltip
    let ended_all_day = all_day_instance("evt_yest", "Kemarin", "2026-12-01", "2026-12-02");
    let live = timed_instance(
        "evt_live",
        "   ",
        "2026-12-02T02:30:00Z",
        "2026-12-02T03:20:00Z",
        "#1A73E8",
    );
    // Exactly 15m00s away (03:15:00Z) -> must NOT preempt Live (< 15m strictly)
    let exact_15m = timed_instance(
        "evt_15m",
        "Boundary Sync",
        "2026-12-02T03:15:00Z",
        "2026-12-02T03:45:00Z",
        "#F4511E",
    );

    let model_exact = compute_taskbar_model(
        now,
        Jakarta,
        &[ended_all_day, live.clone(), exact_15m],
        Language::En,
        TimeFormat::H24,
    );
    assert_eq!(model_exact.primary_text, "Live: (Untitled) · 20m left");
    assert!(model_exact.is_live);
    assert!(!model_exact.tooltip.contains("Kemarin"));

    // 14m59s away (03:14:59Z) -> DOES preempt Live
    let under_15m = timed_instance(
        "evt_14m",
        "Preempting Sync",
        "2026-12-02T03:14:59Z",
        "2026-12-02T03:45:00Z",
        "#F4511E",
    );
    let model_preempt = compute_taskbar_model(
        now,
        Jakarta,
        &[live, under_15m],
        Language::Id,
        TimeFormat::H24,
    );
    assert_eq!(model_preempt.primary_text, "Preempting Sync · 14 mnt");
    assert!(model_preempt.is_urgent);
}

#[test]
fn toast_xml_from_event_record_extracts_meeting_url_and_startup_args_check() {
    let ev = EventRecord {
        id: "evt_zoom_1".to_string(),
        calendar_id: "cal_1".to_string(),
        ical_uid: None,
        summary: "Sprint Demo".to_string(),
        description: "Dial in at https://us05web.zoom.us/j/123456789?pwd=xyz.".to_string(),
        location: String::new(),
        start_at: "2026-12-02T07:00:00Z".to_string(),
        end_at: "2026-12-02T08:00:00Z".to_string(),
        start_tz: "Asia/Jakarta".to_string(),
        end_tz: "Asia/Jakarta".to_string(),
        is_all_day: false,
        color_id: None,
        status: EventStatus::Confirmed,
        visibility: "default".to_string(),
        transparency: "opaque".to_string(),
        rrule: None,
        exdate: vec![],
        rdate: vec![],
        recurring_event_id: None,
        original_start_time: None,
        use_default_reminders: true,
        reminders_overrides: vec![],
        organizer_email: None,
        organizer_display_name: None,
        is_organizer: true,
        guests_can_modify: false,
        self_rsvp: RsvpStatus::Accepted,
        attendees: vec![],
        conference_url: None,
        conference_data_json: None,
        pending_meet: false,
        pending_send_updates: None,
        provenance: Provenance::Local,
        etag: None,
        updated_at: "2026-12-02T00:00:00Z".to_string(),
        deleted_at: None,
    };

    let xml = build_event_toast_xml_for_record(
        &ev,
        "2026-12-02T07:00:00Z",
        "Sprint Demo",
        "10 menit lagi",
        5,
        Language::En,
    );
    assert!(xml.contains("content=\"Join Zoom\""));
    assert!(xml.contains("action=join&amp;event=evt_zoom_1"));

    let join_parsed = parse_toast_uri(
        "gcalender://toast?action=join&event=evt_zoom_1&start=2026-12-02T07%3A00%3A00Z",
    );
    assert_eq!(
        join_parsed,
        Some(ToastDeepLinkAction::Join {
            event_id: "evt_zoom_1".to_string(),
            instance_start: "2026-12-02T07:00:00Z".to_string(),
        })
    );

    assert!(should_open_main_on_startup(&["gcalender.exe".to_string()]));
    assert!(!should_open_main_on_startup(&[
        "gcalender.exe".to_string(),
        "--minimized".to_string()
    ]));
    assert!(!should_open_main_on_startup(&[
        "gcalender.exe".to_string(),
        "gcalender://toast?action=open&event=e1&start=s1".to_string()
    ]));
}

#[test]
fn dynamic_toast_primary_action_labels_cover_all_platforms_and_locations() {
    let cases = [
        (
            Some("https://meet.google.com/abc-defg-hij"),
            Some(MeetingProvider::Meet),
            "",
            "Join Meet",
            "join",
        ),
        (
            Some("https://teams.microsoft.com/l/meetup-join/19%3ameeting"),
            Some(MeetingProvider::Teams),
            "",
            "Join Teams",
            "join",
        ),
        (
            Some("https://us05web.zoom.us/j/123456"),
            Some(MeetingProvider::Zoom),
            "",
            "Join Zoom",
            "join",
        ),
        (
            Some("https://discord.gg/rust-lang"),
            Some(MeetingProvider::Discord),
            "",
            "Join Discord",
            "join",
        ),
        (
            Some("https://company.webex.com/meet/room"),
            Some(MeetingProvider::Webex),
            "",
            "Join Webex",
            "join",
        ),
        (
            Some("https://meet.jit.si/myroom"),
            Some(MeetingProvider::Jitsi),
            "",
            "Join Jitsi",
            "join",
        ),
        (None, None, "  Room   302 \nSecond line", "Go to Room 302", "open"),
        (
            None,
            None,
            "Gedung Labtek V Ruang Diskusi Lantai 3",
            "Go to Gedung Labtek V R…",
            "open",
        ),
        (
            None,
            None,
            "https://maps.google.com/?q=Office",
            "Go to https://maps.goog…",
            "open_location",
        ),
        (None, None, "   \n  ", "Go to Event", "open"),
    ];

    for (url, prov, loc, expected_label, expected_action) in cases {
        let resolved = resolve_toast_primary_action(url, prov, loc);
        assert_eq!(resolved.label, expected_label, "url={url:?}, loc={loc}");
        assert_eq!(resolved.action, expected_action, "url={url:?}, loc={loc}");
    }

    let loc_xml = build_event_toast_xml(
        "evt_loc",
        "2026-12-02T03:00:00Z",
        "Lunch",
        "10:00",
        None,
        None,
        "https://maps.example.com/spot",
        5,
        Language::En,
    );
    assert!(loc_xml.contains("action=open_location&amp;event=evt_loc"));
    assert_eq!(
        parse_toast_uri("gcalender://toast?action=open_location&event=evt_loc&start=2026-12-02T03%3A00%3A00Z"),
        Some(ToastDeepLinkAction::OpenLocation {
            event_id: "evt_loc".to_string(),
            instance_start: "2026-12-02T03:00:00Z".to_string(),
        })
    );
}

#[test]
fn catchup_reminders_fire_missed_today_once_dedup_multi_offsets_and_ignore_yesterday() {
    use gcalender_lib::models::AccessRole;

    let cal = CalendarRecord {
        id: "cal_1".to_string(),
        summary: "Main".to_string(),
        description: String::new(),
        time_zone: "Asia/Jakarta".to_string(),
        color_id: None,
        background_color: "#1A73E8".to_string(),
        foreground_color: "#FFFFFF".to_string(),
        access_role: AccessRole::Owner,
        is_primary: true,
        is_selected: true,
        default_reminders: vec![
            ReminderRule { method: ReminderMethod::Popup, minutes: 60 },
            ReminderRule { method: ReminderMethod::Popup, minutes: 10 },
        ],
        all_day_default_reminders: vec![],
        provenance: Provenance::Local,
        has_sync_token: false,
        updated_at: "2026-12-02T00:00:00Z".to_string(),
        sync_token: None,
        etag: None,
        deleted_at: None,
    };

    let make_rec = |id: &str, summary: &str, start_at: &str, end_at: &str| EventRecord {
        id: id.to_string(),
        calendar_id: "cal_1".to_string(),
        ical_uid: None,
        summary: summary.to_string(),
        description: String::new(),
        location: "Office".to_string(),
        start_at: start_at.to_string(),
        end_at: end_at.to_string(),
        start_tz: "Asia/Jakarta".to_string(),
        end_tz: "Asia/Jakarta".to_string(),
        is_all_day: false,
        color_id: None,
        status: EventStatus::Confirmed,
        visibility: "default".to_string(),
        transparency: "opaque".to_string(),
        rrule: None,
        exdate: vec![],
        rdate: vec![],
        recurring_event_id: None,
        original_start_time: None,
        use_default_reminders: true,
        reminders_overrides: vec![],
        organizer_email: None,
        organizer_display_name: None,
        is_organizer: true,
        guests_can_modify: false,
        self_rsvp: RsvpStatus::Accepted,
        attendees: vec![],
        conference_url: None,
        conference_data_json: None,
        pending_meet: false,
        pending_send_updates: None,
        provenance: Provenance::Local,
        etag: None,
        updated_at: "2026-12-02T00:00:00Z".to_string(),
        deleted_at: None,
    };

    // Today 2026-12-02 14:00 WIB == 07:00 UTC
    let now = Utc.with_ymd_and_hms(2026, 12, 2, 7, 0, 0).unwrap();

    // Event earlier today (09:00-10:00 WIB == 02:00-03:00 UTC) -> both 60m & 10m triggers missed today
    let today_past = make_rec(
        "evt_today_past",
        "Morning Standup",
        "2026-12-02T02:00:00Z",
        "2026-12-02T03:00:00Z",
    );
    // Event yesterday (2026-12-01 14:00-15:00 WIB == 07:00-08:00 UTC) -> must be ignored
    let yesterday_ev = make_rec(
        "evt_yesterday",
        "Yesterday Sync",
        "2026-12-01T07:00:00Z",
        "2026-12-01T08:00:00Z",
    );

    let mut records = HashMap::new();
    records.insert(today_past.id.clone(), today_past.clone());
    records.insert(yesterday_ev.id.clone(), yesterday_ev.clone());

    let mut cals = HashMap::new();
    cals.insert(cal.id.clone(), cal.clone());

    let instances = vec![
        build_event_instance(&today_past, Some(&cal), false, false),
        build_event_instance(&yesterday_ev, Some(&cal), false, false),
    ];

    let mut settings = AppSettings::default();
    settings.language = Language::En;

    let mut fired_set: HashSet<(String, String, u32)> = HashSet::new();

    // 1. Cold boot catch-up: fires 1 toast for today's past event (latest trigger = 10m), marks both [60, 10], ignores yesterday
    let due = select_due_reminders(
        now,
        Jakarta,
        true,
        &instances,
        &records,
        &cals,
        &settings,
        |eid, st, mins| fired_set.contains(&(eid.to_string(), st.to_string(), mins)),
    );
    assert_eq!(due.len(), 1);
    assert_eq!(due[0].event_id, "evt_today_past");
    assert_eq!(due[0].reminder_minutes, 10);
    assert_eq!(due[0].all_offsets_to_mark_fired, vec![60, 10]);
    assert!(due[0].subtitle.starts_with("Missed · 09:00 - 10:00"));
    assert!(!due[0].subtitle.contains("In 10 min"));

    for off in &due[0].all_offsets_to_mark_fired {
        fired_set.insert((due[0].event_id.clone(), due[0].instance_start.clone(), *off));
    }

    // 2. Restart same day: all offsets already fired -> 0 toasts
    let due_restart = select_due_reminders(
        now,
        Jakarta,
        true,
        &instances,
        &records,
        &cals,
        &settings,
        |eid, st, mins| fired_set.contains(&(eid.to_string(), st.to_string(), mins)),
    );
    assert!(due_restart.is_empty());

    // 3. Normal background tick (`is_catchup = false`): ended past event must NOT fire even if unfired
    let due_normal = select_due_reminders(
        now,
        Jakarta,
        false,
        &instances,
        &records,
        &cals,
        &settings,
        |_, _, _| false,
    );
    assert!(due_normal.is_empty());
}

#[test]
fn catchup_toast_subtitle_reflects_missed_in_progress_and_remaining_minutes() {
    // Now = 2026-12-02 10:00 WIB == 03:00 UTC
    let now = Utc.with_ymd_and_hms(2026, 12, 2, 3, 0, 0).unwrap();

    let mut settings_en = AppSettings::default();
    settings_en.language = Language::En;
    let mut settings_id = AppSettings::default();
    settings_id.language = Language::Id;

    // Ended earlier today (08:00-09:00 WIB == 01:00-02:00 UTC)
    let ended = timed_instance(
        "evt_ended",
        "Early Standup",
        "2026-12-02T01:00:00Z",
        "2026-12-02T02:00:00Z",
        "#1A73E8",
    );
    let sub_ended_en = format_event_subtitle(&ended, 10, now, true, Jakarta, &settings_en);
    let sub_ended_id = format_event_subtitle(&ended, 10, now, true, Jakarta, &settings_id);
    assert_eq!(sub_ended_en, "Missed · 08:00 - 09:00");
    assert!(!sub_ended_en.contains("In 10 min"));
    assert_eq!(sub_ended_id, "Terlewat · 08:00 - 09:00");

    // In progress now (09:30-10:30 WIB == 02:30-03:30 UTC)
    let live = timed_instance(
        "evt_live",
        "Design Review",
        "2026-12-02T02:30:00Z",
        "2026-12-02T03:30:00Z",
        "#1A73E8",
    );
    assert_eq!(
        format_event_subtitle(&live, 15, now, true, Jakarta, &settings_en),
        "In progress · 09:30 - 10:30"
    );
    assert_eq!(
        format_event_subtitle(&live, 15, now, true, Jakarta, &settings_id),
        "Sedang berlangsung · 09:30 - 10:30"
    );

    // Upcoming in 12m (10:12-11:00 WIB == 03:12-04:00 UTC), catching up a 60m reminder trigger
    let upcoming = timed_instance(
        "evt_soon",
        "Demo",
        "2026-12-02T03:12:00Z",
        "2026-12-02T04:00:00Z",
        "#1A73E8",
    );
    assert_eq!(
        format_event_subtitle(&upcoming, 60, now, true, Jakarta, &settings_en),
        "In 12 minutes · 10:12 - 11:00"
    );
    assert_eq!(
        format_event_subtitle(&upcoming, 60, now, true, Jakarta, &settings_id),
        "12 menit lagi · 10:12 - 11:00"
    );

    // Normal 0m trigger just before start (10:00:05 WIB == 03:00:05 UTC)
    let starting_now = timed_instance(
        "evt_now",
        "Now",
        "2026-12-02T03:00:05Z",
        "2026-12-02T04:00:00Z",
        "#1A73E8",
    );
    assert_eq!(
        format_event_subtitle(&starting_now, 0, now, false, Jakarta, &settings_en),
        "Starting now · 10:00 - 11:00"
    );
}

#[test]
fn popover_and_quickadd_bounds_clamp_to_small_and_scaled_work_areas() {
    // Normal 1080p work area (48px taskbar)
    let (px, py, pw, ph) = clamp_popover_bounds(0.0, 0.0, 1920.0, 1032.0);
    assert_eq!((pw, ph), (380.0, 540.0));
    assert_eq!((px, py), (1528.0, 480.0));

    let (qx, qy, qw, qh) = clamp_quickadd_bounds(0.0, 0.0, 1920.0, 1032.0);
    assert_eq!((qw, qh), (540.0, 360.0));
    assert!((qx - 690.0).abs() < 0.01);
    assert!(qy >= 12.0 && qy + qh <= 1020.0);

    // Scaled laptop / small work area with non-zero origin
    let (px_s, py_s, pw_s, ph_s) = clamp_popover_bounds(100.0, 40.0, 640.0, 460.0);
    assert_eq!((pw_s, ph_s), (380.0, 436.0));
    assert_eq!((px_s, py_s), (348.0, 52.0));
    assert!(py_s >= 40.0 + 12.0);
    assert!(py_s + ph_s <= 40.0 + 460.0 - 12.0);

    // Tiny quickadd work area clamps below 540x360 cleanly
    let (qx_s, qy_s, qw_s, qh_s) = clamp_quickadd_bounds(100.0, 40.0, 420.0, 300.0);
    assert_eq!((qw_s, qh_s), (396.0, 276.0));
    assert!(qx_s >= 112.0 && qx_s + qw_s <= 508.0);
    assert!(qy_s >= 52.0 && qy_s + qh_s <= 328.0);
}

#[test]
fn api_error_to_app_error_maps_client_4xx_to_non_retryable_error_while_keeping_network_retryable() {
    let err_403 = api_error_to_app_error(ApiError::Client {
        status: 403,
        body: "insufficientPermissions".to_string(),
    });
    assert_eq!(err_403.code, AppErrorCode::Forbidden);
    assert!(!err_403.retryable);
    assert!(err_403.message.contains("403"));

    let err_400 = api_error_to_app_error(ApiError::Client {
        status: 400,
        body: "badRequest".to_string(),
    });
    assert_eq!(err_400.code, AppErrorCode::Forbidden);
    assert!(!err_400.retryable);

    let err_net = api_error_to_app_error(ApiError::Network("timeout".to_string()));
    assert_eq!(err_net.code, AppErrorCode::Network);
    assert!(err_net.retryable);

    let err_503 = api_error_to_app_error(ApiError::Retryable {
        status: 503,
        body: "unavailable".to_string(),
    });
    assert_eq!(err_503.code, AppErrorCode::Network);
    assert!(err_503.retryable);

    let err_auth = api_error_to_app_error(ApiError::Unauthorized("revoked".to_string()));
    assert_eq!(err_auth.code, AppErrorCode::Auth);
    assert!(!err_auth.retryable);
}

#[test]
fn batch4_wrong_day_and_wrong_weekday_recurrence_never_fire_at_same_hhmm() {
    use gcalender_lib::models::AccessRole;

    let cal = CalendarRecord {
        id: "cal_1".to_string(),
        summary: "Main".to_string(),
        description: String::new(),
        time_zone: "Asia/Jakarta".to_string(),
        color_id: None,
        background_color: "#1A73E8".to_string(),
        foreground_color: "#FFFFFF".to_string(),
        access_role: AccessRole::Owner,
        is_primary: true,
        is_selected: true,
        default_reminders: vec![ReminderRule {
            method: ReminderMethod::Popup,
            minutes: 10,
        }],
        all_day_default_reminders: vec![],
        provenance: Provenance::Local,
        has_sync_token: false,
        updated_at: "2026-12-01T00:00:00Z".to_string(),
        sync_token: None,
        etag: None,
        deleted_at: None,
    };

    // Monday recurring event 09:00-10:00 WIB (02:00-03:00Z), 2026-12-07 is Monday
    let rec_master = EventRecord {
        id: "evt_mon".to_string(),
        calendar_id: "cal_1".to_string(),
        ical_uid: None,
        summary: "Monday Standup".to_string(),
        description: String::new(),
        location: String::new(),
        start_at: "2026-12-07T02:00:00Z".to_string(),
        end_at: "2026-12-07T03:00:00Z".to_string(),
        start_tz: "Asia/Jakarta".to_string(),
        end_tz: "Asia/Jakarta".to_string(),
        is_all_day: false,
        color_id: None,
        status: EventStatus::Confirmed,
        visibility: "default".to_string(),
        transparency: "opaque".to_string(),
        rrule: Some("FREQ=WEEKLY;BYDAY=MO".to_string()),
        exdate: vec![],
        rdate: vec![],
        recurring_event_id: None,
        original_start_time: None,
        use_default_reminders: true,
        reminders_overrides: vec![],
        organizer_email: None,
        organizer_display_name: None,
        is_organizer: true,
        guests_can_modify: false,
        self_rsvp: RsvpStatus::Accepted,
        attendees: vec![],
        conference_url: None,
        conference_data_json: None,
        pending_meet: false,
        pending_send_updates: None,
        provenance: Provenance::Local,
        etag: None,
        updated_at: "2026-12-01T00:00:00Z".to_string(),
        deleted_at: None,
    };

    let mut cals = HashMap::new();
    cals.insert(cal.id.clone(), cal);
    let mut records = HashMap::new();
    records.insert(rec_master.id.clone(), rec_master.clone());

    let range_start = Utc.with_ymd_and_hms(2026, 12, 6, 0, 0, 0).unwrap();
    let range_end = Utc.with_ymd_and_hms(2026, 12, 20, 0, 0, 0).unwrap();
    let instances = expand_events(&[rec_master], &[], &cals, range_start, range_end, Jakarta);
    assert_eq!(instances.len(), 2);

    let settings = AppSettings::default();
    // Tuesday Dec 8 at 08:50 WIB (01:50Z) — same HH:mm as trigger for Monday, MUST NOT fire!
    let tuesday_same_hhmm = Utc.with_ymd_and_hms(2026, 12, 8, 1, 50, 0).unwrap();
    assert!(select_due_reminders(
        tuesday_same_hhmm,
        Jakarta,
        false,
        &instances,
        &records,
        &cals,
        &settings,
        |_, _, _| false,
    )
    .is_empty());
    assert!(select_due_reminders(
        tuesday_same_hhmm,
        Jakarta,
        true,
        &instances,
        &records,
        &cals,
        &settings,
        |_, _, _| false,
    )
    .is_empty());

    // Sunday Dec 6 at 08:50 WIB — day BEFORE Monday Dec 7, MUST NOT fire!
    let sunday_before = Utc.with_ymd_and_hms(2026, 12, 6, 1, 50, 0).unwrap();
    assert!(select_due_reminders(
        sunday_before,
        Jakarta,
        false,
        &instances,
        &records,
        &cals,
        &settings,
        |_, _, _| false,
    )
    .is_empty());

    // Monday Dec 7 at 08:50 WIB (01:50Z) — EXACT day + HH:mm -> fires once!
    let monday_exact = Utc.with_ymd_and_hms(2026, 12, 7, 1, 50, 0).unwrap();
    let due = select_due_reminders(
        monday_exact,
        Jakarta,
        false,
        &instances,
        &records,
        &cals,
        &settings,
        |_, _, _| false,
    );
    assert_eq!(due.len(), 1);
    assert_eq!(due[0].instance_start, "2026-12-07T02:00:00Z");
}

#[test]
fn batch4_multiday_advance_reminders_and_snooze_subtitles_and_digest_epoch() {
    use gcalender_lib::models::AccessRole;

    let cal = CalendarRecord {
        id: "cal_1".to_string(),
        summary: "Main".to_string(),
        description: String::new(),
        time_zone: "Asia/Jakarta".to_string(),
        color_id: None,
        background_color: "#1A73E8".to_string(),
        foreground_color: "#FFFFFF".to_string(),
        access_role: AccessRole::Owner,
        is_primary: true,
        is_selected: true,
        default_reminders: vec![ReminderRule {
            method: ReminderMethod::Popup,
            minutes: 1440,
        }],
        all_day_default_reminders: vec![],
        provenance: Provenance::Local,
        has_sync_token: false,
        updated_at: "2026-12-01T00:00:00Z".to_string(),
        sync_token: None,
        etag: None,
        deleted_at: None,
    };

    // Event tomorrow (2026-12-05 09:00-10:00 WIB == 02:00-03:00Z)
    let ev_tmr = EventRecord {
        id: "evt_adv".to_string(),
        calendar_id: "cal_1".to_string(),
        ical_uid: None,
        summary: "Flight".to_string(),
        description: String::new(),
        location: "Terminal 3".to_string(),
        start_at: "2026-12-05T02:00:00Z".to_string(),
        end_at: "2026-12-05T03:00:00Z".to_string(),
        start_tz: "Asia/Jakarta".to_string(),
        end_tz: "Asia/Jakarta".to_string(),
        is_all_day: false,
        color_id: None,
        status: EventStatus::Confirmed,
        visibility: "default".to_string(),
        transparency: "opaque".to_string(),
        rrule: None,
        exdate: vec![],
        rdate: vec![],
        recurring_event_id: None,
        original_start_time: None,
        use_default_reminders: false,
        reminders_overrides: vec![ReminderRule {
            method: ReminderMethod::Popup,
            minutes: 1440,
        }],
        organizer_email: None,
        organizer_display_name: None,
        is_organizer: true,
        guests_can_modify: false,
        self_rsvp: RsvpStatus::Accepted,
        attendees: vec![],
        conference_url: None,
        conference_data_json: None,
        pending_meet: false,
        pending_send_updates: None,
        provenance: Provenance::Local,
        etag: None,
        updated_at: "2026-12-01T00:00:00Z".to_string(),
        deleted_at: None,
    };

    let mut cals = HashMap::new();
    cals.insert(cal.id.clone(), cal.clone());
    let mut records = HashMap::new();
    records.insert(ev_tmr.id.clone(), ev_tmr.clone());
    let inst_tmr = build_event_instance(&ev_tmr, Some(&cal), false, false);

    // 2026-12-04 09:00 WIB == 02:00Z (exact 1440m ahead)
    let now = Utc.with_ymd_and_hms(2026, 12, 4, 2, 0, 0).unwrap();
    let mut settings_id = AppSettings::default();
    settings_id.language = Language::Id;
    let mut settings_en = AppSettings::default();
    settings_en.language = Language::En;

    let due_id = select_due_reminders(
        now,
        Jakarta,
        false,
        &[inst_tmr.clone()],
        &records,
        &cals,
        &settings_id,
        |_, _, _| false,
    );
    assert_eq!(due_id.len(), 1);
    assert_eq!(
        due_id[0].subtitle,
        "1 hari lagi · Besok, 09:00 - 10:00 · Terminal 3"
    );

    assert_eq!(
        format_event_subtitle(&inst_tmr, 1440, now, false, Jakarta, &settings_en),
        "In 1 day · Tomorrow, 09:00 - 10:00 · Terminal 3"
    );

    // 3 days ahead (Dec 7 from Dec 4)
    let dec7_inst = timed_instance(
        "evt_dec7",
        "Demo Day",
        "2026-12-07T02:00:00Z",
        "2026-12-07T03:00:00Z",
        "#1A73E8",
    );
    assert_eq!(
        format_event_subtitle(&dec7_inst, 4320, now, false, Jakarta, &settings_id),
        "3 hari lagi · 7 Des, 09:00 - 10:00"
    );
    assert_eq!(
        format_event_subtitle(&dec7_inst, 4320, now, false, Jakarta, &settings_en),
        "In 3 days · Dec 7, 09:00 - 10:00"
    );

    // All-day tomorrow includes explicit date
    let mut ad_tmr = all_day_instance("evt_ad_tmr", "Trip", "2026-12-05", "2026-12-06");
    ad_tmr.location = "Bali".to_string();
    assert_eq!(
        format_event_subtitle(&ad_tmr, 1440, now, false, Jakarta, &settings_id),
        "1 hari lagi · Besok · Bali"
    );
    assert_eq!(
        format_event_subtitle(&ad_tmr, 1440, now, false, Jakarta, &settings_en),
        "In 1 day · Tomorrow · Bali"
    );

    // Snooze subtitle formats event date & range cleanly
    assert_eq!(
        format_snooze_subtitle(&ev_tmr, "2026-12-05T02:00:00Z", now, Jakarta, &settings_id),
        "Besok, 09:00 - 10:00 · Terminal 3"
    );
    assert_eq!(
        format_snooze_subtitle(&ev_tmr, "2026-12-05T02:00:00Z", now, Jakarta, &settings_en),
        "Tomorrow, 09:00 - 10:00 · Terminal 3"
    );

    // Daily tasks digest timezone-aware epoch check (including NY spring-forward DST gap)
    assert_eq!(
        is_daily_digest_due(
            Utc.with_ymd_and_hms(2026, 12, 4, 0, 59, 59).unwrap(), // 07:59:59 WIB
            Jakarta,
            "08:00",
            None
        ),
        None
    );
    assert_eq!(
        is_daily_digest_due(
            Utc.with_ymd_and_hms(2026, 12, 4, 1, 0, 0).unwrap(), // 08:00:00 WIB
            Jakarta,
            "08:00",
            None
        ),
        Some("2026-12-04".to_string())
    );
    assert_eq!(
        is_daily_digest_due(
            Utc.with_ymd_and_hms(2026, 12, 4, 5, 0, 0).unwrap(),
            Jakarta,
            "08:00",
            Some("2026-12-04")
        ),
        None
    );
    let ny: chrono_tz::Tz = "America/New_York".parse().unwrap();
    // 2026-03-08 02:30 AM NY doesn't exist (spring forward), target shifts cleanly to 03:30 EDT == 07:30 UTC
    assert_eq!(
        is_daily_digest_due(
            Utc.with_ymd_and_hms(2026, 3, 8, 7, 29, 0).unwrap(),
            ny,
            "02:30",
            None
        ),
        None
    );
    assert_eq!(
        is_daily_digest_due(
            Utc.with_ymd_and_hms(2026, 3, 8, 7, 30, 0).unwrap(),
            ny,
            "02:30",
            None
        ),
        Some("2026-03-08".to_string())
    );
}
