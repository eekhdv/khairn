use std::collections::HashMap;
use std::fmt;
use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

use khairn_domain::StorageError;

const SERVICE_NAME: &str = "dev.khairn.App";

/// Validates secret lookup keys strictly so values can never inject flags or paths.
pub fn validate_secret_key(key: &str) -> Result<(), StorageError> {
    if key.is_empty() || key.len() > 64 {
        return Err(StorageError::Io(
            "secret key must be between 1 and 64 characters".to_owned(),
        ));
    }
    if !key
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
    {
        return Err(StorageError::Io(
            "secret key may only contain ASCII letters, digits, '.', '_', or '-'".to_owned(),
        ));
    }
    Ok(())
}

/// Abstract secret storage backed by Linux Secret Service or an in-memory test double.
pub trait SecretStore: Send + Sync {
    fn store_secret(&self, key: &str, value: &str) -> Result<(), StorageError>;
    fn load_secret(&self, key: &str) -> Result<Option<String>, StorageError>;
    fn delete_secret(&self, key: &str) -> Result<(), StorageError>;
}

/// Linux Freedesktop Secret Service adapter invoking `secret-tool` with explicit argv
/// and piping secret values via stdin (never passed on the command line).
#[derive(Debug, Default, Clone)]
pub struct LinuxSecretServiceStore;

impl LinuxSecretServiceStore {
    pub fn new() -> Self {
        Self
    }

    pub fn is_available() -> bool {
        Command::new("secret-tool")
            .arg("--version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok()
    }
}

impl SecretStore for LinuxSecretServiceStore {
    fn store_secret(&self, key: &str, value: &str) -> Result<(), StorageError> {
        validate_secret_key(key)?;
        let label = format!("Khairn ({key})");
        let mut child = Command::new("secret-tool")
            .args([
                "store",
                "--label",
                &label,
                "service",
                SERVICE_NAME,
                "key",
                key,
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|err| StorageError::Io(format!("spawn secret-tool store: {err}")))?;

        if let Some(mut stdin) = child.stdin.take() {
            stdin
                .write_all(value.as_bytes())
                .map_err(|err| StorageError::Io(format!("write secret to stdin: {err}")))?;
        }

        let output = child
            .wait_with_output()
            .map_err(|err| StorageError::Io(format!("wait secret-tool store: {err}")))?;
        if !output.status.success() {
            return Err(StorageError::Io(format!(
                "secret-tool store failed: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            )));
        }
        Ok(())
    }

    fn load_secret(&self, key: &str) -> Result<Option<String>, StorageError> {
        validate_secret_key(key)?;
        let output = Command::new("secret-tool")
            .args(["lookup", "service", SERVICE_NAME, "key", key])
            .output()
            .map_err(|err| StorageError::Io(format!("spawn secret-tool lookup: {err}")))?;
        if !output.status.success() {
            return Ok(None);
        }
        let secret = String::from_utf8(output.stdout)
            .map_err(|err| StorageError::Io(format!("decode secret UTF-8: {err}")))?;
        Ok(Some(secret))
    }

    fn delete_secret(&self, key: &str) -> Result<(), StorageError> {
        validate_secret_key(key)?;
        let output = Command::new("secret-tool")
            .args(["clear", "service", SERVICE_NAME, "key", key])
            .output()
            .map_err(|err| StorageError::Io(format!("spawn secret-tool clear: {err}")))?;
        if !output.status.success() {
            return Err(StorageError::Io(format!(
                "secret-tool clear failed: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            )));
        }
        Ok(())
    }
}

/// Redacting in-memory secret store for offline unit/integration tests and headless CI.
#[derive(Clone, Default)]
pub struct InMemorySecretStore {
    entries: Arc<Mutex<HashMap<String, String>>>,
}

impl InMemorySecretStore {
    pub fn new() -> Self {
        Self::default()
    }
}

impl fmt::Debug for InMemorySecretStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let count = self.entries.lock().map(|g| g.len()).unwrap_or(0);
        f.debug_struct("InMemorySecretStore")
            .field("entry_count", &count)
            .field("values", &"<redacted>")
            .finish()
    }
}

impl SecretStore for InMemorySecretStore {
    fn store_secret(&self, key: &str, value: &str) -> Result<(), StorageError> {
        validate_secret_key(key)?;
        let mut guard = self
            .entries
            .lock()
            .map_err(|_| StorageError::Io("secret store mutex poisoned".to_owned()))?;
        guard.insert(key.to_owned(), value.to_owned());
        Ok(())
    }

    fn load_secret(&self, key: &str) -> Result<Option<String>, StorageError> {
        validate_secret_key(key)?;
        let guard = self
            .entries
            .lock()
            .map_err(|_| StorageError::Io("secret store mutex poisoned".to_owned()))?;
        Ok(guard.get(key).cloned())
    }

    fn delete_secret(&self, key: &str) -> Result<(), StorageError> {
        validate_secret_key(key)?;
        let mut guard = self
            .entries
            .lock()
            .map_err(|_| StorageError::Io("secret store mutex poisoned".to_owned()))?;
        guard.remove(key);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_invalid_secret_keys_when_validated_then_rejects() {
        for bad in ["", "../escape", "has space", "bad;cmd", "key/slash"] {
            assert!(
                validate_secret_key(bad).is_err(),
                "expected reject for {bad}"
            );
        }
        assert!(validate_secret_key("db_sqlcipher.key-1").is_ok());
    }

    #[test]
    fn given_in_memory_store_when_roundtripped_then_redacts_debug_output() {
        let store = InMemorySecretStore::new();
        let secret = "super-sensitive-passphrase-42";
        assert!(store.store_secret("db.key", secret).is_ok());
        assert_eq!(store.load_secret("db.key"), Ok(Some(secret.to_owned())));

        let dbg_str = format!("{store:?}");
        assert!(!dbg_str.contains(secret));
        assert!(dbg_str.contains("<redacted>"));

        assert!(store.delete_secret("db.key").is_ok());
        assert_eq!(store.load_secret("db.key"), Ok(None));
    }
}
