//! Port of the symfony/semaphore component. See README.md for the
//! contract.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeExample;

#[cfg(feature = "dependency-injection")]
pub mod bundle;
pub mod exception;
pub mod key;
pub mod persisting_store_interface;
pub mod php;
pub mod semaphore;
pub mod semaphore_factory;
pub mod semaphore_interface;
#[cfg(feature = "serializer")]
pub mod serializer;
pub mod store;

pub use exception::{Exception, ExceptionClass};
pub use key::Key;
pub use persisting_store_interface::{CloseableStore, PersistingStoreInterface, Store};
pub use semaphore::{Logger, Semaphore};
pub use semaphore_factory::SemaphoreFactory;
pub use semaphore_interface::SemaphoreInterface;
