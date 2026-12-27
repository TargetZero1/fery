use crate::error::{FeryError, Result};
use keyring::{Entry, Error as KeyringError};

pub struct KeychainStore;

impl KeychainStore {
    pub fn default_service() -> &'static str {
        "io.targetzero1.fery"
    }

    pub fn get_secret(service: &str, account: &str) -> Result<String> {
        let entry = make_entry(service, account)?;
        match entry.get_password() {
            Ok(secret) => Ok(secret),
            Err(KeyringError::NoEntry) => Err(FeryError::Auth(format!(
                "no keychain entry for service '{service}', account '{account}'"
            ))),
            Err(err) => Err(FeryError::Auth(format!(
                "keychain read failed for '{service}/{account}': {err}"
            ))),
        }
    }

    pub fn set_secret(service: &str, account: &str, secret: &str) -> Result<()> {
        let entry = make_entry(service, account)?;
        entry.set_password(secret).map_err(|err| {
            FeryError::Auth(format!(
                "keychain write failed for '{service}/{account}': {err}"
            ))
        })
    }

    pub fn delete_secret(service: &str, account: &str) -> Result<()> {
        let entry = make_entry(service, account)?;
        match entry.delete_credential() {
            Ok(()) | Err(KeyringError::NoEntry) => Ok(()),
            Err(err) => Err(FeryError::Auth(format!(
                "keychain delete failed for '{service}/{account}': {err}"
            ))),
        }
    }

    pub fn parse_key_pair(raw: &str) -> Option<(String, String)> {
        let (ak, sk) = raw.split_once(':')?;
        if ak.trim().is_empty() || sk.is_empty() {
            return None;
        }
        Some((ak.trim().to_string(), sk.to_string()))
    }
}

fn make_entry(service: &str, account: &str) -> Result<Entry> {
    if service.trim().is_empty() {
        return Err(FeryError::Auth("keychain service cannot be empty".into()));
    }
    if account.trim().is_empty() {
        return Err(FeryError::Auth("keychain account cannot be empty".into()));
    }
    Entry::new(service, account).map_err(|err| {
        FeryError::Auth(format!(
            "invalid keychain entry '{service}/{account}': {err}"
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_empty_service_or_account() {
        assert!(matches!(
            KeychainStore::get_secret("", "alice"),
            Err(FeryError::Auth(_))
        ));
        assert!(matches!(
            KeychainStore::set_secret("svc", "   ", "pw"),
            Err(FeryError::Auth(_))
        ));
        assert!(matches!(
            KeychainStore::delete_secret("", ""),
            Err(FeryError::Auth(_))
        ));
    }

    #[test]
    fn parses_s3_key_pair_from_keychain_value() {
        assert_eq!(
            KeychainStore::parse_key_pair("AKIA123:sec:ret"),
            Some(("AKIA123".to_string(), "sec:ret".to_string()))
        );
        assert_eq!(KeychainStore::parse_key_pair("no-colon"), None);
        assert_eq!(KeychainStore::parse_key_pair(":only-secret"), None);
        assert_eq!(KeychainStore::parse_key_pair("only-key:"), None);
    }
}
