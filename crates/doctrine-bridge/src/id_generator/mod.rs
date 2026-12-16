//! Symfony\Bridge\Doctrine\IdGenerator: ORM id generators of uids.
//!
//! Upstream: none

pub mod ulid_generator;
pub mod uuid_generator;

use php_value::Thrown;
pub use ulid_generator::{UlidFactoryInterface, UlidGenerator};
pub use uuid_generator::{UuidFactoryInterface, UuidGenerator};

/// A symfony/uid exception, thrown.
fn thrown(error: &symfony_uid::Error) -> Thrown {
    Thrown::new(error.class().name(), error.message(), 0)
}
