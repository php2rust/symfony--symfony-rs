//! Port of Symfony\Component\Translation\Provider\NullProvider.php: a
//! provider that writes and deletes nothing and reads an empty bag.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Provider/NullProvider.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown};

use super::ProviderInterface;
use crate::translator_bag::{TranslatorBag, TranslatorBagInterface};

/// `NullProvider`.
#[derive(Debug, Clone, Copy, Default)]
pub struct NullProvider;

impl NullProvider {
    /// The class name.
    pub const CLASS: &'static str = "Symfony\\Component\\Translation\\Provider\\NullProvider";
}

impl ProviderInterface for NullProvider {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn to_php_string(&self) -> PhpString {
        PhpString::from("null")
    }

    fn write(&self, _translator_bag: &dyn TranslatorBagInterface) -> Result<(), Thrown> {
        Ok(())
    }

    fn read(&self, _domains: &PhpArray, _locales: &PhpArray) -> Result<Arc<TranslatorBag>, Thrown> {
        Ok(Arc::new(TranslatorBag::new()))
    }

    fn delete(&self, _translator_bag: &dyn TranslatorBagInterface) -> Result<(), Thrown> {
        Ok(())
    }
}
