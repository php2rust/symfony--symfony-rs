//! Port of Symfony\Component\Form\Extension\Core\Type\SubmitType.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/Type/SubmitType.php

use std::any::Any;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_options_resolver::OptionsResolver;

use super::{button_type, option, resolver_error};
use crate::exception::Error;
use crate::form_interface::FormRef;
use crate::form_type_interface::FormTypeInterface;
use crate::form_view::FormViewRef;

/// `SubmitType::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\SubmitType";

/// `SubmitType`: a submit button.
#[derive(Debug, Default, Clone, Copy)]
pub struct SubmitType;

impl FormTypeInterface for SubmitType {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn build_view(
        &self,
        view: &FormViewRef,
        form: &FormRef,
        options: &PhpArray,
    ) -> Result<(), Error> {
        let clicked = form.is_clicked().unwrap_or(false);
        let validate = option(options, "validate").is_truthy();
        view.with_vars(|vars| {
            vars.insert(Key::from("clicked"), Value::Bool(clicked));
            if !validate {
                let mut attr = match vars.get(&Key::from("attr")) {
                    Some(Value::Array(attr)) => attr.clone(),
                    _ => PhpArray::new(),
                };
                attr.insert(Key::from("formnovalidate"), Value::Bool(true));
                vars.insert(Key::from("attr"), Value::Array(attr));
            }
        });
        Ok(())
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        (|| {
            resolver.set_default("validate", Value::Bool(true))?;
            resolver.set_allowed_types("validate", "bool")?;
            Ok(())
        })()
        .map_err(|e| resolver_error(&e))
    }

    fn get_parent(&self) -> Option<String> {
        Some(button_type::CLASS.to_owned())
    }

    fn get_block_prefix(&self) -> String {
        "submit".to_owned()
    }

    fn is_submit_button_type(&self) -> bool {
        true
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
