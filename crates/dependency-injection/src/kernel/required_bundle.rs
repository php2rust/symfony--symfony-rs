//! Port of Symfony\Component\DependencyInjection\Kernel\RequiredBundle.php:
//! the repeatable class attribute `#[RequiredBundle(Class::class)]` by
//! which a bundle names a bundle it needs.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dependency-injection Kernel/RequiredBundle.php

/// `#[RequiredBundle($class, $ignoreOnInvalid)]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequiredBundle {
    /// `$class`.
    pub class: String,
    /// `$ignoreOnInvalid`.
    pub ignore_on_invalid: bool,
}

impl RequiredBundle {
    pub const CLASS: &'static str =
        "Symfony\\Component\\DependencyInjection\\Kernel\\RequiredBundle";

    /// `new RequiredBundle($class, $ignoreOnInvalid = false)`.
    pub fn new(class: impl Into<String>, ignore_on_invalid: bool) -> Self {
        Self {
            class: class.into(),
            ignore_on_invalid,
        }
    }
}
