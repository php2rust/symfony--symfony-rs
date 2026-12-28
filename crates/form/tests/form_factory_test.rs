//! Port of FormFactoryTest.php.
//!
//! Upstream: symfony/form Tests/FormFactoryTest.php

use std::any::Any;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::{
    choice_type, number_type, password_type, range_type, text_type,
};
use php2rs_rustfony_form::form_builder_interface::FormBuilderRef;
use php2rs_rustfony_form::form_factory_interface::FormFactoryInterface;
use php2rs_rustfony_form::form_type_guesser_chain::FormTypeGuesserChain;
use php2rs_rustfony_form::form_type_guesser_interface::{
    FormTypeGuesserInterface, FormTypeGuesserRef,
};
use php2rs_rustfony_form::guess::{HIGH_CONFIDENCE, MEDIUM_CONFIDENCE, TypeGuess, ValueGuess};
use php2rs_rustfony_form::preloaded_extension::PreloadedExtension;
use php2rs_rustfony_form::resolved_form_type_factory::ResolvedFormTypeFactory;
use php2rs_rustfony_form::{FormFactory, FormRegistry};

use crate::common::assert_same;
use crate::fixtures::types::ConfigurableFormType;

/// `ConfigurableFormTypeGuesser`: returns the guesses it is given.
#[derive(Default)]
struct ConfigurableFormTypeGuesser {
    type_: Mutex<Option<Arc<TypeGuess>>>,
    required: Mutex<Option<Arc<ValueGuess>>>,
    max_length: Mutex<Option<Arc<ValueGuess>>>,
    pattern: Mutex<Option<Arc<ValueGuess>>>,
}

fn get<G>(guess: &Mutex<Option<Arc<G>>>) -> Option<Arc<G>> {
    guess.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

fn set<G>(guess: &Mutex<Option<Arc<G>>>, value: Result<G, Error>) -> Result<(), Error> {
    *guess.lock().unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(value?));
    Ok(())
}

impl ConfigurableFormTypeGuesser {
    fn configure_type_guess(
        &self,
        type_: &str,
        options: PhpArray,
        confidence: i64,
    ) -> Result<(), Error> {
        set(&self.type_, TypeGuess::new(type_, options, confidence))
    }

    fn configure_required_guess(&self, required: bool, confidence: i64) -> Result<(), Error> {
        set(
            &self.required,
            ValueGuess::new(Value::from(required), confidence),
        )
    }

    fn configure_max_length_guess(&self, max_length: i64, confidence: i64) -> Result<(), Error> {
        set(
            &self.max_length,
            ValueGuess::new(Value::from(max_length), confidence),
        )
    }

    fn configure_pattern_guess(&self, pattern: &str, confidence: i64) -> Result<(), Error> {
        set(
            &self.pattern,
            ValueGuess::new(Value::from(pattern), confidence),
        )
    }
}

impl FormTypeGuesserInterface for ConfigurableFormTypeGuesser {
    fn guess_type(&self, _class: &str, _property: &str) -> Result<Option<Arc<TypeGuess>>, Error> {
        Ok(get(&self.type_))
    }

    fn guess_required(
        &self,
        _class: &str,
        _property: &str,
    ) -> Result<Option<Arc<ValueGuess>>, Error> {
        Ok(get(&self.required))
    }

    fn guess_max_length(
        &self,
        _class: &str,
        _property: &str,
    ) -> Result<Option<Arc<ValueGuess>>, Error> {
        Ok(get(&self.max_length))
    }

    fn guess_pattern(
        &self,
        _class: &str,
        _property: &str,
    ) -> Result<Option<Arc<ValueGuess>>, Error> {
        Ok(get(&self.pattern))
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// `setUp()`.
struct Fixture {
    guesser1: Arc<ConfigurableFormTypeGuesser>,
    guesser2: Arc<ConfigurableFormTypeGuesser>,
    factory: Arc<FormFactory>,
}

fn set_up() -> Fixture {
    let guesser1 = Arc::new(ConfigurableFormTypeGuesser::default());
    let guesser2 = Arc::new(ConfigurableFormTypeGuesser::default());
    let chain = FormTypeGuesserChain::new([
        Arc::clone(&guesser1) as FormTypeGuesserRef,
        Arc::clone(&guesser2) as FormTypeGuesserRef,
    ]);
    let registry = FormRegistry::new(
        vec![Arc::new(PreloadedExtension::new(
            vec![Arc::new(ConfigurableFormType)],
            vec![],
            Some(Arc::new(chain)),
        ))],
        Arc::new(ResolvedFormTypeFactory),
    );
    Fixture {
        guesser1,
        guesser2,
        factory: FormFactory::new(Arc::new(registry)),
    }
}

impl Fixture {
    /// `createBuilderForProperty('Application\Author', 'firstName', null, $options)`.
    fn builder_for_first_name(&self, options: PhpArray) -> Result<FormBuilderRef, Error> {
        self.factory.create_builder_for_property(
            "Application\\Author",
            "firstName",
            Value::Null,
            options,
        )
    }
}

/// `$builder->getOption('attr')`.
fn attr(builder: &FormBuilderRef) -> PhpArray {
    match builder.get_option("attr", Value::Null) {
        Value::Array(attr) => attr,
        other => panic!("attr is not an array: {other:?}"),
    }
}

/// The class of `$builder->getType()->getInnerType()`.
fn inner_type(builder: &FormBuilderRef) -> Option<&'static str> {
    Some(builder.get_type().ok()?.get_inner_type().class())
}

fn options_a_b() -> PhpArray {
    arr!["a" => "1", "b" => "2"]
}

#[test]
fn testCreateNamedBuilderWithTypeName() {
    let f = set_up();
    let builder = f
        .factory
        .create_named_builder(
            "name",
            ConfigurableFormType::CLASS,
            Value::Null,
            options_a_b(),
        )
        .expect("builder");

    assert!(Value::from("1").identical(&builder.get_option("a", Value::Null)));
    assert!(Value::from("2").identical(&builder.get_option("b", Value::Null)));
}

#[test]
fn testCreateNamedBuilderFillsDataOption() {
    let f = set_up();
    let builder = f
        .factory
        .create_named_builder(
            "name",
            ConfigurableFormType::CLASS,
            Value::from("DATA"),
            options_a_b(),
        )
        .expect("builder");

    assert!(Value::from("DATA").identical(&builder.get_option("data", Value::Null)));
}

#[test]
fn testCreateNamedBuilderDoesNotOverrideExistingDataOption() {
    let f = set_up();
    let builder = f
        .factory
        .create_named_builder(
            "name",
            ConfigurableFormType::CLASS,
            Value::from("DATA"),
            arr!["a" => "1", "b" => "2", "data" => "CUSTOM"],
        )
        .expect("builder");

    assert!(Value::from("CUSTOM").identical(&builder.get_option("data", Value::Null)));
}

#[test]
fn testCreateUsesBlockPrefixIfTypeGivenAsString() {
    let f = set_up();
    let form = f
        .factory
        .create(ConfigurableFormType::CLASS, Value::Null, PhpArray::new())
        .expect("form");

    assert_eq!("configurable_form_prefix", form.get_name());
}

#[test]
fn testCreateNamed() {
    let f = set_up();
    let form = f
        .factory
        .create_named(
            "name",
            ConfigurableFormType::CLASS,
            Value::Null,
            options_a_b(),
        )
        .expect("form");

    let config = form.get_config();
    assert!(Value::from("1").identical(&config.get_option("a", Value::Null)));
    assert!(Value::from("2").identical(&config.get_option("b", Value::Null)));
}

#[test]
fn testCreateBuilderForPropertyWithoutTypeGuesser() {
    let f = set_up();
    let builder = f.builder_for_first_name(PhpArray::new()).expect("builder");

    assert_eq!("firstName", builder.get_name());
}

#[test]
fn testCreateBuilderForPropertyCreatesFormWithHighestConfidence() {
    let f = set_up();
    f.guesser1
        .configure_type_guess(
            text_type::CLASS,
            arr!["attr" => arr!["maxlength" => 10]],
            MEDIUM_CONFIDENCE,
        )
        .expect("guess");
    f.guesser2
        .configure_type_guess(
            password_type::CLASS,
            arr!["attr" => arr!["maxlength" => 7]],
            HIGH_CONFIDENCE,
        )
        .expect("guess");

    let builder = f.builder_for_first_name(PhpArray::new()).expect("builder");

    assert_eq!("firstName", builder.get_name());
    assert_same(&arr!["maxlength" => 7], &attr(&builder));
    assert_eq!(Some(password_type::CLASS), inner_type(&builder));
}

#[test]
fn testCreateBuilderCreatesTextFormIfNoGuess() {
    let f = set_up();
    let builder = f.builder_for_first_name(PhpArray::new()).expect("builder");

    assert_eq!("firstName", builder.get_name());
    assert_eq!(Some(text_type::CLASS), inner_type(&builder));
}

#[test]
fn testOptionsCanBeOverridden() {
    let f = set_up();
    f.guesser1
        .configure_type_guess(
            text_type::CLASS,
            arr!["attr" => arr!["class" => "foo", "maxlength" => 10]],
            MEDIUM_CONFIDENCE,
        )
        .expect("guess");

    let builder = f
        .builder_for_first_name(arr!["attr" => arr!["maxlength" => 11]])
        .expect("builder");

    assert_eq!("firstName", builder.get_name());
    assert_same(&arr!["class" => "foo", "maxlength" => 11], &attr(&builder));
    assert_eq!(Some(text_type::CLASS), inner_type(&builder));
}

#[test]
fn testCreateBuilderUsesMaxLengthIfFound() {
    let f = set_up();
    f.guesser1
        .configure_max_length_guess(15, MEDIUM_CONFIDENCE)
        .expect("guess");
    f.guesser2
        .configure_max_length_guess(20, HIGH_CONFIDENCE)
        .expect("guess");

    let builder = f.builder_for_first_name(PhpArray::new()).expect("builder");

    assert_eq!("firstName", builder.get_name());
    assert_same(&arr!["maxlength" => 20], &attr(&builder));
    assert_eq!(Some(text_type::CLASS), inner_type(&builder));
}

#[test]
fn testCreateBuilderUsesMaxLengthAndPattern() {
    let f = set_up();
    f.guesser1
        .configure_max_length_guess(20, HIGH_CONFIDENCE)
        .expect("guess");
    f.guesser2
        .configure_pattern_guess(".{5,}", HIGH_CONFIDENCE)
        .expect("guess");

    let builder = f
        .builder_for_first_name(arr!["attr" => arr!["class" => "tinymce"]])
        .expect("builder");

    assert_eq!("firstName", builder.get_name());
    assert_same(
        &arr!["maxlength" => 20, "pattern" => ".{5,}", "class" => "tinymce"],
        &attr(&builder),
    );
    assert_eq!(Some(text_type::CLASS), inner_type(&builder));
}

#[test]
fn testCreateBuilderUsesMaxLengthAndPatternForChildrenOfTextType() {
    let f = set_up();
    f.guesser1
        .configure_type_guess(password_type::CLASS, PhpArray::new(), HIGH_CONFIDENCE)
        .expect("guess");
    f.guesser1
        .configure_max_length_guess(20, HIGH_CONFIDENCE)
        .expect("guess");
    f.guesser2
        .configure_pattern_guess(".{5,}", HIGH_CONFIDENCE)
        .expect("guess");

    let builder = f.builder_for_first_name(PhpArray::new()).expect("builder");

    assert_same(
        &arr!["maxlength" => 20, "pattern" => ".{5,}"],
        &attr(&builder),
    );
    assert_eq!(Some(password_type::CLASS), inner_type(&builder));
}

#[test]
fn testCreateBuilderIgnoresMaxLengthAndPatternForTypesOtherThanTextInputs() {
    let f = set_up();
    f.guesser1
        .configure_type_guess(choice_type::CLASS, PhpArray::new(), HIGH_CONFIDENCE)
        .expect("guess");
    f.guesser1
        .configure_max_length_guess(20, HIGH_CONFIDENCE)
        .expect("guess");
    f.guesser2
        .configure_pattern_guess(".{5,}", HIGH_CONFIDENCE)
        .expect("guess");

    let builder = f.builder_for_first_name(PhpArray::new()).expect("builder");

    assert_same(&PhpArray::new(), &attr(&builder));
    assert_eq!(Some(choice_type::CLASS), inner_type(&builder));
}

#[test]
fn testCreateBuilderKeepsExplicitAttributesForTypesOtherThanTextInputs() {
    let f = set_up();
    f.guesser1
        .configure_type_guess(choice_type::CLASS, PhpArray::new(), HIGH_CONFIDENCE)
        .expect("guess");
    f.guesser1
        .configure_max_length_guess(20, HIGH_CONFIDENCE)
        .expect("guess");

    let builder = f
        .builder_for_first_name(arr!["attr" => arr!["maxlength" => 11_i64]])
        .expect("builder");

    assert_same(&arr!["maxlength" => 11_i64], &attr(&builder));
}

#[test]
fn testCreateBuilderUsesMaxLengthAndPatternForTypesRenderedAsTextInputs() {
    let f = set_up();
    f.guesser1
        .configure_type_guess(number_type::CLASS, PhpArray::new(), HIGH_CONFIDENCE)
        .expect("guess");
    f.guesser1
        .configure_max_length_guess(4, HIGH_CONFIDENCE)
        .expect("guess");
    f.guesser2
        .configure_pattern_guess(".{1,}", HIGH_CONFIDENCE)
        .expect("guess");

    let builder = f.builder_for_first_name(PhpArray::new()).expect("builder");

    let mut expected = PhpArray::new();
    expected.insert("maxlength", Value::Int(4));
    expected.insert("pattern", Value::from(".{1,}"));
    assert_same(&expected, &attr(&builder));
    assert_eq!(Some(number_type::CLASS), inner_type(&builder));
}

#[test]
fn testCreateBuilderIgnoresMaxLengthAndPatternForChildrenOfTextTypeRenderedAsOtherInputs() {
    let f = set_up();
    f.guesser1
        .configure_type_guess(range_type::CLASS, PhpArray::new(), HIGH_CONFIDENCE)
        .expect("guess");
    f.guesser1
        .configure_max_length_guess(20, HIGH_CONFIDENCE)
        .expect("guess");
    f.guesser2
        .configure_pattern_guess(".{5,}", HIGH_CONFIDENCE)
        .expect("guess");

    let builder = f.builder_for_first_name(PhpArray::new()).expect("builder");

    assert_same(&PhpArray::new(), &attr(&builder));
    assert_eq!(Some(range_type::CLASS), inner_type(&builder));
}

#[test]
fn testCreateBuilderUsesRequiredSettingWithHighestConfidence() {
    let f = set_up();
    f.guesser1
        .configure_required_guess(true, MEDIUM_CONFIDENCE)
        .expect("guess");
    f.guesser2
        .configure_required_guess(false, HIGH_CONFIDENCE)
        .expect("guess");

    let builder = f.builder_for_first_name(PhpArray::new()).expect("builder");

    assert_eq!("firstName", builder.get_name());
    assert!(Value::from(false).identical(&builder.get_option("required", Value::Null)));
    assert_eq!(Some(text_type::CLASS), inner_type(&builder));
}

#[test]
fn testCreateBuilderUsesPatternIfFound() {
    let f = set_up();
    f.guesser1
        .configure_pattern_guess("[a-z]", MEDIUM_CONFIDENCE)
        .expect("guess");
    f.guesser2
        .configure_pattern_guess("[a-zA-Z]", HIGH_CONFIDENCE)
        .expect("guess");

    let builder = f.builder_for_first_name(PhpArray::new()).expect("builder");

    assert_eq!("firstName", builder.get_name());
    assert_same(&arr!["pattern" => "[a-zA-Z]"], &attr(&builder));
    assert_eq!(Some(text_type::CLASS), inner_type(&builder));
}
