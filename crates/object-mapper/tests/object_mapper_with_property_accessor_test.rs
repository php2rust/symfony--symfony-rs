//! Upstream: symfony/object-mapper Tests/ObjectMapperWithPropertyAccessorTest.php Tests/Fixtures/DirectAccess/InfoExtractorSpy.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::datetime::{DateTimeImmutable, TimeZone};
use php2rs_compatibility_tools::value::reflection::ClassInfo;
use php2rs_compatibility_tools::value::{Object, PhpArray, Value};
use php2rs_rustfony_object_mapper::metadata::{
    ReflectionClassMetadataFactory, ReflectionObjectMapperMetadataFactory,
    ReflectionPropertyMetadataFactory,
};
use php2rs_rustfony_object_mapper::object_mapper::{Config, PropertyAccessor as SharedAccessor};
use php2rs_rustfony_object_mapper::{ObjectMapper, Target};
use rstest::rstest;
use symfony_property_access::property_accessor::{
    MAGIC_GET, MAGIC_SET, PropertyAccessorInterface, THROW_ON_INVALID_PROPERTY_PATH,
};
use symfony_property_access::property_path_builder::PathArg;
use symfony_property_access::{Error as AccessError, PropertyAccessor};
use symfony_property_info::extractor::reflection_extractor::ReflectionExtractor;
use symfony_property_info::{
    Context, PropertyReadInfo, PropertyReadInfoExtractor, PropertyWriteInfo,
    PropertyWriteInfoExtractor,
};
use symfony_type_info::Exception;

use crate::bodies::direct_access_date;
use crate::declared::{assert_equals, get};
use crate::object_mapper_test::{assert_property, expect_error, fx, map, s, strings, to};

const INVALID_TYPE_EXCEPTION: &str =
    "Symfony\\Component\\PropertyAccess\\Exception\\InvalidTypeException";

/// `DirectAccess\InfoExtractorSpy`.
struct InfoExtractorSpy {
    lookups: Mutex<Vec<String>>,
    extractor: ReflectionExtractor,
}

impl InfoExtractorSpy {
    fn look_up(&self, what: &str, class: &ClassInfo, property: &str) {
        self.lookups
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(format!("{what} {}::{property}", class.name));
    }
}

impl PropertyReadInfoExtractor for InfoExtractorSpy {
    fn get_read_info(
        &self,
        class: &ClassInfo,
        property: &str,
        context: &Context,
    ) -> Result<Option<PropertyReadInfo>, Exception> {
        self.look_up("read", class, property);
        self.extractor.get_read_info(class, property, context)
    }
}

impl PropertyWriteInfoExtractor for InfoExtractorSpy {
    fn get_write_info(
        &self,
        class: &ClassInfo,
        property: &str,
        context: &Context,
    ) -> Result<Option<PropertyWriteInfo>, Exception> {
        self.look_up("write", class, property);
        self.extractor.get_write_info(class, property, context)
    }
}

/// A `PropertyAccessor` with the default flags that asks `extractor`.
fn accessor<E>(extractor: &Arc<E>) -> SharedAccessor
where
    E: PropertyReadInfoExtractor + PropertyWriteInfoExtractor + 'static,
{
    Arc::new(PropertyAccessor::new(
        MAGIC_GET | MAGIC_SET,
        THROW_ON_INVALID_PROPERTY_PATH,
        None,
        Some(Arc::clone(extractor) as _),
        Some(Arc::clone(extractor) as _),
    ))
}

/// `self::createMapper($propertyAccessor)`.
fn create_mapper(property_accessor: Option<SharedAccessor>) -> Arc<ObjectMapper> {
    let extractor = Arc::new(ReflectionExtractor::default());
    let property_accessor = property_accessor.unwrap_or_else(|| accessor(&extractor));
    let metadata_factory = Arc::new(ReflectionObjectMapperMetadataFactory::new());
    let class_metadata_factory = Arc::new(ReflectionClassMetadataFactory::new(Arc::clone(
        &metadata_factory,
    ) as _));
    let property_metadata_factory = ReflectionPropertyMetadataFactory::new(
        Arc::clone(&metadata_factory) as _,
        Arc::clone(&class_metadata_factory) as _,
    )
    .with_property_accessor(
        Some(Arc::clone(&property_accessor)),
        Some(Arc::clone(&extractor) as _),
        Some(extractor),
    );

    ObjectMapper::with_config(Config {
        metadata_factory: Some(metadata_factory),
        property_accessor: Some(property_accessor),
        class_metadata_factory: Some(class_metadata_factory),
        property_metadata_factory: Some(Arc::new(property_metadata_factory)),
        ..Config::default()
    })
}

/// `new $class()` of `Fixtures\DirectAccess`.
fn direct(class: &str) -> Object {
    fx(&format!("DirectAccess\\{class}"), &[])
}

fn direct_class(class: &str) -> Target {
    to(&format!("DirectAccess\\{class}"))
}

#[test]
fn testPublicPropertiesAreReadAndWrittenWithoutThePropertyAccessor() {
    let spy = Arc::new(InfoExtractorSpy {
        lookups: Mutex::default(),
        extractor: ReflectionExtractor::default(),
    });
    let mapper = create_mapper(Some(accessor(&spy)));

    let target = map(
        &*mapper,
        &direct("PlainSource"),
        direct_class("PlainTarget"),
    );

    assert_property("jane", &target, "name");
    assert_property(Value::Null, &target, "nickname");
    assert_property(strings(&["a", "b"]), &target, "tags");
    assert_property(7, &target, "count");
    let lookups = spy.lookups.lock().unwrap_or_else(PoisonError::into_inner);
    assert_eq!(Vec::<String>::new(), *lookups);
}

fn date() -> Value {
    DateTimeImmutable::from_fields(direct_access_date(), TimeZone::Utc).object()
}

#[rstest]
#[case::getter("GetterSource", "PlainTarget", vec![("name", s("getter"))])]
#[case::get_of_an_unset_property("MagicGetSource", "PlainTarget", vec![("name", s("magic"))])]
#[case::isset_of_an_unset_property("MagicIssetSource", "ConstructorTarget", vec![("name", s("default"))])]
#[case::hooked_property("HookedSource", "ConstructorTarget", vec![("name", Value::Null)])]
#[case::property_of_an_array_object("ArrayObjectSource", "ConstructorTarget", vec![("name", Value::Null)])]
#[case::setter("PlainSource", "SetterTarget", vec![("name", s("JANE"))])]
#[case::adder_and_remover("PlainSource", "AdderTarget", vec![("tags", strings(&["A", "B"]))])]
#[case::readonly_and_private_set(
    "PlainSource",
    "ReadonlyTarget",
    vec![("name", s("constructor")), ("nickname", s("none"))]
)]
#[case::child_class_returned_by_a_transform("TransformedSource", "PlainTarget", vec![("name", s("JANE"))])]
#[case::date_time_converted_by_the_accessor("DateSource", "DateTarget", vec![("at", date())])]
fn testPropertiesNotAccessedAsPlainPublicOnesAreLeftToThePropertyAccessor(
    #[case] source: &str,
    #[case] target_class: &str,
    #[case] expected: Vec<(&str, Value)>,
) {
    let target = map(
        &*create_mapper(None),
        &direct(source),
        direct_class(target_class),
    );

    for (property, value) in expected {
        assert_equals(&value, &get(&target, property));
    }
}

#[test]
fn testTypeMismatchThrowsTheExceptionOfThePropertyAccessor() {
    expect_error(
        create_mapper(None).map(&direct("PlainSource"), direct_class("MismatchedTypeTarget")),
        INVALID_TYPE_EXCEPTION,
        "",
    );
}

#[test]
fn testTypeMismatchCallsMagicSetOnce() {
    let target = direct("MagicSetTarget");

    expect_error(
        create_mapper(None).map(
            &direct("MismatchedTypeSource"),
            Target::Object(Arc::clone(&target)),
        ),
        INVALID_TYPE_EXCEPTION,
        "",
    );

    assert_property(Value::Array(PhpArray::list([s("count")])), &target, "calls");
}

/// The accessor of the test that writes every text in upper case.
struct UpperCaseAccessor(PropertyAccessor);

impl PropertyAccessorInterface for UpperCaseAccessor {
    fn set_value(
        &self,
        object_or_array: &mut Value,
        property_path: PathArg<'_>,
        value: Value,
    ) -> Result<(), AccessError> {
        let value = match value {
            Value::String(text) => s(&text.to_string_lossy().to_ascii_uppercase()),
            value => value,
        };
        self.0.set_value(object_or_array, property_path, value)
    }

    fn get_value(
        &self,
        object_or_array: &Value,
        property_path: PathArg<'_>,
    ) -> Result<Value, AccessError> {
        self.0.get_value(object_or_array, property_path)
    }

    fn is_writable(
        &self,
        object_or_array: &Value,
        property_path: PathArg<'_>,
    ) -> Result<bool, AccessError> {
        self.0.is_writable(object_or_array, property_path)
    }

    fn is_readable(
        &self,
        object_or_array: &Value,
        property_path: PathArg<'_>,
    ) -> Result<bool, AccessError> {
        self.0.is_readable(object_or_array, property_path)
    }
}

#[test]
fn testDecoratedPropertyAccessorIsCalledForEveryProperty() {
    let accessor = UpperCaseAccessor(PropertyAccessor::default());

    let target = map(
        &*create_mapper(Some(Arc::new(accessor))),
        &direct("PlainSource"),
        direct_class("PlainTarget"),
    );

    assert_property("JANE", &target, "name");
}
