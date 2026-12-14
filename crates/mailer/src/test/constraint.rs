//! `Symfony\Component\Mailer\Test\Constraint`, and [`Constraint`]: what
//! PHPUnit's `Constraint` asks of these classes (`toString()`,
//! `matches()`, `failureDescription()`); the caller evaluates them.
//!
//! Upstream: none

mod email_count;
mod email_is_queued;

pub use email_count::EmailCount;
pub use email_is_queued::EmailIsQueued;

/// A PHPUnit constraint on a `T`.
pub trait Constraint<T: ?Sized> {
    /// `toString()`.
    fn to_string(&self) -> String;

    /// `matches($other)`.
    fn matches(&self, other: &T) -> bool;

    /// `failureDescription($other)`.
    fn failure_description(&self, other: &T) -> String;
}
