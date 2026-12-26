use std::path::Path;
use std::process::Command;

use khairn_domain::{ChunkId, DocumentChunk, Modality, RagError, SourceId};

fn decode_xml_entities(input: &str) -> String {
    input
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
}

fn extract_tag_texts(xml: &str, open_tag: &str, close_tag: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cursor = 0usize;

    while cursor < xml.len() {
        let Some(rel_start) = xml[cursor..].find(open_tag) else {
            break;
        };
        let start = cursor + rel_start;
        let Some(rel_gt) = xml[start..].find('>') else {
            break;
        };
        let content_start = start + rel_gt + 1;
        let Some(rel_close) = xml[content_start..].find(close_tag) else {
            break;
        };
        let content_end = content_start + rel_close;
        let inner = decode_xml_entities(xml[content_start..content_end].trim());
        if !inner.is_empty() {
            out.push(inner);
        }
        cursor = content_end + close_tag.len();
    }

    out
}

/// Extracts text runs from a PPTX DrawingML slide or notes XML file.
pub fn extract_pptx_slide_xml(xml: &str) -> String {
    let normalized = xml.replace("</a:p>", "</a:p>\n");
    let mut lines = Vec::new();

    for segment in normalized.lines() {
        let runs = extract_tag_texts(segment, "<a:t", "</a:t>");
        if !runs.is_empty() {
            let line = runs
                .join(" ")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            if !line.is_empty() {
                lines.push(line);
            }
        }
    }

    lines.join("\n")
}

/// Extracts 1-indexed `(slide_number, text)` entries from an ODP `content.xml` file.
pub fn extract_odp_content_xml(xml: &str) -> Vec<(u32, String)> {
    let mut slides = Vec::new();
    let mut cursor = 0usize;
    let mut slide_no = 0u32;

    while cursor < xml.len() {
        let Some(rel_start) = xml[cursor..].find("<draw:page") else {
            break;
        };
        let start = cursor + rel_start;
        let Some(rel_end) = xml[start..].find("</draw:page>") else {
            break;
        };
        let end = start + rel_end;
        slide_no = slide_no.saturating_add(1);
        let page_xml = &xml[start..end];
        let text_parts = extract_tag_texts(page_xml, "<text:p", "</text:p>");
        let mut cleaned_parts = Vec::new();
        for part in text_parts {
            let stripped = strip_inline_xml_tags(&part);
            let collapsed = stripped.split_whitespace().collect::<Vec<_>>().join(" ");
            if !collapsed.is_empty() {
                cleaned_parts.push(collapsed);
            }
        }
        let body = cleaned_parts.join("\n");
        if !body.is_empty() {
            slides.push((slide_no, body));
        }
        cursor = end + "</draw:page>".len();
    }

    slides
}

fn strip_inline_xml_tags(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut in_tag = false;
    for ch in raw.chars() {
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
    out
}

fn build_slide_chunk(source_id: &SourceId, slide_no: u32, content: String) -> DocumentChunk {
    let hash = blake3::hash(content.as_bytes()).to_hex().to_string();
    let chunk_id_raw = format!("{}:{}", source_id.as_str(), &hash[..16]);
    DocumentChunk {
        id: ChunkId::try_from_str(&chunk_id_raw).unwrap_or_default(),
        source_id: source_id.clone(),
        modality: Modality::Slide,
        content,
        page: Some(slide_no),
        line_start: None,
        line_end: None,
        blake3_hash: hash,
    }
}

fn parse_slide_number(entry_name: &str, prefix: &str) -> Option<u32> {
    let rest = entry_name.strip_prefix(prefix)?;
    let num_str = rest.strip_suffix(".xml")?;
    num_str.parse::<u32>().ok()
}

fn unzip_read_entry(archive: &Path, entry: &str) -> Option<String> {
    let out = Command::new("unzip")
        .args(["-p"])
        .arg(archive)
        .arg(entry)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

pub fn parse_pptx_file_chunks(
    source_id: &SourceId,
    path: &Path,
) -> Result<Vec<DocumentChunk>, RagError> {
    let listing = Command::new("unzip")
        .args(["-Z1"])
        .arg(path)
        .output()
        .map_err(|err| RagError::ParseFailed(format!("list pptx {}: {err}", path.display())))?;
    if !listing.status.success() {
        return Err(RagError::ParseFailed(format!(
            "unzip failed for pptx {}",
            path.display()
        )));
    }

    let entries = String::from_utf8_lossy(&listing.stdout);
    let mut slide_entries: Vec<(u32, String)> = entries
        .lines()
        .filter_map(|line| {
            parse_slide_number(line.trim(), "ppt/slides/slide").map(|n| (n, line.trim().to_owned()))
        })
        .collect();
    slide_entries.sort_by_key(|(n, _)| *n);

    let mut chunks = Vec::new();
    for (slide_no, entry) in slide_entries {
        let mut parts = Vec::new();
        if let Some(xml) = unzip_read_entry(path, &entry) {
            let text = extract_pptx_slide_xml(&xml);
            if !text.is_empty() {
                parts.push(text);
            }
        }
        let notes_entry = format!("ppt/notesSlides/notesSlide{slide_no}.xml");
        if let Some(notes_xml) = unzip_read_entry(path, &notes_entry) {
            let notes_text = extract_pptx_slide_xml(&notes_xml);
            if !notes_text.is_empty() {
                parts.push(format!("Notes: {notes_text}"));
            }
        }
        if !parts.is_empty() {
            chunks.push(build_slide_chunk(source_id, slide_no, parts.join("\n")));
        }
    }

    if chunks.is_empty() {
        return Err(RagError::ParseFailed(format!(
            "no extractable slide text in {}",
            path.display()
        )));
    }
    Ok(chunks)
}

pub fn parse_odp_file_chunks(
    source_id: &SourceId,
    path: &Path,
) -> Result<Vec<DocumentChunk>, RagError> {
    let Some(xml) = unzip_read_entry(path, "content.xml") else {
        return Err(RagError::ParseFailed(format!(
            "missing content.xml in odp {}",
            path.display()
        )));
    };
    let slides = extract_odp_content_xml(&xml);
    let chunks: Vec<DocumentChunk> = slides
        .into_iter()
        .map(|(slide_no, text)| build_slide_chunk(source_id, slide_no, text))
        .collect();
    if chunks.is_empty() {
        return Err(RagError::ParseFailed(format!(
            "no extractable slide text in {}",
            path.display()
        )));
    }
    Ok(chunks)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_pptx_slide_xml_when_extracted_then_returns_readable_lines() {
        let xml = r#"<p:sld><p:cSld><p:spTree><p:sp><p:txBody>
            <a:p><a:r><a:t>Q3 Roadmap &amp; Milestones</a:t></a:r></a:p>
            <a:p><a:r><a:t>Offline Linux GA</a:t></a:r></a:p>
        </p:txBody></p:sp></p:spTree></p:cSld></p:sld>"#;
        let text = extract_pptx_slide_xml(xml);
        assert!(text.contains("Q3 Roadmap & Milestones"));
        assert!(text.contains("Offline Linux GA"));
    }

    #[test]
    fn given_odp_content_xml_when_extracted_then_tags_slide_numbers_and_modality() {
        let xml = r#"<office:document-content><office:body><office:presentation>
            <draw:page draw:name="page1"><text:p>Slide One Architecture</text:p></draw:page>
            <draw:page draw:name="page2"><text:p>Slide Two <text:span>Privacy</text:span></text:p></draw:page>
        </office:presentation></office:body></office:document-content>"#;
        let sid = SourceId::try_from_str("src-odp").unwrap_or_default();
        let slides = extract_odp_content_xml(xml);
        assert_eq!(slides.len(), 2);
        let chunk = build_slide_chunk(&sid, slides[1].0, slides[1].1.clone());
        assert_eq!(chunk.modality, Modality::Slide);
        assert_eq!(chunk.page, Some(2));
        assert!(chunk.content.contains("Slide Two Privacy"));
    }
}
