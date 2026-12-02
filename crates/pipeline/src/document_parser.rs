use crate::error::PipelineError;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct ParsedPage {
    pub page_number: Option<u32>,
    pub text: String,
}

#[derive(Debug, Clone)]
pub struct ParsedDocument {
    pub file_name: String,
    pub pages: Vec<ParsedPage>,
}

#[derive(Default)]
pub struct DocumentParser;

impl DocumentParser {
    pub fn parse_file(&self, path: &Path) -> Result<ParsedDocument, PipelineError> {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("document")
            .to_string();

        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();

        let pages = match ext.as_str() {
            "docx" => self.parse_docx(path)?,
            "pptx" => self.parse_pptx(path)?,
            "xlsx" => crate::zip_xlsx::extract_xlsx_pages(&std::fs::read(path).map_err(|e| PipelineError::Extraction(e.to_string()))?)?,
            "ods" => crate::zip_xlsx::extract_ods_pages(&std::fs::read(path).map_err(|e| PipelineError::Extraction(e.to_string()))?)?,
            "odt" => crate::zip_xlsx::extract_odt_pages(&std::fs::read(path).map_err(|e| PipelineError::Extraction(e.to_string()))?)?,
            "key" | "pages" | "numbers" => crate::zip_containers::extract_iwork_pages(&std::fs::read(path).map_err(|e| PipelineError::Extraction(e.to_string()))?)?,
            "fig" => crate::zip_containers::extract_fig_pages(&std::fs::read(path).map_err(|e| PipelineError::Extraction(e.to_string()))?)?,
            "vtt" | "srt" => crate::structured_formats::parse_vtt_srt(&std::fs::read_to_string(path).map_err(|e| PipelineError::Extraction(e.to_string()))?),
            "ics" => crate::structured_formats::parse_ics(&std::fs::read_to_string(path).map_err(|e| PipelineError::Extraction(e.to_string()))?),
            "ipynb" => crate::structured_formats::parse_ipynb(&std::fs::read_to_string(path).map_err(|e| PipelineError::Extraction(e.to_string()))?)?,
            "excalidraw" => crate::structured_formats::parse_excalidraw(&std::fs::read_to_string(path).map_err(|e| PipelineError::Extraction(e.to_string()))?)?,
            "drawio" => crate::structured_formats::parse_drawio(&std::fs::read_to_string(path).map_err(|e| PipelineError::Extraction(e.to_string()))?),
            "eml" => crate::mail_parser::parse_eml(&std::fs::read_to_string(path).map_err(|e| PipelineError::Extraction(e.to_string()))?),
            "mbox" => crate::mail_parser::parse_mbox(&std::fs::read_to_string(path).map_err(|e| PipelineError::Extraction(e.to_string()))?),
            "pdf" => self.parse_pdf(path)?,
            _ => {
                if has_binary_header(path)? {
                    return Ok(ParsedDocument { file_name: name, pages: vec![] });
                }
                let bytes = std::fs::read(path)
                    .map_err(|e| PipelineError::Extraction(e.to_string()))?;
                if is_minified_blob(&bytes) {
                    return Ok(ParsedDocument { file_name: name, pages: vec![] });
                }
                let content = String::from_utf8_lossy(&bytes).into_owned();
                vec![ParsedPage { page_number: None, text: content }]
            }
        };

        Ok(ParsedDocument {
            file_name: name,
            pages,
        })
    }

    pub fn parse_docx(&self, path: &Path) -> Result<Vec<ParsedPage>, PipelineError> {
        let bytes = std::fs::read(path)
            .map_err(|e| PipelineError::Extraction(format!("Failed to read docx: {e}")))?;
        crate::zip_office::extract_docx_pages(&bytes)
    }

    pub fn parse_pptx(&self, path: &Path) -> Result<Vec<ParsedPage>, PipelineError> {
        let bytes = std::fs::read(path)
            .map_err(|e| PipelineError::Extraction(format!("Failed to read pptx: {e}")))?;
        crate::zip_office::extract_pptx_pages(&bytes)
    }

    pub fn parse_pdf(&self, path: &Path) -> Result<Vec<ParsedPage>, PipelineError> {
        let bytes = std::fs::read(path)
            .map_err(|e| PipelineError::Extraction(format!("Failed to read pdf: {e}")))?;
        crate::pdf_parser::parse_pdf_bytes(&bytes)
    }
}

fn has_binary_header(path: &Path) -> Result<bool, PipelineError> {
    use std::io::Read;
    let mut file = std::fs::File::open(path).map_err(|e| PipelineError::Extraction(e.to_string()))?;
    let mut buf = [0u8; 1024];
    let n = file.read(&mut buf).map_err(|e| PipelineError::Extraction(e.to_string()))?;
    Ok(buf[..n].contains(&0))
}

fn is_minified_blob(bytes: &[u8]) -> bool {
    bytes.len() > 32 * 1024 && !bytes[..4096.min(bytes.len())].contains(&b'\n')
}

#[cfg(test)]
mod tests {
    #[test]
    fn test_extract_text_from_xml() {
        let xml = "<w:p><w:r><w:t>Hello FounderOS Team!</w:t></w:r></w:p>";
        let text = crate::zip_office::extract_text_from_xml(xml);
        assert_eq!(text, "Hello FounderOS Team!");
    }

    #[test]
    fn test_extract_pdf_stream_text() {
        let stream = "BT /F1 12 Tf (Confidential Cap Table) Tj (Total Valuation: $20M) Tj ET";
        let text = crate::pdf_parser::extract_pdf_stream_text(stream);
        assert!(text.contains("Confidential Cap Table"));
        assert!(text.contains("Total Valuation: $20M"));
    }
}
