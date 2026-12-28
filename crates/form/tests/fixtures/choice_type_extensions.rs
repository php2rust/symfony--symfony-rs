//! Port of Tests/Fixtures/ChoiceTypeExtension.php and
//! LazyChoiceTypeExtension.php.
//!
//! Their `static $extendedType` is a field here: the tests set it before
//! they make the extension, and only that extension reads it.
//!
//! Upstream: symfony/form Tests/Fixtures/ChoiceTypeExtension.php Tests/Fixtures/LazyChoiceTypeExtension.php

use std::any::Any;

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_form::callable::Callable;
use php2rs_rustfony_form::choice_list::ChoiceList;
use php2rs_rustfony_form::choice_list::values::choice_loader_value;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::form_type_extension_interface::FormTypeExtensionInterface;
use symfony_options_resolver::OptionsResolver;

/// `ChoiceTypeExtension`: the `choices` are `A` and `B`.
#[derive(Debug, Clone)]
pub struct ChoiceTypeExtension {
    /// `ChoiceTypeExtension::$extendedType`.
    pub extended_type: String,
}

impl FormTypeExtensionInterface for ChoiceTypeExtension {
    fn get_extended_types(&self) -> Vec<String> {
        vec![self.extended_type.clone()]
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        resolver
            .set_default("choices", Value::from(arr!["A" => "a", "B" => "b"]))
            .map(drop)
            .map_err(|e| super::resolver_error(&e))
    }

    fn class(&self) -> &'static str {
        "Symfony\\Component\\Form\\Tests\\Fixtures\\ChoiceTypeExtension"
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// `LazyChoiceTypeExtension`: the `choice_loader` loads `Lazy A` and
/// `Lazy B`.
#[derive(Debug, Clone)]
pub struct LazyChoiceTypeExtension {
    /// `LazyChoiceTypeExtension::$extendedType`.
    pub extended_type: String,
}

impl FormTypeExtensionInterface for LazyChoiceTypeExtension {
    fn get_extended_types(&self) -> Vec<String> {
        vec![self.extended_type.clone()]
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        let loader = ChoiceList::lazy(
            self,
            Callable::new(|_| {
                Ok(Value::from(
                    arr!["Lazy A" => "lazy_a", "Lazy B" => "lazy_b"],
                ))
            }),
            &Value::Null,
        );
        resolver
            .set_default("choice_loader", choice_loader_value(loader))
            .map(drop)
            .map_err(|e| super::resolver_error(&e))
    }

    fn class(&self) -> &'static str {
        "Symfony\\Component\\Form\\Tests\\Fixtures\\LazyChoiceTypeExtension"
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
