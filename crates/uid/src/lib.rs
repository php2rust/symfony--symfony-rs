//! Port of the symfony/uid component: UUIDs (RFC 9562) and ULIDs.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

pub mod abstract_uid;
pub mod binary_util;
#[cfg(feature = "dependency-injection")]
pub mod bundle;
#[cfg(feature = "console")]
pub mod command;
pub mod exception;
pub mod factory;
mod generator;
pub mod random;
#[cfg(feature = "console")]
pub mod uid_value_resolver;
pub mod ulid;
pub mod uuid;
pub mod uuid47_transformer;
pub mod value;

pub use abstract_uid::AbstractUid;
pub use exception::{Error, Result};
pub use ulid::{Ulid, UlidClass};
pub use uuid::{Uuid, UuidClass};
