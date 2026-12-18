//! Port of Symfony\Component\HttpKernel\Attribute\AsTargetedValueResolver.php:
//! marks a controller argument value resolver that an argument can target
//! by name (`#[ValueResolver('name')]`). `FrameworkBundle`'s
//! autoconfiguration tags its class `controller.targeted_value_resolver`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel Attribute/AsTargetedValueResolver.php

/// `#[AsTargetedValueResolver]`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AsTargetedValueResolver {
    /// The name with which the resolver can be targeted.
    pub name: Option<String>,
}

impl AsTargetedValueResolver {
    /// `AsTargetedValueResolver::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\HttpKernel\\Attribute\\AsTargetedValueResolver";

    /// `new AsTargetedValueResolver($name)`.
    pub fn new(name: Option<&str>) -> Self {
        Self {
            name: name.map(str::to_owned),
        }
    }
}
