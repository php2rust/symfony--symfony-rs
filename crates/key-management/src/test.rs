//! Port of Symfony\Component\KeyManagement\Test\*.php (feature `test`):
//! a KMS client without cryptography, a client that can be taken down, and
//! a data key store in memory, for the tests of an application.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/key-management Test/InMemoryDataKeyStore.php Test/InMemoryKms.php Test/SwitchableKms.php

mod in_memory_data_key_store;
mod in_memory_kms;
mod switchable_kms;

pub use self::in_memory_data_key_store::{InMemoryDataKeyStore, InMemoryDataKeyStoreOptions};
pub use self::in_memory_kms::InMemoryKms;
pub use self::switchable_kms::SwitchableKms;
