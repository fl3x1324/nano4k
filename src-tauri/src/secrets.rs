//! API key storage. The app uses the OS keychain; tests use `MemoryStore`.

use std::sync::Mutex;

use crate::error::{AppError, AppResult};

pub const ENV_VAR: &str = "GEMINI_API_KEY";

pub trait SecretStore: Send + Sync {
    fn get(&self) -> AppResult<Option<String>>;
    fn set(&self, value: &str) -> AppResult<()>;
    fn clear(&self) -> AppResult<()>;
}

pub struct KeyringStore {
    service: String,
    user: String,
}

impl KeyringStore {
    pub fn new(service: &str, user: &str) -> Self {
        Self {
            service: service.into(),
            user: user.into(),
        }
    }

    fn entry(&self) -> AppResult<keyring::Entry> {
        keyring::Entry::new(&self.service, &self.user).map_err(|e| AppError::Secret(e.to_string()))
    }
}

impl SecretStore for KeyringStore {
    fn get(&self) -> AppResult<Option<String>> {
        match self.entry()?.get_password() {
            Ok(v) => Ok(Some(v)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(AppError::Secret(e.to_string())),
        }
    }

    fn set(&self, value: &str) -> AppResult<()> {
        self.entry()?
            .set_password(value)
            .map_err(|e| AppError::Secret(e.to_string()))
    }

    fn clear(&self) -> AppResult<()> {
        match self.entry()?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(AppError::Secret(e.to_string())),
        }
    }
}

#[derive(Default)]
pub struct MemoryStore(Mutex<Option<String>>);

impl SecretStore for MemoryStore {
    fn get(&self) -> AppResult<Option<String>> {
        Ok(self.0.lock().unwrap().clone())
    }
    fn set(&self, value: &str) -> AppResult<()> {
        *self.0.lock().unwrap() = Some(value.to_string());
        Ok(())
    }
    fn clear(&self) -> AppResult<()> {
        *self.0.lock().unwrap() = None;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum KeySource {
    Keychain,
    Env,
}

/// Keychain first, then the environment variable. Keychain errors fall through
/// to the env var so a broken secret service doesn't lock the user out.
pub fn resolve_key(store: &dyn SecretStore, env: Option<String>) -> AppResult<(String, KeySource)> {
    let stored = store.get();
    if let Ok(Some(k)) = &stored {
        if !k.trim().is_empty() {
            return Ok((k.trim().to_string(), KeySource::Keychain));
        }
    }
    if let Some(k) = env.filter(|k| !k.trim().is_empty()) {
        return Ok((k.trim().to_string(), KeySource::Env));
    }
    match stored {
        Err(e) => Err(e),
        _ => Err(AppError::MissingApiKey),
    }
}

/// Validate before saving: Gemini keys are opaque, but whitespace or a
/// pasted `GEMINI_API_KEY=...` line is a common mistake.
pub fn normalize_key(raw: &str) -> AppResult<String> {
    let k = raw.trim();
    let k = k.strip_prefix(&format!("{ENV_VAR}=")).unwrap_or(k).trim();
    let k = k.trim_matches(|c| c == '"' || c == '\'');
    if k.len() < 20 || k.chars().any(|c| c.is_whitespace()) {
        return Err(AppError::InvalidRequest(
            "That doesn't look like a Gemini API key.".into(),
        ));
    }
    Ok(k.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Broken;
    impl SecretStore for Broken {
        fn get(&self) -> AppResult<Option<String>> {
            Err(AppError::Secret("no secret service".into()))
        }
        fn set(&self, _: &str) -> AppResult<()> {
            Err(AppError::Secret("no secret service".into()))
        }
        fn clear(&self) -> AppResult<()> {
            Ok(())
        }
    }

    #[test]
    fn keychain_wins_over_env() {
        let s = MemoryStore::default();
        s.set("stored-key-0123456789abc").unwrap();
        let (k, src) = resolve_key(&s, Some("env-key".into())).unwrap();
        assert_eq!(
            (k.as_str(), src),
            ("stored-key-0123456789abc", KeySource::Keychain)
        );
    }

    #[test]
    fn env_fallback_and_missing() {
        let s = MemoryStore::default();
        assert_eq!(
            resolve_key(&s, Some("envkey".into())).unwrap().1,
            KeySource::Env
        );
        assert_eq!(resolve_key(&s, None).unwrap_err().kind(), "missing_api_key");
        assert_eq!(
            resolve_key(&s, Some("  ".into())).unwrap_err().kind(),
            "missing_api_key"
        );
    }

    #[test]
    fn broken_keychain_falls_back_to_env_or_reports() {
        assert_eq!(
            resolve_key(&Broken, Some("envkey".into())).unwrap().1,
            KeySource::Env
        );
        assert_eq!(resolve_key(&Broken, None).unwrap_err().kind(), "secret");
    }

    #[test]
    fn normalize() {
        assert_eq!(
            normalize_key("  GEMINI_API_KEY=\"AIzaSyA-abcdefghijklmnop\"\n").unwrap(),
            "AIzaSyA-abcdefghijklmnop"
        );
        assert!(normalize_key("short").is_err());
        assert!(normalize_key("has space in the middle of key").is_err());
    }
}
