//! Port of symfony/loco-translation-provider: the provider that reads and
//! writes translations through the Loco API (localise.biz).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod loco_provider;
pub mod loco_provider_factory;

pub use loco_provider::LocoProvider;
pub use loco_provider_factory::LocoProviderFactory;
