use std::io::{Read, Write};
use std::net::TcpStream;
#[cfg(unix)]
use std::os::unix::net::UnixStream;
use std::time::Duration;

use khairn_domain::{EmbeddingEngine, InferenceError, LlmEngine, LlmRequest, LlmResponse};
use serde::{Deserialize, Serialize};

use crate::loopback_guard::{parse_loopback_target, LoopbackTarget};

/// Maximum HTTP response payload accepted from a local loopback server (4 MiB).
pub const MAX_RESPONSE_BYTES: usize = 4 * 1024 * 1024;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(3);
const IO_TIMEOUT: Duration = Duration::from_secs(30);

/// Strictly loopback-only HTTP/Unix client for a local Ollama server (ADR-0003).
///
/// Uses `std::net::TcpStream` against a validated loopback `SocketAddr` (zero DNS,
/// zero TLS, zero remote capability) or an absolute local Unix socket.
#[derive(Debug, Clone)]
pub struct OllamaLoopbackAdapter {
    target: LoopbackTarget,
    llm_model: String,
    embedding_model: String,
    embedding_dim: usize,
}

#[derive(Serialize)]
struct OllamaGenerateRequest<'a> {
    model: &'a str,
    system: &'a str,
    prompt: &'a str,
    stream: bool,
    options: OllamaOptions,
}

#[derive(Serialize)]
struct OllamaOptions {
    num_predict: usize,
}

#[derive(Deserialize)]
struct OllamaGenerateResponse {
    response: String,
    model: Option<String>,
}

#[derive(Serialize)]
struct OllamaEmbedRequest<'a> {
    model: &'a str,
    prompt: &'a str,
}

#[derive(Deserialize)]
struct OllamaEmbedResponse {
    embedding: Vec<f32>,
}

impl OllamaLoopbackAdapter {
    pub fn new(
        endpoint: &str,
        llm_model: impl Into<String>,
        embedding_model: impl Into<String>,
        embedding_dim: usize,
    ) -> Result<Self, InferenceError> {
        let target = parse_loopback_target(endpoint)?;
        Ok(Self {
            target,
            llm_model: llm_model.into(),
            embedding_model: embedding_model.into(),
            embedding_dim,
        })
    }

    fn post_json(&self, api_path: &str, body_bytes: &[u8]) -> Result<Vec<u8>, InferenceError> {
        let (host_header, full_path) = match &self.target {
            LoopbackTarget::Tcp { addr, base_path } => {
                (addr.to_string(), format!("{base_path}{api_path}"))
            }
            LoopbackTarget::Unix { .. } => ("localhost".to_owned(), api_path.to_owned()),
        };

        let request_head = format!(
            "POST {full_path} HTTP/1.1\r\nHost: {host_header}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body_bytes.len()
        );

        let mut wire_request = Vec::with_capacity(request_head.len() + body_bytes.len());
        wire_request.extend_from_slice(request_head.as_bytes());
        wire_request.extend_from_slice(body_bytes);

        let raw_response = match &self.target {
            LoopbackTarget::Tcp { addr, .. } => {
                if !addr.ip().is_loopback() {
                    return Err(InferenceError::NonLoopbackEndpointRejected(
                        addr.to_string(),
                    ));
                }
                let mut stream =
                    TcpStream::connect_timeout(addr, CONNECT_TIMEOUT).map_err(|err| {
                        InferenceError::Failed(format!("connect loopback ollama: {err}"))
                    })?;
                let _ = stream.set_read_timeout(Some(IO_TIMEOUT));
                let _ = stream.set_write_timeout(Some(IO_TIMEOUT));
                stream
                    .write_all(&wire_request)
                    .and_then(|()| stream.flush())
                    .map_err(|err| {
                        InferenceError::Failed(format!("write loopback request: {err}"))
                    })?;
                let _ = stream.shutdown(std::net::Shutdown::Write);
                read_bounded(&mut stream)?
            }
            LoopbackTarget::Unix { path } => {
                #[cfg(unix)]
                {
                    let mut stream = UnixStream::connect(path).map_err(|err| {
                        InferenceError::Failed(format!("connect unix ollama: {err}"))
                    })?;
                    let _ = stream.set_read_timeout(Some(IO_TIMEOUT));
                    let _ = stream.set_write_timeout(Some(IO_TIMEOUT));
                    stream
                        .write_all(&wire_request)
                        .and_then(|()| stream.flush())
                        .map_err(|err| {
                            InferenceError::Failed(format!("write unix request: {err}"))
                        })?;
                    let _ = stream.shutdown(std::net::Shutdown::Write);
                    read_bounded(&mut stream)?
                }
                #[cfg(not(unix))]
                {
                    return Err(InferenceError::Failed(format!(
                        "unix sockets unsupported on this platform: {}",
                        path.display()
                    )));
                }
            }
        };

        let body = parse_http_json_body(&raw_response)?;
        Ok(body.to_vec())
    }
}

fn read_bounded(reader: &mut impl Read) -> Result<Vec<u8>, InferenceError> {
    let mut limited = reader.take(u64::try_from(MAX_RESPONSE_BYTES).unwrap_or(u64::MAX) + 1);
    let mut buf = Vec::new();
    limited
        .read_to_end(&mut buf)
        .map_err(|err| InferenceError::Failed(format!("read loopback response: {err}")))?;
    if buf.len() > MAX_RESPONSE_BYTES {
        return Err(InferenceError::Failed(
            "loopback inference response exceeded 4 MiB safety limit".to_owned(),
        ));
    }
    Ok(buf)
}

/// Validates HTTP 2xx status and extracts the JSON body bytes from a raw HTTP/1.x response.
pub fn parse_http_json_body(raw: &[u8]) -> Result<&[u8], InferenceError> {
    let Some(split_pos) = raw.windows(4).position(|w| w == b"\r\n\r\n") else {
        return Err(InferenceError::Failed(
            "malformed HTTP response: missing header terminator".to_owned(),
        ));
    };
    let head = std::str::from_utf8(&raw[..split_pos])
        .map_err(|_| InferenceError::Failed("malformed HTTP response headers".to_owned()))?;
    let status_line = head.lines().next().unwrap_or("");
    let status_code = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|code| code.parse::<u16>().ok())
        .unwrap_or(0);
    if !(200..300).contains(&status_code) {
        return Err(InferenceError::Failed(format!(
            "loopback ollama returned HTTP {status_code}"
        )));
    }
    Ok(&raw[split_pos + 4..])
}

impl LlmEngine for OllamaLoopbackAdapter {
    fn model_id(&self) -> &str {
        &self.llm_model
    }

    #[tracing::instrument(skip(self, request), fields(model = %self.llm_model, prompt_chars = request.user_prompt.len()))]
    fn generate(&self, request: &LlmRequest) -> Result<LlmResponse, InferenceError> {
        let prompt = match &request.shorthand_anchor {
            Some(anchor) => format!(
                "Anchor: {}\n\nTranscript:\n{}",
                anchor.trim(),
                request.user_prompt
            ),
            None => request.user_prompt.clone(),
        };
        let payload = OllamaGenerateRequest {
            model: &self.llm_model,
            system: &request.system_prompt,
            prompt: &prompt,
            stream: false,
            options: OllamaOptions {
                num_predict: request.max_tokens.max(16),
            },
        };
        let body = serde_json::to_vec(&payload)
            .map_err(|err| InferenceError::Failed(format!("serialize generate request: {err}")))?;
        let resp_bytes = self.post_json("/api/generate", &body)?;
        let parsed: OllamaGenerateResponse = serde_json::from_slice(&resp_bytes)
            .map_err(|err| InferenceError::Failed(format!("parse ollama generate json: {err}")))?;
        Ok(LlmResponse {
            text: parsed.response.trim().to_owned(),
            model_id: parsed.model.unwrap_or_else(|| self.llm_model.clone()),
        })
    }
}

impl EmbeddingEngine for OllamaLoopbackAdapter {
    fn model_id(&self) -> &str {
        &self.embedding_model
    }

    fn dimension(&self) -> usize {
        self.embedding_dim
    }

    #[tracing::instrument(skip(self, text), fields(model = %self.embedding_model, chars = text.len()))]
    fn embed(&self, text: &str) -> Result<Vec<f32>, InferenceError> {
        let payload = OllamaEmbedRequest {
            model: &self.embedding_model,
            prompt: text,
        };
        let body = serde_json::to_vec(&payload)
            .map_err(|err| InferenceError::Failed(format!("serialize embed request: {err}")))?;
        let resp_bytes = self.post_json("/api/embeddings", &body)?;
        let parsed: OllamaEmbedResponse = serde_json::from_slice(&resp_bytes)
            .map_err(|err| InferenceError::Failed(format!("parse ollama embed json: {err}")))?;
        Ok(parsed.embedding)
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread;

    use khairn_domain::InferencePriority;

    use super::*;

    fn spawn_single_response_server(
        status_line: &str,
        json_body: &str,
    ) -> (String, thread::JoinHandle<()>) {
        let listener = match TcpListener::bind("127.0.0.1:0") {
            Ok(l) => l,
            Err(err) => panic!("bind loopback test server: {err}"),
        };
        let addr = match listener.local_addr() {
            Ok(a) => a,
            Err(err) => panic!("read local_addr: {err}"),
        };
        let response = format!(
            "HTTP/1.1 {status_line}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{json_body}",
            json_body.len()
        );
        let handle = thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buf = Vec::new();
                let _ = stream.read_to_end(&mut buf);
                let _ = stream.write_all(response.as_bytes());
                let _ = stream.flush();
            }
        });
        (format!("http://{addr}"), handle)
    }

    #[test]
    fn given_non_loopback_url_when_constructed_then_hard_rejects() {
        let res = OllamaLoopbackAdapter::new(
            "https://api.openai.com/v1",
            "gemma4:e4b",
            "embeddinggemma",
            384,
        );
        assert!(matches!(
            res,
            Err(InferenceError::NonLoopbackEndpointRejected(_))
        ));
    }

    #[test]
    fn given_loopback_ollama_generate_when_called_then_returns_model_response() {
        let (url, handle) = spawn_single_response_server(
            "200 OK",
            r#"{"response":"launch date — confirmed June 15","model":"gemma4:e4b"}"#,
        );
        let adapter = match OllamaLoopbackAdapter::new(&url, "gemma4:e4b", "embeddinggemma", 384) {
            Ok(a) => a,
            Err(err) => panic!("adapter init failed: {err}"),
        };
        let res = adapter.generate(&LlmRequest {
            priority: InferencePriority::P2Notes,
            system_prompt: "Expand shorthand.".to_owned(),
            user_prompt: "- launch date is June 15".to_owned(),
            shorthand_anchor: Some("launch date".to_owned()),
            max_tokens: 128,
        });
        let _ = handle.join();

        assert_eq!(
            res,
            Ok(LlmResponse {
                text: "launch date — confirmed June 15".to_owned(),
                model_id: "gemma4:e4b".to_owned(),
            })
        );
    }

    #[test]
    fn given_loopback_ollama_embeddings_when_called_then_returns_vector() {
        let (url, handle) =
            spawn_single_response_server("200 OK", r#"{"embedding":[0.1,0.2,0.3]}"#);
        let adapter = match OllamaLoopbackAdapter::new(&url, "gemma4:e4b", "embeddinggemma", 3) {
            Ok(a) => a,
            Err(err) => panic!("adapter init failed: {err}"),
        };
        let vec = adapter.embed("khairn offline notes");
        let _ = handle.join();
        assert_eq!(vec, Ok(vec![0.1, 0.2, 0.3]));
    }

    #[test]
    fn given_http_500_response_when_parsed_then_returns_failed_error() {
        let raw =
            b"HTTP/1.1 500 Internal Server Error\r\nContent-Length: 14\r\n\r\n{\"error\":\"no\"}";
        assert!(matches!(
            parse_http_json_body(raw),
            Err(InferenceError::Failed(_))
        ));
    }
}
