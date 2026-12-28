//! Port of Symfony\Component\Form\Extension\Core\Type\UlidType.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/Type/UlidType.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_options_resolver::OptionsResolver;

use super::resolver_error;
use crate::exception::Error;
use crate::extension::core::data_transformer::UlidToStringTransformer;
use crate::form_builder_interface::FormBuilderInterface;
use crate::form_type_interface::FormTypeInterface;

/// `UlidType::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\UlidType";

/// `UlidType`: a `Ulid` as its string.
#[derive(Debug, Default, Clone, Copy)]
pub struct UlidType;

impl FormTypeInterface for UlidType {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        let _ = options;
        builder.add_view_transformer(Arc::new(UlidToStringTransformer), false)
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        resolver
            .set_defaults([
                ("compound", Value::from(false)),
                ("invalid_message", Value::from("Please enter a valid ULID.")),
            ])
            .map(drop)
            .map_err(|e| resolver_error(&e))
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
