//! Port of Symfony\Component\Form\Extension\Validator\Type\FormTypeValidatorExtension.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Validator/Type/FormTypeValidatorExtension.php

use std::any::Any;
use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_options_resolver::{OptionClosure, OptionsResolver};
use symfony_translation_contracts::TranslatorInterface;
use symfony_validator::mapping::factory::MetadataFactoryInterface;
use symfony_validator::validator::ValidatorInterface;

use super::base_validator_extension;
use crate::exception::Error;
use crate::extension::core::types::{form_type, resolver_error};
use crate::extension::validator::event_listener::ValidationListener;
use crate::extension::validator::violation_mapper::{ViolationMapper, ViolationMapperInterface};
use crate::form_builder_interface::FormBuilderInterface;
use crate::form_renderer::FormRendererInterface;
use crate::form_type_extension_interface::FormTypeExtensionInterface;

/// `Symfony\Component\Validator\Constraint`.
const CONSTRAINT: &str = "Symfony\\Component\\Validator\\Constraint";

/// `FormTypeValidatorExtension`: validates submitted forms (the
/// `constraints`, `validation_groups`, `error_mapping`... options).
pub struct FormTypeValidatorExtension {
    validator: Arc<dyn ValidatorInterface>,
    violation_mapper: Arc<dyn ViolationMapperInterface>,
}

impl fmt::Debug for FormTypeValidatorExtension {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FormTypeValidatorExtension")
            .finish_non_exhaustive()
    }
}

impl FormTypeValidatorExtension {
    /// `FormTypeValidatorExtension::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Form\\Extension\\Validator\\Type\\FormTypeValidatorExtension";

    /// `new FormTypeValidatorExtension($validator, $violationMapper,
    /// $formRenderer, $translator)`: without a violation mapper, a
    /// `ViolationMapper` over the renderer, the translator and the
    /// validator.
    pub fn new(
        validator: Arc<dyn ValidatorInterface>,
        violation_mapper: Option<Arc<dyn ViolationMapperInterface>>,
        form_renderer: Option<Arc<dyn FormRendererInterface>>,
        translator: Option<Arc<dyn TranslatorInterface>>,
    ) -> Self {
        let violation_mapper = violation_mapper.unwrap_or_else(|| {
            let metadata_factory: Arc<dyn MetadataFactoryInterface> = Arc::clone(&validator) as _;
            Arc::new(ViolationMapper::new(
                form_renderer,
                translator,
                Some(metadata_factory),
            ))
        });
        Self {
            validator,
            violation_mapper,
        }
    }
}

impl FormTypeExtensionInterface for FormTypeValidatorExtension {
    fn get_extended_types(&self) -> Vec<String> {
        vec![form_type::CLASS.to_owned()]
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        let _ = options;
        builder.add_event_subscriber(Arc::new(ValidationListener::new(
            Arc::clone(&self.validator),
            Arc::clone(&self.violation_mapper),
        )))
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        base_validator_extension::configure_options(resolver)?;

        // A constraint is always turned into an array.
        let constraints_normalizer = OptionClosure::new(|_, constraints| {
            Ok(match constraints {
                Value::Object(_) => Value::Array(PhpArray::list([constraints])),
                Value::Array(_) => constraints,
                Value::Null => Value::Array(PhpArray::new()),
                other => Value::Array(PhpArray::list([other])),
            })
        });

        (|| {
            resolver.set_defaults([
                ("error_mapping", Value::Array(PhpArray::new())),
                ("constraints", Value::Array(PhpArray::new())),
                ("invalid_message", Value::from("This value is not valid.")),
                ("invalid_message_parameters", Value::Array(PhpArray::new())),
                ("allow_extra_fields", Value::Bool(false)),
                (
                    "extra_fields_message",
                    Value::from("This form should not contain extra fields."),
                ),
            ])?;
            resolver.set_allowed_types(
                "constraints",
                [CONSTRAINT, "Symfony\\Component\\Validator\\Constraint[]"],
            )?;
            resolver.set_normalizer("constraints", constraints_normalizer)?;
            Ok(())
        })()
        .map_err(|e| resolver_error(&e))
    }

    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
