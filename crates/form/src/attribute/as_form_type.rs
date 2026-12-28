//! Port of Symfony\Component\Form\Attribute\AsFormType.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Attribute/AsFormType.php

use php2rs_compatibility_tools::value::PhpArray;

use super::options_argument;

/// `#[AsFormType]`: declares a form type derived from the class the
/// attribute is applied to.
///
/// The class name can then be used wherever a form type name is expected;
/// its properties marked with [`FormField`](super::FormField) become the
/// fields of the form.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AsFormType {
    /// `$options`: the default options of the derived form type.
    pub options: PhpArray,
}

impl AsFormType {
    /// `AsFormType::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Form\\Attribute\\AsFormType";

    /// `new AsFormType($options)`.
    pub const fn new(options: PhpArray) -> Self {
        Self { options }
    }

    /// `$attribute->newInstance()`: the attribute from its arguments,
    /// positional or named.
    pub fn from_arguments(arguments: &PhpArray) -> Self {
        Self::new(options_argument(arguments, 0))
    }
}
