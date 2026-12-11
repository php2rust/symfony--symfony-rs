//! Port of Symfony\Component\Console\Attribute\ValueResolver.php: the
//! `#[ValueResolver]` of a command's parameter, which pins the resolver
//! of its value or disables one.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Attribute/ValueResolver.php

/// `#[ValueResolver]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValueResolver {
    /// The class name of the resolver to use, or its name.
    pub resolver: String,
    /// Whether this value resolver is disabled.
    pub disabled: bool,
}

impl ValueResolver {
    /// `ValueResolver::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Console\\Attribute\\ValueResolver";

    /// `new ValueResolver($resolver, $disabled)`.
    pub fn new(resolver: &str, disabled: bool) -> Self {
        Self {
            resolver: resolver.to_owned(),
            disabled,
        }
    }
}
