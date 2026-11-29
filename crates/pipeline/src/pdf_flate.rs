use flate2::read::ZlibDecoder;
use std::io::Read;

const MAX_DECOMPRESSED_STREAM_BYTES: usize = 8 * 1024 * 1024;
const MAX_TOTAL_PDF_TEXT_BYTES: usize = 16 * 1024 * 1024;

/// Decompresses zlib `/FlateDecode` PDF content streams and extracts readable operator text.
pub(crate) fn extract_flate_pdf_text(bytes: &[u8]) -> String {
    let mut parts = Vec::new();
    let mut total_bytes = 0usize;
    let mut i = 0usize;
    while i + 6 < bytes.len() && total_bytes < MAX_TOTAL_PDF_TEXT_BYTES {
        let Some(rel_stream) = find_subslice(&bytes[i..], b"stream") else { break };
        let s_pos = i + rel_stream;
        let mut data_start = s_pos + 6;
        if bytes.get(data_start) == Some(&b'\r') { data_start += 1; }
        if bytes.get(data_start) == Some(&b'\n') { data_start += 1; }
        if data_start >= bytes.len() { break; }

        let Some(rel_end) = find_subslice(&bytes[data_start..], b"endstream") else { break };
        let data_end = data_start + rel_end;
        let compressed = trim_trailing_eol(&bytes[data_start..data_end]);

        if let Some(decoded) = try_zlib_decompress(compressed) {
            let text_slice = String::from_utf8_lossy(&decoded);
            let extracted = crate::pdf_parser::extract_pdf_stream_text(&text_slice);
            if !extracted.is_empty() {
                total_bytes += extracted.len();
                parts.push(extracted);
            }
        }
        i = data_end + 9;
    }
    parts.join(" ")
}

fn try_zlib_decompress(data: &[u8]) -> Option<Vec<u8>> {
    if data.len() < 4 || data[0] != 0x78 {
        return None;
    }
    let mut dec = ZlibDecoder::new(data).take(MAX_DECOMPRESSED_STREAM_BYTES as u64);
    let mut out = Vec::new();
    dec.read_to_end(&mut out).ok()?;
    (!out.is_empty()).then_some(out)
}

fn trim_trailing_eol(mut s: &[u8]) -> &[u8] {
    while let Some(&last) = s.last() {
        if last == b'\r' || last == b'\n' {
            s = &s[..s.len() - 1];
        } else {
            break;
        }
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
        pdf.extend_from_slice(b"\nendstream\nendobj\n");

        let parsed = crate::pdf_parser::parse_pdf_bytes(&pdf).unwrap();
        assert!(!parsed.is_empty());
        let joined: String = parsed.iter().map(|p| p.text.as_str()).collect::<Vec<_>>().join(" ");
        assert!(joined.contains("Q4 ARR reached $4.2M"), "Got: {joined}");
        assert!(joined.contains("Enterprise"), "Got: {joined}");
    }
}
