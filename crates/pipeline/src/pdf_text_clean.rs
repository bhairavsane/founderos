/// Strips raw PDF `/Info` dictionary timestamps, generator tags, ICC color profiles, and orphaned parens.
pub fn clean_pdf_metadata_noise(input: &str) -> String {
    let s = input
        .replace("\\(unspecified\\)", " ")
        .replace("\\(unspecified\\", " ")
        .replace("(unspecified)", " ")
        .replace("\\(opensource\\)", " ")
        .replace("\\(opensource\\", " ")
        .replace("(opensource)", " ")
        .replace("ReportLab PDF Library", " ")
        .replace("IEC 61966-2.1 Default RGB colour space - sRGB", " ")
        .replace("Reference Viewing Condition in IEC61966-2.1", " ")
        .replace("sRGB IEC61966-2.1", " ")
        .replace("IEC61966-2.1", " ")
        .replace("acspMSFT", " ")
        .replace("CRT desc", " ")
        .replace("\\(", "(")
        .replace("\\)", ")");
    let stripped = strip_pdf_date_tokens(&s);
    stripped
        .split_whitespace()
        .filter(|tok| *tok != "-" && *tok != "\\(" && *tok != "\\)" && *tok != "\\")
        .collect::<Vec<_>>()
        .join(" ")
}

fn strip_pdf_date_tokens(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;
    while i < bytes.len() {
        if i + 10 <= bytes.len()
            && &bytes[i..i + 2] == b"D:"
            && bytes[i + 2..i + 10].iter().all(u8::is_ascii_digit)
        {
            let mut j = i + 10;
            while j < bytes.len()
                && (bytes[j].is_ascii_digit() || matches!(bytes[j], b'+' | b'-' | b'Z' | b'\''))
            {
                j += 1;
            }
            out.push(' ');
            i = j;
        } else if let Some(ch) = input[i..].chars().next() {
            out.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::clean_pdf_metadata_noise;

    #[test]
    fn strips_reportlab_and_pdf_info_timestamps() {
        let noisy = "PALAKURU AKHILESH D:20261023163456+00'00' \\(unspecified\\ D:20261023163456+00'00' ReportLab PDF Library - \\(opensource\\ \\(unspecified\\ Kautilai DevOps Engineer Resume";
        let cleaned = clean_pdf_metadata_noise(noisy);
        assert_eq!(cleaned, "PALAKURU AKHILESH Kautilai DevOps Engineer Resume");
    }
}
