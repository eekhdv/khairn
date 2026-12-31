pub mod docx_parser;
pub mod html_parser;
pub mod ics_parser;
pub mod image_parser;
pub mod markdown_parser;
pub mod pdf_parser;
pub mod slide_parser;

use std::path::Path;

use khairn_domain::{DocumentChunk, RagError, SourceId};

pub use docx_parser::parse_docx_file_chunks;
pub use html_parser::parse_html_chunks;
pub use ics_parser::{parse_ics_calendar_events, parse_ics_chunks};
pub use image_parser::{
    extract_jpeg_dimensions, extract_png_metadata, extract_svg_text, parse_image_file_chunks,
};
pub use markdown_parser::parse_markdown_chunks;
pub use pdf_parser::parse_pdf_file_chunks;
pub use slide_parser::{
    extract_odp_content_xml, extract_pptx_slide_xml, parse_odp_file_chunks, parse_pptx_file_chunks,
};

use crate::chunker::chunk_text_content;

pub const MAX_FILE_BYTES: u64 = 16 * 1024 * 1024;

pub fn is_supported_extension(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|ext| ext.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref(),
        Some(
            "md" | "markdown"
                | "txt"
                | "html"
                | "htm"
                | "ics"
                | "pdf"
                | "docx"
                | "pptx"
                | "odp"
                | "png"
                | "jpg"
                | "jpeg"
                | "webp"
                | "svg"
        )
    )
}

pub fn parse_file_chunks(
    source_id: &SourceId,
    path: &Path,
) -> Result<Vec<DocumentChunk>, RagError> {
    let meta = std::fs::symlink_metadata(path)
        .map_err(|err| RagError::ParseFailed(format!("stat {}: {err}", path.display())))?;
    if meta.file_type().is_symlink() {
        return Err(RagError::ParseFailed(format!(
            "refusing to index symlink {}",
            path.display()
        )));
    }
    if meta.len() > MAX_FILE_BYTES {
        return Err(RagError::ParseFailed(format!(
            "file {} exceeds max size ({MAX_FILE_BYTES} bytes)",
            path.display()
        )));
    }

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();

    match ext.as_str() {
        "pdf" => parse_pdf_file_chunks(source_id, path),
        "docx" => parse_docx_file_chunks(source_id, path),
        "pptx" => parse_pptx_file_chunks(source_id, path),
        "odp" => parse_odp_file_chunks(source_id, path),
        "png" | "jpg" | "jpeg" | "webp" | "svg" => parse_image_file_chunks(source_id, path),
        "md" | "markdown" => {
            let text = read_utf8(path)?;
            Ok(parse_markdown_chunks(source_id, &text))
        }
        "txt" => {
            let text = read_utf8(path)?;
            Ok(chunk_text_content(source_id, &text))
        }
        "html" | "htm" => {
            let html = read_utf8(path)?;
            Ok(parse_html_chunks(source_id, &html))
        }
        "ics" => {
            let ics = read_utf8(path)?;
            Ok(parse_ics_chunks(source_id, &ics))
        }
        other => Err(RagError::ParseFailed(format!(
            "unsupported file extension '.{other}' for {}",
            path.display()
        ))),
    }
}

fn read_utf8(path: &Path) -> Result<String, RagError> {
    std::fs::read_to_string(path)
        .map_err(|err| RagError::ParseFailed(format!("read {}: {err}", path.display())))
}
