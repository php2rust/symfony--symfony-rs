//! Port of Tests/Fixtures/ChoiceSubType.php.
//!
//! Upstream: symfony/form Tests/Fixtures/ChoiceSubType.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::choice_type;
use php2rs_rustfony_form::form_registry::register_type;
use php2rs_rustfony_form::form_type_interface::FormTypeInterface;
use symfony_options_resolver::{DefaultValue, OptionClosure, OptionsResolver};

/// `ChoiceSubType`: an expanded `ChoiceType` whose `choices` normalizer
/// returns fixed choices.
#[derive(Debug, Default, Clone, Copy)]
pub struct ChoiceSubType;

impl ChoiceSubType {
    pub const CLASS: &'static str = "Symfony\\Component\\Form\\Tests\\Fixtures\\ChoiceSubType";
}

impl FormTypeInterface for ChoiceSubType {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        (|| {
            resolver.set_defaults([("expanded", DefaultValue::from(true))])?;
            resolver.set_normalizer(
                "choices",
                OptionClosure::new(|_, _| {
                    Ok(Value::from(
                        arr!["attr1" => "Attribute 1", "attr2" => "Attribute 2"],
                    ))
                }),
            )?;
            Ok(())
        })()
        .map_err(|e: symfony_options_resolver::exception::Error| super::resolver_error(&e))
    }

    fn get_parent(&self) -> Option<String> {
        Some(choice_type::CLASS.to_owned())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Makes the fixture known to `new $class()`.
pub fn register() {
    register_type(ChoiceSubType::CLASS, || Arc::new(ChoiceSubType));
}
