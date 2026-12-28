//! Port of Extension/Core/Type/ChoiceTypeTranslationTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Core/Type/ChoiceTypeTranslationTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value};
use php2rs_rustfony_form::abstract_extension::AbstractExtension;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::core_extension::CoreLoader;
use php2rs_rustfony_form::extension::core::types::choice_type;
use php2rs_rustfony_form::form_factory_builder::FormFactoryBuilder;
use php2rs_rustfony_form::form_factory_interface::FormFactoryRef;
use php2rs_rustfony_form::form_interface::FormRef;
use symfony_translation_contracts::{TranslatorInterface, strtr};

use crate::common::object;

/// `$this->createStub(TranslatorInterface::class)` whose `trans()` returns
/// `strtr(sprintf('Translation of: %s', $key), $params)`.
#[derive(Debug)]
struct TranslatorStub;

impl TranslatorInterface for TranslatorStub {
    fn trans(
        &self,
        id: Option<&[u8]>,
        parameters: &PhpArray,
        _domain: Option<&str>,
        _locale: Option<&str>,
    ) -> Result<PhpString, Thrown> {
        let mut message = b"Translation of: ".to_vec();
        message.extend_from_slice(id.unwrap_or_default());
        strtr(&message, parameters)
    }

    fn get_locale(&self) -> String {
        String::new()
    }
}

/// `$this->factory`, with `getExtensions()`: a `CoreExtension` with the
/// translator stub.
fn factory() -> FormFactoryRef {
    let mut builder = FormFactoryBuilder::new(true);
    builder.add_extension(Arc::new(AbstractExtension::new(CoreLoader::new(
        None,
        None,
        Some(Arc::new(TranslatorStub)),
    ))));
    builder.get_form_factory()
}

/// `$this->choices`.
fn choices() -> PhpArray {
    arr!["Bernhard" => "a", "Fabien" => "b", "Kris" => "c", "Jon" => "d", "Roman" => "e"]
}

/// A multiple field with a custom `invalid_message`.
fn create() -> Result<FormRef, Error> {
    factory().create(
        choice_type::CLASS,
        Value::Null,
        arr![
            "multiple" => true,
            "expanded" => false,
            "choices" => choices(),
            "invalid_message" => "You are not able to use value \"{{ value }}\"",
        ],
    )
}

#[test]
fn testInvalidMessageAwarenessForMultiple() -> Result<(), Error> {
    let form = create()?;

    form.submit(Value::from(list!["My invalid choice"]), true)?;
    assert_eq!(
        "ERROR: Translation of: You are not able to use value \"My invalid choice\"\n",
        form.get_errors(true, true)?.to_string()
    );
    Ok(())
}

#[test]
fn testInvalidMessageAwarenessForMultipleWithoutScalarOrArrayViewData() -> Result<(), Error> {
    let form = create()?;

    form.submit(object(PhpArray::new()), true)?;
    assert_eq!(
        "ERROR: Translation of: You are not able to use value \"stdClass\"\n",
        form.get_errors(true, true)?.to_string()
    );
    Ok(())
}
