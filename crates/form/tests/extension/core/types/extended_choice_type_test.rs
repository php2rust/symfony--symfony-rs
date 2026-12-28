//! Port of Extension/Core/Type/ExtendedChoiceTypeTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Core/Type/ExtendedChoiceTypeTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::choice_list::view::ChoiceView;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::{
    country_type, currency_type, language_type, locale_type, timezone_type,
};
use php2rs_rustfony_form::form_factory_interface::FormFactoryRef;
use php2rs_rustfony_form::form_type_extension_interface::FormTypeExtensionRef;
use php2rs_rustfony_form::forms;

use crate::fixtures::choice_type_extensions::{ChoiceTypeExtension, LazyChoiceTypeExtension};

/// `provideTestedTypes()`.
const TESTED_TYPES: [&str; 5] = [
    country_type::CLASS,
    currency_type::CLASS,
    language_type::CLASS,
    locale_type::CLASS,
    timezone_type::CLASS,
];

/// `Forms::createFormFactoryBuilder()->addTypeExtension($extension)
/// ->getFormFactory()`.
fn factory(extension: &FormTypeExtensionRef) -> FormFactoryRef {
    let mut builder = forms::create_form_factory_builder();
    builder.add_type_extension(extension);
    builder.get_form_factory()
}

/// `$factory->create($type, null, $options)->createView()->vars['choices']`.
fn choices(
    factory: &FormFactoryRef,
    type_: &str,
    options: PhpArray,
) -> Result<Vec<ChoiceView>, Error> {
    let view = factory
        .create(type_, Value::Null, options)?
        .create_view(None)?;
    let Value::Array(choices) = view.var("choices") else {
        return Ok(Vec::new());
    };
    Ok(choices
        .iter()
        .filter_map(|(_, choice)| choice.as_object()?.downcast_ref::<ChoiceView>().cloned())
        .collect())
}

/// Checks the label and the value of a choice view.
#[track_caller]
fn assert_choice(choice: &ChoiceView, label: &str, value: &str) {
    assert!(
        choice.label.identical(&Value::from(label)),
        "label {:?}",
        choice.label
    );
    assert_eq!(value, choice.value.to_string_lossy());
}

#[test]
fn testChoicesAreOverridden() -> Result<(), Error> {
    for type_ in TESTED_TYPES {
        let extension: FormTypeExtensionRef = Arc::new(ChoiceTypeExtension {
            extended_type: type_.to_owned(),
        });
        let factory = factory(&extension);

        let choices = choices(&factory, type_, arr!["choice_loader" => Value::Null])?;

        assert_eq!(2, choices.len());
        assert_choice(&choices[0], "A", "a");
        assert_choice(&choices[1], "B", "b");
    }
    Ok(())
}

#[test]
fn testChoiceLoaderIsOverridden() -> Result<(), Error> {
    for type_ in TESTED_TYPES {
        let extension: FormTypeExtensionRef = Arc::new(LazyChoiceTypeExtension {
            extended_type: type_.to_owned(),
        });
        let factory = factory(&extension);

        let choices = choices(&factory, type_, PhpArray::new())?;

        assert_eq!(2, choices.len());
        assert_choice(&choices[0], "Lazy A", "lazy_a");
        assert_choice(&choices[1], "Lazy B", "lazy_b");
    }
    Ok(())
}
