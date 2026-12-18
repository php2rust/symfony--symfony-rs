//! Port of symfony/crowdin-translation-provider: the provider that reads
//! and writes translations through the Crowdin API.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

pub mod crowdin_provider;
pub mod crowdin_provider_factory;

pub use crowdin_provider::CrowdinProvider;
pub use crowdin_provider_factory::CrowdinProviderFactory;
