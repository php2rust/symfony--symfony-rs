//! Port of Symfony\Component\Form\Extension\Core\Type\SearchType.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/Type/SearchType.php

use std::any::Any;

use php2rs_compatibility_tools::value::Value;
use symfony_options_resolver::OptionsResolver;

use super::{resolver_error, text_type};
use crate::exception::Error;
use crate::form_type_interface::FormTypeInterface;

/// `SearchType::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\SearchType";

/// `SearchType`: a search input.
#[derive(Debug, Default, Clone, Copy)]
pub struct SearchType;

impl FormTypeInterface for SearchType {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        resolver
            .set_defaults([(
                "invalid_message",
                Value::from("Please enter a valid search term."),
            )])
            .map(drop)
            .map_err(|e| resolver_error(&e))
    }

    fn get_parent(&self) -> Option<String> {
        Some(text_type::CLASS.to_owned())
    }

    fn get_block_prefix(&self) -> String {
        "search".to_owned()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
