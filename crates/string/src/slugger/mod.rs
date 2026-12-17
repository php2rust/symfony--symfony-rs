//! Port of Symfony\Component\String\Slugger\SluggerInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/string Slugger/SluggerInterface.php

mod ascii_slugger;

pub use ascii_slugger::{AsciiSlugger, Emoji, SymbolsMap};

use crate::UnicodeString;
use crate::exception::Result;

/// `SluggerInterface`.
pub trait SluggerInterface {
    /// `slug($string, $separator, $locale)`: a slug for the string and the
    /// locale, transliterated as the locale needs.
    fn slug(&self, string: &str, separator: &str, locale: Option<&str>) -> Result<UnicodeString>;
}
