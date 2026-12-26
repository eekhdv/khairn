use khairn_domain::{DocumentChunk, SourceId};

use crate::chunker::chunk_text_content;

fn strip_tag_block(input: &str, tag: &str) -> String {
    let lower = input.to_ascii_lowercase();
    let open_needle = format!("<{tag}");
    let close_needle = format!("</{tag}");
    let mut out = String::with_capacity(input.len());
    let mut cursor = 0usize;

    while cursor < input.len() {
        let Some(rel_start) = lower[cursor..].find(&open_needle) else {
            out.push_str(&input[cursor..]);
            break;
        };
        let start = cursor + rel_start;
        out.push_str(&input[cursor..start]);

        let Some(rel_close) = lower[start..].find(&close_needle) else {
            break;
        };
        let close_start = start + rel_close;
        let Some(rel_end) = lower[close_start..].find('>') else {
            break;
        };
        cursor = close_start + rel_end + 1;
        out.push('\n');
    }

    out
}

fn strip_comments(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut cursor = 0usize;

    while cursor < input.len() {
        let Some(rel_start) = input[cursor..].find("<!--") else {
            out.push_str(&input[cursor..]);
            break;
        };
        let start = cursor + rel_start;
        out.push_str(&input[cursor..start]);

        let Some(rel_end) = input[start + 4..].find("-->") else {
            break;
        };
        cursor = start + 4 + rel_end + 3;
    }

    out
}

fn decode_html_entities(input: &str) -> String {
    input
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ")
}

fn is_block_tag(tag_name: &str) -> bool {
    matches!(
        tag_name,
        "p" | "div"
            | "br"
            | "li"
            | "ul"
            | "ol"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "tr"
            | "td"
            | "th"
            | "section"
            | "article"
            | "header"
            | "footer"
            | "blockquote"
    )
}

pub fn extract_html_text(html: &str) -> String {
    let without_comments = strip_comments(html);
    let without_scripts = strip_tag_block(&without_comments, "script");
    let cleaned = strip_tag_block(&without_scripts, "style");

    let mut out = String::with_capacity(cleaned.len());
    let mut in_tag = false;
    let mut tag_buf = String::new();

    for ch in cleaned.chars() {
        if in_tag {
            if ch == '>' {
                in_tag = false;
                let normalized = tag_buf
                    .trim()
                    .trim_start_matches('/')
                    .split_whitespace()
                    .next()
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if is_block_tag(&normalized) {
                    out.push('\n');
                }
                tag_buf.clear();
            } else {
                tag_buf.push(ch);
            }
        } else if ch == '<' {
            in_tag = true;
            tag_buf.clear();
        } else {
            out.push(ch);
        }
    }

    let decoded = decode_html_entities(&out);
    let mut paragraphs = Vec::new();
    for line in decoded.lines() {
        let collapsed = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if !collapsed.is_empty() {
            paragraphs.push(collapsed);
        }
    }
    paragraphs.join("\n\n")
}

pub fn parse_html_chunks(source_id: &SourceId, html: &str) -> Vec<DocumentChunk> {
    let text = extract_html_text(html);
    chunk_text_content(source_id, &text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_html_with_script_style_and_entities_when_parsed_then_strips_noise_and_decodes_text() {
        let html = r#"
        <html>
          <head>
            <style>body { color: red; }</style>
            <script>alert("ignore me");</script>
          </head>
          <body>
            <!-- hidden comment -->
            <h1>Enterprise SLA &amp; Uptime</h1>
            <p>Target uptime is 99.9% &lt;annualized&gt;.</p>
          </body>
        </html>"#;
        let sid = SourceId::try_from_str("src-html").unwrap_or_default();
        let chunks = parse_html_chunks(&sid, html);
        let joined = chunks
            .iter()
            .map(|c| c.content.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(joined.contains("Enterprise SLA & Uptime"));
        assert!(joined.contains("99.9% <annualized>"));
        assert!(!joined.contains("alert"));
        assert!(!joined.contains("color: red"));
        assert!(!joined.contains("hidden comment"));
    }
}
