use std::path::Path;
use std::process::Command;

use khairn_domain::{DocumentChunk, RagError, SourceId};

use crate::chunker::chunk_text_content;

pub fn extract_docx_xml_text(xml: &str) -> String {
    let with_breaks = xml
        .replace("</w:p>", "\n\n")
        .replace("<w:br/>", "\n")
        .replace("<w:tab/>", " ");

    let mut out = String::with_capacity(with_breaks.len());
    let mut in_tag = false;
    for ch in with_breaks.chars() {
        if in_tag {
            if ch == '>' {
                in_tag = false;
            }
        } else if ch == '<' {
            in_tag = true;
        } else {
            out.push(ch);
        }
    }

    out.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .lines()
        .map(str::trim)
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_owned()
}

pub fn parse_docx_file_chunks(
    source_id: &SourceId,
    path: &Path,
) -> Result<Vec<DocumentChunk>, RagError> {
    let output = Command::new("unzip")
        .args(["-p"])
        .arg(path)
        .arg("word/document.xml")
        .output()
        .map_err(|err| RagError::ParseFailed(format!("run unzip on {}: {err}", path.display())))?;

    if !output.status.success() {
        return Err(RagError::ParseFailed(format!(
            "unzip failed for docx {}: {}",
            path.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }

    let xml = String::from_utf8_lossy(&output.stdout);
    let text = extract_docx_xml_text(&xml);
    if text.is_empty() {
        return Err(RagError::ParseFailed(format!(
            "empty docx document.xml in {}",
            path.display()
        )));
    }

    Ok(chunk_text_content(source_id, &text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_word_xml_when_extracted_then_preserves_paragraphs_and_entities() {
        let xml = r#"<w:document><w:body><w:p><w:r><w:t>First &amp; second</w:t></w:r></w:p><w:p><w:r><w:t>Launch plan</w:t></w:r></w:p></w:body></w:document>"#;
        let text = extract_docx_xml_text(xml);
        assert!(text.contains("First & second"));
        assert!(text.contains("Launch plan"));
    }
}
