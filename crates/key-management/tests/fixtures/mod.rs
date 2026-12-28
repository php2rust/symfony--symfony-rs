//! The backends that the tests use, of Tests/Fixtures.
//!
//! Upstream: symfony/key-management Tests/Fixtures/CountingKms.php Tests/Fixtures/DerivedKeyKms.php Tests/Fixtures/EncryptOnlyKms.php Tests/Fixtures/TwoOperationsKms.php Tests/Fixtures/UnreachableKms.php Tests/Fixtures/WrongLengthDataKeyKms.php Tests/Fixtures/Bridge/RemoteKms.php

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value};
use php2rs_rustfony_key_management::container::KmsLocator;
use php2rs_rustfony_key_management::exception::{Result, decryption_failed, runtime};
use php2rs_rustfony_key_management::key_loader::InMemoryKeyLoader;
use php2rs_rustfony_key_management::local::OpenSslKms;
use php2rs_rustfony_key_management::test::{
    InMemoryDataKeyStore, InMemoryDataKeyStoreOptions, InMemoryKms,
};
use php2rs_rustfony_key_management::{
    Ciphertext, CompositeKms, DataKey, DataKeyGeneratorInterface, DataKeyHandle, DataKeyKms,
    DataKeyStoreInterface, DecrypterInterface, EncrypterInterface, KmsInterface,
    RewrappableDataKeyStoreInterface as _, StoredDataKey,
};

use crate::support::{plaintext, random};

/// `new InMemoryKms()`.
pub fn in_memory() -> Arc<InMemoryKms> {
    Arc::new(InMemoryKms::new().unwrap())
}

/// Counts the data keys that a backend unwraps.
#[derive(Debug)]
pub struct CountingKms {
    inner: Arc<dyn DataKeyGeneratorInterface>,
    unwrapped: AtomicU32,
}

impl CountingKms {
    pub fn new(inner: Arc<dyn DataKeyGeneratorInterface>) -> Self {
        Self {
            inner,
            unwrapped: AtomicU32::new(0),
        }
    }

    pub fn unwrapped(&self) -> u32 {
        self.unwrapped.load(Ordering::Relaxed)
    }
}

impl DataKeyGeneratorInterface for CountingKms {
    fn generate_data_key(&self, key_id: &[u8], length: i64, aad: &[u8]) -> Result<DataKey> {
        self.inner.generate_data_key(key_id, length, aad)
    }

    fn wrap_data_key(&self, key_id: &[u8], data_key: &[u8], aad: &[u8]) -> Result<Ciphertext> {
        self.inner.wrap_data_key(key_id, data_key, aad)
    }

    fn unwrap_data_key(&self, wrapped: &Ciphertext, aad: &[u8]) -> Result<DataKey> {
        self.unwrapped.fetch_add(1, Ordering::Relaxed);
        self.inner.unwrap_data_key(wrapped, aad)
    }
}

/// A backend whose master key derives: it refuses to work without a
/// context.
#[derive(Debug)]
pub struct DerivedKeyKms(InMemoryKms);

impl DerivedKeyKms {
    pub fn new() -> Self {
        Self(InMemoryKms::named("derived"))
    }
}

fn derive(aad: &[u8]) -> Result<&[u8]> {
    if aad.is_empty() {
        Err(runtime("missing 'context' for key derivation"))
    } else {
        Ok(aad)
    }
}

impl DataKeyGeneratorInterface for DerivedKeyKms {
    fn generate_data_key(&self, key_id: &[u8], length: i64, aad: &[u8]) -> Result<DataKey> {
        self.0.generate_data_key(key_id, length, derive(aad)?)
    }

    fn wrap_data_key(&self, key_id: &[u8], data_key: &[u8], aad: &[u8]) -> Result<Ciphertext> {
        self.0.wrap_data_key(key_id, data_key, derive(aad)?)
    }

    fn unwrap_data_key(&self, wrapped: &Ciphertext, aad: &[u8]) -> Result<DataKey> {
        self.0.unwrap_data_key(wrapped, derive(aad)?)
    }
}

/// A backend that generates no data keys.
#[derive(Debug)]
pub struct EncryptOnlyKms;

impl EncrypterInterface for EncryptOnlyKms {
    fn encrypt(&self, key_id: &[u8], plaintext: &[u8], _aad: &[u8]) -> Result<Ciphertext> {
        Ok(Ciphertext::new(plaintext, key_id))
    }
}

impl DecrypterInterface for EncryptOnlyKms {
    fn decrypt(&self, ciphertext: &Ciphertext, _aad: &[u8]) -> Result<Vec<u8>> {
        Ok(ciphertext.blob.as_bytes().to_vec())
    }
}

impl KmsInterface for EncryptOnlyKms {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\KeyManagement\\Tests\\Fixtures\\EncryptOnlyKms"
    }

    fn data_key_kms(self: Arc<Self>) -> Option<Arc<dyn DataKeyKms>> {
        None
    }
}

/// A backend in a `Bridge` namespace, as each shipped provider is.
#[derive(Debug)]
pub struct RemoteKms;

impl EncrypterInterface for RemoteKms {
    fn encrypt(&self, key_id: &[u8], plaintext: &[u8], _aad: &[u8]) -> Result<Ciphertext> {
        Ok(Ciphertext::new([b"remote/", plaintext].concat(), key_id))
    }
}

impl DecrypterInterface for RemoteKms {
    fn decrypt(&self, ciphertext: &Ciphertext, _aad: &[u8]) -> Result<Vec<u8>> {
        Ok(ciphertext.blob.as_bytes()[b"remote/".len()..].to_vec())
    }
}

impl KmsInterface for RemoteKms {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\KeyManagement\\Tests\\Fixtures\\Bridge\\RemoteKms"
    }

    fn data_key_kms(self: Arc<Self>) -> Option<Arc<dyn DataKeyKms>> {
        None
    }
}

/// A backend that wraps a data key and encrypts a payload with two
/// operations, as Azure Key Vault does. Each one reads only what its
/// counterpart wrote.
#[derive(Debug)]
pub struct TwoOperationsKms(pub Arc<InMemoryKms>);

fn strip(operation: &[u8], ciphertext: &Ciphertext) -> Result<Ciphertext> {
    let blob = ciphertext
        .blob
        .as_bytes()
        .strip_prefix(operation)
        .ok_or_else(|| decryption_failed(None))?;
    Ok(Ciphertext::new(blob, ciphertext.key_id.clone()))
}

impl TwoOperationsKms {
    fn prefixed(
        &self,
        operation: &[u8],
        key_id: &[u8],
        plaintext: &[u8],
        aad: &[u8],
    ) -> Result<Ciphertext> {
        let blob = self.0.encrypt(key_id, plaintext, aad)?.blob;
        Ok(Ciphertext::new(
            [operation, blob.as_bytes()].concat(),
            key_id,
        ))
    }
}

impl EncrypterInterface for TwoOperationsKms {
    fn encrypt(&self, key_id: &[u8], plaintext: &[u8], aad: &[u8]) -> Result<Ciphertext> {
        self.prefixed(b"encrypt:", key_id, plaintext, aad)
    }
}

impl DecrypterInterface for TwoOperationsKms {
    fn decrypt(&self, ciphertext: &Ciphertext, aad: &[u8]) -> Result<Vec<u8>> {
        self.0.decrypt(&strip(b"encrypt:", ciphertext)?, aad)
    }
}

impl DataKeyGeneratorInterface for TwoOperationsKms {
    fn generate_data_key(&self, key_id: &[u8], length: i64, aad: &[u8]) -> Result<DataKey> {
        self.0
            .generate_data_key(key_id, length, aad)?
            .use_key(|plaintext| {
                Ok(DataKey::new(
                    plaintext,
                    self.wrap_data_key(key_id, plaintext, aad)?,
                ))
            })
    }

    fn wrap_data_key(&self, key_id: &[u8], data_key: &[u8], aad: &[u8]) -> Result<Ciphertext> {
        self.prefixed(b"wrap:", key_id, data_key, aad)
    }

    fn unwrap_data_key(&self, wrapped: &Ciphertext, aad: &[u8]) -> Result<DataKey> {
        self.0.unwrap_data_key(&strip(b"wrap:", wrapped)?, aad)
    }
}

impl KmsInterface for TwoOperationsKms {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\KeyManagement\\Tests\\Fixtures\\TwoOperationsKms"
    }

    fn data_key_kms(self: Arc<Self>) -> Option<Arc<dyn DataKeyKms>> {
        Some(self)
    }
}

/// A backend that is down for each call.
#[derive(Debug)]
pub struct UnreachableKms(Thrown);

impl UnreachableKms {
    /// `new UnreachableKms()`.
    pub fn new() -> Self {
        Self(Thrown::new("RuntimeException", "The backend is down.", 0))
    }

    /// `new UnreachableKms($failure)`.
    pub fn failing_with(failure: Thrown) -> Self {
        Self(failure)
    }
}

impl EncrypterInterface for UnreachableKms {
    fn encrypt(&self, _key_id: &[u8], _plaintext: &[u8], _aad: &[u8]) -> Result<Ciphertext> {
        Err(self.0.clone())
    }
}

impl DecrypterInterface for UnreachableKms {
    fn decrypt(&self, _ciphertext: &Ciphertext, _aad: &[u8]) -> Result<Vec<u8>> {
        Err(self.0.clone())
    }
}

impl DataKeyGeneratorInterface for UnreachableKms {
    fn generate_data_key(&self, _key_id: &[u8], _length: i64, _aad: &[u8]) -> Result<DataKey> {
        Err(self.0.clone())
    }

    fn wrap_data_key(&self, _key_id: &[u8], _data_key: &[u8], _aad: &[u8]) -> Result<Ciphertext> {
        Err(self.0.clone())
    }

    fn unwrap_data_key(&self, _wrapped: &Ciphertext, _aad: &[u8]) -> Result<DataKey> {
        Err(self.0.clone())
    }
}

impl KmsInterface for UnreachableKms {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\KeyManagement\\Tests\\Fixtures\\UnreachableKms"
    }

    fn data_key_kms(self: Arc<Self>) -> Option<Arc<dyn DataKeyKms>> {
        Some(self)
    }
}

/// A backend that gives data keys of its own length, not of the length
/// that it is asked for.
#[derive(Debug)]
pub struct WrongLengthDataKeyKms {
    pub length: usize,
    /// The backend whose wrappings are read.
    pub kms: Arc<InMemoryKms>,
}

impl DataKeyGeneratorInterface for WrongLengthDataKeyKms {
    fn generate_data_key(&self, key_id: &[u8], _length: i64, aad: &[u8]) -> Result<DataKey> {
        self.kms
            .generate_data_key(key_id, i64::try_from(self.length).unwrap(), aad)
    }

    fn wrap_data_key(&self, key_id: &[u8], data_key: &[u8], aad: &[u8]) -> Result<Ciphertext> {
        self.kms.wrap_data_key(key_id, data_key, aad)
    }

    fn unwrap_data_key(&self, wrapped: &Ciphertext, aad: &[u8]) -> Result<DataKey> {
        let mut key = plaintext(&self.kms.unwrap_data_key(wrapped, aad)?)?;
        key.resize(self.length, 0);
        Ok(DataKey::new(key, wrapped.clone()))
    }
}

/// `new OpenSslKms(new InMemoryKeyLoader([$keyId => random_bytes(32)]))`.
pub fn open_ssl(key_id: &str) -> Arc<OpenSslKms> {
    let keys = InMemoryKeyLoader::new([(key_id, random(32))]);
    Arc::new(OpenSslKms::new(Arc::new(keys)))
}

pub type Client<'a> = (&'a str, Arc<dyn KmsInterface>);
pub type Generator<'a> = (&'a str, Arc<dyn DataKeyGeneratorInterface>);

/// `new ServiceLocator($clients)`.
pub fn locator<const N: usize>(clients: [Client<'_>; N]) -> Arc<KmsLocator> {
    Arc::new(KmsLocator::new(clients))
}

/// `new CompositeKms($clients, $members)`: each member has a master key or
/// null.
pub fn composite<const N: usize>(
    clients: [Client<'_>; N],
    members: &[(&str, Option<&str>)],
) -> CompositeKms {
    composite_with(clients, members, &[])
}

/// `new CompositeKms($clients, $members, $retired)`.
pub fn composite_with<const N: usize>(
    clients: [Client<'_>; N],
    members: &[(&str, Option<&str>)],
    retired: &[&str],
) -> CompositeKms {
    let retired = retired.iter().map(|name| Value::string(*name));
    CompositeKms::new(
        locator(clients),
        &member_map(members),
        &PhpArray::list(retired),
        None,
    )
    .unwrap()
}

/// The members of a composite client as PHP has them.
pub fn member_map(members: &[(&str, Option<&str>)]) -> PhpArray {
    let value = |key: Option<&str>| key.map_or(Value::Null, Value::string);
    PhpArray::from_iter(members.iter().map(|(name, key)| (*name, value(*key))))
}

/// `new InMemoryDataKeyStore($clients, $client)`; no clients for the
/// default one.
pub fn store<const N: usize>(clients: [Generator<'_>; N], client: &str) -> InMemoryDataKeyStore {
    InMemoryDataKeyStore::new(store_options(clients, client)).unwrap()
}

pub fn store_options<const N: usize>(
    clients: [Generator<'_>; N],
    client: &str,
) -> InMemoryDataKeyStoreOptions {
    InMemoryDataKeyStoreOptions {
        clients: clients
            .into_iter()
            .map(|(name, kms)| (name.into(), kms))
            .collect(),
        client: client.into(),
        ..InMemoryDataKeyStoreOptions::default()
    }
}

/// `new InMemoryDataKeyStore()`.
pub fn default_store() -> InMemoryDataKeyStore {
    store([], "default")
}

/// The row of `$store->all()` with a reference.
pub fn row_of(store: &InMemoryDataKeyStore, reference: &PhpString) -> StoredDataKey {
    let rows = store.all(None).unwrap();
    rows.into_iter()
        .find(|row| row.reference == *reference)
        .unwrap()
}

/// `iterator_to_array($store->all())[0]`.
pub fn first_row(store: &InMemoryDataKeyStore) -> StoredDataKey {
    store.all(None).unwrap().remove(0)
}

/// A store that gives one data key for each scope and each reference.
#[derive(Debug)]
pub struct FixedKeyStore {
    pub reference: &'static str,
    pub key: Vec<u8>,
}

impl FixedKeyStore {
    fn handle(&self, reference: &[u8]) -> Result<Arc<DataKeyHandle>> {
        let data_key = DataKey::new(self.key.clone(), Ciphertext::new("wrapped", "app"));
        DataKeyHandle::new(reference, &data_key).map(Arc::new)
    }
}

impl DataKeyStoreInterface for FixedKeyStore {
    fn class(&self) -> &'static str {
        "FixedKeyStore"
    }

    fn current(&self, _scope: &[u8]) -> Result<Arc<DataKeyHandle>> {
        self.handle(self.reference.as_bytes())
    }

    fn get(&self, reference: &[u8]) -> Result<Arc<DataKeyHandle>> {
        self.handle(reference)
    }
}

/// A client whose calls go to another one, which a test can replace.
#[derive(Debug)]
pub struct ReplaceableKms(Mutex<Arc<dyn DataKeyKms>>);

impl ReplaceableKms {
    pub fn new(members: CompositeKms) -> Arc<Self> {
        Arc::new(Self(Mutex::new(Arc::new(members))))
    }

    pub fn replace(&self, members: CompositeKms) {
        *self.0.lock().unwrap() = Arc::new(members);
    }

    fn inner(&self) -> Arc<dyn DataKeyKms> {
        Arc::clone(&self.0.lock().unwrap())
    }
}

impl EncrypterInterface for ReplaceableKms {
    fn encrypt(&self, key_id: &[u8], plaintext: &[u8], aad: &[u8]) -> Result<Ciphertext> {
        self.inner().encrypt(key_id, plaintext, aad)
    }
}

impl DecrypterInterface for ReplaceableKms {
    fn decrypt(&self, ciphertext: &Ciphertext, aad: &[u8]) -> Result<Vec<u8>> {
        self.inner().decrypt(ciphertext, aad)
    }
}

impl DataKeyGeneratorInterface for ReplaceableKms {
    fn generate_data_key(&self, key_id: &[u8], length: i64, aad: &[u8]) -> Result<DataKey> {
        self.inner().generate_data_key(key_id, length, aad)
    }

    fn wrap_data_key(&self, key_id: &[u8], data_key: &[u8], aad: &[u8]) -> Result<Ciphertext> {
        self.inner().wrap_data_key(key_id, data_key, aad)
    }

    fn unwrap_data_key(&self, wrapped: &Ciphertext, aad: &[u8]) -> Result<DataKey> {
        self.inner().unwrap_data_key(wrapped, aad)
    }
}

impl KmsInterface for ReplaceableKms {
    fn class(&self) -> &'static str {
        "ReplaceableKms"
    }

    fn data_key_kms(self: Arc<Self>) -> Option<Arc<dyn DataKeyKms>> {
        Some(self)
    }
}
