//! The adapter layer of symfony/ldap: the interfaces an adapter
//! implements, their shared option handling, and the `ext_ldap` adapter.
//!
//! Upstream: none

pub mod abstract_connection;
pub mod abstract_query;
pub mod adapter_interface;
pub mod collection_interface;
pub mod connection_interface;
pub mod entry_manager_interface;
pub mod ext_ldap;
pub mod query_interface;

pub use adapter_interface::AdapterInterface;
pub use collection_interface::{CollectionInterface, CollectionRef};
pub use connection_interface::{ConnectionInterface, SaslBind};
pub use entry_manager_interface::EntryManagerInterface;
pub use query_interface::{QueryInterface, QueryRef};
