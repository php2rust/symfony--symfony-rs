//! Port of Symfony\Component\Form\Extension\Core\Type\HiddenType.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/Type/HiddenType.php

use std::any::Any;

use php2rs_compatibility_tools::value::Value;
use symfony_options_resolver::OptionsResolver;

use super::resolver_error;
use crate::exception::Error;
use crate::form_type_interface::FormTypeInterface;

/// `HiddenType::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\HiddenType";

/// `HiddenType`: a hidden input, whose errors go to its parent.
#[derive(Debug, Default, Clone, Copy)]
pub struct HiddenType;

impl FormTypeInterface for HiddenType {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        resolver
            .set_defaults([
                // hidden fields cannot have a required attribute
                ("required", Value::from(false)),
                // Pass errors to the parent
                ("error_bubbling", Value::from(true)),
                ("compound", Value::from(false)),
                (
                    "invalid_message",
                    Value::from("The hidden field is invalid."),
                ),
            ])
            .map(drop)
            .map_err(|e| resolver_error(&e))
    }

    fn get_block_prefix(&self) -> String {
        "hidden".to_owned()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
