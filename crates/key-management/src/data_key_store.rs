//! Port of Symfony\Component\KeyManagement\DataKeyStoreInterface.php and
//! RewrappableDataKeyStoreInterface.php: a store of wrapped data keys,
//! which payloads refer to.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/key-management DataKeyStoreInterface.php RewrappableDataKeyStoreInterface.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpString;

use crate::data_key::{DataKey, DataKeyHandle};
use crate::exception::Result;
use crate::stored_data_key::StoredDataKey;

/// `interface DataKeyStoreInterface`.
///
/// Values that are encrypted under the same scope share a data key until
/// the store retires it; when it does so is its own decision.
pub trait DataKeyStoreInterface: fmt::Debug + Send + Sync {
    /// `$store::class`.
    fn class(&self) -> &str;

    /// `current($scope)`: the data key to encrypt with. One is made when
    /// the scope has none, or when the current one is retired.
    ///
    /// # Errors
    ///
    /// `RuntimeException` when the key cannot be made or unwrapped.
    fn current(&self, scope: &[u8]) -> Result<Arc<DataKeyHandle>>;

    /// `get($reference)`: the data key of a payload. A key that the store
    /// already holds may come from memory.
    ///
    /// # Errors
    ///
    /// `DataKeyNotFoundException` when no stored key has the reference,
    /// `DecryptionFailedException` when the key cannot be unwrapped.
    fn get(&self, reference: &[u8]) -> Result<Arc<DataKeyHandle>>;
}

/// `interface RewrappableDataKeyStoreInterface`: a store whose keys can be
/// listed and wrapped again, to change the master key or the provider.
pub trait RewrappableDataKeyStoreInterface: DataKeyStoreInterface {
    /// `all($client)`: the stored keys, the oldest first, or only those
    /// that `client` wrapped. PHP may give a generator; the only caller of
    /// the component reads all rows before it writes one.
    ///
    /// # Errors
    ///
    /// What the backend of the store throws.
    fn all(&self, client: Option<&[u8]>) -> Result<Vec<StoredDataKey>>;

    /// `rewrap($row, $rewrapped, $client, $acceptV1Binding)`: replaces the
    /// wrapping of a stored key, and binds it again under the first secret.
    ///
    /// # Errors
    ///
    /// `DataKeyNotFoundException` when no stored key is `row`,
    /// `DecryptionFailedException` when `rewrapped` is not the data key
    /// that `row` is bound to.
    fn rewrap(
        &self,
        row: &StoredDataKey,
        rewrapped: &DataKey,
        client: &[u8],
        accept_v1_binding: bool,
    ) -> Result<()>;

    /// `wrappingContextOf($row)`: the associated data that this store
    /// wraps `row` with; empty when its backend authenticates none.
    fn wrapping_context_of(&self, row: &StoredDataKey) -> PhpString;

    /// `rotate($scope)`: makes a new current key for the scope.
    ///
    /// # Errors
    ///
    /// `RuntimeException` when the key cannot be made.
    fn rotate(&self, scope: &[u8]) -> Result<Arc<DataKeyHandle>>;
}
