//! Port of Symfony\Bundle\FrameworkBundle\Translation: the translator the
//! `translator.default` service is.
//!
//! Upstream: symfony/framework-bundle Translation/Translator.php

pub mod translator;

pub use translator::Translator;
pub mod translator_object;

pub use translator_object::{LocatorContainer, TRANSLATOR, translator_value};
