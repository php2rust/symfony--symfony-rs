//! Port of Test/InMemoryDataKeyStore.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{PhpString, Thrown};
use symfony_clock::PsrClockInterface;
use symfony_uid::AbstractUid as _;
use symfony_uid::uuid::{Static, Uuid, UuidClass};

use crate::crypto::random_bytes;
use crate::data_key::{DataKey, DataKeyHandle};
use crate::data_key_store::{DataKeyStoreInterface, RewrappableDataKeyStoreInterface};
use crate::exception::{
    Result, data_key_not_found, decryption_failed, invalid_argument, logic, text,
};
use crate::kms::DataKeyGeneratorInterface;
use crate::stored_data_key::StoredDataKey;
use crate::test::InMemoryKms;

/// The named arguments of `new InMemoryDataKeyStore()`.
#[derive(Debug, Clone)]
pub struct InMemoryDataKeyStoreOptions {
    /// The KMS clients by name; none: one [`InMemoryKms`] as `client`.
    pub clients: Vec<(PhpString, Arc<dyn DataKeyGeneratorInterface>)>,
    pub client: PhpString,
    pub master_key_id: PhpString,
    /// The length of the data keys.
    pub key_bytes: i64,
    /// The age from which [`DataKeyStoreInterface::current`] rotates: `0`
    /// for each call, `None` for never.
    pub max_age_seconds: Option<i64>,
    pub clock: Option<Arc<dyn PsrClockInterface>>,
    /// Whether the backend authenticates the wrapping of a data key, see
    /// [`StoredDataKey::wrapping_context_for`].
    pub bind_wrapping_context: bool,
    /// The secrets that authenticate the stored keys: the first one signs,
    /// all of them verify. `None` for a random one.
    pub secrets: Option<Vec<PhpString>>,
}

impl Default for InMemoryDataKeyStoreOptions {
    fn default() -> Self {
        Self {
            clients: Vec::new(),
            client: PhpString::from("default"),
            master_key_id: PhpString::from("app"),
            key_bytes: 32,
            max_age_seconds: None,
            clock: None,
            bind_wrapping_context: false,
            secrets: None,
        }
    }
}

/// `final class InMemoryDataKeyStore`: a store for tests that behaves as a
/// persistent one, but forgets all keys with the process.
///
/// The references are `UUIDv7`, so they are in the order of creation.
#[derive(Debug)]
pub struct InMemoryDataKeyStore {
    options: InMemoryDataKeyStoreOptions,
    /// The first one signs.
    secret: PhpString,
    secrets: Vec<PhpString>,
    held: Mutex<Held>,
}

#[derive(Debug, Default)]
struct Held {
    /// In the order of creation.
    rows: Vec<StoredDataKey>,
    handles: HashMap<PhpString, Arc<DataKeyHandle>>,
}

fn uid_error(error: &symfony_uid::Error) -> Thrown {
    Thrown::new(
        "Symfony\\Component\\Uid\\Exception\\InvalidArgumentException",
        error.to_string(),
        0,
    )
}

impl InMemoryDataKeyStore {
    /// `InMemoryDataKeyStore::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\KeyManagement\\Test\\InMemoryDataKeyStore";

    /// `new InMemoryDataKeyStore(…)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for no secret or an empty one.
    pub fn new(mut options: InMemoryDataKeyStoreOptions) -> Result<Self> {
        if options.clients.is_empty() {
            options.clients = vec![(options.client.clone(), Arc::new(InMemoryKms::new()?))];
        }
        let secrets = match options.secrets.take() {
            Some(secrets) => secrets,
            None => vec![PhpString::from(random_bytes(32)?)],
        };
        match secrets.first() {
            Some(secret) if secrets.iter().all(|secret| !secret.is_empty()) => Ok(Self {
                secret: secret.clone(),
                options,
                secrets,
                held: Mutex::default(),
            }),
            _ => Err(invalid_argument(
                "A data key store needs a secret, and none of its secrets can be empty.",
            )),
        }
    }

    /// `forget()`: drops the data keys in plaintext. The next call asks the
    /// KMS, as a new process does.
    pub fn forget(&self) {
        let handles = std::mem::take(&mut self.held().handles);
        for handle in handles.values() {
            handle.release();
        }
    }

    /// Puts `row` in the place of the stored key with its reference, as a
    /// test of PHP does with reflection.
    pub fn replace_row(&self, row: StoredDataKey) {
        if let Some(stored) = self
            .held()
            .rows
            .iter_mut()
            .find(|stored| stored.reference == row.reference)
        {
            *stored = row;
        }
    }

    fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn row(&self, reference: &[u8]) -> Option<StoredDataKey> {
        self.held()
            .rows
            .iter()
            .find(|row| row.reference.as_bytes() == reference)
            .cloned()
    }

    fn keep(&self, handle: DataKeyHandle) -> Arc<DataKeyHandle> {
        let handle = Arc::new(handle);
        self.held()
            .handles
            .insert(handle.reference.clone(), Arc::clone(&handle));
        handle
    }

    fn handle_for(&self, row: &StoredDataKey) -> Result<Arc<DataKeyHandle>> {
        let client = self.client_for(row.client.as_bytes())?;
        let kept = self
            .held()
            .handles
            .get(&row.reference)
            .filter(|handle| !handle.is_released())
            .cloned();
        let handle = if let Some(handle) = kept {
            handle
        } else {
            let context = self.wrapping_context_of(row);
            let data_key = client.unwrap_data_key(&row.wrapped, context.as_bytes())?;
            Arc::new(DataKeyHandle::new(row.reference.clone(), &data_key)?)
        };
        if !handle.use_key(|plaintext| Ok(row.is_bound(plaintext, &self.secrets, false)))? {
            handle.release();
            return Err(decryption_failed(None));
        }
        self.held()
            .handles
            .insert(row.reference.clone(), Arc::clone(&handle));
        Ok(handle)
    }

    /// `isRetired($row)`: the reference says when the key was made. A
    /// `UUIDv7` made in the same millisecond as others can be ahead of the
    /// clock, so an age is never negative.
    fn is_retired(&self, row: &StoredDataKey) -> Result<bool> {
        let Some(max_age) = self.options.max_age_seconds else {
            return Ok(false);
        };
        let uuid = Uuid::from_binary(Static::Class(UuidClass::Uuid), row.reference.as_bytes())
            .map_err(|e| uid_error(&e))?;
        let Some(created) = uuid.get_date_time() else {
            return Ok(false);
        };
        let created = created.map_err(|e| uid_error(&e))?.get_timestamp();
        let now = self
            .options
            .clock
            .as_ref()
            .map_or_else(php2rs_compatibility_tools::value::clock::time, |clock| {
                clock.now().get_timestamp()
            });
        Ok((now - created).max(0) >= max_age)
    }

    fn wrapping_context(&self, reference: &[u8], scope: &[u8]) -> PhpString {
        if self.options.bind_wrapping_context {
            StoredDataKey::wrapping_context_for(reference, scope)
        } else {
            PhpString::default()
        }
    }

    fn client_for(&self, name: &[u8]) -> Result<Arc<dyn DataKeyGeneratorInterface>> {
        let clients = &self.options.clients;
        if let Some((_, client)) = clients.iter().find(|(known, _)| known.as_bytes() == name) {
            return Ok(Arc::clone(client));
        }
        let names: Vec<&[u8]> = clients.iter().map(|(name, _)| name.as_bytes()).collect();
        Err(logic(text(&[
            b"No KMS client named \"",
            name,
            b"\" was given to the store; available: \"",
            &names.join(&b"\", \""[..]),
            b"\".",
        ])))
    }
}

impl DataKeyStoreInterface for InMemoryDataKeyStore {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn current(&self, scope: &[u8]) -> Result<Arc<DataKeyHandle>> {
        let newest = self
            .held()
            .rows
            .iter()
            .rfind(|row| row.scope.as_bytes() == scope)
            .cloned();
        match newest {
            Some(row) if !self.is_retired(&row)? => self.handle_for(&row),
            _ => self.rotate(scope),
        }
    }

    fn get(&self, reference: &[u8]) -> Result<Arc<DataKeyHandle>> {
        let row = self
            .row(reference)
            .ok_or_else(|| data_key_not_found(reference, None))?;
        self.handle_for(&row)
    }
}

impl RewrappableDataKeyStoreInterface for InMemoryDataKeyStore {
    fn all(&self, client: Option<&[u8]>) -> Result<Vec<StoredDataKey>> {
        Ok(self
            .held()
            .rows
            .iter()
            .filter(|row| client.is_none_or(|client| row.client.as_bytes() == client))
            .cloned()
            .collect())
    }

    /// The data key stays the same, so a handle that is kept stays valid.
    fn rewrap(
        &self,
        row: &StoredDataKey,
        rewrapped: &DataKey,
        client: &[u8],
        accept_v1_binding: bool,
    ) -> Result<()> {
        self.client_for(client)?;
        let reference = row.reference.as_bytes();
        if self
            .row(reference)
            .is_none_or(|stored| stored.scope != row.scope || stored.binding != row.binding)
        {
            return Err(data_key_not_found(reference, None));
        }

        let binding = rewrapped.use_key(|plaintext| {
            if !row.is_bound(plaintext, &self.secrets, accept_v1_binding) {
                return Err(decryption_failed(None));
            }
            Ok(StoredDataKey::binding_for(
                reference,
                row.scope.as_bytes(),
                plaintext,
                self.secret.as_bytes(),
            ))
        })?;
        self.replace_row(StoredDataKey::new(
            row.reference.clone(),
            row.scope.clone(),
            rewrapped.wrapped.clone(),
            client,
            binding,
        ));
        Ok(())
    }

    fn wrapping_context_of(&self, row: &StoredDataKey) -> PhpString {
        self.wrapping_context(row.reference.as_bytes(), row.scope.as_bytes())
    }

    /// The handle takes the plaintext out of the [`DataKey`]: a store
    /// unwraps once and encrypts many payloads.
    fn rotate(&self, scope: &[u8]) -> Result<Arc<DataKeyHandle>> {
        let now = self.options.clock.as_ref().map(|clock| clock.now());
        let uuid = Uuid::generate_v7(now.as_ref())
            .and_then(|uuid| Uuid::from_rfc4122(Static::Class(UuidClass::V7), uuid.as_bytes()))
            .map_err(|e| uid_error(&e))?;
        let reference = uuid.to_binary();

        let options = &self.options;
        let data_key = self
            .client_for(options.client.as_bytes())?
            .generate_data_key(
                options.master_key_id.as_bytes(),
                options.key_bytes,
                self.wrapping_context(&reference, scope).as_bytes(),
            )?;
        let handle = DataKeyHandle::new(&reference[..], &data_key)?;
        let binding = handle.use_key(|plaintext| {
            Ok(StoredDataKey::binding_for(
                &reference,
                scope,
                plaintext,
                self.secret.as_bytes(),
            ))
        })?;
        self.held().rows.push(StoredDataKey::new(
            &reference[..],
            scope,
            data_key.wrapped,
            options.client.clone(),
            binding,
        ));
        Ok(self.keep(handle))
    }
}
