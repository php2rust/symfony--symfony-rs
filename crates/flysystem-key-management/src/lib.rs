//! Port of symfony/flysystem-key-management: the local KMS backends, with
//! their keys in a Flysystem storage.
//!
//! league/flysystem has no port, so [`FilesystemReader`] is the part of
//! its interface that this package calls. An application implements it for
//! the storage that holds its keys.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

pub mod dependency_injection;
mod filesystem_reader;
mod flysystem_key_loader;
mod flysystem_kms_factory;

pub use filesystem_reader::{
    FilesystemReader, FlysystemContainerInterface, FlysystemLocator, ReadError,
};
pub use flysystem_key_loader::FlysystemKeyLoader;
pub use flysystem_kms_factory::FlysystemKmsFactory;
