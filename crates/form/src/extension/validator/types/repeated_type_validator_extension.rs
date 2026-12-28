//! Port of Symfony\Component\Form\Extension\Validator\Type\RepeatedTypeValidatorExtension.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Validator/Type/RepeatedTypeValidatorExtension.php

use std::any::Any;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_options_resolver::{DefaultValue, OptionsResolver};

use crate::exception::Error;
use crate::extension::core::types::resolver_error;
use crate::form_type_extension_interface::FormTypeExtensionInterface;

/// `RepeatedType::class`.
const REPEATED_TYPE: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\RepeatedType";

/// `RepeatedTypeValidatorExtension`: maps the errors of a repeated field
/// to its first field.
#[derive(Debug, Default, Clone, Copy)]
pub struct RepeatedTypeValidatorExtension;

impl RepeatedTypeValidatorExtension {
    /// `RepeatedTypeValidatorExtension::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Form\\Extension\\Validator\\Type\\RepeatedTypeValidatorExtension";
}

impl FormTypeExtensionInterface for RepeatedTypeValidatorExtension {
    fn get_extended_types(&self) -> Vec<String> {
        vec![REPEATED_TYPE.to_owned()]
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        // Map errors to the first field.
        let error_mapping = DefaultValue::lazy(|options| {
            let mut mapping = PhpArray::new();
            mapping.insert(".", options.offset_get("first_name")?);
            Ok(Value::Array(mapping))
        });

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
