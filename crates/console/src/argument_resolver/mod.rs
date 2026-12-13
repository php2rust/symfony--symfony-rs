//! `Symfony\Component\Console\ArgumentResolver`.
//!
//! Upstream: none

#[expect(
    clippy::module_inception,
    reason = "mirrors upstream's ArgumentResolver/ArgumentResolver.php"
)]
pub mod argument_resolver;
pub mod traceable_argument_resolver;
pub mod value_resolver;
