//! Port of Symfony\Component\KeyManagement\Debug\*.php (feature
//! `data-collector`): decorators that report each call to a
//! [`KeyManagementDataCollector`].
//!
//! PHP finds the code that made a call in the stack trace. Here the
//! compiler gives the place of a call to a decorator, but not of one
//! through a trait object: such a call has the place of the outermost
//! decorator's call that contains it, if any, else none.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/key-management Debug/TraceableDataKeyGenerator.php Debug/TraceableDataKeyStore.php Debug/TraceableEnvelopeEncrypter.php Debug/TraceableKms.php Debug/TracesCalls.php

use std::cell::Cell;
use std::panic::Location;
use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpString;

use crate::ciphertext::Ciphertext;
use crate::data_collector::{Call, Caller, KeyManagementDataCollector, Layer};
use crate::data_key::{DataKey, DataKeyHandle};
use crate::data_key_store::DataKeyStoreInterface;
use crate::envelope::Envelope;
use crate::envelope_encrypter::{
    EnvelopeCrypter, EnvelopeDecrypterInterface, EnvelopeEncrypterInterface,
};
use crate::exception::Result;
use crate::kms::{
    DataKeyGeneratorInterface, DataKeyKms, DecrypterInterface, EncrypterInterface, KmsInterface,
};

type Site = &'static Location<'static>;

thread_local! {
    /// The place of the outermost traced call in progress, or nothing when
    /// none is in progress.
    static OUTERMOST: Cell<Option<Site>> = const { Cell::new(None) };
}

/// The outermost call in progress, which ends when this value is dropped.
struct Outermost;

impl Outermost {
    fn enter(site: Site) -> (Site, Option<Self>) {
        OUTERMOST.get().map_or_else(
            || {
                OUTERMOST.set(Some(site));
                (site, Some(Self))
            },
            |outermost| (outermost, None),
        )
    }
}

impl Drop for Outermost {
    fn drop(&mut self) {
        OUTERMOST.set(None);
    }
}

/// `caller()`. A place in this file is the one that a call through a trait
/// object has.
fn caller_of(site: Site) -> Option<Caller> {
    let file = site.file();
    (file != file!()).then(|| Caller {
        name: file.rsplit(['/', '\\']).next().unwrap_or(file).to_owned(),
        file: file.to_owned(),
        line: site.line(),
    })
}

/// `trait TracesCalls`.
#[derive(Debug, Clone)]
struct Tracer {
    collector: KeyManagementDataCollector,
    service: PhpString,
    backend: String,
}

impl Tracer {
    fn trace<T>(
        &self,
        layer: Layer,
        operation: &'static str,
        site: Site,
        run: impl FnOnce(&mut Call) -> Result<T>,
    ) -> Result<T> {
        let (site, _outermost) = Outermost::enter(site);
        let start = self.collector.enter();
        let mut call = Call {
            layer,
            operation,
            service: self.service.clone(),
            backend: Some(self.backend.clone()),
            key: None,
            reference: None,
            stored: false,
            aad: false,
            bytes_in: None,
            bytes_out: None,
            start,
            time: 0.0,
            error: None,
            caller: caller_of(site),
        };
        let result = run(&mut call);
        call.error = result.as_ref().err().cloned();
        call.time = php2rs_compatibility_tools::value::clock::microtime() - start;
        self.collector.collect_call(&call);
        result
    }
}

/// `class TraceableKms`: reports each call to a KMS client.
///
/// A decorator must not claim that a client generates data keys when it
/// does not. [`KmsInterface::data_key_kms`] gives the decorator with that
/// capability ([`TraceableDataKeyGenerator`]) only when the client has it.
#[derive(Debug, Clone)]
pub struct TraceableKms {
    kms: Arc<dyn KmsInterface>,
    generator: Option<Arc<dyn DataKeyKms>>,
    tracer: Tracer,
}

/// `final class TraceableDataKeyGenerator`: a [`TraceableKms`] of a client
/// that generates data keys.
#[derive(Debug, Clone)]
pub struct TraceableDataKeyGenerator {
    generator: Arc<dyn DataKeyKms>,
    traceable: TraceableKms,
}

impl TraceableKms {
    /// `TraceableKms::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\KeyManagement\\Debug\\TraceableKms";

    /// `TraceableKms::wrap($kms, $collector, $name)`.
    pub fn wrap(
        kms: Arc<dyn KmsInterface>,
        collector: &KeyManagementDataCollector,
        name: impl Into<PhpString>,
    ) -> Self {
        Self {
            generator: Arc::clone(&kms).data_key_kms(),
            tracer: Tracer {
                collector: collector.clone(),
                service: name.into(),
                backend: kms.class().to_owned(),
            },
            kms,
        }
    }

    /// `getKms()`: the decorated client.
    pub fn get_kms(&self) -> &Arc<dyn KmsInterface> {
        &self.kms
    }

    /// The decorator that also generates data keys, when the client does.
    pub fn generator(&self) -> Option<TraceableDataKeyGenerator> {
        Some(TraceableDataKeyGenerator {
            generator: Arc::clone(self.generator.as_ref()?),
            traceable: self.clone(),
        })
    }
}

impl EncrypterInterface for TraceableKms {
    #[track_caller]
    fn encrypt(&self, key_id: &[u8], plaintext: &[u8], aad: &[u8]) -> Result<Ciphertext> {
        self.tracer
            .trace(Layer::Kms, "encrypt", Location::caller(), |call| {
                call.key = Some(PhpString::from(key_id));
                call.aad = !aad.is_empty();
                call.bytes_in = Some(plaintext.len());
                let ciphertext = self.kms.encrypt(key_id, plaintext, aad)?;
                call.bytes_out = Some(ciphertext.blob.len());
                Ok(ciphertext)
            })
    }
}

impl DecrypterInterface for TraceableKms {
    #[track_caller]
    fn decrypt(&self, ciphertext: &Ciphertext, aad: &[u8]) -> Result<Vec<u8>> {
        self.tracer
            .trace(Layer::Kms, "decrypt", Location::caller(), |call| {
                call.key = Some(ciphertext.key_id.clone());
                call.aad = !aad.is_empty();
                call.bytes_in = Some(ciphertext.blob.len());
                let plaintext = self.kms.decrypt(ciphertext, aad)?;
                call.bytes_out = Some(plaintext.len());
                Ok(plaintext)
            })
    }
}

impl KmsInterface for TraceableKms {
    fn class(&self) -> &str {
        if self.generator.is_some() {
            TraceableDataKeyGenerator::CLASS
        } else {
            Self::CLASS
        }
    }

    fn data_key_kms(self: Arc<Self>) -> Option<Arc<dyn DataKeyKms>> {
        Some(Arc::new(self.generator()?))
    }

    fn traced_kms(&self) -> Option<Arc<dyn KmsInterface>> {
        Some(Arc::clone(&self.kms))
    }
}

impl TraceableDataKeyGenerator {
    /// `TraceableDataKeyGenerator::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\KeyManagement\\Debug\\TraceableDataKeyGenerator";
}

impl EncrypterInterface for TraceableDataKeyGenerator {
    #[track_caller]
    fn encrypt(&self, key_id: &[u8], plaintext: &[u8], aad: &[u8]) -> Result<Ciphertext> {
        self.traceable.encrypt(key_id, plaintext, aad)
    }
}

impl DecrypterInterface for TraceableDataKeyGenerator {
    #[track_caller]
    fn decrypt(&self, ciphertext: &Ciphertext, aad: &[u8]) -> Result<Vec<u8>> {
        self.traceable.decrypt(ciphertext, aad)
    }
}

impl DataKeyGeneratorInterface for TraceableDataKeyGenerator {
    #[track_caller]
    fn generate_data_key(&self, key_id: &[u8], length: i64, aad: &[u8]) -> Result<DataKey> {
        self.traceable.tracer.trace(
            Layer::Kms,
            "generate_data_key",
            Location::caller(),
            |call| {
                call.key = Some(PhpString::from(key_id));
                call.aad = !aad.is_empty();
                let data_key = self.generator.generate_data_key(key_id, length, aad)?;
                call.bytes_out = Some(data_key.wrapped.blob.len());
                Ok(data_key)
            },
        )
    }

    #[track_caller]
    fn wrap_data_key(&self, key_id: &[u8], data_key: &[u8], aad: &[u8]) -> Result<Ciphertext> {
        self.traceable
            .tracer
            .trace(Layer::Kms, "wrap_data_key", Location::caller(), |call| {
                call.key = Some(PhpString::from(key_id));
                call.aad = !aad.is_empty();
                call.bytes_in = Some(data_key.len());
                let wrapped = self.generator.wrap_data_key(key_id, data_key, aad)?;
                call.bytes_out = Some(wrapped.blob.len());
                Ok(wrapped)
            })
    }

    #[track_caller]
    fn unwrap_data_key(&self, wrapped: &Ciphertext, aad: &[u8]) -> Result<DataKey> {
        self.traceable
            .tracer
            .trace(Layer::Kms, "unwrap_data_key", Location::caller(), |call| {
                call.key = Some(wrapped.key_id.clone());
                call.aad = !aad.is_empty();
                call.bytes_in = Some(wrapped.blob.len());
                self.generator.unwrap_data_key(wrapped, aad)
            })
    }
}

impl KmsInterface for TraceableDataKeyGenerator {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn data_key_kms(self: Arc<Self>) -> Option<Arc<dyn DataKeyKms>> {
        Some(self)
    }

    fn traced_kms(&self) -> Option<Arc<dyn KmsInterface>> {
        self.traceable.traced_kms()
    }
}

/// `final class TraceableDataKeyStore`: reports the data keys that an
/// application asks a store for.
///
/// It is not a
/// [`RewrappableDataKeyStoreInterface`](crate::data_key_store::RewrappableDataKeyStoreInterface):
/// a rewrap runs from the console, on the store itself.
#[derive(Debug, Clone)]
pub struct TraceableDataKeyStore {
    store: Arc<dyn DataKeyStoreInterface>,
    tracer: Tracer,
}

impl TraceableDataKeyStore {
    /// `TraceableDataKeyStore::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\KeyManagement\\Debug\\TraceableDataKeyStore";

    /// `new TraceableDataKeyStore($store, $collector, $name)`.
    pub fn new(
        store: Arc<dyn DataKeyStoreInterface>,
        collector: &KeyManagementDataCollector,
        name: impl Into<PhpString>,
    ) -> Self {
        Self {
            tracer: Tracer {
                collector: collector.clone(),
                service: name.into(),
                backend: store.class().to_owned(),
            },
            store,
        }
    }

    /// `getStore()`: the decorated store.
    pub fn get_store(&self) -> &Arc<dyn DataKeyStoreInterface> {
        &self.store
    }
}

impl DataKeyStoreInterface for TraceableDataKeyStore {
    fn class(&self) -> &str {
        Self::CLASS
    }

    #[track_caller]
    fn current(&self, scope: &[u8]) -> Result<Arc<DataKeyHandle>> {
        self.tracer
            .trace(Layer::Store, "current", Location::caller(), |call| {
                call.key = Some(PhpString::from(scope));
                let handle = self.store.current(scope)?;
                call.reference = Some(handle.reference.clone());
                Ok(handle)
            })
    }

    #[track_caller]
    fn get(&self, reference: &[u8]) -> Result<Arc<DataKeyHandle>> {
        self.tracer
            .trace(Layer::Store, "get", Location::caller(), |call| {
                call.reference = Some(PhpString::from(reference));
                self.store.get(reference)
            })
    }
}

/// `final class TraceableEnvelopeEncrypter`: reports each envelope that an
/// application writes or reads.
#[derive(Debug, Clone)]
pub struct TraceableEnvelopeEncrypter {
    encrypter: Arc<dyn EnvelopeCrypter>,
    tracer: Tracer,
}

impl TraceableEnvelopeEncrypter {
    /// `TraceableEnvelopeEncrypter::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\KeyManagement\\Debug\\TraceableEnvelopeEncrypter";

    /// `new TraceableEnvelopeEncrypter($encrypter, $collector, $name)`.
    pub fn new(
        encrypter: Arc<dyn EnvelopeCrypter>,
        collector: &KeyManagementDataCollector,
        name: impl Into<PhpString>,
    ) -> Self {
        Self {
            tracer: Tracer {
                collector: collector.clone(),
                service: name.into(),
                backend: encrypter.class().to_owned(),
            },
            encrypter,
        }
    }

    /// `getEncrypter()`: the decorated encrypter.
    pub fn get_encrypter(&self) -> &Arc<dyn EnvelopeCrypter> {
        &self.encrypter
    }
}

impl EnvelopeEncrypterInterface for TraceableEnvelopeEncrypter {
    #[track_caller]
    fn encrypt(&self, key: &[u8], plaintext: &[u8], aad: &[u8]) -> Result<Envelope> {
        self.tracer
            .trace(Layer::Envelope, "encrypt", Location::caller(), |call| {
                call.key = Some(PhpString::from(key));
                call.aad = !aad.is_empty();
                call.bytes_in = Some(plaintext.len());
                let envelope = self.encrypter.encrypt(key, plaintext, aad)?;
                call.bytes_out = Some(envelope.ciphertext.len());
                call.stored = envelope.format.is_stored();
                call.reference.clone_from(&envelope.reference);
                Ok(envelope)
            })
    }
}

impl EnvelopeDecrypterInterface for TraceableEnvelopeEncrypter {
    #[track_caller]
    fn decrypt(&self, envelope: &Envelope, aad: &[u8]) -> Result<Vec<u8>> {
        self.tracer
            .trace(Layer::Envelope, "decrypt", Location::caller(), |call| {
                call.key.clone_from(&envelope.key_id);
                call.reference.clone_from(&envelope.reference);
                call.stored = envelope.format.is_stored();
                call.aad = !aad.is_empty();
                call.bytes_in = Some(envelope.ciphertext.len());
                let plaintext = self.encrypter.decrypt(envelope, aad)?;
                call.bytes_out = Some(plaintext.len());
                Ok(plaintext)
            })
    }
}

impl EnvelopeCrypter for TraceableEnvelopeEncrypter {
    fn class(&self) -> &str {
        Self::CLASS
    }
}
