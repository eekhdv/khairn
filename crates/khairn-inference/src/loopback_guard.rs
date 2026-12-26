use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;

use khairn_domain::InferenceError;

/// Parsed and verified strictly-loopback inference transport target (ADR-0003).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoopbackTarget {
    Tcp { addr: SocketAddr, base_path: String },
    Unix { path: PathBuf },
}

/// Parses and validates an optional local inference server endpoint.
///
/// Enforces Khairn's Zero-Cloud Network Law: accepts only explicit loopback IP literals
/// (`127.0.0.1`, `::1`) over `http://` or absolute `unix:///` socket paths. Ambiguous
/// hostnames (including `localhost`) are rejected so DNS overrides or `/etc/hosts`
/// edits cannot redirect meeting transcripts off-device.
pub fn parse_loopback_target(raw: &str) -> Result<LoopbackTarget, InferenceError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(InferenceError::InvalidEndpoint(
            "endpoint must not be empty".to_owned(),
        ));
    }

    if let Some(socket_path) = trimmed.strip_prefix("unix://") {
        if !socket_path.starts_with('/') || socket_path.len() < 2 {
            return Err(InferenceError::InvalidEndpoint(format!(
                "unix socket path must be absolute: {trimmed}"
            )));
        }
        return Ok(LoopbackTarget::Unix {
            path: PathBuf::from(socket_path),
        });
    }

    let after_scheme = if let Some(rest) = trimmed.strip_prefix("http://") {
        rest
    } else if trimmed.starts_with("https://") {
        return Err(InferenceError::NonLoopbackEndpointRejected(
            trimmed.to_owned(),
        ));
    } else {
        return Err(InferenceError::InvalidEndpoint(format!(
            "unsupported scheme in endpoint: {trimmed}"
        )));
    };

    let (authority, base_path) = match after_scheme.split_once('/') {
        Some((auth, path_rest)) => {
            let trimmed_path = path_rest.trim_end_matches('/');
            if trimmed_path.is_empty() {
                (auth, String::new())
            } else {
                (auth, format!("/{trimmed_path}"))
            }
        }
        None => (after_scheme, String::new()),
    };

    if authority.is_empty() || authority.contains('@') {
        return Err(InferenceError::InvalidEndpoint(format!(
            "invalid authority in endpoint: {trimmed}"
        )));
    }

    let (host_part, port) = if let Some(rest) = authority.strip_prefix('[') {
        let Some((ipv6_host, after_bracket)) = rest.split_once(']') else {
            return Err(InferenceError::InvalidEndpoint(format!(
                "unterminated IPv6 literal: {trimmed}"
            )));
        };
        let port = if after_bracket.is_empty() {
            80
        } else {
            validate_port(after_bracket, trimmed)?
        };
        (ipv6_host, port)
    } else if let Some((host, port_str)) = authority.split_once(':') {
        let port = validate_port(&format!(":{port_str}"), trimmed)?;
        (host, port)
    } else {
        (authority, 80)
    };

    let parsed_ip: IpAddr = host_part
        .parse()
        .map_err(|_| InferenceError::NonLoopbackEndpointRejected(trimmed.to_owned()))?;

    if !parsed_ip.is_loopback() {
        return Err(InferenceError::NonLoopbackEndpointRejected(
            trimmed.to_owned(),
        ));
    }

    Ok(LoopbackTarget::Tcp {
        addr: SocketAddr::new(parsed_ip, port),
        base_path,
    })
}

/// Validates that an endpoint string is strictly loopback and returns the trimmed value.
pub fn validate_loopback_endpoint(raw: &str) -> Result<String, InferenceError> {
    let _target = parse_loopback_target(raw)?;
    Ok(raw.trim().to_owned())
}

fn validate_port(port_suffix: &str, raw: &str) -> Result<u16, InferenceError> {
    let Some(port_str) = port_suffix.strip_prefix(':') else {
        return Err(InferenceError::InvalidEndpoint(format!(
            "malformed port in endpoint: {raw}"
        )));
    };
    let port: u16 = port_str
        .parse()
        .map_err(|_| InferenceError::InvalidEndpoint(format!("invalid port in endpoint: {raw}")))?;
    if port == 0 {
        return Err(InferenceError::InvalidEndpoint(format!(
            "port must be non-zero: {raw}"
        )));
    }
    Ok(port)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_loopback_endpoints_when_validated_then_accepts_all_local_forms() {
        let allowed = [
            "http://127.0.0.1:11434",
            "http://127.0.0.1:11434/v1",
            "http://127.0.0.1",
            "http://[::1]:8080",
            "http://[::1]:11434/api/generate",
            "unix:///run/khairn/ollama.sock",
        ];
        for url in allowed {
            assert_eq!(validate_loopback_endpoint(url), Ok(url.to_owned()));
        }
        assert!(matches!(
            parse_loopback_target("http://127.0.0.1:11434/ollama/"),
            Ok(LoopbackTarget::Tcp { addr, base_path })
                if addr.port() == 11434 && base_path == "/ollama"
        ));
    }

    #[test]
    fn given_remote_or_wildcard_endpoints_when_validated_then_hard_rejects() {
        let rejected = [
            "https://api.openai.com/v1",
            "http://192.168.1.5:11434",
            "http://10.0.0.2:8080",
            "http://0.0.0.0:11434",
            "http://example.com:11434",
            "http://localhost:11434",
        ];
        for url in rejected {
            assert_eq!(
                validate_loopback_endpoint(url),
                Err(InferenceError::NonLoopbackEndpointRejected(url.to_owned()))
            );
        }
    }

    #[test]
    fn given_malformed_endpoints_when_validated_then_returns_invalid_endpoint() {
        assert!(matches!(
            validate_loopback_endpoint(""),
            Err(InferenceError::InvalidEndpoint(_))
        ));
        assert!(matches!(
            validate_loopback_endpoint("unix://relative.sock"),
            Err(InferenceError::InvalidEndpoint(_))
        ));
        assert!(matches!(
            validate_loopback_endpoint("http://127.0.0.1:99999"),
            Err(InferenceError::InvalidEndpoint(_))
        ));
    }
}
