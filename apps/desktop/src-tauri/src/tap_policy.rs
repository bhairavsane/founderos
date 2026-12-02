use crate::clipboard_filter::extract_url_domain;
use founderos_pipeline::archive_export::VirtualBundle;
use serde::Deserialize;

pub const WORK_TAP_ALLOWLIST: &[&str] = &[
    "app.slack.com",
    "notion.so",
    "www.notion.so",
    "figma.com",
    "www.figma.com",
    "mail.google.com",
    "outlook.office.com",
    "outlook.office365.com",
    "linear.app",
];

pub const MAX_TAP_BODY_BYTES: usize = 256 * 1024;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TapIngestPayload {
    pub source_url: String,
    pub title: String,
    pub content: String,
    pub thread_id: Option<String>,
}

pub fn is_allowlisted_work_domain(host: &str) -> bool {
    let low = host.trim().to_ascii_lowercase();
    WORK_TAP_ALLOWLIST.iter().any(|d| low == *d)
}

pub fn validate_tap_request(
    expected_token: &str,
    auth_header: Option<&str>,
    payload: &TapIngestPayload,
) -> Result<VirtualBundle, (u16, &'static str)> {
    let valid_auth = auth_header
        .and_then(|h| h.strip_prefix("Bearer "))
        .is_some_and(|tok| !expected_token.is_empty() && tok.trim() == expected_token);
    if !valid_auth {
        return Err((401, "Unauthorized"));
    }
    let Some(host) = extract_url_domain(&payload.source_url) else {
        return Err((403, "Forbidden: invalid source URL"));
    };
    if !is_allowlisted_work_domain(&host) {
        return Err((403, "Forbidden: domain not on work allowlist"));
    }
    let body = payload.content.trim();
    if body.is_empty() || body.len() > MAX_TAP_BODY_BYTES {
        return Err((400, "Bad Request: empty or oversized payload"));
    }
    let trust_tier = if host == "mail.google.com" || host.starts_with("outlook.office") {
        "external_inbound"
    } else {
        "internal_workspace"
    };
    let key = payload
        .thread_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| sanitize_slug(&payload.title));
    let title = if payload.title.trim().is_empty() { host.clone() } else { payload.title.trim().to_string() };
    Ok(VirtualBundle {
        virtual_uri: format!("tap://{host}/{key}"),
        display_name: format!("{title} ({host})"),
        deep_link: payload.source_url.trim().to_string(),
        trust_tier,
        text: format!("# {title}\nSource: {}\n\n{body}", payload.source_url.trim()),
    })
}

fn sanitize_slug(input: &str) -> String {
    let s: String = input
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' })
        .take(48)
        .collect();
    let trimmed = s.trim_matches('-');
    if trimmed.is_empty() { "item".to_string() } else { trimmed.to_string() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_bearer_token_and_work_domain_allowlist() {
        let ok_payload = TapIngestPayload {
            source_url: "https://app.slack.com/client/T1/C1".into(),
            title: "#fundraising".into(),
            content: "Partner deck feedback: ARR is $1.2M".into(),
            thread_id: Some("1700000100".into()),
        };
        assert_eq!(validate_tap_request("sec", None, &ok_payload).unwrap_err().0, 401);
        let bundle = validate_tap_request("sec", Some("Bearer sec"), &ok_payload).unwrap();
        assert_eq!(bundle.virtual_uri, "tap://app.slack.com/1700000100");
        assert_eq!(bundle.trust_tier, "internal_workspace");

        let blocked = TapIngestPayload {
            source_url: "https://web.whatsapp.com/send".into(),
            title: "Personal".into(),
            content: "Private chat".into(),
            thread_id: None,
        };
        assert_eq!(validate_tap_request("sec", Some("Bearer sec"), &blocked).unwrap_err().0, 403);
    }
}
