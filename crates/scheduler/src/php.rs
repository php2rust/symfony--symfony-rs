//! PHP helpers the scheduler shares: a date's `(float) format('U.u')`.
//!
//! Upstream: none

use php_date::DateTimeImmutable;

/// `(float) $date->format('U.u')`.
pub fn timestamp(date: &DateTimeImmutable) -> f64 {
    date.format("U.u").parse().unwrap_or(0.0)
}
