//! Port of Symfony\Component\Form\Extension\Validator\Type\BoundsTypeValidatorExtension.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Validator/Type/BoundsTypeValidatorExtension.php

use std::any::Any;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_options_resolver::OptionsResolver;

use crate::exception::Error;
use crate::extension::core::types::resolver_error;
use crate::form_type_extension_interface::FormTypeExtensionInterface;

/// `BoundsType::class`.
const BOUNDS_TYPE: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\BoundsType";

/// `BoundsTypeValidatorExtension`: maps the errors of a range
/// to its lower bound, the one that has to
/// move to make the range valid.
#[derive(Debug, Default, Clone, Copy)]
pub struct BoundsTypeValidatorExtension;

impl BoundsTypeValidatorExtension {
    /// `BoundsTypeValidatorExtension::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Form\\Extension\\Validator\\Type\\BoundsTypeValidatorExtension";
}

impl FormTypeExtensionInterface for BoundsTypeValidatorExtension {
    fn get_extended_types(&self) -> Vec<String> {
        vec![BOUNDS_TYPE.to_owned()]
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        // Map errors to the lower bound, the one that has to move to make the range valid
        let mut error_mapping = PhpArray::new();
        error_mapping.insert(".", Value::from("from"));

        resolver
            .set_defaults([("error_mapping", error_mapping)])
            .map(|_| ())
            .map_err(|e| resolver_error(&e))
    }

    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
