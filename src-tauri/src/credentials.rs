//! Secrets go to Windows Credential Manager and nowhere else.
//!
//! The refresh path does not call this module. A provider cannot accidentally
//! spend quota with a stored token, because the token is not on that path.
//!
//! The service name shown in Credential Manager is "Leeway". The user name
//! is the account id. The secret itself is whatever the user pasted: a session
//! token, an API key, or a note to their future importer.

pub const SERVICE: &str = "Leeway";

#[cfg(windows)]
pub fn store_secret(account_id: &str, secret: &str) -> Result<(), String> {
    let entry = keyring::Entry::new(SERVICE, account_id).map_err(|err| err.to_string())?;
    entry.set_password(secret).map_err(|err| err.to_string())
}

#[cfg(windows)]
pub fn delete_secret(account_id: &str) -> Result<(), String> {
    let entry = keyring::Entry::new(SERVICE, account_id).map_err(|err| err.to_string())?;
    match entry.delete_credential() {
        Ok(()) => Ok(()),
        Err(keyring::Error::NoEntry) => Ok(()),
        Err(err) => Err(err.to_string()),
    }
}

#[cfg(not(windows))]
pub fn store_secret(_account_id: &str, _secret: &str) -> Result<(), String> {
    Err("Credential storage is implemented for Windows Credential Manager.".into())
}

#[cfg(not(windows))]
pub fn delete_secret(_account_id: &str) -> Result<(), String> {
    Ok(())
}
