//! Port of symfony/lokalise-translation-provider: the provider that reads
//! and writes translations through the Lokalise API.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

pub mod lokalise_provider;
pub mod lokalise_provider_factory;

pub use lokalise_provider::LokaliseProvider;
pub use lokalise_provider_factory::LokaliseProviderFactory;
