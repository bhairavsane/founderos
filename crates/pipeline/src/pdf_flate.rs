use flate2::read::{DeflateDecoder, ZlibDecoder};
use std::io::Read;

const MAX_DECOMPRESSED_STREAM_BYTES: usize = 8 * 1024 * 1024;
const MAX_TOTAL_PDF_TEXT_BYTES: usize = 16 * 1024 * 1024;

/// Decompresses `/FlateDecode` PDF content streams and returns non-empty extracted text per stream.
pub(crate) fn extract_flate_streams_list(bytes: &[u8]) -> Vec<String> {
    let mut parts = Vec::new();
    let mut total_bytes = 0usize;
    let mut i = 0usize;
    while i + 6 < bytes.len() && total_bytes < MAX_TOTAL_PDF_TEXT_BYTES {
        let Some(rel_stream) = find_subslice(&bytes[i..], b"stream") else { break };
        let s_pos = i + rel_stream;
        if s_pos > 0 && bytes[s_pos - 1].is_ascii_alphabetic() {
            i = s_pos + 6;
            continue;
        }
        let mut data_start = s_pos + 6;
        while data_start < bytes.len() && matches!(bytes[data_start], b' ' | b'\t') {
            data_start += 1;
        }
        if bytes.get(data_start) == Some(&b'\r') { data_start += 1; }
        if bytes.get(data_start) == Some(&b'\n') { data_start += 1; }
        if data_start >= bytes.len() { break; }

        let Some(rel_end) = find_subslice(&bytes[data_start..], b"endstream") else { break };
        let data_end = data_start + rel_end;
        let compressed = trim_trailing_eol(&bytes[data_start..data_end]);

        if let Some(decoded) = try_decompress(compressed) {
            let text_slice = String::from_utf8_lossy(&decoded);
            let extracted = extract_stream_operators_text(&text_slice);
            if !extracted.is_empty() {
                total_bytes += extracted.len();
                parts.push(extracted);
            }
        }
        i = data_end + 9;
    }
    parts
}

fn try_decompress(data: &[u8]) -> Option<Vec<u8>> {
    if data.len() < 4 {
        return None;
    }
    if data[0] == 0x78 {
        let mut dec = ZlibDecoder::new(data).take(MAX_DECOMPRESSED_STREAM_BYTES as u64);
        let mut out = Vec::new();
        if dec.read_to_end(&mut out).is_ok() && !out.is_empty() {
            return Some(out);
        }
    }
    let mut raw_dec = DeflateDecoder::new(data).take(MAX_DECOMPRESSED_STREAM_BYTES as u64);
    let mut out = Vec::new();
    raw_dec.read_to_end(&mut out).ok()?;
    (!out.is_empty()).then_some(out)
}

pub(crate) fn extract_stream_operators_text(stream: &str) -> String {
    let literal = crate::pdf_parser::extract_pdf_stream_text(stream);
    let hex = extract_hex_pdf_strings(stream);
    match (literal.is_empty(), hex.is_empty()) {
        (false, true) => literal,
        (true, false) => hex,
        (false, false) => format!("{literal} {hex}"),
        (true, true) => String::new(),
    }
}

fn extract_hex_pdf_strings(stream: &str) -> String {
    let mut out = Vec::new();
    let bytes = stream.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'<' && bytes.get(i + 1) != Some(&b'<') {
            let start = i + 1;
            let mut end = start;
            while end < bytes.len() && bytes[end] != b'>' && (end - start) <= 4096 {
                end += 1;
            }
            if end < bytes.len() && bytes[end] == b'>' && (end - start) >= 4 {
                if let Some(decoded) = decode_pdf_hex_token(&bytes[start..end]) {
                    let clean = crate::pdf_text_clean::clean_pdf_metadata_noise(&decoded);
                    if clean.len() > 1 && !crate::pdf_parser::is_raw_pdf_syntax(&clean) {
                        out.push(clean);
                    }
                }
                i = end + 1;
                continue;
            }
        }
        i += 1;
    }
    out.join(" ")
}

fn decode_pdf_hex_token(hex: &[u8]) -> Option<String> {
    let filtered: Vec<u8> = hex.iter().copied().filter(|b| b.is_ascii_hexdigit()).collect();
    if filtered.len() < 4 || !filtered.len().is_multiple_of(2) {
        return None;
    }
    let mut raw = Vec::with_capacity(filtered.len() / 2);
    for pair in filtered.as_chunks::<2>().0 {
        let s = std::str::from_utf8(pair).ok()?;
        raw.push(u8::from_str_radix(s, 16).ok()?);
    }
    if raw.starts_with(&[0xFE, 0xFF]) || (raw.len() >= 4 && raw.iter().skip(1).step_by(2).all(|&b| b == 0)) {
        let u16s: Vec<u16> = raw
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .filter(|&u| u != 0xFEFF && (0x20..0x7F).contains(&u))
            .collect();
        let s = String::from_utf16(&u16s).ok()?;
        return (s.trim().len() >= 2).then_some(s);
    }
    let ascii: String = raw.into_iter().filter(|&b| (0x20..0x7F).contains(&b)).map(char::from).collect();
    (ascii.trim().len() >= 2 && ascii.chars().any(|c| c.is_ascii_alphabetic())).then_some(ascii)
}

fn trim_trailing_eol(mut s: &[u8]) -> &[u8] {
    while let Some(&last) = s.last() {
        if last == b'\r' || last == b'\n' { s = &s[..s.len() - 1]; } else { break; }
    }
    s
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

#[cfg(test)]
mod tests {
    use flate2::{write::ZlibEncoder, Compression};
    use std::io::Write;

    #[test]
    fn decompresses_flate_decode_pdf_text_streams() {
        let raw_ops = b"BT /F1 12 Tf (Q4 ARR reached $4.2M) Tj [(Enterprise ) -15 (Contracts)] TJ ET";
        let mut enc = ZlibEncoder::new(Vec::new(), Compression::default());
        enc.write_all(raw_ops).unwrap();
        let compressed = enc.finish().unwrap();

        let mut pdf = Vec::new();
        pdf.extend_from_slice(b"%PDF-1.4\n1 0 obj\n<< /Type /Page >>\nendobj\n2 0 obj\n<< /Filter /FlateDecode >>\nstream\n");
        pdf.extend_from_slice(&compressed);
        pdf.extend_from_slice(b"\nendstream\nendobj\n15 0 obj\n<< /Title (Kautilai DevOps Engineer Resume) /Producer (ReportLab PDF Library) >>\nendobj\n");

        let parsed = crate::pdf_parser::parse_pdf_bytes(&pdf).unwrap();
        assert!(!parsed.is_empty());
        let joined: String = parsed.iter().map(|p| p.text.as_str()).collect::<Vec<_>>().join(" ");
        assert!(joined.contains("Q4 ARR reached $4.2M"), "Got: {joined}");
        assert!(joined.contains("Enterprise"), "Got: {joined}");
    }
}
