//! Port of symfony/amp-sql-messenger: an SQL transport of
//! symfony/messenger.
//!
//! Upstream runs on `amphp/sql`, whose calls suspend the calling fiber.
//! This port's calls block the calling thread, as every transport of the
//! port does; [`sql`] has the part of `amphp/sql` that the transport uses.
//!
//! Upstream: none

#![forbid(unsafe_code)]

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod sql;
pub mod transport;
