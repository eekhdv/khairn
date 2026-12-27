#![forbid(unsafe_code)]

pub mod citation_verifier;
pub mod diff_ops;
pub mod markdown_export;
pub mod note_ast;

pub use citation_verifier::verify_citations;
pub use diff_ops::compute_inline_diff;
pub use markdown_export::export_meeting_markdown;
pub use note_ast::{
    next_revision, synthesize_enhanced_block, synthesize_meeting_notes, synthesize_meeting_summary,
};
