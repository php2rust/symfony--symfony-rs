//! Port of Symfony\Component\Form\Extension\Core\Type\RangeType.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/Type/RangeType.php

use std::any::Any;

use symfony_options_resolver::OptionsResolver;

use super::{resolver_error, text_type};
use crate::exception::Error;
use crate::form_type_interface::FormTypeInterface;

/// `RangeType::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\RangeType";

/// `RangeType`: a range input.
#[derive(Debug, Default, Clone, Copy)]
pub struct RangeType;

impl FormTypeInterface for RangeType {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        resolver
            .set_defaults([("invalid_message", "Please choose a valid range.")])
            .map(drop)
            .map_err(|e| resolver_error(&e))
    }

    fn get_parent(&self) -> Option<String> {
        Some(text_type::CLASS.to_owned())
    }

    fn get_block_prefix(&self) -> String {
        "range".to_owned()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
