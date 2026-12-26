use std::net::IpAddr;

use khairn_domain::InferenceError;

/// Validates that an optional local HTTP inference server endpoint is strictly loopback
/// (`127.0.0.1`, `::1`, or a local `unix:///` socket path).
///
/// Enforces Khairn's Zero-Cloud Network Law (ADR-0003). Ambiguous hostnames such as
/// `localhost` are rejected in favor of explicit loopback IPs so DNS overrides or
/// `/etc/hosts` changes cannot accidentally exfiltrate meeting transcripts.
pub fn validate_loopback_endpoint(raw: &str) -> Result<String, InferenceError> {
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
        return Ok(trimmed.to_owned());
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

    let authority = after_scheme.split('/').next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') {
        return Err(InferenceError::InvalidEndpoint(format!(
            "invalid authority in endpoint: {trimmed}"
        )));
    }

    let host_part = if let Some(rest) = authority.strip_prefix('[') {
        let Some((ipv6_host, after_bracket)) = rest.split_once(']') else {
            return Err(InferenceError::InvalidEndpoint(format!(
                "unterminated IPv6 literal: {trimmed}"
            )));
        };
        if !after_bracket.is_empty() {
            validate_port(after_bracket, trimmed)?;
        }
        ipv6_host
    } else if let Some((host, port)) = authority.split_once(':') {
        validate_port(&format!(":{port}"), trimmed)?;
        host
    } else {
        authority
    };

    let parsed_ip: IpAddr = host_part
        .parse()
        .map_err(|_| InferenceError::NonLoopbackEndpointRejected(trimmed.to_owned()))?;

    if !parsed_ip.is_loopback() {
        return Err(InferenceError::NonLoopbackEndpointRejected(
            trimmed.to_owned(),
        ));
    }

    Ok(trimmed.to_owned())
}

fn validate_port(port_suffix: &str, raw: &str) -> Result<(), InferenceError> {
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
    Ok(())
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
