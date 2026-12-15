//! Port of Symfony\Component\Translation\IdentityTranslator.php: a
//! translator that does not translate anything (`TranslatorTrait` alone).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation IdentityTranslator.php

use php_value::{PhpArray, PhpString, Thrown};
use symfony_translation_contracts::{LocaleAwareInterface, TranslatorInterface, TranslatorTrait};

/// `IdentityTranslator`.
#[derive(Debug, Default)]
pub struct IdentityTranslator {
    translator: TranslatorTrait,
}

impl IdentityTranslator {
    pub const CLASS: &str = "Symfony\\Component\\Translation\\IdentityTranslator";

    pub fn new() -> Self {
        Self::default()
    }
}

impl TranslatorInterface for IdentityTranslator {
    fn trans(
        &self,
        id: Option<&[u8]>,
        parameters: &PhpArray,
        _domain: Option<&[u8]>,
        locale: Option<&[u8]>,
    ) -> Result<PhpString, Thrown> {
        self.translator.trans_with(self, id, parameters, locale)
    }

    fn get_locale(&self) -> PhpString {
        self.translator.get_locale()
    }
}

impl LocaleAwareInterface for IdentityTranslator {
    fn set_locale(&self, locale: &[u8]) -> Result<(), Thrown> {
        self.translator.set_locale(locale);
        Ok(())
    }

    fn get_locale(&self) -> PhpString {
        self.translator.get_locale()
    }
}
