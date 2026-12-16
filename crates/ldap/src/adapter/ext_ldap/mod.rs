//! The `ext_ldap` adapter: symfony/ldap on PHP's LDAP extension, here on
//! [`crate::php_ldap`].
//!
//! Upstream: none

pub mod adapter;
pub mod collection;
pub mod connection;
pub mod connection_options;
pub mod entry_manager;
pub mod query;
pub mod update_operation;

pub use adapter::Adapter;
pub use collection::Collection;
pub use connection::Connection;
pub use entry_manager::EntryManager;
pub use query::Query;
pub use update_operation::UpdateOperation;
