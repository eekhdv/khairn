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

/// Formats an interactive `/usr/bin/security -i` command line safely for stdin piping,
/// keeping secret values out of process `argv`.
pub fn format_security_add_command(key: &str, value: &str) -> Result<String, StorageError> {
    validate_secret_key(key)?;
    if value.contains('\n') || value.contains('\r') || value.contains('\0') {
        return Err(StorageError::Io(
            "secret value must not contain newlines or null bytes".to_owned(),
        ));
    }
    let escaped = value.replace('\\', "\\\\").replace('"', "\\\"");
    Ok(format!(
        "add-generic-password -U -s {SERVICE_NAME} -a {key} -w \"{escaped}\"\n"
    ))
}

/// Abstract secret storage backed by OS keyring or an in-memory test double.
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

/// macOS Keychain adapter invoking `/usr/bin/security -i` via stdin so secret values
/// never appear in process arguments.
#[derive(Debug, Default, Clone)]
pub struct MacOsKeychainStore;

impl MacOsKeychainStore {
    pub fn new() -> Self {
        Self
    }

    pub fn is_available() -> bool {
        cfg!(target_os = "macos") && std::path::Path::new("/usr/bin/security").is_file()
    }
}

impl SecretStore for MacOsKeychainStore {
    fn store_secret(&self, key: &str, value: &str) -> Result<(), StorageError> {
        let cmd_line = format_security_add_command(key, value)?;
        let mut child = Command::new("/usr/bin/security")
            .arg("-i")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|err| StorageError::Io(format!("spawn security -i: {err}")))?;

        if let Some(mut stdin) = child.stdin.take() {
            stdin
                .write_all(cmd_line.as_bytes())
                .map_err(|err| StorageError::Io(format!("write security command: {err}")))?;
        }

        let output = child
            .wait_with_output()
            .map_err(|err| StorageError::Io(format!("wait security -i: {err}")))?;
        if !output.status.success() {
            return Err(StorageError::Io(format!(
                "security add-generic-password failed: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            )));
        }
        Ok(())
    }

    fn load_secret(&self, key: &str) -> Result<Option<String>, StorageError> {
        validate_secret_key(key)?;
        let output = Command::new("/usr/bin/security")
            .args(["find-generic-password", "-s", SERVICE_NAME, "-a", key, "-w"])
            .output()
            .map_err(|err| StorageError::Io(format!("spawn security lookup: {err}")))?;
        if !output.status.success() {
            return Ok(None);
        }
        let secret = String::from_utf8(output.stdout)
            .map_err(|err| StorageError::Io(format!("decode keychain secret UTF-8: {err}")))?;
        Ok(Some(secret.trim_end_matches(&['\n', '\r'][..]).to_owned()))
    }

    fn delete_secret(&self, key: &str) -> Result<(), StorageError> {
        validate_secret_key(key)?;
        let output = Command::new("/usr/bin/security")
            .args(["delete-generic-password", "-s", SERVICE_NAME, "-a", key])
            .output()
            .map_err(|err| StorageError::Io(format!("spawn security delete: {err}")))?;
        if !output.status.success() {
            return Err(StorageError::Io(format!(
                "security delete-generic-password failed: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            )));
        }
        Ok(())
    }
}

/// Returns the platform-native secret store with safe in-memory fallback.
pub fn default_secret_store() -> Box<dyn SecretStore> {
    if cfg!(target_os = "macos") && MacOsKeychainStore::is_available() {
        Box::new(MacOsKeychainStore::new())
    } else if cfg!(target_os = "linux") && LinuxSecretServiceStore::is_available() {
        Box::new(LinuxSecretServiceStore::new())
    } else {
        Box::new(InMemorySecretStore::new())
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
    fn given_security_add_command_when_formatted_then_escapes_quotes_and_rejects_newlines() {
        let ok = format_security_add_command("vault.key", "pa\"ss\\word");
        assert_eq!(
            ok,
            Ok(
                "add-generic-password -U -s dev.khairn.App -a vault.key -w \"pa\\\"ss\\\\word\"\n"
                    .to_owned()
            )
        );
        assert!(format_security_add_command("vault.key", "line1\nline2").is_err());
        assert!(format_security_add_command("bad key", "secret").is_err());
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
