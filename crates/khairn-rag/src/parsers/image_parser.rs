use std::path::Path;
use std::process::Command;

use khairn_domain::{ChunkId, DocumentChunk, Modality, RagError, SourceId};

const PNG_SIG: &[u8; 8] = b"\x89PNG\r\n\x1a\n";

/// Reads width, height, and embedded `tEXt` metadata strings from a PNG byte slice safely.
pub fn extract_png_metadata(bytes: &[u8]) -> Option<(u32, u32, Vec<String>)> {
    if bytes.len() < 24 || !bytes.starts_with(PNG_SIG) {
        return None;
    }

    let mut width = 0u32;
    let mut height = 0u32;
    let mut found_ihdr = false;
    let mut texts = Vec::new();
    let mut offset = 8usize;

    while offset.saturating_add(12) <= bytes.len() {
        let len_bytes = [
            bytes[offset],
            bytes[offset + 1],
            bytes[offset + 2],
            bytes[offset + 3],
        ];
        let chunk_len = u32::from_be_bytes(len_bytes) as usize;
        let chunk_type = &bytes[offset + 4..offset + 8];
        let data_start = offset + 8;
        let Some(data_end) = data_start.checked_add(chunk_len) else {
            break;
        };
        let Some(next_offset) = data_end.checked_add(4) else {
            break;
        };
        if next_offset > bytes.len() {
            break;
        }
        let data = &bytes[data_start..data_end];

        if chunk_type == b"IHDR" && data.len() >= 8 {
            width = u32::from_be_bytes([data[0], data[1], data[2], data[3]]);
            height = u32::from_be_bytes([data[4], data[5], data[6], data[7]]);
            found_ihdr = true;
        } else if chunk_type == b"tEXt" {
            let text = String::from_utf8_lossy(data).replace('\0', ": ");
            let trimmed = text.trim();
            if !trimmed.is_empty() {
                texts.push(trimmed.to_owned());
            }
        } else if chunk_type == b"IEND" {
            break;
        }

        offset = next_offset;
    }

    if found_ihdr {
        Some((width, height, texts))
    } else {
        None
    }
}

/// Reads width, height, and optional `COM` text comments from a JPEG byte slice safely.
pub fn extract_jpeg_dimensions(bytes: &[u8]) -> Option<(u32, u32, Vec<String>)> {
    if bytes.len() < 4 || bytes[0] != 0xFF || bytes[1] != 0xD8 {
        return None;
    }

    let mut offset = 2usize;
    let mut dims: Option<(u32, u32)> = None;
    let mut comments = Vec::new();

    while offset.saturating_add(4) <= bytes.len() {
        if bytes[offset] != 0xFF {
            offset += 1;
            continue;
        }
        let marker = bytes[offset + 1];
        if marker == 0xD9 || marker == 0xDA {
            break;
        }
        let seg_len = u16::from_be_bytes([bytes[offset + 2], bytes[offset + 3]]) as usize;
        if seg_len < 2 {
            break;
        }
        let seg_start = offset + 4;
        let Some(seg_end) = seg_start.checked_add(seg_len - 2) else {
            break;
        };
        if seg_end > bytes.len() {
            break;
        }
        let data = &bytes[seg_start..seg_end];

        if matches!(marker, 0xC0 | 0xC2) && data.len() >= 5 {
            let height = u32::from(u16::from_be_bytes([data[1], data[2]]));
            let width = u32::from(u16::from_be_bytes([data[3], data[4]]));
            dims = Some((width, height));
        } else if marker == 0xFE {
            let comment = String::from_utf8_lossy(data).trim().to_owned();
            if !comment.is_empty() {
                comments.push(comment);
            }
        }
        offset = seg_end;
    }

    dims.map(|(w, h)| (w, h, comments))
}

fn extract_svg_tag_texts(svg: &str, tag: &str) -> Vec<String> {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let mut out = Vec::new();
    let mut cursor = 0usize;

    while cursor < svg.len() {
        let Some(rel_start) = svg[cursor..].find(&open) else {
            break;
        };
        let start = cursor + rel_start;
        let Some(rel_gt) = svg[start..].find('>') else {
            break;
        };
        let body_start = start + rel_gt + 1;
        let Some(rel_close) = svg[body_start..].find(&close) else {
            break;
        };
        let body_end = body_start + rel_close;
        let text = svg[body_start..body_end]
            .replace("&amp;", "&")
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if !text.is_empty() {
            out.push(text);
        }
        cursor = body_end + close.len();
    }

    out
}

/// Extracts `<title>`, `<desc>`, and `<text>` labels from an SVG diagram.
pub fn extract_svg_text(svg: &str) -> String {
    let mut parts = Vec::new();
    for tag in ["title", "desc", "text"] {
        parts.extend(extract_svg_tag_texts(svg, tag));
    }
    parts.join("\n")
}

fn try_tesseract_ocr(path: &Path) -> Option<String> {
    let out = Command::new("tesseract")
        .arg(path)
        .arg("stdout")
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

fn build_image_chunk(source_id: &SourceId, content: String) -> DocumentChunk {
    let hash = blake3::hash(content.as_bytes()).to_hex().to_string();
    let chunk_id_raw = format!("{}:{}", source_id.as_str(), &hash[..16]);
    DocumentChunk {
        id: ChunkId::try_from_str(&chunk_id_raw).unwrap_or_default(),
        source_id: source_id.clone(),
        modality: Modality::Image,
        content,
        page: None,
        line_start: None,
        line_end: None,
        blake3_hash: hash,
    }
}

pub fn parse_image_file_chunks(
    source_id: &SourceId,
    path: &Path,
) -> Result<Vec<DocumentChunk>, RagError> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("image");

    let mut lines = Vec::new();
    match ext.as_str() {
        "svg" => {
            let svg = std::fs::read_to_string(path).map_err(|err| {
                RagError::ParseFailed(format!("read svg {}: {err}", path.display()))
            })?;
            let text = extract_svg_text(&svg);
            lines.push(format!("Image diagram: {stem}"));
            if !text.is_empty() {
                lines.push(text);
            }
        }
        "png" => {
            let bytes = std::fs::read(path).map_err(|err| {
                RagError::ParseFailed(format!("read png {}: {err}", path.display()))
            })?;
            let Some((w, h, texts)) = extract_png_metadata(&bytes) else {
                return Err(RagError::ParseFailed(format!(
                    "invalid png header in {}",
                    path.display()
                )));
            };
            lines.push(format!("Image: {stem} ({w}x{h} PNG)"));
            lines.extend(texts);
            if let Some(ocr) = try_tesseract_ocr(path) {
                lines.push(ocr);
            }
        }
        "jpg" | "jpeg" => {
            let bytes = std::fs::read(path).map_err(|err| {
                RagError::ParseFailed(format!("read jpeg {}: {err}", path.display()))
            })?;
            let Some((w, h, comments)) = extract_jpeg_dimensions(&bytes) else {
                return Err(RagError::ParseFailed(format!(
                    "invalid jpeg header in {}",
                    path.display()
                )));
            };
            lines.push(format!("Image: {stem} ({w}x{h} JPEG)"));
            lines.extend(comments);
            if let Some(ocr) = try_tesseract_ocr(path) {
                lines.push(ocr);
            }
        }
        "webp" => {
            let bytes = std::fs::read(path).map_err(|err| {
                RagError::ParseFailed(format!("read webp {}: {err}", path.display()))
            })?;
            if bytes.len() < 12 || !bytes.starts_with(b"RIFF") || &bytes[8..12] != b"WEBP" {
                return Err(RagError::ParseFailed(format!(
                    "invalid webp header in {}",
                    path.display()
                )));
            }
            lines.push(format!("Image: {stem} (WEBP)"));
            if let Some(ocr) = try_tesseract_ocr(path) {
                lines.push(ocr);
            }
        }
        other => {
            return Err(RagError::ParseFailed(format!(
                "unsupported image extension '.{other}'"
            )));
        }
    }

    Ok(vec![build_image_chunk(source_id, lines.join("\n"))])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_synthetic_png(width: u32, height: u32, text_kv: &str) -> Vec<u8> {
        let mut out = PNG_SIG.to_vec();
        let mut ihdr = Vec::new();
        ihdr.extend_from_slice(&width.to_be_bytes());
        ihdr.extend_from_slice(&height.to_be_bytes());
        ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
        out.extend_from_slice(&(ihdr.len() as u32).to_be_bytes());
        out.extend_from_slice(b"IHDR");
        out.extend_from_slice(&ihdr);
        out.extend_from_slice(&[0, 0, 0, 0]);

        let text_bytes = text_kv.as_bytes();
        out.extend_from_slice(&(text_bytes.len() as u32).to_be_bytes());
        out.extend_from_slice(b"tEXt");
        out.extend_from_slice(text_bytes);
        out.extend_from_slice(&[0, 0, 0, 0]);

        out.extend_from_slice(&0u32.to_be_bytes());
        out.extend_from_slice(b"IEND");
        out.extend_from_slice(&[0, 0, 0, 0]);
        out
    }

    #[test]
    fn given_synthetic_png_with_text_chunk_when_parsed_then_extracts_dims_and_image_modality() {
        let Ok(dir) = tempfile::tempdir() else {
            panic!("tempdir failed");
        };
        let path = dir.path().join("architecture.png");
        let bytes = build_synthetic_png(1280, 720, "Description\0Khairn multimodal diagram");
        assert!(std::fs::write(&path, bytes).is_ok());

        let sid = SourceId::try_from_str("src-img").unwrap_or_default();
        let chunks = parse_image_file_chunks(&sid, &path);
        assert!(matches!(
            chunks,
            Ok(ref list)
                if list.len() == 1
                    && list[0].modality == Modality::Image
                    && list[0].content.contains("1280x720 PNG")
                    && list[0].content.contains("Khairn multimodal diagram")
        ));
    }

    #[test]
    fn given_corrupt_png_when_parsed_then_returns_parse_failed() {
        let Ok(dir) = tempfile::tempdir() else {
            panic!("tempdir failed");
        };
        let path = dir.path().join("broken.png");
        assert!(std::fs::write(&path, b"not a png file").is_ok());
        let sid = SourceId::try_from_str("src-bad-img").unwrap_or_default();
        assert!(matches!(
            parse_image_file_chunks(&sid, &path),
            Err(RagError::ParseFailed(_))
        ));
    }

    #[test]
    fn given_svg_diagram_when_extracted_then_reads_title_desc_and_text() {
        let svg = r#"<svg><title>Slide Indexing Flow</title><desc>Local OCR and XML parser</desc><text x="0" y="10">Modality Slide</text></svg>"#;
        let text = extract_svg_text(svg);
        assert!(text.contains("Slide Indexing Flow"));
        assert!(text.contains("Local OCR and XML parser"));
        assert!(text.contains("Modality Slide"));
    }
}
