//! Port of ReflectionExtractorTest.php.
//!
//! Upstream: symfony/property-info Tests/Extractor/ReflectionExtractorTest.php

#![expect(clippy::unwrap_used, reason = "test helpers; a failure fails the test")]

use php2rs_compatibility_tools::value::reflection::{ClassInfo, Visibility};
use php2rs_rustfony_property_info::exception::MAPPING_EXCEPTION;
use php2rs_rustfony_property_info::extractor::ReflectionExtractor;
use php2rs_rustfony_property_info::extractor::reflection_extractor::{
    ALLOW_MAGIC_GET, ALLOW_MAGIC_SET, ALLOW_PRIVATE, ALLOW_PROTECTED, ALLOW_PUBLIC,
    DISALLOW_MAGIC_METHODS, camelize,
};
use php2rs_rustfony_property_info::{
    Context, PropertyNameExtractor, PropertyReadInfo, PropertyWriteInfo, ReadType, WriteType,
};
use rstest::rstest;
use symfony_string::inflector::Inflector;
use symfony_type_info::{Exception, Type};

use crate::common::{declare_fixtures, fixture};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn extractor() -> ReflectionExtractor {
    declare_fixtures();
    ReflectionExtractor::default()
}

/// `new ReflectionExtractor($mutatorPrefixes, $accessorPrefixes,
/// $arrayMutatorPrefixes, true, $accessFlags)`.
fn extractor_with(
    mutator_prefixes: Option<&[&str]>,
    accessor_prefixes: Option<&[&str]>,
    array_mutator_prefixes: Option<&[&str]>,
    access_flags: i64,
) -> ReflectionExtractor {
    declare_fixtures();
    let owned = |p: Option<&[&str]>| p.map(|p| p.iter().map(|&s| s.to_owned()).collect());
    ReflectionExtractor::new(
        owned(mutator_prefixes),
        owned(accessor_prefixes),
        owned(array_mutator_prefixes),
        true,
        access_flags,
        None,
        ALLOW_MAGIC_GET | ALLOW_MAGIC_SET,
    )
}

fn all_access() -> ReflectionExtractor {
    extractor_with(
        None,
        None,
        None,
        ALLOW_PUBLIC | ALLOW_PROTECTED | ALLOW_PRIVATE,
    )
}

/// The fixture class `name` (`Dummy::class`).
#[expect(
    clippy::expect_used,
    reason = "a test helper; a failure fails the test"
)]
fn class(name: &str) -> ClassInfo {
    declare_fixtures();
    symfony_type_info::class_table::get(&fixture(name))
        .expect("a declared fixture")
        .info
        .clone()
}

fn read_info(
    extractor: &ReflectionExtractor,
    class_name: &str,
    property: &str,
    context: &Context,
) -> Option<PropertyReadInfo> {
    extractor
        .read_info(&class(class_name), property, context)
        .unwrap()
}

fn write_info(
    extractor: &ReflectionExtractor,
    class_name: &str,
    property: &str,
    context: &Context,
) -> PropertyWriteInfo {
    extractor
        .write_info(&class(class_name), property, context)
        .unwrap()
}

fn getter_setter() -> Context {
    Context {
        enable_getter_setter_extraction: Some(true),
        ..Context::default()
    }
}

fn get_type(
    extractor: &ReflectionExtractor,
    class_name: &str,
    property: &str,
) -> Result<Option<Type>, Exception> {
    extractor.type_of(&fixture(class_name), property, &Context::default())
}

fn object(class_name: &str) -> Type {
    Type::object_of(&fixture(class_name))
}

fn properties(names: &[&str]) -> Vec<String> {
    names.iter().map(|&n| n.to_owned()).collect()
}

const DUMMY_COMMON: [&str; 38] = [
    "bal",
    "parent",
    "collection",
    "collectionAsObject",
    "nestedCollection",
    "mixedCollection",
    "B",
    "Guid",
    "g",
    "h",
    "i",
    "j",
    "nullableCollectionOfNonNullableElements",
    "nonNullableCollectionOfNullableElements",
    "nullableCollectionOfMultipleNonNullableElementTypes",
    "emptyVar",
    "iteratorCollection",
    "iteratorCollectionWithKey",
    "nestedIterators",
    "arrayWithKeys",
    "arrayWithKeysAndComplexValue",
    "arrayOfMixed",
    "noDocBlock",
    "listOfStrings",
    "parentAnnotation",
    "genericInterface",
    "nullableTypedCollection",
    "unionWithMixed",
    "foo",
    "foo2",
    "foo3",
    "foo4",
    "foo5",
    "files",
    "propertyTypeStatic",
    "parentAnnotationNoParent",
    "rootDummyItems",
    "rootDummyItem",
];

#[test]
fn testGetProperties() {
    let extractor = extractor();
    let mut expected = DUMMY_COMMON.to_vec();
    expected.extend([
        "a",
        "DOB",
        "Id",
        "123",
        "self",
        "realParent",
        "xTotals",
        "YT",
        "date",
        "element",
        "c",
        "ct",
        "cf",
        "d",
        "dt",
        "df",
        "e",
        "f",
    ]);
    assert_eq!(
        Some(properties(&expected)),
        extractor
            .properties(&fixture("Dummy"), &Context::default())
            .unwrap()
    );

    assert_eq!(
        None,
        extractor
            .properties(&fixture("NoProperties"), &Context::default())
            .unwrap()
    );
}

#[test]
fn testGetPropertiesWithCustomPrefixes() {
    let custom_extractor = extractor_with(
        Some(&["add", "remove"]),
        Some(&["is", "can"]),
        None,
        ALLOW_PUBLIC,
    );
    let mut expected = DUMMY_COMMON.to_vec();
    expected.extend(["date", "c", "ct", "cf", "d", "dt", "df", "e", "f"]);
    assert_eq!(
        Some(properties(&expected)),
        custom_extractor
            .properties(&fixture("Dummy"), &Context::default())
            .unwrap()
    );
}

#[test]
fn testGetPropertiesIgnoresMethodsThatOnlyLookLikeAccessors() {
    assert_eq!(
        Some(properties(&["real"])),
        extractor()
            .properties(&fixture("NotAnAccessorDummy"), &Context::default())
            .unwrap()
    );
}

#[test]
fn testGetPropertiesWithNoPrefixes() {
    let no_prefix_extractor = extractor_with(Some(&[]), Some(&[]), Some(&[]), ALLOW_PUBLIC);
    assert_eq!(
        Some(properties(&DUMMY_COMMON)),
        no_prefix_extractor
            .properties(&fixture("Dummy"), &Context::default())
            .unwrap()
    );
}

#[test]
fn testExtractTypeFromPropertyDeclarationWhenAdderRequiresSeveralParameters() -> TestResult {
    assert_eq!(
        Some(Type::nullable(object("MultiParameterAdderValue"))?),
        get_type(&extractor(), "MultiParameterAdderDummy", "link")?
    );
    Ok(())
}

#[test]
fn testIsNotWritableWhenAdderRequiresSeveralParameters() {
    assert_eq!(
        Some(false),
        extractor()
            .is_writable(
                &fixture("MultiParameterAdderParentDummy"),
                "link",
                &Context::default()
            )
            .unwrap()
    );
}

#[test]
fn testReadonlyPropertiesAreNotWriteable() {
    assert_eq!(
        Some(false),
        extractor()
            .is_writable(&fixture("Php81Dummy"), "foo", &Context::default())
            .unwrap()
    );
}

#[test]
fn testIsReadable() {
    let extractor = extractor();
    for (class_name, property, expected) in [
        ("Dummy", "bar", false),
        ("Dummy", "baz", false),
        ("Dummy", "parent", true),
        ("Dummy", "a", true),
        ("Dummy", "b", false),
        ("Dummy", "c", true),
        ("Dummy", "d", true),
        ("Dummy", "e", false),
        ("Dummy", "f", false),
        ("Dummy", "Id", true),
        ("Dummy", "id", true),
        ("Dummy", "Guid", true),
        ("Dummy", "guid", false),
        ("Dummy", "element", false),
        ("UnderscoreDummy", "_", true),
        ("UnderscoreDummy", "__", true),
        ("UnderscoreDummy", "___", false),
    ] {
        assert_eq!(
            expected,
            extractor
                .is_readable(&fixture(class_name), property, &Context::default())
                .unwrap(),
            "{class_name}::{property}"
        );
    }
}

#[test]
fn testIsWritable() {
    let extractor = extractor();
    for (property, expected) in [
        ("bar", false),
        ("baz", false),
        ("parent", true),
        ("a", false),
        ("b", true),
        ("c", false),
        ("d", false),
        ("e", true),
        ("f", true),
        ("Id", false),
        ("Guid", true),
        ("guid", false),
        ("privateMutator", false),
        ("protectedMutator", false),
    ] {
        assert_eq!(
            Some(expected),
            extractor
                .is_writable(&fixture("Dummy"), property, &Context::default())
                .unwrap(),
            "{property}"
        );
    }
}

#[test]
fn testIsReadableSnakeCase() {
    let extractor = extractor();
    let class_name = fixture("SnakeCaseDummy");
    assert!(
        extractor
            .is_readable(&class_name, "snake_property", &Context::default())
            .unwrap()
    );
    assert!(
        extractor
            .is_readable(&class_name, "snake_readonly", &Context::default())
            .unwrap()
    );
}

#[test]
fn testIsWriteableSnakeCase() {
    let extractor = extractor();
    let class_name = fixture("SnakeCaseDummy");
    assert_eq!(
        Some(true),
        extractor
            .is_writable(&class_name, "snake_property", &Context::default())
            .unwrap()
    );
    assert_eq!(
        Some(false),
        extractor
            .is_writable(&class_name, "snake_readonly", &Context::default())
            .unwrap()
    );
    // Ensure that it's still possible to write to the property using the (old) snake name
    assert_eq!(
        Some(true),
        extractor
            .is_writable(&class_name, "snake_method", &Context::default())
            .unwrap()
    );
}

#[test]
fn testSingularize() {
    let extractor = extractor();
    let class_name = fixture("AdderRemoverDummy");
    assert_eq!(
        Some(true),
        extractor
            .is_writable(&class_name, "analyses", &Context::default())
            .unwrap()
    );
    assert_eq!(
        Some(true),
        extractor
            .is_writable(&class_name, "feet", &Context::default())
            .unwrap()
    );
    assert_eq!(
        Some(properties(&["analyses", "feet"])),
        extractor
            .properties(&class_name, &Context::default())
            .unwrap()
    );
}

#[test]
fn testPrivatePropertyExtractor() {
    let dummy = fixture("Dummy");
    let private_extractor = all_access();
    let properties = private_extractor
        .properties(&dummy, &Context::default())
        .unwrap()
        .unwrap_or_default();

    assert!(properties.iter().any(|p| p == "bar"));
    assert!(properties.iter().any(|p| p == "baz"));

    assert!(
        private_extractor
            .is_readable(&dummy, "bar", &Context::default())
            .unwrap()
    );
    assert!(
        private_extractor
            .is_readable(&dummy, "baz", &Context::default())
            .unwrap()
    );

    let protected_extractor = extractor_with(None, None, None, ALLOW_PUBLIC | ALLOW_PROTECTED);
    let properties = protected_extractor
        .properties(&dummy, &Context::default())
        .unwrap()
        .unwrap_or_default();

    assert!(!properties.iter().any(|p| p == "bar"));
    assert!(properties.iter().any(|p| p == "baz"));

    assert!(
        !protected_extractor
            .is_readable(&dummy, "bar", &Context::default())
            .unwrap()
    );
    assert!(
        protected_extractor
            .is_readable(&dummy, "baz", &Context::default())
            .unwrap()
    );
}

#[test]
fn testIsInitializable() {
    use php2rs_rustfony_property_info::PropertyInitializableExtractor;

    let extractor = extractor();
    for (class_name, property, expected) in [
        ("Php71Dummy", "string", true),
        ("Php71Dummy", "intPrivate", true),
        ("Php71Dummy", "notExist", false),
        ("Php71DummyExtended2", "intWithAccessor", true),
        ("Php71DummyExtended2", "intPrivate", false),
        ("NotInstantiable", "foo", false),
    ] {
        assert_eq!(
            Some(expected),
            extractor.is_initializable(&fixture(class_name), property, &Context::default()),
            "{class_name}::{property}"
        );
    }
}

#[test]
fn testNullOnPrivateProtectedAccessor() {
    let extractor = extractor();
    let context = Context::default();
    let bar_accessor = read_info(&extractor, "Dummy", "bar", &context);
    let bar_mutator = write_info(&extractor, "Dummy", "bar", &context);
    let other_accessor = read_info(&extractor, "Dummy", "baz", &context);
    let other_mutator = write_info(&extractor, "Dummy", "baz", &context);

    assert!(bar_accessor.is_none());
    assert_eq!(WriteType::None, bar_mutator.get_type());
    assert!(other_accessor.is_none());
    assert_eq!(WriteType::None, other_mutator.get_type());
}

/// What `testGetReadAccessor` checks: type, name, visibility, static.
type ReadAccessor<'a> = (ReadType, &'a str, Visibility, bool);

#[test]
fn testGetReadAccessor() {
    use ReadType::{Method, Property};
    use Visibility::{Private, Protected, Public};

    let extractor = all_access();
    let cases: [(&str, &str, Option<ReadAccessor<'_>>); 14] = [
        ("Dummy", "bar", Some((Property, "bar", Private, false))),
        ("Dummy", "baz", Some((Property, "baz", Protected, false))),
        ("Dummy", "bal", Some((Property, "bal", Public, false))),
        ("Dummy", "parent", Some((Property, "parent", Public, false))),
        ("Dummy", "static", Some((Method, "getStatic", Public, true))),
        ("Dummy", "foo", Some((Property, "foo", Public, false))),
        ("Php71Dummy", "foo", Some((Method, "getFoo", Public, false))),
        ("Php71Dummy", "buz", None),
        (
            "UnderscoreDummy",
            "_",
            Some((Method, "get_", Public, false)),
        ),
        (
            "UnderscoreDummy",
            "__",
            Some((Method, "get__", Public, false)),
        ),
        ("UnderscoreDummy", "foo_bar", None),
        ("UnderscoreDummy", "_foo_", None),
        // PHP calls __get() for these
        (
            "DummyWithMagicGet",
            "protected",
            Some((Property, "protected", Public, false)),
        ),
        (
            "DummyWithMagicGet",
            "private",
            Some((Property, "private", Public, false)),
        ),
    ];
    for (class_name, property, expected) in cases {
        let read_accessor = read_info(&extractor, class_name, property, &Context::default());
        let actual = read_accessor.as_ref().map(|r| {
            (
                r.get_type(),
                r.get_name(),
                r.get_visibility(),
                r.is_static(),
            )
        });
        assert_eq!(expected, actual, "{class_name}::{property}");
    }
}

#[test]
fn testGetReadAccessorPrefersTheGetterSetterOverIsHasCanAccessors() {
    let extractor = extractor();
    let read_accessor = read_info(
        &extractor,
        "DummyWithGetterSetter",
        "payments",
        &getter_setter(),
    );
    assert_eq!(
        Some((ReadType::Method, "payments")),
        read_accessor.as_ref().map(|r| (r.get_type(), r.get_name()))
    );

    let read_accessor = read_info(
        &extractor,
        "DummyWithGetterSetter",
        "payments",
        &Context::default(),
    );
    assert_eq!(
        Some((ReadType::Method, "hasPayments")),
        read_accessor.as_ref().map(|r| (r.get_type(), r.get_name()))
    );
}

#[test]
fn testGetReadAccessorDoesNotPreferTheStaticNamedConstructor() {
    let read_accessor = read_info(
        &extractor(),
        "DummyWithStaticConstructorAndAccessor",
        "zero",
        &getter_setter(),
    );
    assert_eq!(
        Some((ReadType::Method, "isZero")),
        read_accessor.as_ref().map(|r| (r.get_type(), r.get_name()))
    );
}

#[test]
fn testGetReadAccessorTriesTheStaticMethodNamedAfterThePropertyLast() {
    let read_accessor = read_info(
        &extractor(),
        "DummyWithStaticConstructorAndAccessor",
        "one",
        &getter_setter(),
    );
    assert_eq!(
        Some((ReadType::Method, "one", true)),
        read_accessor
            .as_ref()
            .map(|r| (r.get_type(), r.get_name(), r.is_static()))
    );
}

#[test]
fn testGetReadAccessorKeepsAConfiguredStaticAccessorWhenGetterSetterExtractionIsDisabled() {
    let extractor = extractor_with(None, Some(&[""]), None, ALLOW_PUBLIC);
    let read_accessor = read_info(
        &extractor,
        "DummyWithNonAsciiStaticAccessor",
        "émail",
        &Context::default(),
    );
    assert_eq!(
        Some((ReadType::Method, "émail", true)),
        read_accessor
            .as_ref()
            .map(|r| (r.get_type(), r.get_name(), r.is_static()))
    );
}

#[test]
fn testGetReadAccessorPrefersThePropertyOverTheStaticMethodNamedAfterIt() {
    let read_accessor = read_info(
        &extractor(),
        "DummyWithStaticConstructorAndAccessor",
        "positive",
        &getter_setter(),
    );
    assert_eq!(
        Some((ReadType::Property, "positive")),
        read_accessor.as_ref().map(|r| (r.get_type(), r.get_name()))
    );
}

#[test]
fn testGetReadAccessorDoesNotPreferAMethodReturningTheDeclaringClass() {
    let extractor = extractor();
    for (case, class_name, property, expected_accessor) in [
        (
            "self",
            "DummyWithSelfReturningAccessor",
            "negative",
            "isNegative",
        ),
        (
            "static",
            "DummyWithSelfReturningAccessor",
            "positive",
            "isPositive",
        ),
        (
            "implemented interface",
            "DummyWithSelfReturningAccessor",
            "halved",
            "isHalved",
        ),
        (
            "union member",
            "DummyWithSelfReturningAccessor",
            "incremented",
            "isIncremented",
        ),
        (
            "parent",
            "ChildDummyWithSelfReturningAccessor",
            "tripled",
            "isTripled",
        ),
        (
            "unrelated class",
            "DummyWithSelfReturningAccessor",
            "truncated",
            "truncated",
        ),
    ] {
        let read_accessor = read_info(&extractor, class_name, property, &getter_setter());
        assert_eq!(
            Some((ReadType::Method, expected_accessor)),
            read_accessor.as_ref().map(|r| (r.get_type(), r.get_name())),
            "{case}"
        );
    }
}

#[test]
fn testGetReadAccessorPrefersThePropertyOverTheMethodReturningTheDeclaringClass() {
    let read_accessor = read_info(
        &extractor(),
        "DummyWithSelfReturningAccessor",
        "rounded",
        &getter_setter(),
    );
    assert_eq!(
        Some((ReadType::Property, "rounded")),
        read_accessor.as_ref().map(|r| (r.get_type(), r.get_name()))
    );
}

#[test]
fn testGetReadAccessorTriesTheMethodReturningTheDeclaringClassLast() {
    let read_accessor = read_info(
        &extractor(),
        "DummyWithSelfReturningAccessor",
        "doubled",
        &getter_setter(),
    );
    assert_eq!(
        Some((ReadType::Method, "doubled", false)),
        read_accessor
            .as_ref()
            .map(|r| (r.get_type(), r.get_name(), r.is_static()))
    );
}

/// What `testGetWriteMutator` checks of a write info: the type, then the
/// adder and remover names, or the name, or the name, visibility and
/// static flag.
#[derive(Debug, PartialEq)]
enum Mutator<'a> {
    None,
    AdderAndRemover(&'a str, &'a str),
    Constructor(&'a str),
    Property(&'a str, Visibility, bool),
    Method(&'a str, Visibility, bool),
}

fn mutator(
    info: &PropertyWriteInfo,
) -> Result<Mutator<'_>, php2rs_compatibility_tools::value::Thrown> {
    Ok(match info.get_type() {
        WriteType::None => Mutator::None,
        WriteType::AdderAndRemover => Mutator::AdderAndRemover(
            info.get_adder_info()?.get_name()?,
            info.get_remover_info()?.get_name()?,
        ),
        WriteType::Constructor => Mutator::Constructor(info.get_name()?),
        WriteType::Property => {
            Mutator::Property(info.get_name()?, info.get_visibility()?, info.is_static()?)
        }
        WriteType::Method => {
            Mutator::Method(info.get_name()?, info.get_visibility()?, info.is_static()?)
        }
    })
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "upstream's data provider, case by case"
)]
fn testGetWriteMutator() -> TestResult {
    use Visibility::{Private, Protected, Public};

    let extractor = all_access();
    let cases = [
        (
            "Dummy",
            "bar",
            false,
            Mutator::Property("bar", Private, false),
        ),
        (
            "Dummy",
            "baz",
            false,
            Mutator::Property("baz", Protected, false),
        ),
        (
            "Dummy",
            "bal",
            false,
            Mutator::Property("bal", Public, false),
        ),
        (
            "Dummy",
            "parent",
            false,
            Mutator::Property("parent", Public, false),
        ),
        (
            "Dummy",
            "staticSetter",
            false,
            Mutator::Method("staticSetter", Public, true),
        ),
        (
            "Dummy",
            "foo",
            false,
            Mutator::Property("foo", Public, false),
        ),
        (
            "Php71Dummy",
            "bar",
            false,
            Mutator::Method("setBar", Public, false),
        ),
        ("Php71Dummy", "string", false, Mutator::None),
        ("Php71Dummy", "string", true, Mutator::Constructor("string")),
        (
            "Php71Dummy",
            "baz",
            false,
            Mutator::AdderAndRemover("addBaz", "removeBaz"),
        ),
        (
            "Php71DummyExtended",
            "bar",
            false,
            Mutator::Method("setBar", Public, false),
        ),
        ("Php71DummyExtended", "string", false, Mutator::None),
        (
            "Php71DummyExtended",
            "string",
            true,
            Mutator::Constructor("string"),
        ),
        (
            "Php71DummyExtended",
            "baz",
            false,
            Mutator::AdderAndRemover("addBaz", "removeBaz"),
        ),
        (
            "Php71DummyExtended2",
            "bar",
            false,
            Mutator::Method("setBar", Public, false),
        ),
        ("Php71DummyExtended2", "string", false, Mutator::None),
        ("Php71DummyExtended2", "string", true, Mutator::None),
        (
            "Php71DummyExtended2",
            "baz",
            false,
            Mutator::AdderAndRemover("addBaz", "removeBaz"),
        ),
        (
            "SnakeCaseDummy",
            "snake_property",
            false,
            Mutator::Method("setSnakeProperty", Public, false),
        ),
        (
            "SnakeCaseDummy",
            "snake_method",
            false,
            Mutator::Method("setSnake_method", Public, false),
        ),
        ("SnakeCaseDummy", "snake_readonly", false, Mutator::None),
        // PHP calls __set() for these
        (
            "DummyWithMagicSet",
            "protected",
            false,
            Mutator::Property("protected", Public, false),
        ),
        (
            "DummyWithMagicSet",
            "private",
            false,
            Mutator::Property("private", Public, false),
        ),
    ];
    for (class_name, property, allow_construct, expected) in cases {
        let write_mutator = write_info(
            &extractor,
            class_name,
            property,
            &Context {
                enable_constructor_extraction: Some(allow_construct),
                enable_getter_setter_extraction: Some(true),
                ..Context::default()
            },
        );
        assert_eq!(
            expected,
            mutator(&write_mutator)?,
            "{class_name}::{property} (constructor: {allow_construct})"
        );
    }
    Ok(())
}

#[test]
fn testDisabledAdderAndRemoverReturnsError() {
    let write_mutator = write_info(
        &extractor(),
        "Php71Dummy",
        "baz",
        &Context {
            enable_adder_remover_extraction: Some(false),
            ..Context::default()
        },
    );

    assert_eq!(WriteType::None, write_mutator.get_type());
    assert_eq!(
        [format!(
            "The property \"baz\" in class \"{}\" can be defined with the methods \"addBaz()\", \"removeBaz()\" but the new value must be an array or an instance of \\Traversable",
            fixture("Php71Dummy")
        )],
        write_mutator.get_errors()
    );
}

#[test]
fn testGetWriteMutatorPrefersTheSetterOverTheStaticMethodNamedAfterTheProperty() -> TestResult {
    let write_mutator = write_info(
        &extractor(),
        "DummyWithStaticMutator",
        "quantity",
        &getter_setter(),
    );
    assert_eq!(WriteType::Method, write_mutator.get_type());
    assert_eq!("setQuantity", write_mutator.get_name()?);
    Ok(())
}

#[test]
fn testGetWriteMutatorPrefersThePropertyOverTheStaticMethodNamedAfterIt() -> TestResult {
    let write_mutator = write_info(
        &extractor(),
        "DummyWithStaticMutator",
        "value",
        &getter_setter(),
    );
    assert_eq!(WriteType::Property, write_mutator.get_type());
    assert_eq!("value", write_mutator.get_name()?);
    Ok(())
}

#[test]
fn testGetWriteMutatorTriesTheStaticMethodNamedAfterThePropertyLast() -> TestResult {
    let write_mutator = write_info(
        &extractor(),
        "DummyWithStaticMutator",
        "amount",
        &getter_setter(),
    );
    assert_eq!(WriteType::Method, write_mutator.get_type());
    assert_eq!("amount", write_mutator.get_name()?);
    assert!(write_mutator.is_static()?);
    Ok(())
}

#[test]
fn testGetWriteInfoReadonlyProperties() {
    let extractor = extractor();
    let construct = |enabled| Context {
        enable_constructor_extraction: Some(enabled),
        ..Context::default()
    };
    let write_mutator_constructor = write_info(&extractor, "Php81Dummy", "foo", &construct(true));
    let write_mutator_without_constructor =
        write_info(&extractor, "Php81Dummy", "foo", &construct(false));

    assert_eq!(WriteType::Constructor, write_mutator_constructor.get_type());
    assert_eq!(
        WriteType::None,
        write_mutator_without_constructor.get_type()
    );
}

/// `isReadable()` and `isWritable()` of `AsymmetricVisibility`'s
/// `publicPrivate`, `publicProtected` and `protectedPrivate`.
fn asymmetric(extractor: &ReflectionExtractor) -> [bool; 6] {
    let class_name = fixture("AsymmetricVisibility");
    let context = Context::default();
    let properties = ["publicPrivate", "publicProtected", "protectedPrivate"];
    let readable = properties.map(|p| extractor.is_readable(&class_name, p, &context).unwrap());
    let writable =
        properties.map(|p| extractor.is_writable(&class_name, p, &context).unwrap() == Some(true));
    [
        readable[0],
        readable[1],
        readable[2],
        writable[0],
        writable[1],
        writable[2],
    ]
}

#[test]
fn testAsymmetricVisibility() {
    assert_eq!(
        [true, true, false, false, false, false],
        asymmetric(&extractor())
    );
}

#[test]
fn testAsymmetricVisibilityAllowPublicOnly() {
    let extractor = extractor_with(None, None, None, ALLOW_PUBLIC);
    assert_eq!(
        [true, true, false, false, false, false],
        asymmetric(&extractor)
    );
}

#[test]
fn testAsymmetricVisibilityAllowProtectedOnly() {
    let extractor = extractor_with(None, None, None, ALLOW_PROTECTED);
    assert_eq!(
        [false, false, true, false, true, false],
        asymmetric(&extractor)
    );
}

#[test]
fn testAsymmetricVisibilityAllowPrivateOnly() {
    let extractor = extractor_with(None, None, None, ALLOW_PRIVATE);
    assert_eq!(
        [false, false, false, true, false, true],
        asymmetric(&extractor)
    );
}

#[test]
fn testVirtualProperties() {
    let extractor = extractor();
    let class_name = fixture("VirtualProperties");
    let context = Context::default();
    assert!(
        extractor
            .is_readable(&class_name, "virtualNoSetHook", &context)
            .unwrap()
    );
    assert!(
        extractor
            .is_readable(&class_name, "virtualSetHookOnly", &context)
            .unwrap()
    );
    assert!(
        extractor
            .is_readable(&class_name, "virtualHook", &context)
            .unwrap()
    );
    assert_eq!(
        Some(false),
        extractor
            .is_writable(&class_name, "virtualNoSetHook", &context)
            .unwrap()
    );
    assert_eq!(
        Some(true),
        extractor
            .is_writable(&class_name, "virtualSetHookOnly", &context)
            .unwrap()
    );
    assert_eq!(
        Some(true),
        extractor
            .is_writable(&class_name, "virtualHook", &context)
            .unwrap()
    );
    assert!(
        !extractor
            .is_readable(&class_name, "virtualSetOnly", &context)
            .unwrap()
    );
    assert_eq!(
        Some(true),
        extractor
            .is_writable(&class_name, "virtualSetOnly", &context)
            .unwrap()
    );

    // has a hook, is virtual
    for (property, expected) in [
        ("virtualNoSetHook", (true, true)),
        ("virtualSetHookOnly", (false, false)),
        ("virtualSetOnly", (false, true)),
        ("virtualHook", (true, false)),
    ] {
        let info = read_info(&extractor, "VirtualProperties", property, &context);
        assert_eq!(
            Some(expected),
            info.map(|i| (i.has_hook() == Some(true), i.is_virtual() == Some(true))),
            "{property}"
        );
    }

    let extractor = all_access();
    assert!(
        !extractor
            .is_readable(&class_name, "virtualSetOnly", &context)
            .unwrap()
    );
    assert_eq!(
        Some(false),
        extractor
            .is_writable(&class_name, "virtualNoSetHook", &context)
            .unwrap()
    );
}

#[test]
fn testPropertyHookExpandedSetterType() -> TestResult {
    assert_eq!(
        Some(Type::nullable(Type::string())?),
        get_type(&extractor(), "VirtualProperties", "expandedSetterType")?
    );
    Ok(())
}

#[test]
fn testPropertyHookSameSetterType() -> TestResult {
    assert_eq!(
        Some(Type::string()),
        get_type(&extractor(), "VirtualProperties", "sameSetterType")?
    );
    Ok(())
}

#[test]
fn testPropertyHookShorthand() -> TestResult {
    let extractor = extractor();
    for (case, property) in [
        ("set hook only", "virtualSetHookOnly"),
        ("get and set hooks", "virtualHook"),
        ("get only falls back to declared type", "virtualNoSetHook"),
    ] {
        assert_eq!(
            Some(Type::bool()),
            get_type(&extractor, "VirtualProperties", property)?,
            "{case}"
        );
    }
    Ok(())
}

/// The read and write visibilities `testAsymmetricVisibilityMutator`
/// and `testVirtualPropertiesMutator` check.
fn mutator_visibilities(
    class_name: &str,
    property: &str,
) -> Result<(ReadType, WriteType, Visibility, Visibility), Box<dyn std::error::Error>> {
    let extractor = all_access();
    let read_mutator =
        read_info(&extractor, class_name, property, &Context::default()).ok_or("no read info")?;
    let write_mutator = write_info(&extractor, class_name, property, &getter_setter());
    Ok((
        read_mutator.get_type(),
        write_mutator.get_type(),
        read_mutator.get_visibility(),
        write_mutator.get_visibility()?,
    ))
}

#[test]
fn testAsymmetricVisibilityMutator() -> TestResult {
    use Visibility::{Private, Protected, Public};

    for (property, read_visibility, write_visibility) in [
        ("publicPrivate", Public, Private),
        ("publicProtected", Public, Protected),
        ("protectedPrivate", Protected, Private),
    ] {
        assert_eq!(
            (
                ReadType::Property,
                WriteType::Property,
                read_visibility,
                write_visibility
            ),
            mutator_visibilities("AsymmetricVisibility", property)?,
            "{property}"
        );
    }
    Ok(())
}

#[test]
fn testVirtualPropertiesMutator() -> TestResult {
    use Visibility::{Private, Public};

    for (property, read_visibility, write_visibility) in [
        ("virtualNoSetHook", Public, Private),
        ("virtualSetHookOnly", Public, Public),
        ("virtualHook", Public, Public),
        ("virtualSetOnly", Private, Public),
    ] {
        assert_eq!(
            (
                ReadType::Property,
                WriteType::Property,
                read_visibility,
                write_visibility
            ),
            mutator_visibilities("VirtualProperties", property)?,
            "{property}"
        );
    }
    Ok(())
}

#[test]
fn testExtractors() -> TestResult {
    let extractor = extractor();
    let date_time_immutable = || Type::object_of("DateTimeImmutable");
    for (property, ty) in [
        ("a", None),
        ("b", Some(Type::nullable(object("ParentDummy"))?)),
        ("e", None),
        ("f", Some(Type::list(Some(date_time_immutable()))?)),
        ("donotexist", None),
        ("staticGetter", None),
        ("staticSetter", None),
        ("self", Some(object("Dummy"))),
        ("realParent", Some(object("ParentDummy"))),
        ("date", Some(date_time_immutable())),
        ("dates", Some(Type::list(Some(date_time_immutable()))?)),
    ] {
        assert_eq!(ty, get_type(&extractor, "Dummy", property)?, "{property}");
    }
    Ok(())
}

#[test]
fn testExtractPhp7Type() -> TestResult {
    let extractor = extractor();
    for (class_name, property, ty) in [
        (
            "Php7Dummy",
            "foo",
            Some(Type::array(None, None, symfony_type_info::IsList::No)?),
        ),
        ("Php7Dummy", "bar", Some(Type::int())),
        ("Php7Dummy", "baz", Some(Type::list(Some(Type::string()))?)),
        ("Php7Dummy", "buz", Some(object("Php7Dummy"))),
        ("Php7Dummy", "biz", Some(object("Php7ParentDummy"))),
        ("Php7Dummy", "donotexist", None),
        (
            "Php7ParentDummy",
            "parent",
            Some(Type::object_of("stdClass")),
        ),
    ] {
        assert_eq!(
            ty,
            get_type(&extractor, class_name, property)?,
            "{class_name}::{property}"
        );
    }
    Ok(())
}

fn array() -> Result<Type, Exception> {
    Type::array(None, None, symfony_type_info::IsList::No)
}

#[test]
fn testExtractPhp71Type() -> TestResult {
    let extractor = extractor();
    for (property, ty) in [
        ("foo", Some(Type::nullable(array()?)?)),
        ("buz", Some(Type::void())),
        ("bar", Some(Type::nullable(Type::int())?)),
        ("baz", Some(Type::list(Some(Type::string()))?)),
        ("donotexist", None),
    ] {
        assert_eq!(
            ty,
            get_type(&extractor, "Php71Dummy", property)?,
            "{property}"
        );
    }
    Ok(())
}

#[test]
fn testExtractPhp80Type() -> TestResult {
    let extractor = extractor();
    for (property, ty) in [
        ("foo", Some(Type::nullable(array()?)?)),
        ("bar", Some(Type::nullable(Type::int())?)),
        (
            "timeout",
            Some(Type::union(vec![Type::int(), Type::float()])?),
        ),
        (
            "optional",
            Some(Type::nullable(Type::union(vec![
                Type::float(),
                Type::int(),
            ])?)?),
        ),
        (
            "string",
            Some(Type::union(vec![
                Type::string(),
                Type::object_of("Stringable"),
            ])?),
        ),
        ("payload", Some(Type::mixed())),
        ("data", Some(Type::mixed())),
        ("mixedProperty", Some(Type::mixed())),
    ] {
        assert_eq!(
            ty,
            get_type(&extractor, "Php80Dummy", property)?,
            "{property}"
        );
    }
    Ok(())
}

fn traversable_and_countable() -> Result<Type, Exception> {
    Type::intersection(vec![
        Type::object_of("Traversable"),
        Type::object_of("Countable"),
    ])
}

#[test]
fn testExtractPhp81Type() -> TestResult {
    let extractor = extractor();
    for (property, ty) in [
        ("nothing", Some(Type::never())),
        ("collection", Some(traversable_and_countable()?)),
    ] {
        assert_eq!(
            ty,
            get_type(&extractor, "Php81Dummy", property)?,
            "{property}"
        );
    }
    Ok(())
}

#[test]
fn testExtractPhp82Type() -> TestResult {
    let extractor = extractor();
    for (property, ty) in [
        ("nil", Some(Type::null())),
        ("false", Some(Type::false_type())),
        ("true", Some(Type::true_type())),
        (
            "someCollection",
            Some(Type::union(vec![
                traversable_and_countable()?,
                Type::null(),
            ])?),
        ),
    ] {
        assert_eq!(
            ty,
            get_type(&extractor, "Php82Dummy", property)?,
            "{property}"
        );
    }
    Ok(())
}

#[test]
fn testExtractWithDefaultValue() -> TestResult {
    let extractor = extractor();
    for (property, ty) in [
        ("defaultInt", Some(Type::int())),
        ("defaultFloat", Some(Type::float())),
        ("defaultString", Some(Type::string())),
        ("defaultArray", Some(array()?)),
        ("defaultNull", None),
    ] {
        assert_eq!(
            ty,
            get_type(&extractor, "DefaultValue", property)?,
            "{property}"
        );
    }
    Ok(())
}

#[test]
fn testExtractTypeConstructor() -> TestResult {
    // Check that constructor extractions works by default, and if passed in via context.
    // Check that null is returned if constructor extraction is disabled
    let extractor = extractor();
    let construct = |enabled| Context {
        enable_constructor_extraction: Some(enabled),
        ..Context::default()
    };
    for (class_name, property, ty) in [
        // php71 dummy has following constructor: __construct(string $string, int $intPrivate)
        ("Php71Dummy", "string", Some(Type::string())),
        // Php71DummyExtended2 adds int $intWithAccessor
        ("Php71DummyExtended2", "intWithAccessor", Some(Type::int())),
        ("Php71Dummy", "intPrivate", Some(Type::int())),
        ("Php71DummyExtended2", "intPrivate", Some(Type::int())),
        ("DefaultValue", "foo", None),
    ] {
        let class_name = fixture(class_name);
        assert_eq!(
            ty,
            extractor.type_of(&class_name, property, &Context::default())?,
            "{class_name}::{property}"
        );
        assert_eq!(
            ty,
            extractor.type_of(&class_name, property, &construct(true))?,
            "{class_name}::{property}"
        );
        assert_eq!(
            None,
            extractor.type_of(&class_name, property, &construct(false))?,
            "{class_name}::{property}"
        );
    }
    Ok(())
}

#[test]
fn testTypedProperties() -> TestResult {
    let extractor = extractor();
    let php74 = |property| get_type(&extractor, "Php74Dummy", property);
    assert_eq!(Some(object("Dummy")), php74("dummy")?);
    assert_eq!(
        Some(Type::nullable(Type::bool())?),
        php74("nullableBoolProp")?
    );
    assert_eq!(
        Some(Type::list(Some(Type::string()))?),
        php74("stringCollection")?
    );
    assert_eq!(
        Some(Type::nullable(Type::int())?),
        php74("nullableWithDefault")?
    );
    assert_eq!(Some(array()?), php74("collection")?);
    assert_eq!(
        Some(Type::nullable(Type::list(Some(object("Dummy")))?)?),
        php74("nullableTypedCollection")?
    );
    Ok(())
}

#[test]
fn testExtractConstructorType() -> TestResult {
    let extractor = extractor();
    for (property, ty) in [
        ("timezone", Some(Type::object_of("DateTimeZone"))),
        ("date", None),
        ("dateObject", None),
        ("dateTime", Some(Type::object_of("DateTimeImmutable"))),
        ("ddd", None),
    ] {
        assert_eq!(
            ty,
            extractor.type_from_constructor(&fixture("ConstructorDummy"), property)?,
            "{property}"
        );
    }
    Ok(())
}

#[test]
fn testCamelize() {
    for (case, input, expected) in [
        ("single underscore", "_", "_"),
        ("double underscore", "__", "__"),
        ("triple underscore", "___", "___"),
        ("snake case", "foo_bar", "FooBar"),
        ("double snake case", "foo__bar", "FooBar"),
        ("leading underscore", "_foo", "Foo"),
        ("trailing underscore", "foo_", "Foo"),
        ("leading and trailing", "_foo_bar_", "FooBar"),
        ("empty string", "", ""),
        ("no underscore", "fooBar", "FooBar"),
        ("pascal case", "FooBar", "FooBar"),
    ] {
        assert_eq!(expected, camelize(input), "{case}");
    }
}

#[test]
fn testSkipVoidNeverReturnTypeAccessors() {
    let extractor = extractor();
    let class_name = fixture("VoidNeverReturnTypeDummy");
    let context = Context::default();
    assert!(
        !extractor
            .is_readable(&class_name, "voidProperty", &context)
            .unwrap()
    );
    assert!(
        !extractor
            .is_readable(&class_name, "neverProperty", &context)
            .unwrap()
    );
    assert!(
        extractor
            .is_readable(&class_name, "normalProperty", &context)
            .unwrap()
    );
    assert!(
        read_info(
            &extractor,
            "VoidNeverReturnTypeDummy",
            "voidProperty",
            &context
        )
        .is_none()
    );
    assert!(
        read_info(
            &extractor,
            "VoidNeverReturnTypeDummy",
            "neverProperty",
            &context
        )
        .is_none()
    );
}

#[test]
fn testHasserDoesNotOverridePropertyType() -> TestResult {
    assert_eq!(
        Some(Type::nullable(Type::string())?),
        get_type(&extractor(), "DummyWithHasser", "url")?
    );
    Ok(())
}

#[test]
fn testIsserUsedForBoolPropertyWithoutOtherTypeSource() -> TestResult {
    assert_eq!(
        Some(Type::bool()),
        get_type(&extractor(), "DummyWithHasser", "enabled")?
    );
    Ok(())
}

#[test]
fn testAccessorWithoutProperty() -> TestResult {
    let extractor = extractor();
    for property in ["url", "view", "active", "fromConstructor"] {
        assert_eq!(
            Some(Type::bool()),
            get_type(&extractor, "DummyWithAccessorWithoutProperty", property)?,
            "{property}"
        );
    }
    Ok(())
}

#[test]
fn testTypeAndWriteInfoUseTheSameMutator() -> TestResult {
    let set_first_extractor = extractor_with(Some(&["set", "with"]), None, None, ALLOW_PUBLIC);

    assert_eq!(
        Some(Type::object_of("stdClass")),
        get_type(&set_first_extractor, "MutatorPrefixesDummy", "prop")?
    );
    assert_eq!(
        "setProp",
        write_info(
            &set_first_extractor,
            "MutatorPrefixesDummy",
            "prop",
            &Context::default()
        )
        .get_name()?
    );

    let with_first_extractor = extractor_with(Some(&["with", "set"]), None, None, ALLOW_PUBLIC);

    assert_eq!(
        Some(Type::string()),
        get_type(&with_first_extractor, "MutatorPrefixesDummy", "prop")?
    );
    assert_eq!(
        "withProp",
        write_info(
            &with_first_extractor,
            "MutatorPrefixesDummy",
            "prop",
            &Context::default()
        )
        .get_name()?
    );
    Ok(())
}

#[test]
fn testSingularPropertyTypeComesFromTheAdder() -> TestResult {
    let extractor = extractor();
    assert_eq!(
        Some(Type::list(Some(Type::object_of("DateTime")))?),
        get_type(&extractor, "MutatorPrefixesDummy", "item")?
    );
    assert_eq!(
        "addItem",
        write_info(
            &extractor,
            "MutatorPrefixesDummy",
            "item",
            &Context::default()
        )
        .get_adder_info()?
        .get_name()?
    );
    Ok(())
}

#[test]
fn testGetWriteInfoKeepsTheNonPublicPropertyWhenMagicSetIsDisabled() -> TestResult {
    let context = Context {
        enable_magic_methods_extraction: Some(DISALLOW_MAGIC_METHODS),
        ..Context::default()
    };
    let write_mutator = write_info(&all_access(), "DummyWithMagicSet", "private", &context);
    assert_eq!(
        Mutator::Property("private", Visibility::Private, false),
        mutator(&write_mutator)?
    );
    Ok(())
}

#[rstest]
#[case("publicSet", Mutator::Property("publicSet", Visibility::Public, false))]
#[case("public", Mutator::None)]
#[case("privateSet", Mutator::None)]
#[case(
    "promotedPublicSet",
    Mutator::Property("promotedPublicSet", Visibility::Public, false)
)]
#[case("promoted", Mutator::None)]
fn testReadonlyPropertiesMutator(
    #[case] property: &str,
    #[case] expected: Mutator<'_>,
) -> TestResult {
    let context = Context {
        enable_constructor_extraction: Some(false),
        ..Context::default()
    };
    let write_mutator = write_info(&extractor(), "ReadonlyPublicSet", property, &context);
    assert_eq!(expected, mutator(&write_mutator)?);
    Ok(())
}

#[rstest]
#[case("virtualSetOnly", Visibility::Private, false)]
#[case("privateVirtualSetOnly", Visibility::Public, true)]
fn testVirtualPropertiesWithMagicGet(
    #[case] property: &str,
    #[case] read_visibility: Visibility,
    #[case] expected_readable: bool,
) -> TestResult {
    let class_name = "Php84DummyWithMagicGet";
    let extractor = extractor();
    let context = Context {
        enable_magic_methods_extraction: Some(ALLOW_MAGIC_GET),
        ..Context::default()
    };
    let info = read_info(&extractor, class_name, property, &context).ok_or("no read info")?;
    assert_eq!(ReadType::Property, info.get_type());
    assert_eq!(read_visibility, info.get_visibility());
    assert_eq!(
        expected_readable,
        extractor
            .is_readable(&fixture(class_name), property, &context)
            .unwrap()
    );
    Ok(())
}

#[rstest]
#[case("publicPrivate", Visibility::Private)]
#[case("publicProtected", Visibility::Protected)]
#[case("protectedPrivate", Visibility::Public)]
#[case("virtualNoSetHook", Visibility::Private)]
fn testAsymmetricVisibilityAndVirtualPropertiesWithMagicSet(
    #[case] property: &str,
    #[case] write_visibility: Visibility,
) -> TestResult {
    let write_mutator = write_info(
        &all_access(),
        "Php84DummyWithMagicSet",
        property,
        &Context::default(),
    );
    assert_eq!(WriteType::Property, write_mutator.get_type());
    assert_eq!(write_visibility, write_mutator.get_visibility()?);
    Ok(())
}

/// The write info of a property of `DummyWithSingularAndPlural`.
#[track_caller]
fn check_singular_and_plural(property: &str, expected: &Mutator<'_>) -> TestResult {
    let write_mutator = write_info(
        &extractor(),
        "DummyWithSingularAndPlural",
        property,
        &Context::default(),
    );
    assert_eq!(*expected, mutator(&write_mutator)?);
    Ok(())
}

#[test]
fn testGetWriteInfoPrefersTheSetterForASingularPropertyNextToItsPluralProperty() -> TestResult {
    check_singular_and_plural(
        "network",
        &Mutator::Method("setNetwork", Visibility::Public, false),
    )
}

#[test]
fn testGetWriteInfoKeepsTheAdderAndRemoverForThePluralProperty() -> TestResult {
    check_singular_and_plural(
        "networks",
        &Mutator::AdderAndRemover("addNetwork", "removeNetwork"),
    )
}

#[test]
fn testGetWriteInfoKeepsTheAdderAndRemoverWhenASingularPropertyHasNoSetter() -> TestResult {
    check_singular_and_plural("tag", &Mutator::AdderAndRemover("addTag", "removeTag"))
}

#[test]
fn testGetWriteInfoKeepsTheAdderAndRemoverWhenTheSingularAndPluralAreTheSame() -> TestResult {
    check_singular_and_plural(
        "aircraft",
        &Mutator::AdderAndRemover("addAircraft", "removeAircraft"),
    )
}

#[test]
fn testGetWriteInfoKeepsTheAdderAndRemoverWhenNoDistinctPluralPropertyExists() -> TestResult {
    check_singular_and_plural(
        "staff",
        &Mutator::AdderAndRemover("addStaff", "removeStaff"),
    )
}

#[test]
fn testGetPropertiesWithAttribute() {
    assert_eq!(
        Some(properties(&[
            "priority", "tags", "mailbox", "active", "name"
        ])),
        extractor()
            .properties(&fixture("WithAccessors\\Bar"), &Context::default())
            .unwrap()
    );
}

#[test]
fn testGetPropertyName() {
    let extractor = extractor();
    for (class_name, method, expected) in [
        (fixture("Dummy"), "getA", Some("a")),
        (fixture("Dummy"), "getDOB", Some("DOB")),
        (fixture("Dummy"), "getId", Some("Id")),
        (fixture("Dummy"), "get123", Some("123")),
        (fixture("Dummy"), "getXTotals", Some("xTotals")),
        (fixture("Dummy"), "setB", Some("B")),
        (fixture("Dummy"), "setSelf", Some("self")),
        (fixture("Dummy"), "setRealParent", Some("realParent")),
        (fixture("Dummy"), "setDate", Some("date")),
        (fixture("Dummy"), "isC", Some("c")),
        (fixture("Dummy"), "canD", Some("d")),
        (fixture("Dummy"), "hasElement", Some("element")),
        (fixture("DummyWithHasser"), "hasUrl", Some("url")),
        (fixture("DummyWithHasser"), "isEnabled", Some("enabled")),
        (
            fixture("DummyWithAccessorWithoutProperty"),
            "canView",
            Some("view"),
        ),
        (
            fixture("DummyWithAccessorWithoutProperty"),
            "isActive",
            Some("active"),
        ),
        (
            fixture("DummyWithAccessorWithoutProperty"),
            "hasFromConstructor",
            Some("fromConstructor"),
        ),
        (fixture("AdderRemoverDummy"), "addAnalyse", Some("analyses")),
        (fixture("AdderRemoverDummy"), "removeFoot", Some("feet")),
        (fixture("Dummy"), "addDate", Some("date")),
        (fixture("FalseAccessorDummy"), "hash", None),
        (fixture("FalseAccessorDummy"), "cancel", None),
        (fixture("FalseAccessorDummy"), "gettings", None),
        (fixture("FalseAccessorDummy"), "settings", None),
        (fixture("FalseAccessorDummy"), "isolate", None),
        (fixture("FalseAccessorDummy"), "getValid", Some("valid")),
        (fixture("FalseAccessorDummy"), "getFoo", Some("Foo")),
        (fixture("FalseAccessorDummy"), "get_foo", Some("_foo")),
        (fixture("Dummy"), "getStatic", None),
        (fixture("Dummy"), "staticGetter", None),
        (fixture("Dummy"), "staticSetter", None),
        (fixture("Dummy"), "nonExistentMethod", None),
        ("NonExistent\\ClassName".to_owned(), "someMethod", None),
        (
            fixture("WithAccessors\\Bar"),
            "currentPriority",
            Some("priority"),
        ),
        (
            fixture("WithAccessors\\Bar"),
            "changePriority",
            Some("priority"),
        ),
        (fixture("WithAccessors\\Bar"), "allTags", Some("tags")),
        (fixture("WithAccessors\\Bar"), "replaceTags", Some("tags")),
        (fixture("WithAccessors\\Bar"), "attachTag", Some("tags")),
        (fixture("WithAccessors\\Bar"), "detachTag", Some("tags")),
        (fixture("WithAccessors\\Bar"), "isEnabled", Some("active")),
        (fixture("WithAccessors\\Bar"), "retrieveName", Some("name")),
        (fixture("WithAccessors\\Bar"), "renameTo", Some("name")),
        (
            fixture("WithAccessors\\JustGetterOrSetter"),
            "checkVisibility",
            Some("visible"),
        ),
        (
            fixture("WithAccessors\\JustGetterOrSetter"),
            "updateStatus",
            Some("status"),
        ),
        (
            fixture("WithAccessors\\JustAdderAndRemover"),
            "enqueue",
            Some("items"),
        ),
        (
            fixture("WithAccessors\\JustAdderAndRemover"),
            "dequeue",
            Some("items"),
        ),
    ] {
        assert_eq!(
            expected.map(str::to_owned),
            extractor
                .get_property_name(&class_name, method, &Context::default())
                .unwrap(),
            "{class_name}::{method}"
        );
    }
}

#[test]
fn testIsReadableWithAttribute() {
    let extractor = extractor();
    for (class_name, property, expected) in [
        ("WithAccessors\\Bar", "name", true),
        ("WithAccessors\\Bar", "priority", true),
        ("WithAccessors\\JustGetterOrSetter", "visible", true),
        ("WithAccessors\\JustGetterOrSetter", "status", false),
        ("WithAccessors\\JustAdderAndRemover", "items", false),
    ] {
        assert_eq!(
            expected,
            extractor
                .is_readable(&fixture(class_name), property, &Context::default())
                .unwrap(),
            "{class_name}::{property}"
        );
    }
}

#[test]
fn testIsWritableWithAttribute() {
    let extractor = extractor();
    for (class_name, property, expected) in [
        ("WithAccessors\\Bar", "name", true),
        ("WithAccessors\\Bar", "priority", true),
        ("WithAccessors\\JustGetterOrSetter", "visible", false),
        ("WithAccessors\\JustGetterOrSetter", "status", true),
        ("WithAccessors\\JustAdderAndRemover", "items", true),
    ] {
        assert_eq!(
            Some(expected),
            extractor
                .is_writable(&fixture(class_name), property, &Context::default())
                .unwrap(),
            "{class_name}::{property}"
        );
    }
}

/// Upstream's extractors share one read info object through a static
/// cache; here they compute equal ones.
#[test]
fn testExtractorsWithTheSameConfigurationShareTheirReadInfo() {
    let info = read_info(&extractor(), "Dummy", "foo", &Context::default());
    assert!(info.is_some());
    assert_eq!(
        info,
        read_info(&extractor(), "Dummy", "foo", &Context::default())
    );
}

#[test]
fn testReadInfoDependsOnTheConfigurationOfTheExtractor() {
    let context = Context::default();
    assert_eq!(None, read_info(&extractor(), "Dummy", "bar", &context));
    let private = extractor_with(None, None, None, ALLOW_PRIVATE);
    assert_eq!(
        Some("bar"),
        read_info(&private, "Dummy", "bar", &context)
            .as_ref()
            .map(PropertyReadInfo::get_name)
    );
    assert_eq!(None, read_info(&extractor(), "Dummy", "bar", &context));
}

#[test]
fn testGetReadAccessorPrefersPublicPropertiesOverMagicGet() {
    let read_accessor = read_info(
        &all_access(),
        "DummyWithMagicGet",
        "public",
        &Context::default(),
    );
    assert_eq!(
        Some((ReadType::Property, true)),
        read_accessor.map(|r| (r.get_type(), r.can_be_reference()))
    );
}

#[test]
fn testGetReadAccessorPrefersMagicGetOverPublicStaticProperties() {
    let read_accessor = read_info(
        &extractor(),
        "DummyWithMagicGet",
        "static",
        &Context::default(),
    );
    assert_eq!(
        Some((ReadType::Property, false, false)),
        read_accessor.map(|r| (r.get_type(), r.is_static(), r.can_be_reference()))
    );
}

#[test]
fn testGetReadAccessorKeepsTheNonPublicPropertyWhenMagicGetIsDisabled() {
    let context = Context {
        enable_magic_methods_extraction: Some(DISALLOW_MAGIC_METHODS),
        ..Context::default()
    };
    let read_accessor = read_info(&all_access(), "DummyWithMagicGet", "private", &context);
    assert_eq!(
        Some((ReadType::Property, Visibility::Private)),
        read_accessor.map(|r| (r.get_type(), r.get_visibility()))
    );
}

#[rstest]
#[case("name", "retrieveName")]
#[case("priority", "currentPriority")]
#[case("tags", "allTags")]
#[case("mailbox", "readMailbox")]
#[case("active", "isEnabled")]
fn testGetReadAccessorWithAttribute(#[case] property: &str, #[case] expected: &str) {
    let read_accessor = read_info(
        &extractor(),
        "WithAccessors\\Bar",
        property,
        &Context::default(),
    );
    assert_eq!(
        Some((ReadType::Method, expected, Visibility::Public, false)),
        read_accessor.as_ref().map(|r| (
            r.get_type(),
            r.get_name(),
            r.get_visibility(),
            r.is_static()
        ))
    );
}

#[test]
fn testGetWriteInfoWithCustomInflector() -> TestResult {
    struct BazInflector;

    impl Inflector for BazInflector {
        fn singularize(&self, _: &[u8]) -> Result<Vec<Vec<u8>>, symfony_string::Error> {
            Ok(vec![b"Baz".to_vec()])
        }

        fn pluralize(&self, singular: &[u8]) -> Result<Vec<Vec<u8>>, symfony_string::Error> {
            Ok(vec![singular.to_vec()])
        }
    }

    let extractor = ReflectionExtractor::new(
        None,
        None,
        None,
        true,
        ALLOW_PUBLIC,
        Some(Box::new(BazInflector)),
        ALLOW_MAGIC_GET | ALLOW_MAGIC_SET,
    );
    let info = write_info(&extractor, "Php71Dummy", "qux", &Context::default());
    assert_eq!(
        Mutator::AdderAndRemover("addBaz", "removeBaz"),
        mutator(&info)?
    );
    Ok(())
}

/// `['enable_adder_remover_extraction' => false]`.
fn no_adder_remover() -> Context {
    Context {
        enable_adder_remover_extraction: Some(false),
        ..Context::default()
    }
}

#[test]
fn testDisabledAdderAndRemoverReportsAPartialAdderAndRemover() {
    let write_mutator = write_info(
        &extractor(),
        "AdderRemoverDummy",
        "analyses",
        &no_adder_remover(),
    );
    assert_eq!(WriteType::None, write_mutator.get_type());
    assert_eq!(
        [format!(
            "The add method \"addAnalyse\" in class \"{}\" was found, but the corresponding remove method \"removeAnalyse\" was not found",
            fixture("AdderRemoverDummy")
        )],
        write_mutator.get_errors()
    );
}

#[test]
fn testGetWriteMutatorWithAttribute() -> TestResult {
    let extractor = extractor();
    for (class_name, property, expected) in [
        (
            "WithAccessors\\Bar",
            "name",
            Mutator::Method("renameTo", Visibility::Public, false),
        ),
        (
            "WithAccessors\\Bar",
            "priority",
            Mutator::Method("changePriority", Visibility::Public, false),
        ),
        (
            "WithAccessors\\Bar",
            "tags",
            Mutator::AdderAndRemover("attachTag", "detachTag"),
        ),
        (
            "WithAccessors\\Bar",
            "mailbox",
            Mutator::AdderAndRemover("attachLetter", "detachLetter"),
        ),
        (
            "WithAccessors\\JustGetterOrSetter",
            "status",
            Mutator::Method("updateStatus", Visibility::Public, false),
        ),
    ] {
        let info = write_info(&extractor, class_name, property, &Context::default());
        assert_eq!(expected, mutator(&info)?, "{class_name}::{property}");
    }
    Ok(())
}

#[test]
fn testDisabledAdderAndRemoverWithAttributeReturnsError() {
    let class_name = "WithAccessors\\JustAdderAndRemover";
    let write_mutator = write_info(&extractor(), class_name, "items", &no_adder_remover());
    assert_eq!(WriteType::None, write_mutator.get_type());
    assert_eq!(
        [format!(
            "The property \"items\" in class \"{}\" can be defined with the methods \"enqueue()\", \"dequeue()\" but the new value must be an array or an instance of \\Traversable",
            fixture(class_name)
        )],
        write_mutator.get_errors()
    );
}

#[rstest]
#[case::defaults(None)]
#[case::is_before_get(Some(&["is", "get", "has", "can"][..]))]
#[case::no_get_at_all(Some(&["is"][..]))]
fn testAttributeAccessorWinsWhateverThePrefixesAre(
    #[case] accessor_prefixes: Option<&[&str]>,
) -> TestResult {
    let extractor = extractor_with(None, accessor_prefixes, None, ALLOW_PUBLIC);
    assert_eq!(
        Some(Type::bool()),
        get_type(&extractor, "WithAccessors\\DivergingTypes", "enabled")?
    );
    Ok(())
}

#[rstest]
#[case::defaults(None)]
#[case::set_before_add(Some(&["set", "add", "remove"][..]))]
#[case::no_add_at_all(Some(&["set"][..]))]
fn testAttributeAdderWinsWhateverThePrefixesAre(
    #[case] mutator_prefixes: Option<&[&str]>,
) -> TestResult {
    let extractor = extractor_with(mutator_prefixes, None, None, ALLOW_PUBLIC);
    assert_eq!(
        Some(Type::list(Some(Type::string()))?),
        get_type(&extractor, "WithAccessors\\DivergingTypes", "items")?
    );
    Ok(())
}

#[test]
fn testMappingExceptionOnInvalidAccessorMethod() {
    let result = extractor().is_readable(
        &fixture("WithAccessors\\InvalidMapping"),
        "prop",
        &Context::default(),
    );
    let Err(Exception::Thrown(thrown)) = result else {
        panic!("{result:?}");
    };
    assert_eq!(MAPPING_EXCEPTION, thrown.class);
    assert!(
        String::from_utf8_lossy(&thrown.message)
            .contains("Invalid #[WithAccessors] mapping on property \"prop\" of class"),
        "{}",
        thrown.message
    );
}

#[test]
fn testHookedProperties() -> TestResult {
    let extractor = extractor();
    // the read info has a hook, is virtual; the write info has a hook
    for (property, expected) in [
        ("hookGetOnly", (true, false, false)),
        ("hookSetOnly", (false, false, true)),
        ("hookBoth", (true, false, true)),
    ] {
        let context = Context::default();
        let read =
            read_info(&extractor, "HookedProperties", property, &context).ok_or("no read info")?;
        let write = write_info(&extractor, "HookedProperties", property, &context);
        assert_eq!(
            expected,
            (
                read.has_hook() == Some(true),
                read.is_virtual() == Some(true),
                write.has_hook() == Some(true)
            ),
            "{property}"
        );
    }
    Ok(())
}

#[test]
fn testExtractTypeWithAttribute() -> TestResult {
    let extractor = extractor();
    let ints = || Type::list(Some(Type::int()));
    for (class_name, property, expected) in [
        ("Bar", "name", Type::string()),
        ("Bar", "priority", Type::int()),
        ("Bar", "tags", ints()?),
        ("Bar", "mailbox", ints()?),
        ("Bar", "active", Type::bool()),
        ("JustGetterOrSetter", "visible", Type::bool()),
        (
            "JustGetterOrSetter",
            "status",
            Type::nullable(Type::string())?,
        ),
        ("JustAdderAndRemover", "items", ints()?),
    ] {
        assert_eq!(
            Some(expected),
            get_type(
                &extractor,
                &format!("WithAccessors\\{class_name}"),
                property
            )?,
            "{class_name}::{property}"
        );
    }
    Ok(())
}

fn list(ty: Type) -> Type {
    Type::list(Some(ty)).unwrap()
}

#[rstest]
#[case::scalar_setter("points", Type::int())]
#[case::object_setter_and_remover("parents", Type::nullable(object("Dummy")).unwrap())]
#[case::adder_and_remover_with_a_plural_name("coins", Type::int())]
#[case::scalar_setter_and_constructor_argument("stocks", Type::int())]
#[case::public_property("credits", Type::int())]
#[case::array_setter("items", list(object("Dummy")))]
#[case::traversable_setter("children", list(object("Dummy")))]
#[case::untyped_setter("values", list(Type::int()))]
#[case::union_setter("tags", list(Type::string()))]
#[case::variadic_setter("dummies", list(object("Dummy")))]
#[case::public_array_property("labels", list(Type::string()))]
#[case::magic_setter("photos", list(Type::string()))]
#[case::adder_and_remover("votes", list(Type::int()))]
fn testLoneAdderDoesNotTurnTheTypeIntoAListWhenTheWriteTargetCannotHoldOne(
    #[case] property: &str,
    #[case] expected: Type,
) -> TestResult {
    assert_eq!(
        Some(expected),
        get_type(&extractor(), "LoneAdderDummy", property)?
    );
    Ok(())
}
