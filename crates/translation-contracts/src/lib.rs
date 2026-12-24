//! Port of symfony/translation-contracts: the translator interfaces and
//! [`TranslatorTrait`], the translator that only replaces parameters and
//! chooses a plural form (Symfony's `IdentityTranslator`, and the default
//! translator of symfony/validator).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation-contracts TranslatorInterface.php LocaleAwareInterface.php TranslatableInterface.php

pub mod translatable_object;
pub mod translator_object;
pub mod translator_trait;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown};
pub use translator_trait::{TranslatorTrait, strtr};

/// `TranslatorInterface`.
pub trait TranslatorInterface: Send + Sync {
    /// `trans($id, $parameters, $domain, $locale)`: the message `id`
    /// translated, with its parameters replaced.
    fn trans(
        &self,
        id: Option<&[u8]>,
        parameters: &PhpArray,
        domain: Option<&str>,
        locale: Option<&str>,
    ) -> Result<PhpString, Thrown>;

    /// `getLocale()`.
    fn get_locale(&self) -> String;
}

/// `LocaleAwareInterface`.
pub trait LocaleAwareInterface {
    /// `setLocale()`.
    fn set_locale(&mut self, locale: &str);

    /// `getLocale()`.
    fn get_locale(&self) -> String;
}

/// `TranslatableInterface`: a message that translates itself.
pub trait TranslatableInterface: Send + Sync {
    /// `trans($translator, $locale)`.
    fn trans(
        &self,
        translator: &dyn TranslatorInterface,
        locale: Option<&str>,
    ) -> Result<PhpString, Thrown>;
}
