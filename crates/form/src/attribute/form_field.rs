//! Port of Symfony\Component\Form\Attribute\FormField.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Attribute/FormField.php

use php2rs_compatibility_tools::value::PhpArray;

use super::{options_argument, string_argument};

/// `#[FormField]`: declares a field of the form type derived from a class
/// marked with [`AsFormType`](super::AsFormType).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FormField {
    /// `$type`: the form type of the field, guessed when null.
    pub type_: Option<String>,
    /// `$options`: the options of the field.
    pub options: PhpArray,
    /// `$name`: the name of the field, defaults to the property name.
    pub name: Option<String>,
}

impl FormField {
    /// `FormField::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Form\\Attribute\\FormField";

    /// `new FormField($type, $options, $name)`.
    pub fn new(type_: Option<&str>, options: PhpArray, name: Option<&str>) -> Self {
        Self {
            type_: type_.map(str::to_owned),
            options,
            name: name.map(str::to_owned),
        }
    }

    /// `$attribute->newInstance()`: the attribute from its arguments,
    /// positional or named.
    pub fn from_arguments(arguments: &PhpArray) -> Self {
        Self {
            type_: string_argument(arguments, 0, "type"),
            options: options_argument(arguments, 1),
            name: string_argument(arguments, 2, "name"),
        }
    }
}
