//! Port of symfony/phrase-translation-provider: the provider that reads
//! and writes translations through the Phrase API.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

pub mod phrase_provider;
pub mod phrase_provider_factory;

pub use phrase_provider::PhraseProvider;
pub use phrase_provider_factory::PhraseProviderFactory;
