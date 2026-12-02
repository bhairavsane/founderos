pub const DEFAULT_EXCLUDED_APPS: &[&str] = &[
    "1password", "bitwarden", "keepassxc", "keepass", "keychain access",
    "lastpass", "dashlane", "proton pass", "enpass", "secretservice",
];

pub const DEFAULT_PERSONAL_CHAT_APPS: &[&str] = &[
    "whatsapp", "instagram", "facebook", "messenger", "telegram", "signal", "imessage", "messages",
];

pub const DEFAULT_PERSONAL_CHAT_DOMAINS: &[&str] = &[
    "whatsapp.com", "instagram.com", "facebook.com", "messenger.com", "telegram.org", "t.me",
];

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClipboardMarkers {
    pub concealed: bool,
    pub transient: bool,
    pub auto_generated: bool,
    pub clipboard_history_disabled: bool,
    pub is_image_only: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaptureDecision {
    Allow { kind: &'static str, domain: Option<String> },
    Skip(&'static str),
}

#[derive(Debug, Clone)]
pub struct NativeClipboardSnapshot {
    pub seq: u64,
    pub markers: ClipboardMarkers,
    pub source_app: Option<String>,
    pub content: String,
}

pub fn extract_url_domain(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let rest = trimmed.strip_prefix("https://").or_else(|| trimmed.strip_prefix("http://"))?;
    let host_port = rest.split(['/', '?', '#']).next()?;
    let host = host_port.split(':').next()?.trim().to_ascii_lowercase();
    (!host.is_empty() && host.contains('.')).then_some(host)
}

pub fn evaluate_clipboard_policy(
    markers: &ClipboardMarkers,
    source_app: Option<&str>,
    excluded_apps: &[String],
    excluded_domains: &[String],
    content_preview: &str,
) -> CaptureDecision {
    if markers.concealed || markers.transient || markers.auto_generated || markers.clipboard_history_disabled {
        return CaptureDecision::Skip("concealed");
    }
    if let Some(app) = source_app.map(str::trim).filter(|s| !s.is_empty()) {
        let low = app.to_ascii_lowercase();
        if DEFAULT_PERSONAL_CHAT_APPS.iter().any(|p| low.contains(p)) {
            return CaptureDecision::Skip("excluded_personal_app");
        }
        if DEFAULT_EXCLUDED_APPS.iter().copied().chain(excluded_apps.iter().map(String::as_str)).any(|ex| low.contains(&ex.to_ascii_lowercase())) {
            return CaptureDecision::Skip("excluded_app");
        }
    }
    let trimmed = content_preview.trim();
    if trimmed.is_empty() && !markers.is_image_only { return CaptureDecision::Skip("empty"); }
    let domain = extract_url_domain(trimmed);
    if let Some(ref d) = domain {
        if DEFAULT_PERSONAL_CHAT_DOMAINS.iter().any(|p| d == p || d.ends_with(&format!(".{p}"))) {
            return CaptureDecision::Skip("excluded_personal_app");
        }
        if excluded_domains.iter().any(|ex| {
            let ex_l = ex.trim().to_ascii_lowercase();
            !ex_l.is_empty() && (d == &ex_l || d.ends_with(&format!(".{ex_l}")))
        }) {
            return CaptureDecision::Skip("excluded_domain");
        }
    }
    let kind = if markers.is_image_only { "image" } else if domain.is_some() && !trimmed.contains(char::is_whitespace) { "link" } else { "text" };
    CaptureDecision::Allow { kind, domain }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn concealment_and_exclusions_block_capture_before_storage() {
        assert_eq!(evaluate_clipboard_policy(&ClipboardMarkers { concealed: true, ..Default::default() }, None, &[], &[], "secret"), CaptureDecision::Skip("concealed"));
        assert_eq!(evaluate_clipboard_policy(&ClipboardMarkers { transient: true, ..Default::default() }, None, &[], &[], "x"), CaptureDecision::Skip("concealed"));
        assert_eq!(evaluate_clipboard_policy(&ClipboardMarkers { auto_generated: true, ..Default::default() }, None, &[], &[], "x"), CaptureDecision::Skip("concealed"));
        assert_eq!(evaluate_clipboard_policy(&ClipboardMarkers { clipboard_history_disabled: true, ..Default::default() }, None, &[], &[], "x"), CaptureDecision::Skip("concealed"));
        assert_eq!(evaluate_clipboard_policy(&ClipboardMarkers::default(), Some("1Password"), &[], &[], "pw"), CaptureDecision::Skip("excluded_app"));
        assert_eq!(evaluate_clipboard_policy(&ClipboardMarkers::default(), Some("Bitwarden"), &[], &[], "pw"), CaptureDecision::Skip("excluded_app"));
        assert_eq!(evaluate_clipboard_policy(&ClipboardMarkers::default(), Some("KeePassXC"), &[], &[], "pw"), CaptureDecision::Skip("excluded_app"));
        assert_eq!(evaluate_clipboard_policy(&ClipboardMarkers::default(), Some("Keychain Access"), &[], &[], "pw"), CaptureDecision::Skip("excluded_app"));
        assert_eq!(evaluate_clipboard_policy(&ClipboardMarkers::default(), Some("VaultApp"), &["vaultapp".into()], &[], "pw"), CaptureDecision::Skip("excluded_app"));
        assert_eq!(evaluate_clipboard_policy(&ClipboardMarkers::default(), Some("Chrome"), &[], &["internal.bank.com".into()], "https://app.internal.bank.com/auth"), CaptureDecision::Skip("excluded_domain"));
        assert_eq!(evaluate_clipboard_policy(&ClipboardMarkers::default(), Some("Notes"), &[], &[], "https://docs.rs/tauri"), CaptureDecision::Allow { kind: "link", domain: Some("docs.rs".into()) });
        assert_eq!(evaluate_clipboard_policy(&ClipboardMarkers::default(), Some("Notes"), &[], &[], "Quarterly OKR plan"), CaptureDecision::Allow { kind: "text", domain: None });
        assert_eq!(evaluate_clipboard_policy(&ClipboardMarkers::default(), Some("WhatsApp"), &[], &[], "hey"), CaptureDecision::Skip("excluded_personal_app"));
        assert_eq!(evaluate_clipboard_policy(&ClipboardMarkers::default(), Some("Instagram"), &[], &[], "dm"), CaptureDecision::Skip("excluded_personal_app"));
        assert_eq!(evaluate_clipboard_policy(&ClipboardMarkers::default(), Some("Chrome"), &[], &[], "https://web.whatsapp.com/chat"), CaptureDecision::Skip("excluded_personal_app"));
    }
}
