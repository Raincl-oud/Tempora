use url::Url;

use crate::i18n::strings_for;
use crate::models::{EventRecord, Language, ToastDeepLinkAction};
use crate::recurrence::extract_meeting_url;

pub fn escape_xml(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

pub fn encode_uri_component(input: &str) -> String {
    url::form_urlencoded::byte_serialize(input.as_bytes()).collect()
}

fn build_toast_uri(
    action: &str,
    event_id: Option<&str>,
    instance_start: Option<&str>,
    mins: Option<u32>,
) -> String {
    let mut url = Url::parse("gcalender://toast").expect("valid static base url");
    {
        let mut q = url.query_pairs_mut();
        q.append_pair("action", action);
        if let Some(ev) = event_id {
            q.append_pair("event", ev);
        }
        if let Some(st) = instance_start {
            q.append_pair("start", st);
        }
        if let Some(m) = mins {
            q.append_pair("mins", &m.to_string());
        }
    }
    url.to_string()
}

pub fn build_event_toast_xml(
    event_id: &str,
    instance_start: &str,
    title: &str,
    subtitle: &str,
    meeting_url: Option<&str>,
    snooze_minutes: u32,
    lang: Language,
) -> String {
    let s = strings_for(lang);
    let clamped_snooze = snooze_minutes.clamp(1, 120);
    let launch_uri = build_toast_uri("open", Some(event_id), Some(instance_start), None);
    let snooze_uri = build_toast_uri(
        "snooze",
        Some(event_id),
        Some(instance_start),
        Some(clamped_snooze),
    );
    let snooze_label = s
        .toast_snooze_fmt
        .replace("{n}", &clamped_snooze.to_string());

    let join_action = match meeting_url.map(str::trim).filter(|u| !u.is_empty()) {
        Some(_) => {
            let join_uri = build_toast_uri("join", Some(event_id), Some(instance_start), None);
            format!(
                "\n    <action content=\"{}\" arguments=\"{}\" activationType=\"protocol\" />",
                escape_xml(s.toast_join_meeting),
                escape_xml(&join_uri),
            )
        }
        None => String::new(),
    };

    format!(
        "<toast launch=\"{}\" activationType=\"protocol\" scenario=\"reminder\">\n\
         \x20 <visual>\n\
         \x20   <binding template=\"ToastGeneric\">\n\
         \x20     <text>{}</text>\n\
         \x20     <text>{}</text>\n\
         \x20   </binding>\n\
         \x20 </visual>\n\
         \x20 <actions>{}\n\
         \x20   <action content=\"{}\" arguments=\"{}\" activationType=\"protocol\" />\n\
         \x20 </actions>\n\
         </toast>",
        escape_xml(&launch_uri),
        escape_xml(title),
        escape_xml(subtitle),
        join_action,
        escape_xml(&snooze_label),
        escape_xml(&snooze_uri),
    )
}

pub fn build_event_toast_xml_for_record(
    event: &EventRecord,
    instance_start: &str,
    title: &str,
    subtitle: &str,
    snooze_minutes: u32,
    lang: Language,
) -> String {
    let (meeting_url, _) = extract_meeting_url(
        event.conference_url.as_deref(),
        event.conference_data_json.as_deref(),
        &event.location,
        &event.description,
    );
    build_event_toast_xml(
        &event.id,
        instance_start,
        title,
        subtitle,
        meeting_url.as_deref(),
        snooze_minutes,
        lang,
    )
}

pub fn build_tasks_digest_toast_xml(incomplete_count: usize, lang: Language) -> String {
    let s = strings_for(lang);
    let launch_uri = build_toast_uri("open_tasks", None, None, None);
    let body = s
        .toast_tasks_body_fmt
        .replace("{n}", &incomplete_count.to_string());

    format!(
        "<toast launch=\"{}\" activationType=\"protocol\" scenario=\"reminder\">\n\
         \x20 <visual>\n\
         \x20   <binding template=\"ToastGeneric\">\n\
         \x20     <text>{}</text>\n\
         \x20     <text>{}</text>\n\
         \x20   </binding>\n\
         \x20 </visual>\n\
         </toast>",
        escape_xml(&launch_uri),
        escape_xml(s.toast_tasks_title),
        escape_xml(&body),
    )
}

pub fn parse_toast_uri(uri: &str) -> Option<ToastDeepLinkAction> {
    let trimmed = uri.trim().trim_matches('"');
    let parsed = Url::parse(trimmed).ok()?;
    if !parsed.scheme().eq_ignore_ascii_case("gcalender") {
        return None;
    }
    if !parsed
        .host_str()
        .is_some_and(|h| h.eq_ignore_ascii_case("toast"))
    {
        return None;
    }

    let mut action: Option<String> = None;
    let mut event_id: Option<String> = None;
    let mut instance_start: Option<String> = None;
    let mut mins: Option<u32> = None;

    for (k, v) in parsed.query_pairs() {
        match k.as_ref() {
            "action" => action = Some(v.into_owned()),
            "event" => event_id = Some(v.into_owned()),
            "start" => instance_start = Some(v.into_owned()),
            "mins" | "minutes" => mins = v.parse::<u32>().ok().map(|m| m.clamp(1, 120)),
            _ => {}
        }
    }

    match action.as_deref()? {
        "open" => {
            let event_id = event_id.filter(|s| !s.is_empty())?;
            Some(ToastDeepLinkAction::Open {
                event_id,
                instance_start: instance_start.unwrap_or_default(),
            })
        }
        "join" => {
            let event_id = event_id.filter(|s| !s.is_empty())?;
            Some(ToastDeepLinkAction::Join {
                event_id,
                instance_start: instance_start.unwrap_or_default(),
            })
        }
        "snooze" => {
            let event_id = event_id.filter(|s| !s.is_empty())?;
            Some(ToastDeepLinkAction::Snooze {
                event_id,
                instance_start: instance_start.unwrap_or_default(),
                minutes: mins,
            })
        }
        "open_tasks" => Some(ToastDeepLinkAction::OpenTasks),
        _ => None,
    }
}
