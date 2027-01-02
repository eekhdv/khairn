#![forbid(unsafe_code)]

pub mod calendar_sync;
pub mod chunker;
pub mod context_card_gate;
pub mod indexer;
pub mod parsers;
pub mod qa_engine;
pub mod retriever;
pub mod rrf_ranker;
pub mod watcher;

pub use calendar_sync::{
    collect_ics_files, decode_http_calendar_body, extract_caldav_ics_blocks,
    find_matching_calendar_event, find_next_upcoming_event, load_ics_path_events,
    MAX_LOOPBACK_BYTES,
};
pub use chunker::chunk_text_content;
pub use context_card_gate::{excerpt_line, format_chunk_span, ContextCardGate};
pub use indexer::{
    index_local_source, needs_embedding_reindex, rebuild_embeddings_for_active_model,
    EmbeddingRebuildReport, IndexProgress,
};
pub use parsers::{
    extract_jpeg_dimensions, extract_odp_content_xml, extract_png_metadata, extract_pptx_slide_xml,
    extract_svg_text, is_supported_extension, parse_docx_file_chunks, parse_file_chunks,
    parse_html_chunks, parse_ics_calendar_events, parse_ics_chunks, parse_image_file_chunks,
    parse_markdown_chunks, parse_odp_file_chunks, parse_pdf_file_chunks, parse_pptx_file_chunks,
    MAX_FILE_BYTES,
};
pub use qa_engine::{answer_question_grounded, QaRequest, NOT_FOUND_ANSWER};
pub use retriever::{
    check_embedding_index_meta, content_tokens, lexical_overlap_ratio, retrieve_hybrid,
    HybridSearchConfig,
};
pub use rrf_ranker::fuse_rrf;
pub use watcher::{scan_local_path, FolderChangeTracker, FolderDiff, SourceWatcher};
