//! Port of Test/SwitchableKms.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{PhpString, Thrown};

use crate::ciphertext::Ciphertext;
use crate::data_key::DataKey;
use crate::exception::Result;
use crate::kms::{
    DataKeyGeneratorInterface, DataKeyKms, DecrypterInterface, EncrypterInterface, KmsInterface,
};

/// `final class SwitchableKms`: a client that a test takes down, and that
/// counts what it is asked.
///
/// While it is up, each call goes to the client that it wraps. While it is
/// down, each call fails, by default as an SDK fails when its backend
/// cannot be reached. The calls are counted in both cases.
#[derive(Debug)]
pub struct SwitchableKms {
    inner: Arc<dyn DataKeyKms>,
    failure: Thrown,
    down: AtomicBool,
    asked: Mutex<Asked>,
}

#[derive(Debug, Default)]
struct Asked {
    calls: BTreeMap<&'static str, u64>,
    key_ids: Vec<PhpString>,
}

impl SwitchableKms {
    /// `SwitchableKms::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\KeyManagement\\Test\\SwitchableKms";

    /// `new SwitchableKms($inner)`: down, it throws a `RuntimeException`
    /// of PHP.
    pub fn new(inner: Arc<dyn DataKeyKms>) -> Self {
        Self::failing_with(
            inner,
            Thrown::new("RuntimeException", "The backend is down.", 0),
        )
    }

    /// `new SwitchableKms($inner, $failure)`.
    pub fn failing_with(inner: Arc<dyn DataKeyKms>, failure: Thrown) -> Self {
        Self {
            inner,
            failure,
            down: AtomicBool::new(false),
            asked: Mutex::default(),
        }
    }

    /// `$kms->down = $down`.
    pub fn set_down(&self, down: bool) {
        self.down.store(down, Ordering::Relaxed);
    }

    /// `$kms->down`.
    pub fn is_down(&self) -> bool {
        self.down.load(Ordering::Relaxed)
    }

    /// `$kms->calls`: the number of calls by the PHP name of the method
    /// (`generateDataKey`).
    pub fn calls(&self) -> BTreeMap<&'static str, u64> {
        self.asked().calls.clone()
    }

    /// `$kms->keyIds`: the key id of each `encrypt()`, `generateDataKey()`
    /// and `wrapDataKey()` call.
    pub fn key_ids(&self) -> Vec<PhpString> {
        self.asked().key_ids.clone()
    }

    fn asked(&self) -> MutexGuard<'_, Asked> {
        self.asked.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn up(&self, method: &'static str, key_id: Option<&[u8]>) -> Result<&dyn DataKeyKms> {
        {
            let mut asked = self.asked();
            asked.key_ids.extend(key_id.map(PhpString::from));
            *asked.calls.entry(method).or_default() += 1;
        }
        if self.is_down() {
            Err(self.failure.clone())
        } else {
            Ok(&*self.inner)
        }
    }
}

impl EncrypterInterface for SwitchableKms {
    fn encrypt(&self, key_id: &[u8], plaintext: &[u8], aad: &[u8]) -> Result<Ciphertext> {
        self.up("encrypt", Some(key_id))?
            .encrypt(key_id, plaintext, aad)
    }
}

impl DecrypterInterface for SwitchableKms {
    fn decrypt(&self, ciphertext: &Ciphertext, aad: &[u8]) -> Result<Vec<u8>> {
        self.up("decrypt", None)?.decrypt(ciphertext, aad)
    }
}

impl DataKeyGeneratorInterface for SwitchableKms {
    fn generate_data_key(&self, key_id: &[u8], length: i64, aad: &[u8]) -> Result<DataKey> {
        self.up("generateDataKey", Some(key_id))?
            .generate_data_key(key_id, length, aad)
    }

    fn wrap_data_key(&self, key_id: &[u8], data_key: &[u8], aad: &[u8]) -> Result<Ciphertext> {
        self.up("wrapDataKey", Some(key_id))?
            .wrap_data_key(key_id, data_key, aad)
    }

    fn unwrap_data_key(&self, wrapped: &Ciphertext, aad: &[u8]) -> Result<DataKey> {
        self.up("unwrapDataKey", None)?
            .unwrap_data_key(wrapped, aad)
    }
}

impl KmsInterface for SwitchableKms {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn data_key_kms(self: Arc<Self>) -> Option<Arc<dyn DataKeyKms>> {
        Some(self)
    }
}
