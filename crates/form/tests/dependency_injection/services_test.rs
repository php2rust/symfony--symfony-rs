//! The constructors of the form services: the `translator` service, the
//! upload messages, the storage of form flows and the enum guesser.
//!
//! Upstream: none

#![allow(
    clippy::unwrap_used,
    reason = "test helpers; a panic is a test failure"
)]

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value, php_array};
use php2rs_rustfony_form::dependency_injection::services::{
    form_type_extension_of, form_type_guesser_of, form_type_of, register_classes,
};
use php2rs_rustfony_form::extension::core::core_extension::core_extension;
use php2rs_rustfony_form::extension::core::types::{choice_type, color_type, file_type, form_type};
use php2rs_rustfony_form::flow::types::form_flow_type;
use php2rs_rustfony_form::form_factory_builder::FormFactoryBuilder;
use php2rs_rustfony_form::form_factory_interface::FormFactoryInterface;
use php2rs_rustfony_form::preloaded_extension::PreloadedExtension;
use rstest::rstest;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::exception::Result as DiResult;
use symfony_translation_contracts::TranslatorInterface;
use symfony_translation_contracts::translator_object::{TRANSLATOR_INTERFACE, TranslatorObject};

const TRANSFORMATION_FAILURE: &str =
    "Symfony\\Component\\Form\\Extension\\Core\\Type\\TransformationFailureExtension";
const VIOLATION_MAPPER: &str =
    "Symfony\\Component\\Form\\Extension\\Validator\\ViolationMapper\\ViolationMapper";
const UPLOAD_VALIDATOR: &str =
    "Symfony\\Component\\Form\\Extension\\Validator\\Type\\UploadValidatorExtension";
const FLOW_STORAGE: &str = "Symfony\\Component\\Form\\Extension\\HttpFoundation\\Type\\FormFlowTypeSessionDataStorageExtension";
const ENUM_GUESSER: &str = "Symfony\\Component\\Form\\EnumFormTypeGuesser";

/// `trans()` gives `[$domain] $id`.
struct MarkingTranslator;

impl TranslatorInterface for MarkingTranslator {
    fn trans(
        &self,
        id: Option<&[u8]>,
        _parameters: &PhpArray,
        domain: Option<&str>,
        _locale: Option<&str>,
    ) -> Result<PhpString, Thrown> {
        Ok(PhpString::from(format!(
            "[{}] {}",
            domain.unwrap_or_default(),
            String::from_utf8_lossy(id.unwrap_or_default())
        )))
    }

    fn get_locale(&self) -> String {
        "en".to_owned()
    }
}

fn translator() -> Value {
    Value::new_object(TranslatorObject::new(
        &[TRANSLATOR_INTERFACE],
        Arc::new(MarkingTranslator),
    ))
}

/// `new $class(...$arguments)`.
fn construct(class: &str, arguments: &PhpArray) -> DiResult<Value> {
    let mut registry = ClassRegistry::new();
    register_classes(&mut registry);
    registry
        .class(class)
        .unwrap()
        .constructor
        .as_ref()
        .unwrap()
        .call(arguments)
}

#[test]
fn a_form_type_translates_its_messages_with_the_translator_service() {
    let color = construct(color_type::CLASS, &php_array![translator()]).unwrap();
    // The first extension that has a type gives it, so this one is before the
    // core extension, whose own type has no translator.
    let mut builder = FormFactoryBuilder::new(false);
    builder
        .add_extension(Arc::new(PreloadedExtension::new(
            vec![form_type_of(&color).unwrap()],
            Vec::new(),
            None,
        )))
        .add_extension(Arc::new(core_extension()));
    let form = builder
        .get_form_factory()
        .create(color_type::CLASS, Value::Null, php_array!["html5" => true])
        .unwrap();
    form.submit(Value::from("foo"), true).unwrap();

    let errors = form.get_errors(false, true).unwrap();
    assert_eq!(1, errors.count());
    assert!(
        errors
            .to_string()
            .contains("[validators] This value is not a valid HTML5 color."),
        "{errors}"
    );
}

#[test]
fn the_other_services_take_the_translator() {
    for (class, arguments) in [
        (choice_type::CLASS, php_array![Value::Null, translator()]),
        (file_type::CLASS, php_array![translator()]),
        (TRANSFORMATION_FAILURE, php_array![translator()]),
        (VIOLATION_MAPPER, php_array![Value::Null, translator()]),
        (UPLOAD_VALIDATOR, php_array![translator(), "validators"]),
    ] {
        let service = construct(class, &arguments).unwrap();
        assert_eq!(class, service.debug_type());
    }
}

#[test]
fn a_translator_argument_of_another_type_is_a_type_error() {
    let object = php2rs_compatibility_tools::value::object::StdClass::object(PhpArray::new());
    let error = construct(color_type::CLASS, &php_array![object]).unwrap_err();
    assert!(
        error.message().contains("TranslatorInterface"),
        "{}",
        error.message()
    );
}

#[test]
fn the_extensions_know_their_types() {
    let upload = construct(UPLOAD_VALIDATOR, &php_array![translator(), "validators"]).unwrap();
    assert_eq!(
        vec![form_type::CLASS.to_owned()],
        form_type_extension_of(&upload)
            .unwrap()
            .get_extended_types()
    );
    let flow = construct(FLOW_STORAGE, &php_array![Value::Null]).unwrap();
    assert_eq!(
        vec![form_flow_type::CLASS.to_owned()],
        form_type_extension_of(&flow).unwrap().get_extended_types()
    );
    let guesser = construct(ENUM_GUESSER, &PhpArray::new()).unwrap();
    assert!(form_type_guesser_of(&guesser).is_some());
}

#[rstest]
#[case::post_max_size_is_not_exceeded("hasPostMaxSizeBeenExceeded", Value::Bool(false))]
#[case::post_max_size("getPostMaxSize", Value::Int(8 * 1024 * 1024))]
#[case::normalized_ini_post_max_size("getNormalizedIniPostMaxSize", Value::from("8M"))]
fn the_server_parameters_answer_by_name(#[case] method: &str, #[case] expected: Value) {
    let params = construct(
        "Symfony\\Component\\Form\\Util\\ServerParams",
        &PhpArray::new(),
    )
    .expect("the service is made");
    let object = params.as_object().expect("an object");

    let value = object
        .call_method(method, &[])
        .expect("the method is there")
        .expect("no exception");

    assert!(value.identical(&expected), "{value:?}");
}
