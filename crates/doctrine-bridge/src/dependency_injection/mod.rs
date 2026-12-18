//! Port of Symfony\Bridge\Doctrine\DependencyInjection: the compiler
//! passes Doctrine bundles add.
//!
//! Upstream: none

pub mod compiler_pass;
#[cfg(feature = "security-bundle")]
pub mod security;
