//! Port of Symfony\Component\Console\Attribute\AsTargetedValueResolver.php:
//! marks a value resolver that command arguments can target by name.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Attribute/AsTargetedValueResolver.php

/// `#[AsTargetedValueResolver]`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AsTargetedValueResolver {
    /// The name with which the resolver can be targeted.
    pub name: Option<String>,
}

impl AsTargetedValueResolver {
    /// `AsTargetedValueResolver::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Console\\Attribute\\AsTargetedValueResolver";

    /// `new AsTargetedValueResolver($name)`.
    pub fn new(name: Option<&str>) -> Self {
        Self {
            name: name.map(str::to_owned),
        }
    }
}
