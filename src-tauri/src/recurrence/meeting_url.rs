use crate::models::MeetingProvider;

fn trim_trailing_url_punct(raw: &str) -> &str {
    raw.trim_end_matches(|c: char| matches!(c, '.' | ',' | ';' | ')' | '>' | ']' | '"' | '\''))
}

fn classify_provider(url: &str) -> Option<MeetingProvider> {
    let lower = url.to_ascii_lowercase();
    if lower.contains("meet.google.com/") {
        Some(MeetingProvider::Meet)
    } else if lower.contains("zoom.us/j/")
        || lower.contains("zoom.us/my/")
        || lower.contains("zoom.us/wc/")
    {
        Some(MeetingProvider::Zoom)
    } else if lower.contains("teams.microsoft.com/l/meetup-join/")
        || lower.contains("teams.live.com/meet/")
    {
        Some(MeetingProvider::Teams)
    } else if lower.contains("webex.com/") {
        Some(MeetingProvider::Webex)
    } else {
        None
    }
}

fn scan_text_for_meeting_url(text: &str) -> Option<(String, MeetingProvider)> {
    for token in text.split_whitespace() {
        let stripped = token.trim_start_matches(|c: char| matches!(c, '(' | '<' | '[' | '"' | '\''));
        if let Some(pos) = stripped.find("https://").or_else(|| stripped.find("http://")) {
            let candidate = trim_trailing_url_punct(&stripped[pos..]);
            if let Some(provider) = classify_provider(candidate) {
                return Some((candidate.to_string(), provider));
            }
        }
    }
    None
}

pub fn extract_meeting_url(
    conference_url: Option<&str>,
    conference_data_json: Option<&str>,
    location: &str,
    description: &str,
) -> (Option<String>, Option<MeetingProvider>) {
    if let Some(raw) = conference_url {
        let trimmed = trim_trailing_url_punct(raw.trim());
        if !trimmed.is_empty() && (trimmed.starts_with("https://") || trimmed.starts_with("http://")) {
            let provider = classify_provider(trimmed).unwrap_or(MeetingProvider::Other);
            return (Some(trimmed.to_string()), Some(provider));
        }
    }

    if let Some(raw_json) = conference_data_json {
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(raw_json) {
            if let Some(entries) = val.get("entryPoints").and_then(|v| v.as_array()) {
                for entry in entries {
                    let is_video = entry
                        .get("entryPointType")
                        .and_then(|v| v.as_str())
                        .is_some_and(|t| t == "video");
                    if is_video {
                        if let Some(uri) = entry.get("uri").and_then(|v| v.as_str()) {
                            let cleaned = trim_trailing_url_punct(uri.trim());
                            if !cleaned.is_empty() {
                                let provider =
                                    classify_provider(cleaned).unwrap_or(MeetingProvider::Other);
                                return (Some(cleaned.to_string()), Some(provider));
                            }
                        }
                    }
                }
            }
        }
    }

    if let Some((url, provider)) = scan_text_for_meeting_url(location) {
        return (Some(url), Some(provider));
    }

    if let Some((url, provider)) = scan_text_for_meeting_url(description) {
        return (Some(url), Some(provider));
    }

    (None, None)
}
