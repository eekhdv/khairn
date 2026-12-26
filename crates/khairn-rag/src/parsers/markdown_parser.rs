use khairn_domain::{DocumentChunk, SourceId};

use crate::chunker::chunk_text_content;

pub fn parse_markdown_chunks(source_id: &SourceId, markdown: &str) -> Vec<DocumentChunk> {
    chunk_text_content(source_id, markdown)
}
