use std::path::Path;
use std::process::Command;

use khairn_domain::{DocumentChunk, RagError, SourceId};

use crate::chunker::chunk_text_content;

/// Extracts literal text strings `(text) Tj` / `[...] TJ` from uncompressed PDF content streams.
pub fn extract_pdf_literal_text(bytes: &[u8]) -> String {
    let lossy = String::from_utf8_lossy(bytes);
    let mut paragraphs = Vec::new();
    let mut current = String::new();
    let mut in_paren = false;
    let mut paren_depth = 0usize;
    let mut escaped = false;

    for ch in lossy.chars() {
        if !in_paren {
            if ch == '(' {
                in_paren = true;
                paren_depth = 1;
                current.clear();
            }
            continue;
        }

        if escaped {
            match ch {
                'n' => current.push('\n'),
                'r' => current.push(' '),
                't' => current.push(' '),
                other => current.push(other),
            }
            escaped = false;
            continue;
        }

        match ch {
            '\\' => escaped = true,
            '(' => {
                paren_depth += 1;
                current.push('(');
            }
            ')' => {
                paren_depth = paren_depth.saturating_sub(1);
                if paren_depth == 0 {
                    in_paren = false;
                    let cleaned = current.trim();
                    if cleaned.chars().any(char::is_alphanumeric) {
                        paragraphs.push(cleaned.to_owned());
                    }
                } else {
                    current.push(')');
                }
            }
            _ => current.push(ch),
        }
    }

    paragraphs.join("\n\n")
}

fn try_pdftotext(path: &Path) -> Option<String> {
    let output = Command::new("pdftotext")
        .args(["-layout", "-nopgbrk"])
        .arg(path)
        .arg("-")
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

pub fn parse_pdf_file_chunks(
    source_id: &SourceId,
    path: &Path,
) -> Result<Vec<DocumentChunk>, RagError> {
    let text = if let Some(extracted) = try_pdftotext(path) {
        extracted
    } else {
        let bytes = std::fs::read(path)
            .map_err(|err| RagError::ParseFailed(format!("read pdf {}: {err}", path.display())))?;
        if !bytes.starts_with(b"%PDF") {
            return Err(RagError::ParseFailed(format!(
                "invalid pdf header in {}",
                path.display()
            )));
        }
        let fallback = extract_pdf_literal_text(&bytes);
        if fallback.trim().is_empty() {
            return Err(RagError::ParseFailed(format!(
                "no extractable text found in pdf {} (install pdftotext for compressed PDFs)",
                path.display()
            )));
        }
        fallback
    };

    Ok(chunk_text_content(source_id, &text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_uncompressed_pdf_fixture_when_parsed_then_extracts_text_chunks() {
        let Ok(dir) = tempfile::tempdir() else {
            panic!("tempdir failed");
        };
        let pdf_path = dir.path().join("sample.pdf");
        let raw = b"%PDF-1.4\n1 0 obj\n<< /Length 44 >>\nstream\nBT (Khairn offline PDF summary) Tj ET\nendstream\nendobj\n%%EOF";
        assert!(std::fs::write(&pdf_path, raw).is_ok());

        let sid = SourceId::try_from_str("src-pdf").unwrap_or_default();
        let chunks = parse_pdf_file_chunks(&sid, &pdf_path);
        assert!(matches!(
            chunks,
            Ok(ref list) if !list.is_empty() && list[0].content.contains("Khairn offline PDF summary")
        ));
    }

    #[test]
    fn given_corrupt_pdf_when_parsed_then_returns_parse_failed() {
        let Ok(dir) = tempfile::tempdir() else {
            panic!("tempdir failed");
        };
        let pdf_path = dir.path().join("corrupt.pdf");
        assert!(std::fs::write(&pdf_path, b"not a pdf").is_ok());

        let sid = SourceId::try_from_str("src-pdf-bad").unwrap_or_default();
        assert!(matches!(
            parse_pdf_file_chunks(&sid, &pdf_path),
            Err(RagError::ParseFailed(_))
        ));
    }
}
