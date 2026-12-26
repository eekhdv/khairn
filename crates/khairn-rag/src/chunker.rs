use khairn_domain::{ChunkId, DocumentChunk, Modality, SourceId};

/// Splits text into paragraph-aligned chunks tagged with `Modality::Text` and
/// deterministic BLAKE3 content hashes so unchanged chunks skip re-embedding (ADR-0004).
pub fn chunk_text_content(source_id: &SourceId, text: &str) -> Vec<DocumentChunk> {
    let mut chunks = Vec::new();
    let mut current_lines: Vec<&str> = Vec::new();
    let mut start_line: u32 = 1;

    for (idx, line) in text.lines().enumerate() {
        let line_no = idx as u32 + 1;
        if line.trim().is_empty() {
            if !current_lines.is_empty() {
                chunks.push(build_chunk(
                    source_id,
                    &current_lines,
                    start_line,
                    line_no.saturating_sub(1),
                ));
                current_lines.clear();
            }
            start_line = line_no + 1;
        } else {
            if current_lines.is_empty() {
                start_line = line_no;
            }
            current_lines.push(line);
        }
    }

    if !current_lines.is_empty() {
        let end_line = start_line
            .saturating_add(current_lines.len() as u32)
            .saturating_sub(1);
        chunks.push(build_chunk(source_id, &current_lines, start_line, end_line));
    }

    chunks
}

fn build_chunk(
    source_id: &SourceId,
    lines: &[&str],
    line_start: u32,
    line_end: u32,
) -> DocumentChunk {
    let content = lines.join("\n");
    let hash = blake3::hash(content.as_bytes()).to_hex().to_string();
    let chunk_id_raw = format!("{}:{}", source_id.as_str(), &hash[..16]);
    let id = ChunkId::try_from_str(&chunk_id_raw).unwrap_or_default();

    DocumentChunk {
        id,
        source_id: source_id.clone(),
        modality: Modality::Text,
        content,
        page: None,
        line_start: Some(line_start),
        line_end: Some(line_end),
        blake3_hash: hash,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_modified_second_paragraph_when_rechunked_then_first_chunk_hash_is_unchanged() {
        let source_id = SourceId::try_from_str("src-1").unwrap_or_default();
        let v1 = "Alpha invariant.\n\nBeta original text.";
        let v2 = "Alpha invariant.\n\nBeta updated text.";

        let c1 = chunk_text_content(&source_id, v1);
        let c2 = chunk_text_content(&source_id, v2);

        assert_eq!(c1.len(), 2);
        assert_eq!(c2.len(), 2);
        assert_eq!(c1[0].blake3_hash, c2[0].blake3_hash);
        assert_ne!(c1[1].blake3_hash, c2[1].blake3_hash);
        assert_eq!(c1[0].modality, Modality::Text);
    }
}
