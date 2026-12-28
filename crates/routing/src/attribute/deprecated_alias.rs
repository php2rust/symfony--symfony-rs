//! Port of Symfony\Component\Routing\Attribute\DeprecatedAlias.php: a
//! deprecated alias in a `#[Route]` attribute's `alias` argument.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing Attribute/DeprecatedAlias.php

use php2rs_compatibility_tools::value::{PhpString, Value};

/// `Symfony\Component\Routing\Attribute\DeprecatedAlias`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DeprecatedAlias {
    pub alias_name: PhpString,
    pub package: PhpString,
    pub version: PhpString,
    pub message: PhpString,
}

impl DeprecatedAlias {
    /// `DeprecatedAlias::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Routing\\Attribute\\DeprecatedAlias";

    /// `new DeprecatedAlias($aliasName, $package, $version, $message)`.
    pub fn new(
        alias_name: impl Into<PhpString>,
        package: impl Into<PhpString>,
        version: impl Into<PhpString>,
        message: impl Into<PhpString>,
    ) -> Self {
        Self {
            alias_name: alias_name.into(),
            package: package.into(),
            version: version.into(),
            message: message.into(),
        }
    }

    /// The `DeprecatedAlias` object `value` is (an object of that class,
    /// as an attribute's arguments hold it), read from its properties.
    pub fn of(value: &Value) -> Option<Self> {
        let Value::Object(object) = value else {
            return None;
        };
        if object.class() != Self::CLASS {
            return None;
        }
        let properties = object.properties();
        let property = |name: &str| {
            properties
                .get(&php2rs_compatibility_tools::value::array::Key::from(name))
                .map_or_default(crate::attribute::string_value)
        };
        Some(Self::new(
            property("aliasName"),
            property("package"),
            property("version"),
            property("message"),
        ))
    }
}
