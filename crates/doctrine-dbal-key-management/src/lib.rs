//! Port of symfony/doctrine-dbal-key-management: a store that keeps the
//! data keys in a database table, and a column type that encrypts its
//! values.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

mod binary_column;
mod data_key_store;
#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
mod encrypted_type;

pub use data_key_store::{DataKeyStore, DataKeyStoreOptions, ExecuteStatement};
pub use encrypted_type::EncryptedType;
