//! Port of Symfony\Component\Translation\IdentityTranslator.php: the
//! contracts' `TranslatorTrait` with `setLocale()`, which symfony
//! translation-contracts' [`TranslatorTrait`] already is.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation IdentityTranslator.php

pub use symfony_translation_contracts::TranslatorTrait;

/// `IdentityTranslator`: parameters replaced and a plural form chosen,
/// nothing translated.
pub type IdentityTranslator = TranslatorTrait;
