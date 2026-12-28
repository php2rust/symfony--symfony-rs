//! Port of the symfony/key-management component: encryption with the keys
//! of a key management service (KMS), envelope encryption with data keys,
//! stores of data keys, and blind indexes.
//!
//! The keys can also be in the application itself, see [`local`]. The
//! clients of the services of AWS, Azure, Google and others are crates of
//! their own, as they are packages of their own in PHP.
//!
//! An exception is a [`php2rs_compatibility_tools::value::Thrown`] with the class of PHP: see
//! [`exception`]. Data keys and other secrets are wiped from the memory
//! when they are released. PHP marks the parameters with a secret so that
//! they are not in a stack trace; an error of Rust has no arguments in it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

pub mod base64_url_safe;
pub mod blind_index;
#[cfg(feature = "dependency-injection")]
pub mod bundle;
pub mod ciphertext;
#[cfg(feature = "console")]
pub mod command;
pub mod composite_kms;
pub mod container;
pub mod crypto;
#[cfg(feature = "data-collector")]
pub mod data_collector;
pub mod data_key;
pub mod data_key_store;
#[cfg(feature = "data-collector")]
pub mod debug;
#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod dsn;
pub mod dsn_options;
pub mod envelope;
pub mod envelope_encrypter;
pub mod envelope_format;
pub mod exception;
pub mod factory;
#[cfg(feature = "http-client")]
pub mod http;
pub mod key_loader;
pub mod key_material;
pub mod kms;
pub mod local;
mod local_aead;
#[cfg(feature = "serializer")]
pub mod serializer;
pub mod stored_data_key;
pub mod stored_envelope_encrypter;
#[cfg(feature = "test")]
pub mod test;

pub use ciphertext::Ciphertext;
pub use composite_kms::CompositeKms;
pub use data_key::{DataKey, DataKeyHandle};
pub use data_key_store::{DataKeyStoreInterface, RewrappableDataKeyStoreInterface};
pub use dsn::Dsn;
pub use envelope::Envelope;
pub use envelope_encrypter::{
    EnvelopeCrypter, EnvelopeDecrypterInterface, EnvelopeEncrypter, EnvelopeEncrypterInterface,
};
pub use kms::{
    DataKeyGeneratorInterface, DataKeyKms, DecrypterInterface, EncrypterInterface, KmsInterface,
};
pub use stored_data_key::StoredDataKey;
pub use stored_envelope_encrypter::StoredEnvelopeEncrypter;
