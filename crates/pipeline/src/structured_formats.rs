use crate::document_parser::ParsedPage;
use crate::error::PipelineError;
use crate::rag_formatter::strip_markup_and_control;

pub(crate) fn parse_vtt_srt(raw: &str) -> Vec<ParsedPage> {
    let mut lines = Vec::new();
    let mut cur_ts: Option<String> = None;
    for raw_line in raw.replace("\r\n", "\n").lines() {
        let line = raw_line.trim();
        if line.is_empty() || line == "WEBVTT" || line.starts_with("NOTE") || line.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        if line.contains("-->") {
            let start = line.split("-->").next().unwrap_or("").trim();
            let short = start.split(['.', ',']).next().unwrap_or(start);
            cur_ts = Some(short.to_string());
            continue;
        }
        let cleaned = format_vtt_speaker(line);
        if cleaned.is_empty() {
            continue;
        }
        if let Some(ts) = cur_ts.take() {
            lines.push(format!("[{ts}] {cleaned}"));
        } else {
            lines.push(cleaned);
        }
    }
    vec![ParsedPage { page_number: Some(1), text: lines.join("\n") }]
}

fn format_vtt_speaker(line: &str) -> String {
    if let Some(rest) = line.strip_prefix("<v ") {
        if let Some((speaker, msg)) = rest.split_once('>') {
            let body = strip_markup_and_control(msg).trim().to_string();
            return format!("{}: {body}", speaker.trim());
        }
    }
    strip_markup_and_control(line).trim().to_string()
}

pub(crate) fn parse_ics(raw: &str) -> Vec<ParsedPage> {
    let unfolded = raw.replace("\r\n ", "").replace("\r\n\t", "").replace("\n ", "").replace("\r\n", "\n");
    let mut events = Vec::new();
    for block in unfolded.split("BEGIN:VEVENT").skip(1) {
        let body = block.split("END:VEVENT").next().unwrap_or("");
        let (mut summary, mut dtstart, mut desc, mut loc) = (String::new(), String::new(), String::new(), String::new());
        let mut attendees = Vec::new();
        for line in body.lines() {
            let Some((k_full, val)) = line.split_once(':') else { continue; };
            let key = k_full.split(';').next().unwrap_or("").to_ascii_uppercase();
            let v = val.replace("\\n", " ").replace("\\,", ",").trim().to_string();
            match key.as_str() {
                "SUMMARY" => summary = v,
                "DTSTART" => dtstart = v,
                "DESCRIPTION" => desc = v,
                "LOCATION" => loc = v,
                "ATTENDEE" => {
                    let email = v.strip_prefix("mailto:").or_else(|| v.strip_prefix("MAILTO:")).unwrap_or(&v);
                    if !email.is_empty() { attendees.push(email.to_string()); }
                }
                _ => {}
            }
        }
        if summary.is_empty() && desc.is_empty() { continue; }
        let mut out = format!("Event: {summary}");
        if !dtstart.is_empty() { out.push_str(&format!("\nStart: {dtstart}")); }
        if !loc.is_empty() { out.push_str(&format!("\nLocation: {loc}")); }
        if !attendees.is_empty() { out.push_str(&format!("\nAttendees: {}", attendees.join(", "))); }
        if !desc.is_empty() { out.push_str(&format!("\nNotes: {desc}")); }
        events.push(out);
    }
    vec![ParsedPage { page_number: Some(1), text: events.join("\n\n") }]
}

pub(crate) fn parse_ipynb(raw: &str) -> Result<Vec<ParsedPage>, PipelineError> {
    let doc: serde_json::Value = serde_json::from_str(raw)
        .map_err(|e| PipelineError::Extraction(format!("Invalid ipynb JSON: {e}")))?;
    let cells = doc.get("cells").and_then(|c| c.as_array()).cloned().unwrap_or_default();
    let mut parts = Vec::new();
    for (idx, cell) in cells.iter().enumerate() {
        let ctype = cell.get("cell_type").and_then(|s| s.as_str()).unwrap_or("code");
        let src = match cell.get("source") {
            Some(serde_json::Value::Array(arr)) => arr.iter().filter_map(|v| v.as_str()).collect::<String>(),
            Some(serde_json::Value::String(s)) => s.clone(),
            _ => String::new(),
        };
        if !src.trim().is_empty() {
            parts.push(format!("[Cell {} - {ctype}]\n{}", idx + 1, src.trim()));
        }
    }
    Ok(vec![ParsedPage { page_number: Some(1), text: parts.join("\n\n") }])
}

pub(crate) fn parse_excalidraw(raw: &str) -> Result<Vec<ParsedPage>, PipelineError> {
    let doc: serde_json::Value = serde_json::from_str(raw)
        .map_err(|e| PipelineError::Extraction(format!("Invalid excalidraw JSON: {e}")))?;
    let els = doc.get("elements").and_then(|e| e.as_array()).cloned().unwrap_or_default();
    let texts: Vec<String> = els
        .iter()
        .filter(|e| e.get("type").and_then(|t| t.as_str()) == Some("text"))
        .filter_map(|e| e.get("text").and_then(|t| t.as_str()).map(str::trim))
        .filter(|t| !t.is_empty())
        .map(str::to_string)
        .collect();
    Ok(vec![ParsedPage { page_number: Some(1), text: texts.join("\n") }])
}

pub(crate) fn parse_drawio(raw: &str) -> Vec<ParsedPage> {
    let mut labels = Vec::new();
    for part in raw.split("value=\"").skip(1) {
        let Some(end) = part.find('"') else { continue; };
        let decoded = part[..end]
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&amp;", "&")
            .replace("&quot;", "\"");
        let clean = strip_markup_and_control(&decoded).trim().to_string();
        if clean.len() >= 2 && !labels.contains(&clean) {
            labels.push(clean);
        }
    }
    vec![ParsedPage { page_number: Some(1), text: labels.join("\n") }]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_vtt_and_ics_events() {
        let vtt = "WEBVTT\n\n00:01:20.000 --> 00:01:25.000\n<v Priya>Our Q4 gross margin is 78%.</v>\n";
        let vtt_pages = parse_vtt_srt(vtt);
        assert_eq!(vtt_pages[0].text, "[00:01:20] Priya: Our Q4 gross margin is 78%.");

        let ics = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nDTSTART:20261201T100000Z\r\nSUMMARY:Sequoia Partner Sync\r\nATTENDEE;CN=Pat:mailto:pat@sequoia.com\r\nDESCRIPTION:Discuss ARR \r\n and retention.\r\nEND:VEVENT\r\nEND:VCALENDAR";
        let ics_pages = parse_ics(ics);
        assert!(ics_pages[0].text.contains("Event: Sequoia Partner Sync"));
        assert!(ics_pages[0].text.contains("pat@sequoia.com"));
        assert!(ics_pages[0].text.contains("Discuss ARR and retention."));
    }

    #[test]
    fn parses_ipynb_stripping_base64_and_excalidraw_drawio() {
        let nb = r##"{"cells":[{"cell_type":"markdown","source":["# Burn Model\n","Runway 18 mo"]},{"cell_type":"code","source":["arr = 1200000"],"outputs":[{"data":{"image/png":"AAAA"}}]}]}"##;
        let nb_pages = parse_ipynb(nb).unwrap();
        assert!(nb_pages[0].text.contains("Runway 18 mo"));
        assert!(!nb_pages[0].text.contains("AAAA"));

        let exc = r#"{"type":"excalidraw","elements":[{"type":"rectangle"},{"type":"text","text":"Hybrid RRF Pipeline"}]}"#;
        assert_eq!(parse_excalidraw(exc).unwrap()[0].text, "Hybrid RRF Pipeline");

        let draw = r#"<mxCell id="2" value="Gateway &lt;b&gt;Auth&lt;/b&gt;" vertex="1"/>"#;
        assert_eq!(parse_drawio(draw)[0].text, "Gateway Auth");
    }
}
