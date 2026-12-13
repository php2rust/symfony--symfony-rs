//! Port of Symfony\Bundle\FrameworkBundle\Translation: the translator the
//! `translator.default` service is.
//!
//! Upstream: symfony/framework-bundle Translation/Translator.php

pub mod translator;

pub use translator::Translator;
