//! Where the reader's API key is kept: the macOS Keychain, and nowhere else.

use anyhow::Result;

pub trait Keys: Send + Sync {
    fn get(&self) -> Result<Option<String>>;
    /// `None` deletes the key.
    fn set(&self, key: Option<&str>) -> Result<()>;
}

/// `0` is the service name that the Keychain shows.
pub struct Keychain(pub String);

const ACCOUNT: &str = "Claude API key";

#[cfg(target_os = "macos")]
impl Keys for Keychain {
    fn get(&self) -> Result<Option<String>> {
        use security_framework::passwords::get_generic_password;
        match get_generic_password(&self.0, ACCOUNT) {
            Ok(bytes) => Ok(Some(String::from_utf8(bytes)?)),
            Err(e) if e.code() == NOT_FOUND => Ok(None),
            Err(e) => Err(anyhow::anyhow!("macOS did not give cho the key from the Keychain: {e}")),
        }
    }

    fn set(&self, key: Option<&str>) -> Result<()> {
        use security_framework::passwords::{delete_generic_password, set_generic_password};
        let done = match key {
            Some(key) => set_generic_password(&self.0, ACCOUNT, key.as_bytes()),
            None => delete_generic_password(&self.0, ACCOUNT),
        };
        match done {
            Err(e) if e.code() != NOT_FOUND => Err(anyhow::anyhow!("macOS did not let cho change the Keychain: {e}")),
            _ => Ok(()),
        }
    }
}

/// errSecItemNotFound
#[cfg(target_os = "macos")]
const NOT_FOUND: i32 = -25300;

#[cfg(not(target_os = "macos"))]
impl Keys for Keychain {
    fn get(&self) -> Result<Option<String>> {
        Ok(None)
    }

    fn set(&self, _: Option<&str>) -> Result<()> {
        anyhow::bail!("cho can keep a key only on a Mac")
    }
}

/// Forgets everything when it goes away. For tests.
#[derive(Default)]
pub struct InMemory(std::sync::Mutex<Option<String>>);

impl Keys for InMemory {
    fn get(&self) -> Result<Option<String>> {
        Ok(crate::provider::lock(&self.0).clone())
    }

    fn set(&self, key: Option<&str>) -> Result<()> {
        *crate::provider::lock(&self.0) = key.map(str::to_owned);
        Ok(())
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    /// Changes the Keychain of whoever runs it, so it runs only when asked for.
    #[test]
    #[ignore]
    fn keeps_a_key_in_the_keychain() {
        let keys = Keychain("cho automated test".into());
        keys.set(None).unwrap();
        assert_eq!(keys.get().unwrap(), None);
        for key in ["not-a-key", "not-a-key-either"] {
            keys.set(Some(key)).unwrap();
            assert_eq!(keys.get().unwrap().as_deref(), Some(key));
        }
        keys.set(None).unwrap();
        assert_eq!(keys.get().unwrap(), None);
    }
}
