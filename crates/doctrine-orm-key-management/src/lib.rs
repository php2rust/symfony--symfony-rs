//! Port of symfony/doctrine-orm-key-management: columns of Doctrine ORM
//! entities that are encrypted at rest, blind indexes that are filled on
//! flush, and the table of the data key store in the generated schema.
//!
//! An entity declares the two attributes of this package with its mapping
//! attributes ([`Encrypted`] and [`BlindIndexed`] convert to a
//! `MappingAttribute` of `php2rust_doctrine_orm::mapping::attributes`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

mod attribute;
mod data_key_store_schema_listener;
pub mod dependency_injection;
pub mod event_listener;

pub use attribute::{BlindIndexed, Encrypted};
pub use data_key_store_schema_listener::DataKeyStoreSchemaListener;
