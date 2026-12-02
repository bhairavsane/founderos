use crate::document_parser::ParsedPage;
use crate::error::PipelineError;
use crate::zip_office::{extract_text_from_xml, read_zip_entries};

pub(crate) fn extract_xlsx_pages(bytes: &[u8]) -> Result<Vec<ParsedPage>, PipelineError> {
    let entries = read_zip_entries(bytes, |n| {
        n == "xl/sharedStrings.xml"
            || n == "xl/workbook.xml"
            || (n.starts_with("xl/worksheets/sheet") && n.ends_with(".xml"))
    })?;
    let shared = entries
        .iter()
        .find(|(n, _)| n == "xl/sharedStrings.xml")
        .map(|(_, b)| parse_shared_strings(&String::from_utf8_lossy(b)))
        .unwrap_or_default();
    let sheet_names = entries
        .iter()
        .find(|(n, _)| n == "xl/workbook.xml")
        .map(|(_, b)| parse_workbook_names(&String::from_utf8_lossy(b)))
        .unwrap_or_default();

    let mut sheets: Vec<(u32, &Vec<u8>)> = entries
        .iter()
        .filter(|(n, _)| n.starts_with("xl/worksheets/sheet") && n.ends_with(".xml"))
        .map(|(n, b)| (sheet_index_from_path(n), b))
        .collect();
    sheets.sort_by_key(|(idx, _)| *idx);

    let mut pages = Vec::new();
    for (pos, (idx, xml_bytes)) in sheets.into_iter().enumerate() {
        let name = sheet_names.get(pos).cloned().unwrap_or_else(|| format!("Sheet {idx}"));
        let rows = parse_xlsx_sheet_rows(&String::from_utf8_lossy(xml_bytes), &shared);
        if !rows.is_empty() {
            pages.push(ParsedPage {
                page_number: Some((pos + 1) as u32),
                text: format!("# Sheet: {name}\n{}", format_markdown_table(&rows)),
            });
        }
    }
    if pages.is_empty() {
        pages.push(ParsedPage { page_number: Some(1), text: String::new() });
    }
    Ok(pages)
}

pub(crate) fn extract_ods_pages(bytes: &[u8]) -> Result<Vec<ParsedPage>, PipelineError> {
    let xml = read_odt_ods_content(bytes)?;
    let mut pages = Vec::new();
    for (idx, table_chunk) in xml.split("<table:table ").skip(1).enumerate() {
        let body = table_chunk.split("</table:table>").next().unwrap_or("");
        let name = extract_attr(body, "table:name=\"").unwrap_or_else(|| format!("Sheet {}", idx + 1));
        let mut rows = Vec::new();
        for row_chunk in body.split("<table:table-row").skip(1) {
            let row_xml = row_chunk.split("</table:table-row>").next().unwrap_or("");
            let cells: Vec<String> = row_xml
                .split("<table:table-cell")
                .skip(1)
                .map(|c| {
                    let inner = c.split("</table:table-cell>").next().unwrap_or("");
                    decode_xml_entities(&extract_text_from_xml(&format!("<r{inner}")))
                })
                .collect();
            if cells.iter().any(|c| !c.is_empty()) {
                rows.push(cells);
            }
        }
        if !rows.is_empty() {
            pages.push(ParsedPage {
                page_number: Some((idx + 1) as u32),
                text: format!("# Sheet: {name}\n{}", format_markdown_table(&rows)),
            });
        }
    }
    if pages.is_empty() {
        pages.push(ParsedPage { page_number: Some(1), text: String::new() });
    }
    Ok(pages)
}

pub(crate) fn extract_odt_pages(bytes: &[u8]) -> Result<Vec<ParsedPage>, PipelineError> {
    let xml = read_odt_ods_content(bytes)?;
    Ok(vec![ParsedPage {
        page_number: Some(1),
        text: decode_xml_entities(&extract_text_from_xml(&xml)),
    }])
}

fn read_odt_ods_content(bytes: &[u8]) -> Result<String, PipelineError> {
    let entries = read_zip_entries(bytes, |n| n == "content.xml")?;
    let Some((_, raw)) = entries.into_iter().next() else {
        return Err(PipelineError::Extraction("Missing content.xml in ODF archive".into()));
    };
    Ok(String::from_utf8_lossy(&raw).into_owned())
}

fn sheet_index_from_path(name: &str) -> u32 {
    name.trim_start_matches("xl/worksheets/sheet")
        .trim_end_matches(".xml")
        .parse::<u32>()
        .unwrap_or(u32::MAX)
}

fn parse_workbook_names(xml: &str) -> Vec<String> {
    xml.split("<sheet ")
        .skip(1)
        .filter_map(|s| extract_attr(s, "name=\""))
        .map(|n| decode_xml_entities(&n))
        .collect()
}

fn parse_shared_strings(xml: &str) -> Vec<String> {
    xml.split("<si")
        .skip(1)
        .map(|si| {
            let body = si.split("</si>").next().unwrap_or("");
            decode_xml_entities(&extract_tag_runs(body, "t"))
        })
        .collect()
}

fn parse_xlsx_sheet_rows(xml: &str, shared: &[String]) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    for row_chunk in xml.split("<row ").skip(1) {
        let row_body = row_chunk.split("</row>").next().unwrap_or("");
        let mut cells: Vec<String> = Vec::new();
        for cell_chunk in row_body.split("<c ").skip(1) {
            let cell_body = cell_chunk.split("</c>").next().unwrap_or("");
            let col_idx = extract_attr(cell_body, "r=\"")
                .and_then(|r| col_ref_to_index(&r))
                .unwrap_or(cells.len());
            let cell_type = extract_attr(cell_body, "t=\"").unwrap_or_default();
            let raw_val = match cell_type.as_str() {
                "inlineStr" => extract_tag_runs(cell_body, "t"),
                "s" => {
                    let idx = extract_tag_runs(cell_body, "v").trim().parse::<usize>().ok();
                    idx.and_then(|i| shared.get(i).cloned()).unwrap_or_default()
                }
                _ => extract_tag_runs(cell_body, "v"),
            };
            let val = decode_xml_entities(raw_val.trim());
            if col_idx >= cells.len() {
                cells.resize(col_idx + 1, String::new());
            }
            cells[col_idx] = val;
        }
        if cells.iter().any(|c| !c.is_empty()) {
            rows.push(cells);
        }
    }
    rows
}

fn col_ref_to_index(cell_ref: &str) -> Option<usize> {
    let mut col = 0usize;
    let mut seen = false;
    for b in cell_ref.bytes() {
        if b.is_ascii_alphabetic() {
            seen = true;
            col = col * 26 + ((b.to_ascii_uppercase() - b'A') as usize + 1);
        } else {
            break;
        }
    }
    seen.then(|| col.saturating_sub(1))
}

fn extract_attr(fragment: &str, key: &str) -> Option<String> {
    let tag_end = fragment.find('>')?;
    let head = &fragment[..tag_end];
    let start = head.find(key)? + key.len();
    let end = head[start..].find('"')?;
    Some(head[start..start + end].to_string())
}

fn extract_tag_runs(xml: &str, tag: &str) -> String {
    let open_prefix = format!("<{tag}");
    let close_tag = format!("</{tag}>");
    let mut out = String::new();
    for part in xml.split(&open_prefix).skip(1) {
        let Some(gt) = part.find('>') else { continue; };
        if part.as_bytes().get(gt.saturating_sub(1)) == Some(&b'/') { continue; }
        if let Some(end) = part[gt + 1..].find(&close_tag) {
            out.push_str(&part[gt + 1..gt + 1 + end]);
        }
    }
    out
}

fn decode_xml_entities(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
}

fn format_markdown_table(rows: &[Vec<String>]) -> String {
    let cols = rows.iter().map(|r| r.len()).max().unwrap_or(1).max(1);
    let mut lines = Vec::with_capacity(rows.len() + 1);
    for (idx, row) in rows.iter().enumerate() {
        let padded: Vec<String> = (0..cols)
            .map(|c| row.get(c).map(|s| s.replace('|', "\\|")).unwrap_or_default())
            .collect();
        lines.push(format!("| {} |", padded.join(" | ")));
        if idx == 0 {
            lines.push(format!("| {} |", vec!["---"; cols].join(" | ")));
        }
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::zip_office::tests::build_test_zip;

    #[test]
    fn extracts_xlsx_sheets_with_shared_strings_and_sparse_columns() {
        let wb = b"<workbook><sheets><sheet name=\"Cap Table\" sheetId=\"1\"/></sheets></workbook>";
        let ss = b"<sst><si><t>Investor</t></si><si><t>Shares &amp; Equity</t></si></sst>";
        let sheet = b"<worksheet><sheetData><row r=\"1\"><c r=\"A1\" t=\"s\"><v>0</v></c><c r=\"C1\" t=\"s\"><v>1</v></c></row><row r=\"2\"><c r=\"A2\" t=\"inlineStr\"><is><t>Sequoia</t></is></c><c r=\"C2\"><v>1250000</v></c></row></sheetData></worksheet>";
        let xlsx = build_test_zip(&[
            ("xl/workbook.xml", wb),
            ("xl/sharedStrings.xml", ss),
            ("xl/worksheets/sheet1.xml", sheet),
        ]);
        let pages = extract_xlsx_pages(&xlsx).unwrap();
        assert_eq!(pages.len(), 1);
        assert!(pages[0].text.contains("# Sheet: Cap Table"));
        assert!(pages[0].text.contains("| Investor |  | Shares & Equity |"));
        assert!(pages[0].text.contains("| Sequoia |  | 1250000 |"));
    }

    #[test]
    fn extracts_ods_and_odt_content_xml() {
        let ods = build_test_zip(&[(
            "content.xml",
            b"<office:spreadsheet><table:table table:name=\"Burn\"><table:table-row><table:table-cell><text:p>Month</text:p></table:table-cell><table:table-cell><text:p>$45k</text:p></table:table-cell></table:table-row></table:table></office:spreadsheet>",
        )]);
        let ods_pages = extract_ods_pages(&ods).unwrap();
        assert!(ods_pages[0].text.contains("# Sheet: Burn"));
        assert!(ods_pages[0].text.contains("$45k"));

        let odt = build_test_zip(&[("content.xml", b"<office:text><text:p>Founder Memo &amp; Plan</text:p></office:text>")]);
        let odt_pages = extract_odt_pages(&odt).unwrap();
        assert_eq!(odt_pages[0].text, "Founder Memo & Plan");
    }
}
