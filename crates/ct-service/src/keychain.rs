//! The operating system's keychain, where the API keys are kept (ADR-0171): Windows Credential
//! Manager, the macOS Keychain, or on Linux the desktop's keyring (Secret Service). All keys are one
//! entry, so a system that asks before it opens an entry asks once. What the settings do with it,
//! and what happens where there is none, is in `settings.rs`.
//!
//! A keychain may wait for the person (a password prompt) or never answer, so it is only ever asked
//! on a thread of its own, for a limited time. No message here holds what an entry holds.

use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Duration;

use crate::settings::Settings;

/// The name the entry stands under in the keychain.
const SERVICE: &str = "OpenChainTrail";

/// What the person's system calls its keychain, as it reads inside a sentence.
pub const NAME: &str = if cfg!(windows) {
    "Windows Credential Manager"
} else if cfg!(target_os = "macos") {
    "the macOS Keychain"
} else {
    "your desktop's keyring"
};

/// How long a start waits for the keychain, and a page that finds it changed.
pub const SHORT_WAIT: Duration = Duration::from_secs(10);
/// How long an answer is waited for when the person asked: they may be typing a password.
pub const LONG_WAIT: Duration = Duration::from_secs(60);

/// Why the keychain was not read or written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeychainError {
    /// This computer has none that runs (a Linux without a desktop).
    Absent,
    /// There is one and it did not open: locked, refused by the person, or failing.
    Refused(String),
    /// It has not answered yet: the system may be showing its own question.
    Waiting,
}

impl std::fmt::Display for KeychainError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            KeychainError::Absent => write!(f, "it is not running"),
            KeychainError::Refused(why) => write!(f, "it did not open ({why})"),
            KeychainError::Waiting => write!(
                f,
                "it has not answered yet; your system may be asking for your permission or password"
            ),
        }
    }
}

type Answer<T> = std::result::Result<T, KeychainError>;

/// One entry per account name. The system's own ([`system`]), or a made-up one in tests.
pub trait Keychain: Send + Sync + std::fmt::Debug {
    /// What the entry holds, `None` where there is no entry.
    fn read(&self, account: &str) -> Answer<Option<Vec<u8>>>;
    fn write(&self, account: &str, secret: &[u8]) -> Answer<()>;
    /// Removes the entry; one that is not there is no error.
    fn remove(&self, account: &str) -> Answer<()>;
}

/// This computer's keychain. The programs a person runs ask for it; a service made in a test
/// folder has none ([`crate::ServiceConfig::keychain`]).
pub fn system() -> Option<Arc<dyn Keychain>> {
    #[cfg(any(windows, target_os = "macos", target_os = "linux"))]
    return Some(Arc::new(os::System));
    #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
    None
}

#[cfg(any(windows, target_os = "macos", target_os = "linux"))]
mod os {
    use super::{Answer, Keychain, KeychainError, SERVICE};
    use keyring_core::{Entry, Error, api::CredentialStoreApi};

    #[derive(Debug)]
    pub struct System;

    fn entry(account: &str) -> Answer<Entry> {
        #[cfg(target_os = "macos")]
        let (store, more) = (
            apple_native_keyring_store::keychain::Store::new(),
            std::collections::HashMap::new(),
        );
        // On this computer only: the default would copy it to every computer of a company's domain.
        #[cfg(windows)]
        let (store, more) = (
            windows_native_keyring_store::Store::new(),
            std::collections::HashMap::from([("persistence", "Local")]),
        );
        #[cfg(target_os = "linux")]
        let (store, more) = (
            // It fails only where no program offers the Secret Service in this session.
            zbus_secret_service_keyring_store::Store::new().map_err(|_| Error::NoDefaultStore),
            std::collections::HashMap::from([("label", "OpenChainTrail API keys")]),
        );
        store
            .and_then(|s| s.build(SERVICE, account, Some(&more)))
            .map_err(said)
    }

    /// The library's errors in our words. Those that carry what the entry holds
    /// (`BadEncoding`, `BadDataFormat`) print none of it.
    fn said(e: Error) -> KeychainError {
        match e {
            Error::NoDefaultStore => KeychainError::Absent,
            Error::NoStorageAccess(_) => {
                KeychainError::Refused("it is locked, or opening it was refused".into())
            }
            e => KeychainError::Refused(crate::error::short_reason(e)),
        }
    }

    impl Keychain for System {
        fn read(&self, account: &str) -> Answer<Option<Vec<u8>>> {
            match entry(account)?.get_secret() {
                Ok(secret) => Ok(Some(secret)),
                Err(Error::NoEntry) => Ok(None),
                Err(e) => Err(said(e)),
            }
        }

        fn write(&self, account: &str, secret: &[u8]) -> Answer<()> {
            entry(account)?.set_secret(secret).map_err(said)
        }

        fn remove(&self, account: &str) -> Answer<()> {
            match entry(account)?.delete_credential() {
                Ok(()) | Err(Error::NoEntry) => Ok(()),
                Err(e) => Err(said(e)),
            }
        }
    }
}

/// The keys as last read from the keychain, and which writing of them that was.
#[derive(Clone)]
struct Held {
    stamp: Option<u64>,
    keys: Answer<Settings>,
}

#[derive(Default)]
struct State {
    held: Option<Held>,
    reading: bool,
}

/// The API keys of one settings file in the keychain. They are read once and held: the settings
/// are asked for at every lookup, and a system may ask the person at every read. The settings file
/// states a stamp that changes with every writing, so what another window or the command line
/// changed is read again.
pub struct KeyRing {
    keychain: Arc<dyn Keychain>,
    account: String,
    state: Arc<(Mutex<State>, Condvar)>,
}

fn lock(state: &Mutex<State>) -> MutexGuard<'_, State> {
    state.lock().unwrap_or_else(|e| e.into_inner())
}

impl KeyRing {
    /// The keys that belong to the settings in `folder`: two data folders never share an entry.
    pub fn new(keychain: Arc<dyn Keychain>, folder: &std::path::Path) -> Self {
        KeyRing {
            keychain,
            account: format!("API keys for {}", folder.display()),
            state: Arc::default(),
        }
    }

    /// The keys held, read first where the stamp says they changed.
    pub fn keys(&self, stamp: Option<u64>) -> Answer<Settings> {
        if let Some(h) = &lock(&self.state.0).held
            && h.stamp == stamp
        {
            return h.keys.clone();
        }
        self.read(stamp, SHORT_WAIT)
    }

    /// The keys read from the keychain now. An answer that comes after `wait` is still held, for
    /// whoever asks next.
    pub fn read(&self, stamp: Option<u64>, wait: Duration) -> Answer<Settings> {
        let mut state = lock(&self.state.0);
        if !state.reading {
            state.reading = true;
            let (keychain, account) = (self.keychain.clone(), self.account.clone());
            let shared = self.state.clone();
            std::thread::spawn(move || {
                let keys = guarded(|| keychain.read(&account)).and_then(parse);
                let mut state = lock(&shared.0);
                state.held = Some(Held { stamp, keys });
                state.reading = false;
                shared.1.notify_all();
            });
        }
        let (mut state, late) = self
            .state
            .1
            .wait_timeout_while(state, wait, |s| s.reading)
            .unwrap_or_else(|e| e.into_inner());
        if late.timed_out() {
            let keys = Err(KeychainError::Waiting);
            state.held = Some(Held { stamp, keys });
        }
        match &state.held {
            Some(h) => h.keys.clone(),
            None => Err(KeychainError::Waiting),
        }
    }

    /// Keep these keys and no others; the entry goes when there are none. It is read back before it
    /// counts as written, because the settings file then forgets them.
    pub fn write(&self, keys: &Settings, stamp: Option<u64>) -> Answer<()> {
        let secret = keys.has_keys().then(|| serde_json::to_vec(keys));
        let secret = secret
            .transpose()
            .map_err(|e| KeychainError::Refused(e.to_string()))?;
        let (keychain, account) = (self.keychain.clone(), self.account.clone());
        let (tell, told) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let done = guarded(|| match &secret {
                None => keychain.remove(&account),
                Some(secret) => {
                    keychain.write(&account, secret)?;
                    if keychain.read(&account)?.as_ref() == Some(secret) {
                        Ok(())
                    } else {
                        Err(KeychainError::Refused(
                            "it did not give back what was put in".into(),
                        ))
                    }
                }
            });
            let _ = tell.send(done);
        });
        told.recv_timeout(LONG_WAIT)
            .unwrap_or(Err(KeychainError::Waiting))?;
        lock(&self.state.0).held = Some(Held {
            stamp,
            keys: Ok(keys.clone()),
        });
        Ok(())
    }
}

/// A fault in the system's library is a keychain that did not open, never a wait without end.
fn guarded<T>(ask: impl FnOnce() -> Answer<T>) -> Answer<T> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(ask))
        .unwrap_or_else(|_| Err(KeychainError::Refused("it failed".into())))
}

fn parse(secret: Option<Vec<u8>>) -> Answer<Settings> {
    let Some(secret) = secret else {
        return Ok(Settings::default());
    };
    // Never the parser's words: they may quote the text, which holds keys.
    serde_json::from_slice::<Settings>(&secret)
        .map(|s| s.only_keys())
        .map_err(|_| KeychainError::Refused("its OpenChainTrail entry cannot be read".into()))
}

/// A keychain in memory, for tests: it can be absent, locked or slow.
#[cfg(test)]
pub(crate) mod testing {
    use super::*;

    #[derive(Debug, Default)]
    pub struct Memory {
        pub entries: Mutex<std::collections::HashMap<String, Vec<u8>>>,
        pub fails: Mutex<Option<KeychainError>>,
        pub fails_to_write: Mutex<bool>,
        pub reads: std::sync::atomic::AtomicUsize,
    }

    impl Memory {
        pub fn fail(&self, with: Option<KeychainError>) {
            *self.fails.lock().unwrap() = with;
        }

        /// Everything it holds, as one text.
        pub fn text(&self) -> String {
            let entries = self.entries.lock().unwrap();
            entries
                .values()
                .map(|v| String::from_utf8_lossy(v).into_owned())
                .collect()
        }

        fn open(&self) -> Answer<()> {
            self.fails.lock().unwrap().clone().map_or(Ok(()), Err)
        }
    }

    impl Keychain for Memory {
        fn read(&self, account: &str) -> Answer<Option<Vec<u8>>> {
            self.reads.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            self.open()?;
            Ok(self.entries.lock().unwrap().get(account).cloned())
        }

        fn write(&self, account: &str, secret: &[u8]) -> Answer<()> {
            self.open()?;
            if *self.fails_to_write.lock().unwrap() {
                return Err(KeychainError::Refused("full".into()));
            }
            let mut entries = self.entries.lock().unwrap();
            entries.insert(account.into(), secret.to_vec());
            Ok(())
        }

        fn remove(&self, account: &str) -> Answer<()> {
            self.open()?;
            self.entries.lock().unwrap().remove(account);
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug)]
    struct Slow;
    impl Keychain for Slow {
        fn read(&self, _: &str) -> Answer<Option<Vec<u8>>> {
            std::thread::sleep(Duration::from_millis(300));
            Ok(Some(br#"{"infura_key":"i"}"#.to_vec()))
        }
        fn write(&self, _: &str, _: &[u8]) -> Answer<()> {
            panic!("a fault in the library")
        }
        fn remove(&self, _: &str) -> Answer<()> {
            Ok(())
        }
    }

    #[test]
    fn a_late_answer_is_not_waited_for_and_is_there_for_the_next_question() {
        let ring = KeyRing::new(Arc::new(Slow), "folder".as_ref());
        let first = ring.read(None, Duration::from_millis(20));
        assert_eq!(first.unwrap_err(), KeychainError::Waiting);
        // Said at once from then on, not waited for at every lookup.
        assert_eq!(ring.keys(None).unwrap_err(), KeychainError::Waiting);
        let next = ring.read(None, Duration::from_secs(20)).unwrap();
        assert_eq!(next.infura_key.as_deref(), Some("i"));
        assert!(ring.keys(None).is_ok());
        // A fault in the system's library is said, and does not take the program with it.
        assert!(ring.write(&next, Some(1)).is_err());
    }

    #[test]
    fn an_entry_that_cannot_be_read_never_shows_its_text() {
        let e = parse(Some(b"{\"alchemy_key\": SECRET".to_vec())).unwrap_err();
        assert!(!format!("{e} {e:?}").contains("SECRET"));
    }
}
