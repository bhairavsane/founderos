use crate::error::PipelineError;
use crate::zip_office::read_zip_entries;
use std::collections::{BTreeMap, HashMap};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VirtualBundle {
    pub virtual_uri: String,
    pub display_name: String,
    pub deep_link: String,
    pub trust_tier: &'static str,
    pub text: String,
}

pub fn parse_export_zip(zip_bytes: &[u8]) -> Result<Vec<VirtualBundle>, PipelineError> {
    let entries = read_zip_entries(zip_bytes, |n| {
        !n.starts_with("__MACOSX/") && (n.ends_with(".json") || n.ends_with(".md") || n.ends_with(".csv"))
    })?;
    if entries.iter().any(|(n, _)| n == "channels.json") {
        return Ok(parse_slack_export(&entries));
    }
    Ok(parse_notion_export(&entries))
}

fn parse_slack_export(entries: &[(String, Vec<u8>)]) -> Vec<VirtualBundle> {
    let channels = parse_id_name_map(entries, &["channels.json", "groups.json"]);
    let users = parse_users_map(entries);
    let mut by_channel: BTreeMap<String, Vec<serde_json::Value>> = BTreeMap::new();

    for (path, raw) in entries {
        if !path.ends_with(".json") || !path.contains('/') { continue; }
        let channel = path.split('/').next().unwrap_or("general").to_string();
        if let Ok(serde_json::Value::Array(msgs)) = serde_json::from_slice(raw) {
            by_channel.entry(channel).or_default().extend(msgs);
        }
    }

    let mut bundles = Vec::new();
    for (channel, msgs) in by_channel {
        let mut buckets: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for msg in msgs {
            let sub = msg.get("subtype").and_then(|s| s.as_str()).unwrap_or("");
            if matches!(sub, "channel_join" | "channel_leave" | "bot_add") { continue; }
            let text = msg.get("text").and_then(|s| s.as_str()).unwrap_or("").trim();
            if text.is_empty() { continue; }
            let uid = msg.get("user").and_then(|s| s.as_str()).unwrap_or("member");
            let sender = users.get(uid).map(String::as_str).unwrap_or(uid);
            let ts_raw = msg.get("ts").and_then(|s| s.as_str()).unwrap_or("0");
            let bucket = msg
                .get("thread_ts")
                .and_then(|s| s.as_str())
                .map(str::to_string)
                .unwrap_or_else(|| {
                    let secs = ts_raw.split('.').next().and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
                    ((secs / 900) * 900).to_string()
                });
            buckets.entry(bucket).or_default().push(format!("{sender}: {text}"));
        }
        let cid = channels.get(&channel);
        let deep_link = cid.map(|id| format!("slack://channel?id={id}")).unwrap_or_else(|| "slack://open".into());
        for (bucket, lines) in buckets {
            bundles.push(VirtualBundle {
                virtual_uri: format!("slack://channel/{channel}/{bucket}"),
                display_name: format!("Slack #{channel} ({bucket})"),
                deep_link: deep_link.clone(),
                trust_tier: "internal_workspace",
                text: format!("# Slack #{channel}\n{}", lines.join("\n")),
            });
        }
    }
    bundles
}

fn parse_id_name_map(entries: &[(String, Vec<u8>)], names: &[&str]) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for (path, raw) in entries {
        if !names.contains(&path.as_str()) { continue; }
        if let Ok(serde_json::Value::Array(items)) = serde_json::from_slice(raw) {
            for item in items {
                if let (Some(id), Some(name)) = (item.get("id").and_then(|s| s.as_str()), item.get("name").and_then(|s| s.as_str())) {
                    map.insert(name.to_string(), id.to_string());
                }
            }
        }
    }
    map
}

fn parse_users_map(entries: &[(String, Vec<u8>)]) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let Some((_, raw)) = entries.iter().find(|(n, _)| n == "users.json") else { return map; };
    if let Ok(serde_json::Value::Array(items)) = serde_json::from_slice(raw) {
        for u in items {
            let Some(id) = u.get("id").and_then(|s| s.as_str()) else { continue; };
            let name = u.get("real_name").and_then(|s| s.as_str())
                .or_else(|| u.get("name").and_then(|s| s.as_str()))
                .unwrap_or(id);
            map.insert(id.to_string(), name.to_string());
        }
    }
    map
}

fn parse_notion_export(entries: &[(String, Vec<u8>)]) -> Vec<VirtualBundle> {
    let mut bundles = Vec::new();
    for (path, raw) in entries {
        if !path.ends_with(".md") && !path.ends_with(".csv") { continue; }
        let body = String::from_utf8_lossy(raw).trim().to_string();
        if body.is_empty() { continue; }
        let fname = path.rsplit('/').next().unwrap_or(path);
        let stem = fname.rsplit_once('.').map(|(a, _)| a).unwrap_or(fname);
        let (title, page_id) = split_notion_uuid_suffix(stem);
        let slug = page_id.clone().unwrap_or_else(|| title.replace(' ', "-").to_ascii_lowercase());
        let deep_link = page_id.map(|id| format!("notion://www.notion.so/{id}")).unwrap_or_else(|| "notion://".into());
        bundles.push(VirtualBundle {
            virtual_uri: format!("notion://page/{slug}"),
            display_name: format!("Notion: {title}"),
            deep_link,
            trust_tier: "internal_workspace",
            text: body,
        });
    }
    bundles
}

pub(crate) fn split_notion_uuid_suffix(stem: &str) -> (String, Option<String>) {
    if let Some((head, tail)) = stem.rsplit_once(' ') {
        if tail.len() == 32 && tail.bytes().all(|b| b.is_ascii_hexdigit()) {
            return (head.trim().to_string(), Some(tail.to_string()));
        }
    }
    (stem.trim().to_string(), None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::zip_office::tests::build_test_zip;

    #[test]
    fn parses_slack_export_zip_into_thread_compacted_bundles() {
        let channels = br#"[{"id":"C01","name":"fundraising"}]"#;
        let users = br#"[{"id":"U1","real_name":"Priya"}]"#;
        let msgs = br#"[{"type":"message","subtype":"channel_join","text":"joined"},{"type":"message","user":"U1","text":"Sequoia wants $1.2M ARR","ts":"1700000100.000100","thread_ts":"1700000100.000100"},{"type":"message","user":"U1","text":"Updated cohort sheet sent","ts":"1700000200.000200","thread_ts":"1700000100.000100"}]"#;
        let zip = build_test_zip(&[("channels.json", channels), ("users.json", users), ("fundraising/2026-11-01.json", msgs)]);
        let bundles = parse_export_zip(&zip).unwrap();
        assert_eq!(bundles.len(), 1);
        assert_eq!(bundles[0].deep_link, "slack://channel?id=C01");
        assert!(bundles[0].text.contains("Priya: Sequoia wants $1.2M ARR"));
        assert!(bundles[0].text.contains("Updated cohort sheet sent"));
        assert!(!bundles[0].text.contains("joined"));
    }

    #[test]
    fn parses_notion_export_zip_and_extracts_32hex_deep_link() {
        let md = b"# Q4 Board Notes\nGross margin is 78%.";
        let zip = build_test_zip(&[("Board Notes 0123456789abcdef0123456789abcdef.md", md)]);
        let bundles = parse_export_zip(&zip).unwrap();
        assert_eq!(bundles.len(), 1);
        assert_eq!(bundles[0].display_name, "Notion: Board Notes");
        assert_eq!(bundles[0].deep_link, "notion://www.notion.so/0123456789abcdef0123456789abcdef");
    }
}
