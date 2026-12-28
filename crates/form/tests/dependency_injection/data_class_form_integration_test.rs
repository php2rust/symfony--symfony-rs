//! Port of Symfony\Component\Form\Tests\DependencyInjection\DataClassFormIntegrationTest.php.
//!
//! Upstream: symfony/form Tests/DependencyInjection/DataClassFormIntegrationTest.php

#![allow(
    clippy::expect_used,
    reason = "test helpers; a panic is a test failure"
)]

use std::any::Any;
use std::ops::Deref;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::reflection::{ClassInfo, MethodInfo, ParameterInfo};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::choice_list::view::ChoiceView;
use php2rs_rustfony_form::dependency_injection::FormPass;
use php2rs_rustfony_form::dependency_injection::services::{
    extended_types, form_extension_of, form_type_extension_value, form_type_guesser_value,
    register_classes,
};
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::{date_time_type, integer_type};
use php2rs_rustfony_form::form_builder_interface::{BuilderChild, FormBuilderInterface};
use php2rs_rustfony_form::form_factory_interface::FormFactoryRef;
use php2rs_rustfony_form::form_type_extension_interface::FormTypeExtensionInterface;
use php2rs_rustfony_form::type_info_form_type_guesser::TypeInfoFormTypeGuesser;
use php2rs_rustfony_form::{Callable, FormRef, forms};
use symfony_dependency_injection::argument::IteratorArgument;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_dependency_injection::{
    ContainerBuilder, InvalidBehavior, Result as DiResult, service_locator,
};
use symfony_php_classes::{Body, UserClass};

use crate::common::assert_exception;
use crate::fixtures::as_form_type::{
    self, ADMIN_DATA, CAR_DATA, COMPANION_DATA, KEYNOTE_SPEAKER_DATA, PERCENT_DATA, REFERENCE_DATA,
    RENAMED_FIELD_DATA, SPEAKER_DATA, TYPED_FIELDS_DATA, USER_DATA, VEHICLE_DATA,
};
use crate::fixtures::classes::{self, call, get};

const DI_EXTENSION: &str =
    "Symfony\\Component\\Form\\Extension\\DependencyInjection\\DependencyInjectionExtension";
const TYPE_INFO_GUESSER: &str = "Symfony\\Component\\Form\\TypeInfoFormTypeGuesser";
const COLOR_LABELER: &str = "Symfony\\Component\\Form\\Tests\\DependencyInjection\\ColorLabeler";
const DATE_POINT: &str = "Symfony\\Component\\Clock\\DatePoint";

/// A type extension that adds the unmapped field `field` to the form of
/// the class `extended`.
#[derive(Debug)]
struct FieldExtension {
    class: &'static str,
    extended: &'static str,
    field: &'static str,
}

/// `UserDataExtension`.
const USER_DATA_EXTENSION: FieldExtension = FieldExtension {
    class: "Symfony\\Component\\Form\\Tests\\DependencyInjection\\UserDataExtension",
    extended: USER_DATA,
    field: "extra",
};

/// `CompanionExtension`.
const COMPANION_EXTENSION: FieldExtension = FieldExtension {
    class: "Symfony\\Component\\Form\\Tests\\DependencyInjection\\CompanionExtension",
    extended: COMPANION_DATA,
    field: "companion",
};

impl FormTypeExtensionInterface for FieldExtension {
    fn get_extended_types(&self) -> Vec<String> {
        vec![self.extended.to_owned()]
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        _options: &PhpArray,
    ) -> Result<(), Error> {
        builder.add(
            BuilderChild::from(self.field),
            None,
            arr!["mapped" => false],
        )?;
        Ok(())
    }

    fn class(&self) -> &'static str {
        self.class
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// `ColorLabeler`: `label()` gives the choice in upper case.
fn color_labeler() -> Value {
    classes::declare(
        UserClass::new(
            ClassInfo::new(COLOR_LABELER).method(
                MethodInfo::new("label")
                    .parameter(ParameterInfo::new("choice").typed("string"))
                    .returns("string"),
            ),
        )
        .body(
            "label",
            Body::rust(|_, arguments| {
                let choice = arguments.first().and_then(Value::to_php_string);
                let choice = choice.unwrap_or_default().as_bytes().to_ascii_uppercase();
                Ok(Value::String(choice.into()))
            }),
        ),
        &[],
    );
    classes::new(COLOR_LABELER, PhpArray::new())
}

/// The classes that the containers of this test use.
fn registry() -> Arc<ClassRegistry> {
    let mut registry = ClassRegistry::new();
    service_locator::register_classes(&mut registry);
    register_classes(&mut registry);
    as_form_type::reflect(&mut registry);
    registry
        .add_class(ClassMetadata::class(COLOR_LABELER).with_constructor(|_| Ok(color_labeler())));
    registry.add_class(
        ClassMetadata::class(TYPE_INFO_GUESSER).with_constructor(|_| {
            Ok(form_type_guesser_value(
                TYPE_INFO_GUESSER,
                Arc::new(TypeInfoFormTypeGuesser::new(None, None)),
            ))
        }),
    );
    for extension in [USER_DATA_EXTENSION, COMPANION_EXTENSION] {
        let (class, types) = (extension.class, extension.get_extended_types());
        let extension = Arc::new(extension);
        registry.add_class(
            ClassMetadata::class(class).with_constructor(move |_| {
                Ok(form_type_extension_value(Arc::clone(&extension) as _))
            }),
        );
        extended_types(&mut registry, class, &types);
    }
    Arc::new(registry)
}

/// `$container->register($class, $class)->addResourceTag('form.data_class')`.
fn register_data_class(container: &mut ContainerBuilder, class: &str) -> DiResult<()> {
    container
        .register(class, Some(class))?
        .add_resource_tag("form.data_class", PhpArray::new());
    Ok(())
}

/// A form factory, with the container that its extension reads.
struct Factory {
    factory: FormFactoryRef,
    _container: Arc<Mutex<ContainerBuilder>>,
}

impl Deref for Factory {
    type Target = FormFactoryRef;

    fn deref(&self) -> &FormFactoryRef {
        &self.factory
    }
}

/// `createFormFactory($configurator)`.
fn create_form_factory(
    configurator: impl FnOnce(&mut ContainerBuilder) -> DiResult<()>,
) -> DiResult<Factory> {
    as_form_type::load();
    let mut container = ContainerBuilder::new();
    container.set_class_registry(registry());
    container
        .register("form.extension", Some(DI_EXTENSION))?
        .set_public(true)
        .set_arguments(PhpArray::list([
            Value::Null,
            Value::Array(PhpArray::new()),
            Value::from(IteratorArgument::new(PhpArray::new())),
        ]));
    container.add_compiler_pass(Pass::new(FormPass::new()), PassType::BeforeOptimization, 0)?;

    register_data_class(&mut container, USER_DATA)?;
    register_data_class(&mut container, ADMIN_DATA)?;
    container
        .register(&format!(".abstract.{VEHICLE_DATA}"), Some(VEHICLE_DATA))?
        .set_abstract(true)
        .add_resource_tag("form.data_class", PhpArray::new());
    register_data_class(&mut container, CAR_DATA)?;

    configurator(&mut container)?;

    container.compile(false)?;

    let container = Arc::new(Mutex::new(container));
    let extension = {
        let mut builder = container.lock().expect("the container");
        builder.set_shared(Arc::downgrade(&container));
        builder.get("form.extension", InvalidBehavior::Exception)?
    };
    let factory = forms::create_form_factory_builder()
        .add_extension(
            extension
                .as_ref()
                .and_then(form_extension_of)
                .expect("a form extension"),
        )
        .get_form_factory();
    Ok(Factory {
        factory,
        _container: container,
    })
}

/// The factory of a container with one more data class.
fn factory_with(class: &str) -> DiResult<Factory> {
    create_form_factory(|container| register_data_class(container, class))
}

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// `new $class()`.
fn new(class: &str) -> Value {
    as_form_type::load();
    classes::new(class, PhpArray::new())
}

/// `$factory->create($class, $data)`.
fn create(factory: &FormFactoryRef, class: &str, data: &Value) -> Result<FormRef, Error> {
    factory.create(class, data.clone(), PhpArray::new())
}

/// `assertSame($expected, array_keys($form->all()))`.
#[track_caller]
fn assert_fields(expected: &[&str], form: &FormRef) {
    let names: Vec<String> = form.all().into_iter().map(|(name, _)| name).collect();
    assert_eq!(expected, names);
}

/// `$form->getConfig()->getOption($name)`.
fn option(form: &FormRef, name: &str) -> Value {
    form.get_config().get_option(name, Value::Null)
}

/// The properties of the object have these values.
#[track_caller]
fn assert_properties<const N: usize>(expected: [(&str, Value); N], object: &Value) {
    for (name, value) in expected {
        let actual = get(object, name);
        assert!(value.identical(&actual), "{name} is {actual:?}");
    }
}

/// `$form->createView()->vars['block_prefixes']` contains the prefix.
#[track_caller]
fn assert_block_prefix(prefix: &str, form: &FormRef) -> Result<(), Error> {
    let prefixes = form.create_view(None)?.var("block_prefixes");
    let prefixes = prefixes.as_array().expect("block prefixes");
    assert!(
        prefixes.values().any(|value| *value == Value::from(prefix)),
        "no {prefix} in {prefixes:?}"
    );
    Ok(())
}

#[test]
fn testCreateFormFromDataClass() -> TestResult {
    let factory = create_form_factory(|_| Ok(()))?;

    let user = new(USER_DATA);
    let form = create(&factory, USER_DATA, &user)?;

    assert_fields(&["name", "bio", "publicName"], &form);
    assert_eq!(Value::from("User"), option(&form, "label"));
    assert_eq!(Value::from(USER_DATA), option(&form, "data_class"));
    assert_block_prefix("user_data", &form)?;

    form.submit(
        Value::from(arr!["name" => "Ada", "bio" => "Hi", "publicName" => "ada"]),
        true,
    )?;

    assert!(form.is_synchronized());
    assert_properties(
        [
            ("name", "Ada".into()),
            ("bio", "Hi".into()),
            ("internalName", "ada".into()),
        ],
        &user,
    );
    Ok(())
}

#[test]
fn testFieldsAreInheritedThroughTheParentType() -> TestResult {
    let factory = create_form_factory(|_| Ok(()))?;

    let admin = new(ADMIN_DATA);
    let form = create(&factory, ADMIN_DATA, &admin)?;

    assert_fields(&["name", "bio", "publicName", "role"], &form);
    assert_eq!(Value::from(ADMIN_DATA), option(&form, "data_class"));

    form.submit(
        Value::from(arr!["name" => "Ada", "bio" => "Hi", "publicName" => "ada", "role" => "admin"]),
        true,
    )?;

    assert_properties([("role", "admin".into()), ("name", "Ada".into())], &admin);
    Ok(())
}

#[test]
fn testAbstractParentDataClass() -> TestResult {
    let factory = create_form_factory(|_| Ok(()))?;

    let car = new(CAR_DATA);
    let form = create(&factory, CAR_DATA, &car)?;

    assert_fields(&["name", "seats"], &form);

    form.submit(
        Value::from(arr!["name" => "Corvette", "seats" => "2"]),
        true,
    )?;

    assert_properties(
        [("name", "Corvette".into()), ("seats", Value::Int(2))],
        &car,
    );
    assert_block_prefix("car_data", &form)?;
    assert_block_prefix("vehicle_data", &form)?;
    Ok(())
}

#[test]
fn testFieldsAreReadFromParentClassesWithoutAsFormType() -> TestResult {
    let factory = create_form_factory(|container| {
        register_data_class(container, SPEAKER_DATA)?;
        register_data_class(container, KEYNOTE_SPEAKER_DATA)
    })?;

    let speaker = new(KEYNOTE_SPEAKER_DATA);
    let form = create(&factory, KEYNOTE_SPEAKER_DATA, &speaker)?;

    assert_fields(
        &[
            "email",
            "phoneNumber",
            "city",
            "name",
            "company",
            "bio",
            "talk",
        ],
        &form,
    );
    assert_eq!(
        Value::from("Organization"),
        option(&form.get("company")?, "label")
    );

    form.submit(
        Value::from(arr![
            "email" => "ada@example.com",
            "phoneNumber" => "555",
            "city" => "London",
            "name" => "Ada",
            "company" => "Analytical",
            "bio" => "Hi",
            "talk" => "Engines",
        ]),
        true,
    )?;

    assert!(form.is_synchronized());
    assert_eq!(Value::from("555"), call(&speaker, "getPhone"));
    assert_properties(
        [
            ("email", "ada@example.com".into()),
            ("city", "London".into()),
            ("name", "Ada".into()),
            ("company", "Analytical".into()),
            ("talk", "Engines".into()),
        ],
        &speaker,
    );
    Ok(())
}

/// The form has the unmapped field.
#[track_caller]
fn assert_unmapped(form: &FormRef, field: &str) -> Result<(), Error> {
    assert!(form.has(field));
    assert!(!form.get(field)?.get_config().get_mapped());
    Ok(())
}

/// `$container->register($class, $class)->addTag('form.type_extension')`.
fn register_extension(
    container: &mut ContainerBuilder,
    extension: &FieldExtension,
) -> DiResult<()> {
    container
        .register(extension.class, Some(extension.class))?
        .add_tag("form.type_extension", PhpArray::new());
    Ok(())
}

#[test]
fn testTypeExtensionsApplyToDataClassTypes() -> TestResult {
    let factory =
        create_form_factory(|container| register_extension(container, &USER_DATA_EXTENSION))?;

    let form = create(&factory, USER_DATA, &Value::Null)?;

    assert_unmapped(&form, "extra")?;
    Ok(())
}

#[test]
fn testLiteralPercentSignsInOptions() -> TestResult {
    let factory = factory_with(PERCENT_DATA)?;

    let form = create(&factory, PERCENT_DATA, &Value::Null)?;

    assert_eq!(Value::from("%root%"), option(&form, "label"));
    assert_eq!(
        Value::from("100% of %value%"),
        option(&form.get("rate")?, "label")
    );
    Ok(())
}

#[test]
fn testServiceReferenceInOptions() -> TestResult {
    let factory = create_form_factory(|container| {
        container.register("color_labeler", Some(COLOR_LABELER))?;
        register_data_class(container, REFERENCE_DATA)
    })?;

    let form = create(&factory, REFERENCE_DATA, &Value::Null)?;
    let choices = form.get("color")?.create_view(None)?.var("choices");

    let labels: Vec<Value> = choices
        .as_array()
        .expect("choices")
        .values()
        .filter_map(|choice| {
            let view = choice.as_object()?.downcast_ref::<ChoiceView>()?;
            Some(view.label.clone())
        })
        .collect();
    assert_eq!(vec![Value::from("RED"), Value::from("BLUE")], labels);
    Ok(())
}

#[test]
fn testTypeExtensionCanTargetADataClass() -> TestResult {
    let factory = create_form_factory(|container| {
        register_extension(container, &COMPANION_EXTENSION)?;
        register_data_class(container, COMPANION_DATA)
    })?;

    let form = create(&factory, COMPANION_DATA, &Value::Null)?;

    assert_unmapped(&form, "companion")?;
    Ok(())
}

#[test]
fn testTheEmptyDataOfARenamedFieldIsGuessedFromTheProperty() -> TestResult {
    let factory = factory_with(RENAMED_FIELD_DATA)?;

    let data = new(RENAMED_FIELD_DATA);
    let form = create(&factory, RENAMED_FIELD_DATA, &data)?;

    let empty_data =
        |name: &str| -> Result<Value, Error> { Ok(form.get(name)?.get_config().get_empty_data()) };
    assert_eq!(Value::from(""), empty_data("publicName")?);
    assert!(Callable::from_value(&empty_data("publicNickname")?).is_some());

    form.submit(
        Value::from(arr!["publicName" => "", "publicNickname" => ""]),
        true,
    )?;

    assert!(form.is_synchronized());
    assert_properties(
        [
            ("internalName", "".into()),
            ("internalNickname", Value::Null),
        ],
        &data,
    );
    Ok(())
}

#[test]
fn testFieldTypesAreGuessedFromTheDeclaredTypesOfTheProperties() -> TestResult {
    let factory = create_form_factory(|container| {
        container
            .register("form.type_guesser.type_info", Some(TYPE_INFO_GUESSER))?
            .add_tag("form.type_guesser", PhpArray::new());
        register_data_class(container, TYPED_FIELDS_DATA)
    })?;

    let data = new(TYPED_FIELDS_DATA);
    let form = create(&factory, TYPED_FIELDS_DATA, &data)?;

    let inner_type = |name: &str| -> Result<&'static str, Error> {
        let type_ = form.get(name)?.get_config().get_type()?;
        Ok(type_.get_inner_type().class())
    };
    for name in ["minutes", "publicAge"] {
        assert_eq!(integer_type::CLASS, inner_type(name)?);
        assert!(!form.get(name)?.is_required());
    }
    assert_eq!(date_time_type::CLASS, inner_type("startsAt")?);

    form.submit(
        Value::from(arr![
            "minutes" => "90",
            "publicAge" => "42",
            "startsAt" => "2026-10-10T18:30",
        ]),
        true,
    )?;

    assert!(form.is_synchronized());
    assert_properties(
        [("minutes", Value::Int(90)), ("internalAge", Value::Int(42))],
        &data,
    );
    let starts_at = get(&data, "startsAt");
    let class = starts_at
        .as_object()
        .map(|object| object.class().to_owned());
    assert_eq!(Some(DATE_POINT.to_owned()), class);
    let starts_at = php2rs_compatibility_tools::date::object::date_of(&starts_at).expect("a date");
    assert_eq!("2026-10-10 18:30", starts_at.format("Y-m-d H:i"));
    Ok(())
}

#[test]
fn testUndiscoveredDataClassGetsADedicatedError() -> TestResult {
    let factory = create_form_factory(|_| Ok(()))?;

    let result = create(&factory, REFERENCE_DATA, &Value::Null).map(|_| ());

    assert_eq!(
        Some(
            "Could not load type \"Symfony\\Component\\Form\\Tests\\DependencyInjection\\ReferenceData\": the class uses the #[AsFormType] attribute but is not registered as a form type. Make sure the class is discovered by the service container."
        ),
        result.as_ref().err().map(|error| error.message.as_str())
    );
    assert_exception("InvalidArgumentException", result);
    Ok(())
}
