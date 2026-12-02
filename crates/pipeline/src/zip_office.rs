use crate::document_parser::ParsedPage;
use crate::error::PipelineError;
use flate2::read::DeflateDecoder;
use std::io::Read;

const MAX_XML_ENTRY_BYTES: usize = 8 * 1024 * 1024;

pub(crate) fn extract_text_from_xml(xml: &str) -> String {
    let mut text = String::with_capacity(xml.len() / 3);
    let mut in_tag = false;
    for ch in xml.chars() {
        if ch == '<' {
            in_tag = true;
            text.push(' ');
        } else if ch == '>' {
            in_tag = false;
        } else if !in_tag {
            text.push(ch);
        }
    }
    text.split_whitespace().collect::<Vec<&str>>().join(" ")
}

pub(crate) fn extract_docx_pages(bytes: &[u8]) -> Result<Vec<ParsedPage>, PipelineError> {
    let entries = read_zip_entries(bytes, |name| name == "word/document.xml")?;
    let Some((_, xml_bytes)) = entries.into_iter().next() else {
        return Err(PipelineError::Extraction("Missing word/document.xml".into()));
    };
    let xml = String::from_utf8_lossy(&xml_bytes);
    Ok(vec![ParsedPage { page_number: Some(1), text: extract_text_from_xml(&xml) }])
}

pub(crate) fn extract_pptx_pages(bytes: &[u8]) -> Result<Vec<ParsedPage>, PipelineError> {
    let mut entries = read_zip_entries(bytes, |name| {
        name.starts_with("ppt/slides/slide") && name.ends_with(".xml")
    })?;
    entries.sort_by_key(|(name, _)| slide_sort_key(name));
    let pages: Vec<ParsedPage> = entries
        .into_iter()
        .enumerate()
        .map(|(idx, (_, xml_bytes))| {
            let xml = String::from_utf8_lossy(&xml_bytes);
            ParsedPage { page_number: Some((idx + 1) as u32), text: extract_text_from_xml(&xml) }
        })
        .collect();
    if pages.is_empty() {
        return Ok(vec![ParsedPage { page_number: Some(1), text: String::new() }]);
    }
    Ok(pages)
}

fn slide_sort_key(name: &str) -> u32 {
    name.trim_start_matches("ppt/slides/slide")
        .trim_end_matches(".xml")
        .parse::<u32>()
        .unwrap_or(u32::MAX)
}

/// Reads matching entries from a ZIP archive using Central Directory offsets (supports stored & deflate).
pub(crate) fn read_zip_entries<F>(bytes: &[u8], filter: F) -> Result<Vec<(String, Vec<u8>)>, PipelineError>
where
    F: Fn(&str) -> bool,
{
    let eocd = find_eocd(bytes).ok_or_else(|| PipelineError::Extraction("Invalid ZIP/Office archive".into()))?;
    let total_entries = read_u16(bytes, eocd + 10) as usize;
    let cd_offset = read_u32(bytes, eocd + 16) as usize;
    let mut pos = cd_offset;
    let mut out = Vec::new();
    for _ in 0..total_entries {
        if pos + 46 > bytes.len() || &bytes[pos..pos + 4] != b"PK\x01\x02" {
            break;
        }
        let method = read_u16(bytes, pos + 10);
        let comp_size = read_u32(bytes, pos + 20) as usize;
        let name_len = read_u16(bytes, pos + 28) as usize;
        let extra_len = read_u16(bytes, pos + 30) as usize;
        let comment_len = read_u16(bytes, pos + 32) as usize;
        let local_off = read_u32(bytes, pos + 42) as usize;
        let name_end = pos + 46 + name_len;
        if name_end > bytes.len() { break; }
        let name = String::from_utf8_lossy(&bytes[pos + 46..name_end]).into_owned();
        pos = name_end + extra_len + comment_len;
        if filter(&name) {
            if let Some(data) = extract_local_entry(bytes, local_off, method, comp_size) {
                out.push((name, data));
            }
        }
    }
    Ok(out)
}

fn extract_local_entry(bytes: &[u8], local_off: usize, method: u16, comp_size: usize) -> Option<Vec<u8>> {
    if local_off + 30 > bytes.len() || &bytes[local_off..local_off + 4] != b"PK\x03\x04" {
        return None;
    }
    let name_len = read_u16(bytes, local_off + 26) as usize;
    let extra_len = read_u16(bytes, local_off + 28) as usize;
    let data_start = local_off + 30 + name_len + extra_len;
    let data_end = data_start.checked_add(comp_size)?.min(bytes.len());
    let slice = &bytes[data_start..data_end];
    match method {
        0 => Some(slice[..slice.len().min(MAX_XML_ENTRY_BYTES)].to_vec()),
        8 => {
            let mut dec = DeflateDecoder::new(slice).take(MAX_XML_ENTRY_BYTES as u64);
            let mut buf = Vec::new();
            dec.read_to_end(&mut buf).ok()?;
            Some(buf)
        }
        _ => None,
    }
}

fn find_eocd(bytes: &[u8]) -> Option<usize> {
    if bytes.len() < 22 { return None; }
    let min_pos = bytes.len().saturating_sub(65_557);
    (min_pos..=bytes.len() - 22).rev().find(|&i| &bytes[i..i + 4] == b"PK\x05\x06")
}

fn read_u16(b: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([b[off], b[off + 1]])
}

fn read_u32(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use flate2::{write::DeflateEncoder, Compression};
    use std::io::Write;

    pub(crate) fn build_test_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut cd = Vec::new();
        for (name, raw) in entries {
            let mut enc = DeflateEncoder::new(Vec::new(), Compression::default());
            enc.write_all(raw).unwrap();
            let comp = enc.finish().unwrap();
            let local_off = out.len() as u32;
            out.extend_from_slice(b"PK\x03\x04");
            out.extend_from_slice(&20u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&8u16.to_le_bytes());
            out.extend_from_slice(&[0u8; 8]);
            out.extend_from_slice(&(comp.len() as u32).to_le_bytes());
            out.extend_from_slice(&(raw.len() as u32).to_le_bytes());
            out.extend_from_slice(&(name.len() as u16).to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(name.as_bytes());
            out.extend_from_slice(&comp);

            cd.extend_from_slice(b"PK\x01\x02");
            cd.extend_from_slice(&[20, 0, 20, 0, 0, 0]);
            cd.extend_from_slice(&8u16.to_le_bytes());
            cd.extend_from_slice(&[0u8; 8]);
            cd.extend_from_slice(&(comp.len() as u32).to_le_bytes());
            cd.extend_from_slice(&(raw.len() as u32).to_le_bytes());
            cd.extend_from_slice(&(name.len() as u16).to_le_bytes());
            cd.extend_from_slice(&[0u8; 12]);
            cd.extend_from_slice(&local_off.to_le_bytes());
            cd.extend_from_slice(name.as_bytes());
        }
        let cd_off = out.len() as u32;
        out.extend_from_slice(&cd);
        out.extend_from_slice(b"PK\x05\x06\x00\x00\x00\x00");
        out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        out.extend_from_slice(&(cd.len() as u32).to_le_bytes());
        out.extend_from_slice(&cd_off.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out
    }

    #[test]
    fn extracts_docx_and_pptx_in_pure_rust() {
        let docx = build_test_zip(&[("word/document.xml", b"<w:p><w:t>Series A Term Sheet</w:t></w:p>")]);
        let pages = extract_docx_pages(&docx).unwrap();
        assert_eq!(pages[0].text, "Series A Term Sheet");

        let pptx = build_test_zip(&[
            ("ppt/slides/slide2.xml", b"<a:t>Financials $5M ARR</a:t>"),
            ("ppt/slides/slide1.xml", b"<a:t>FounderOS Pitch</a:t>"),
        ]);
        let slides = extract_pptx_pages(&pptx).unwrap();
        assert_eq!(slides.len(), 2);
        assert_eq!(slides[0].text, "FounderOS Pitch");
        assert_eq!(slides[1].text, "Financials $5M ARR");
    }
}
