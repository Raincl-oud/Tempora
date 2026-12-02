use chrono::{TimeZone, Utc};
use chrono_tz::Asia::Jakarta;
use gcalender_lib::desktop::next_event::compute_taskbar_model;
use gcalender_lib::desktop::toast_xml::{
    build_event_toast_xml, build_event_toast_xml_for_record, build_tasks_digest_toast_xml,
    escape_xml, parse_toast_uri,
};
use gcalender_lib::desktop::windows::should_open_main_on_startup;
use gcalender_lib::models::{
    EventInstance, EventRecord, EventStatus, Language, MeetingProvider, Provenance, RsvpStatus,
    TimeFormat, ToastDeepLinkAction,
};
use gcalender_lib::recurrence::extract_meeting_url;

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
        5,
        Language::Id,
    );

    assert!(xml_with_meet.contains("activationType=\"protocol\""));
    assert!(xml_with_meet.contains("scenario=\"reminder\""));
    assert!(xml_with_meet.contains("Design &amp; Sync &lt;Q4&gt; &quot;Final&quot;"));
    assert!(xml_with_meet.contains("Room &apos;A&apos;"));
    assert!(xml_with_meet.contains("content=\"Gabung Meeting\""));
    assert!(xml_with_meet.contains("content=\"Tunda 5 mnt\""));
    assert!(xml_with_meet.contains("gcalender://toast?action=join&amp;event=evt%261%3C2%3E"));

    let xml_no_meet = build_event_toast_xml(
        "evt_plain",
        "2026-12-02T02:00:00Z",
        "Lunch Break",
        "12:00",
        None,
        10,
        Language::En,
    );
    assert!(!xml_no_meet.contains("Join Meeting"));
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
    assert!(xml.contains("content=\"Join Meeting\""));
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
