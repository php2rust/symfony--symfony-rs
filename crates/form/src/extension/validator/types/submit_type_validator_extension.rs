//! Port of Symfony\Component\Form\Extension\Validator\Type\SubmitTypeValidatorExtension.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Validator/Type/SubmitTypeValidatorExtension.php

use std::any::Any;

use symfony_options_resolver::OptionsResolver;

use super::base_validator_extension;
use crate::exception::Error;
use crate::extension::core::types::submit_type;
use crate::form_type_extension_interface::FormTypeExtensionInterface;

/// `SubmitTypeValidatorExtension`: the `validation_groups` option of
/// submit buttons.
#[derive(Debug, Default, Clone, Copy)]
pub struct SubmitTypeValidatorExtension;

impl SubmitTypeValidatorExtension {
    /// `SubmitTypeValidatorExtension::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Form\\Extension\\Validator\\Type\\SubmitTypeValidatorExtension";
}

impl FormTypeExtensionInterface for SubmitTypeValidatorExtension {
    fn get_extended_types(&self) -> Vec<String> {
        vec![submit_type::CLASS.to_owned()]
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        base_validator_extension::configure_options(resolver)
    }

    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
