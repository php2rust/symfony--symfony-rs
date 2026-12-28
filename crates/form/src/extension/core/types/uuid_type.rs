//! Port of Symfony\Component\Form\Extension\Core\Type\UuidType.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/Type/UuidType.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_options_resolver::OptionsResolver;

use super::resolver_error;
use crate::exception::Error;
use crate::extension::core::data_transformer::UuidToStringTransformer;
use crate::form_builder_interface::FormBuilderInterface;
use crate::form_type_interface::FormTypeInterface;

/// `UuidType::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\UuidType";

/// `UuidType`: a `Uuid` as its string.
#[derive(Debug, Default, Clone, Copy)]
pub struct UuidType;

impl FormTypeInterface for UuidType {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        let _ = options;
        builder.add_view_transformer(Arc::new(UuidToStringTransformer), false)
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        resolver
            .set_defaults([
                ("compound", Value::from(false)),
                ("invalid_message", Value::from("Please enter a valid UUID.")),
            ])
            .map(drop)
            .map_err(|e| resolver_error(&e))
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
