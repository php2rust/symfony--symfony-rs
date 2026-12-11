//! Port of Symfony\Component\Form\Extension\Core\Type\RadioType.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/Type/RadioType.php

use std::any::Any;

use symfony_options_resolver::{DefaultValue, OptionsResolver};

use super::{checkbox_type, resolver_error};
use crate::exception::Error;
use crate::form_type_interface::FormTypeInterface;

/// `RadioType::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\RadioType";

/// `RadioType`: a radio button, a checkbox of which only one in a group
/// is checked.
#[derive(Debug, Default, Clone, Copy)]
pub struct RadioType;

impl FormTypeInterface for RadioType {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        resolver
            .set_defaults([(
                "invalid_message",
                DefaultValue::from("Please select a valid option."),
            )])
            .map(drop)
            .map_err(|e| resolver_error(&e))
    }

    fn get_parent(&self) -> Option<String> {
        Some(checkbox_type::CLASS.to_owned())
    }

    fn get_block_prefix(&self) -> String {
        "radio".to_owned()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
