//! Port of Symfony\Component\PropertyInfo\Attribute\WithAccessors.php: the
//! attribute that names the methods that read and write a property. A
//! class puts it in [`ClassSource::property_attributes`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! [`ClassSource::property_attributes`]: symfony_type_info::class_table::ClassSource::property_attributes
//!
//! Upstream: symfony/property-info Attribute/WithAccessors.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown};

use crate::exception::logic_exception;

/// `#[WithAccessors]`: the accessors of a property.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WithAccessors {
    /// The method that reads the property.
    pub getter: Option<String>,
    /// The method that writes the property.
    pub setter: Option<String>,
    /// The method that adds one item.
    pub adder: Option<String>,
    /// The method that removes one item.
    pub remover: Option<String>,
}

/// PHP's truthiness of a `?string`.
fn truthy(name: Option<&str>) -> bool {
    name.is_some_and(|name| !name.is_empty() && name != "0")
}

impl WithAccessors {
    /// `WithAccessors::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\PropertyInfo\\Attribute\\WithAccessors";

    /// `new WithAccessors($getter, $setter, $adder, $remover)`.
    ///
    /// # Errors
    ///
    /// A `LogicException` when no accessor is given, or only one of the
    /// adder and the remover.
    pub fn new(
        getter: Option<String>,
        setter: Option<String>,
        adder: Option<String>,
        remover: Option<String>,
    ) -> Result<Self, Thrown> {
        let has_adder = truthy(adder.as_deref());
        let has_remover = truthy(remover.as_deref());
        if !(truthy(getter.as_deref()) || truthy(setter.as_deref()) || has_adder || has_remover) {
            return Err(logic_exception(
                "At least one of \"getter\", \"setter\", \"adder\", or \"remover\" must be defined.",
            ));
        }
        if has_adder != has_remover {
            return Err(logic_exception(
                "Both \"adder\" and \"remover\" must be defined when either is set.",
            ));
        }

        Ok(Self {
            getter,
            setter,
            adder,
            remover,
        })
    }

    /// `newInstance()` of the attribute with these arguments.
    ///
    /// # Errors
    ///
    /// What [`WithAccessors::new`] throws.
    pub fn from_arguments(arguments: &PhpArray) -> Result<Self, Thrown> {
        let argument = |position: i64, name: &str| {
            arguments
                .get(&Key::Int(position))
                .or_else(|| arguments.get(&Key::from(name)))
                .filter(|value| !value.is_null())
                .and_then(php2rs_compatibility_tools::value::Value::to_php_string)
                .map(|value| value.to_string_lossy().into_owned())
        };
        Self::new(
            argument(0, "getter"),
            argument(1, "setter"),
            argument(2, "adder"),
            argument(3, "remover"),
        )
    }

    /// The accessors that are set, in the order getter, setter, adder,
    /// remover.
    pub(crate) fn names(&self) -> impl Iterator<Item = &str> {
        [&self.getter, &self.setter, &self.adder, &self.remover]
            .into_iter()
            .filter_map(Option::as_deref)
    }
}
