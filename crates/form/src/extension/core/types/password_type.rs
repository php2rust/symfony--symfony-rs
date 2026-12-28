//! Port of Symfony\Component\Form\Extension\Core\Type\PasswordType.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/Type/PasswordType.php

use std::any::Any;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_options_resolver::OptionsResolver;

use super::{option, resolver_error, text_type};
use crate::exception::Error;
use crate::form_interface::FormRef;
use crate::form_type_interface::FormTypeInterface;
use crate::form_view::FormViewRef;

/// `PasswordType::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\PasswordType";

/// `PasswordType`: a password input, which is empty by default.
#[derive(Debug, Default, Clone, Copy)]
pub struct PasswordType;

impl FormTypeInterface for PasswordType {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn build_view(
        &self,
        view: &FormViewRef,
        form: &FormRef,
        options: &PhpArray,
    ) -> Result<(), Error> {
        if option(options, "always_empty").is_truthy() || !form.is_submitted() {
            view.set_var("value", Value::from(""));
        }
        Ok(())
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        resolver
            .set_defaults([
                ("always_empty", Value::from(true)),
                ("trim", Value::from(false)),
                ("invalid_message", Value::from("The password is invalid.")),
            ])
            .map(drop)
            .map_err(|e| resolver_error(&e))
    }

    fn get_parent(&self) -> Option<String> {
        Some(text_type::CLASS.to_owned())
    }

    fn get_block_prefix(&self) -> String {
        "password".to_owned()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
