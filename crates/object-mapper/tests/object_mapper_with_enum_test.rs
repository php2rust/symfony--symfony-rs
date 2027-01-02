//! Upstream: symfony/object-mapper Tests/ObjectMapperWithEnumTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::reflection::{ClassInfo, Visibility};
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, Value};
use php2rs_rustfony_object_mapper::attribute::map;
use php2rs_rustfony_object_mapper::metadata::{
    EnumMappingMetadataFactory, ReflectionObjectMapperMetadataFactory,
    ReverseClassObjectMapperMetadataFactory,
};
use php2rs_rustfony_object_mapper::object_mapper::Config;
use php2rs_rustfony_object_mapper::php::{self, Attribute, Attributes, UserClass};
use php2rs_rustfony_object_mapper::{ObjectMapper, Target};
use rstest::rstest;

use crate::declared::{anonymous_in, call, case, define, fixture, new, property_info, set};
use crate::object_mapper_test::{
    MAPPING_TRANSFORM_EXCEPTION, accessor, assert_instance_of, assert_property, assert_same,
    class_target, expect_error, map, s,
};

const STRING_STATUS: &str = "EnumMapping\\StringStatus";
const INT_PRIORITY: &str = "EnumMapping\\IntPriority";
const PURE_COLOR: &str = "EnumMapping\\PureColor";

fn status(name: &str) -> Value {
    case(STRING_STATUS, name)
}

fn priority(name: &str) -> Value {
    case(INT_PRIORITY, name)
}

fn color(name: &str) -> Value {
    case(PURE_COLOR, name)
}

/// `new $class()` of `Fixtures\EnumMapping` with the values of its
/// properties.
fn source(class: &str, values: &[(&str, Value)]) -> Object {
    let object = new(&fixture(&format!("EnumMapping\\{class}")), &[]);
    for (name, value) in values {
        set(&object, name, value.clone());
    }
    object
}

fn to(class: &str) -> Target {
    class_target(&fixture(&format!("EnumMapping\\{class}")))
}

/// The arguments of a `#[Map]`.
fn arguments(pairs: &[(&str, Value)]) -> PhpArray {
    pairs
        .iter()
        .map(|(k, v)| (Key::from(*k), v.clone()))
        .collect()
}

/// A property of an anonymous class: its name, its type, its default value
/// and the arguments of its `#[Map]`.
struct Property<'a>(&'a str, &'a str, Option<Value>, Option<PhpArray>);

impl<'a> Property<'a> {
    /// `public $ty $name;` with a type that may be an enum of the fixtures.
    const fn plain(name: &'a str, ty: &'a str) -> Self {
        Self(name, ty, None, None)
    }

    /// `#[Map] public $ty $name;`.
    fn mapped(name: &'a str, ty: &'a str) -> Self {
        Self(name, ty, None, Some(PhpArray::new()))
    }
}

/// `new class { ... }`, at the line of this file that calls.
#[track_caller]
fn anonymous(properties: Vec<Property<'_>>) -> String {
    let line = std::panic::Location::caller().line();
    let name = anonymous_in("ObjectMapperWithEnumTest", line);
    let mut info = ClassInfo::new(&name);
    let mut attributes = Attributes::default();
    for Property(property, ty, default, map) in properties {
        let ty = if ty.starts_with("EnumMapping\\") {
            fixture(ty)
        } else {
            ty.to_owned()
        };
        info.properties.push(property_info(
            &name,
            property,
            Visibility::Public,
            Some(&ty),
            default,
        ));
        attributes.properties.push((
            property.to_owned(),
            map.map(|map| Attribute::new(map::CLASS, map))
                .into_iter()
                .collect(),
        ));
    }
    define(UserClass::new(info).attributes(attributes));
    name
}

/// An object of an anonymous class with the values of its properties.
fn object(class: &str, values: &[(&str, Value)]) -> Object {
    let object = new(class, &[]);
    for (name, value) in values {
        set(&object, name, value.clone());
    }
    object
}

/// `createMapper()`.
fn mapper() -> Arc<ObjectMapper> {
    ObjectMapper::with_config(Config {
        metadata_factory: Some(Arc::new(EnumMappingMetadataFactory::new(Arc::new(
            ReflectionObjectMapperMetadataFactory::new(),
        )))),
        ..Config::default()
    })
}

fn active_high() -> [(&'static str, Value); 2] {
    [("status", status("Active")), ("priority", priority("High"))]
}

#[test]
fn testMapBackedEnumToScalar() {
    let class = anonymous(vec![
        Property::plain("status", STRING_STATUS),
        Property::plain("priority", INT_PRIORITY),
    ]);

    let via_source = map(
        &*mapper(),
        &source("EnumSource", &active_high()),
        Target::None,
    );
    let via_target = map(
        &*mapper(),
        &object(&class, &active_high()),
        to("ScalarTarget"),
    );

    for target in [via_source, via_target] {
        assert_property("active", &target, "status");
        assert_property(2, &target, "priority");
    }
}

#[test]
fn testMapScalarToBackedEnum() {
    let values = [("status", s("active")), ("priority", Value::Int(1))];
    let class = anonymous(vec![
        Property::plain("status", "string"),
        Property::plain("priority", "int"),
    ]);

    let via_source = map(&*mapper(), &source("ScalarSource", &values), Target::None);
    let via_target = map(&*mapper(), &object(&class, &values), to("EnumTarget"));

    for target in [via_source, via_target] {
        assert_property(status("Active"), &target, "status");
        assert_property(priority("Low"), &target, "priority");
    }
}

#[test]
fn testMapEnumToScalarWithExplicitMapAttribute() {
    let source = source(
        "EnumWithExplicitMapSource",
        &[("status", status("Inactive"))],
    );
    let target = map(&*mapper(), &source, Target::None);
    assert_instance_of(&target, &fixture("EnumMapping\\EnumWithExplicitMapTarget"));
    assert_property("inactive", &target, "targetStatus");
}

#[test]
fn testMapEnumToScalarWithoutPropertyMapAttribute() {
    let target = map(
        &*mapper(),
        &source("ImplicitEnum", &active_high()),
        to("ImplicitScalar"),
    );
    assert_instance_of(&target, &fixture("EnumMapping\\ImplicitScalar"));
    assert_property("active", &target, "status");
    assert_property(2, &target, "priority");
}

#[test]
fn testMapScalarToEnumWithoutPropertyMapAttribute() {
    let source = source(
        "ImplicitScalar",
        &[("status", s("active")), ("priority", Value::Int(2))],
    );
    let target = map(&*mapper(), &source, to("ImplicitEnum"));
    assert_instance_of(&target, &fixture("EnumMapping\\ImplicitEnum"));
    assert_property(status("Active"), &target, "status");
    assert_property(priority("High"), &target, "priority");
}

#[test]
fn testMapEnumWhenMetadataIsReadFromTarget() {
    let class = anonymous(vec![
        Property::plain("status", "string"),
        Property::plain("priority", "int"),
    ]);
    let source = object(
        &class,
        &[("status", s("active")), ("priority", Value::Int(2))],
    );
    let target = map(&*mapper(), &source, to("EnumTarget"));
    assert_instance_of(&target, &fixture("EnumMapping\\EnumTarget"));
    assert_property(status("Active"), &target, "status");
    assert_property(priority("High"), &target, "priority");
}

/// An `EnumSource` with `StringStatus::Active` and `$priority`.
fn active_source(priority_name: &str) -> Object {
    source(
        "EnumSource",
        &[
            ("status", status("Active")),
            ("priority", priority(priority_name)),
        ],
    )
}

#[test]
fn testExplicitMapEnumTransformerIsNotDuplicated() {
    let target = map(&*mapper(), &active_source("Low"), to("ScalarTarget"));
    assert_instance_of(&target, &fixture("EnumMapping\\ScalarTarget"));
    assert_property("active", &target, "status");
}

#[test]
fn testMapSameEnumIsUnchanged() {
    let same_enum = anonymous(vec![Property::mapped("status", STRING_STATUS)]);
    let plain = anonymous(vec![Property::plain("status", STRING_STATUS)]);
    let with_target_metadata = object(&plain, &[("status", status("Active"))]);

    for source in [active_source("Low"), with_target_metadata] {
        let target = map(&*mapper(), &source, class_target(&same_enum));
        assert_property(status("Active"), &target, "status");
    }
}

/// A case of `invalidEnumMappingProvider()`: its name, the class of the
/// exception, the source with metadata and its target, the plain source
/// and its target.
type InvalidCase = (&'static str, &'static str, Object, Target, Object, Target);

/// Sources with and without `#[Map]` on their property, and the class with
/// the property that no value of the sources fits.
fn invalid_property(
    name: &'static str,
    property: &str,
    value: &Value,
    [mapped, target, plain]: [&str; 3],
) -> InvalidCase {
    let values = [(property, value.clone())];
    (
        name,
        MAPPING_TRANSFORM_EXCEPTION,
        object(mapped, &values),
        class_target(target),
        object(plain, &values),
        class_target(target),
    )
}

/// `pureEnumCases()`.
fn pure_enum_cases() -> Vec<InvalidCase> {
    let enum_source = anonymous(vec![Property::mapped("color", PURE_COLOR)]);
    let scalar_target = anonymous(vec![Property::mapped("color", "string")]);
    let plain_enum = anonymous(vec![Property::plain("color", PURE_COLOR)]);
    let scalar_source = anonymous(vec![Property::mapped("color", "string")]);
    let enum_target = anonymous(vec![Property::mapped("color", PURE_COLOR)]);
    let plain_scalar = anonymous(vec![Property::plain("color", "string")]);
    vec![
        invalid_property(
            "pure enum to scalar",
            "color",
            &color("Red"),
            [&enum_source, &scalar_target, &plain_enum],
        ),
        invalid_property(
            "scalar to pure enum",
            "color",
            &s("red"),
            [&scalar_source, &enum_target, &plain_scalar],
        ),
    ]
}

/// An `EnumSource` and a plain source with one of its enums, to a class
/// whose property has another type.
fn from_enum_source(
    name: &'static str,
    exception: &'static str,
    source: Object,
    target: &str,
    plain: Object,
) -> InvalidCase {
    let target = || class_target(target);
    (name, exception, source, target(), plain, target())
}

/// `backingTypeMismatchCases()`.
fn backing_type_mismatch_cases() -> Vec<InvalidCase> {
    let int_status = anonymous(vec![Property::mapped("status", "int")]);
    let plain_status = anonymous(vec![Property::plain("status", STRING_STATUS)]);
    let string_priority = anonymous(vec![Property::mapped("priority", "string")]);
    let enum_priority = anonymous(vec![Property::mapped("priority", INT_PRIORITY)]);
    let plain_string = anonymous(vec![Property::plain("priority", "string")]);
    let int_source = anonymous(vec![Property::mapped("status", "int")]);
    let enum_status = anonymous(vec![Property::mapped("status", STRING_STATUS)]);
    let plain_int = anonymous(vec![Property::plain("status", "int")]);
    let string_target = anonymous(vec![Property::mapped("priority", "string")]);
    let plain_priority = anonymous(vec![Property::plain("priority", INT_PRIORITY)]);
    vec![
        from_enum_source(
            "string-backed enum to int",
            MAPPING_TRANSFORM_EXCEPTION,
            active_source("Low"),
            &int_status,
            object(&plain_status, &[("status", status("Active"))]),
        ),
        invalid_property(
            "string to int-backed enum",
            "priority",
            &s("high"),
            [&string_priority, &enum_priority, &plain_string],
        ),
        invalid_property(
            "int to string-backed enum",
            "status",
            &Value::Int(42),
            [&int_source, &enum_status, &plain_int],
        ),
        from_enum_source(
            "int-backed enum to string",
            MAPPING_TRANSFORM_EXCEPTION,
            active_source("High"),
            &string_target,
            object(&plain_priority, &[("priority", priority("High"))]),
        ),
    ]
}

/// `invalidValueCases()`.
fn invalid_value_cases() -> Vec<InvalidCase> {
    let plain = anonymous(vec![
        Property::plain("status", "string"),
        Property::plain("priority", "int"),
    ]);
    let invalid = |name: &'static str, status: &str, priority: i64| {
        let values = [("status", s(status)), ("priority", Value::Int(priority))];
        (
            name,
            MAPPING_TRANSFORM_EXCEPTION,
            source("ScalarSource", &values),
            Target::None,
            object(&plain, &values),
            to("EnumTarget"),
        )
    };
    vec![
        invalid("invalid string to string-backed enum", "nonexistent", 1),
        invalid("invalid int to int-backed enum", "active", 999),
    ]
}

/// `enumToEnumCases()`.
fn enum_to_enum_cases() -> Vec<InvalidCase> {
    let target = anonymous(vec![Property::mapped("status", INT_PRIORITY)]);
    let plain = anonymous(vec![Property::plain("status", STRING_STATUS)]);
    vec![from_enum_source(
        "enum to other enum",
        "TypeError",
        active_source("Low"),
        &target,
        object(&plain, &[("status", status("Active"))]),
    )]
}

#[test]
fn testInvalidEnumMappingThrows() {
    let cases = pure_enum_cases()
        .into_iter()
        .chain(backing_type_mismatch_cases())
        .chain(invalid_value_cases())
        .chain(enum_to_enum_cases());
    for (name, exception, mapped, mapped_target, plain, plain_target) in cases {
        for (source, target) in [(mapped, mapped_target), (plain, plain_target)] {
            println!("{name}");
            expect_error(mapper().map(&source, target), exception, "");
        }
    }
}

#[test]
fn testMapEnumToScalarWithExplicitTarget() {
    let source = anonymous(vec![Property::plain("status", STRING_STATUS)]);
    let target = anonymous(vec![Property::plain("status", "string")]);
    let source = object(&source, &[("status", status("Active"))]);
    let target = map(&*mapper(), &source, class_target(&target));
    assert_property("active", &target, "status");
}

/// `$this->assertSame($expected, get_object_vars($object))`.
#[track_caller]
fn assert_vars(expected: &[(&str, Value)], object: &Object) {
    let vars = php::object_vars(object);
    let expected = arguments(expected);
    assert!(
        Value::Array(expected.clone()).identical(&Value::Array(vars.clone())),
        "expected {expected:?}, got {vars:?}"
    );
}

#[test]
fn testUserTransformReceivesTheEnum() {
    let source = new(
        &anonymous(vec![
            Property("status", STRING_STATUS, Some(status("Active")), None),
            Property("color", PURE_COLOR, Some(color("Red")), None),
        ]),
        &[],
    );
    let formatter = fixture("EnumMapping\\EnumFormatter");
    let callable = |method: &str| Value::Array(PhpArray::list([s(&formatter), s(method)]));
    let mapping = |source: &str, transform: Value| {
        Some(arguments(&[
            ("source", s(source)),
            ("transform", transform),
        ]))
    };

    // userTransformProvider()
    let label = || s(&format!("{formatter}::label"));
    let cases = [
        (
            anonymous(vec![Property(
                "label",
                "string",
                None,
                mapping("status", label()),
            )]),
            ("label", s("Active")),
        ),
        (
            anonymous(vec![Property(
                "label",
                "string",
                None,
                mapping("status", callable("label")),
            )]),
            ("label", s("Active")),
        ),
        (
            anonymous(vec![Property(
                "length",
                "int",
                None,
                mapping("status", callable("length")),
            )]),
            ("length", Value::Int(6)),
        ),
        (
            anonymous(vec![Property(
                "color",
                "string",
                None,
                mapping("color", callable("name")),
            )]),
            ("color", s("Red")),
        ),
    ];
    for (target, expected) in cases {
        assert_vars(
            &[expected],
            &map(&*mapper(), &source, class_target(&target)),
        );
    }
}

#[test]
fn testDisabledMappingOfAPureEnumIsSkipped() {
    let source = anonymous(vec![Property(
        "color",
        PURE_COLOR,
        Some(color("Red")),
        None,
    )]);
    let target = anonymous(vec![Property(
        "color",
        "string",
        Some(s("none")),
        Some(arguments(&[("if", Value::Bool(false))])),
    )]);
    let target = map(&*mapper(), &new(&source, &[]), class_target(&target));
    assert_property("none", &target, "color");
}

/// The targets of the class map, the target, and the properties it gets.
type ClassMapCase<'a> = (&'a [&'a str], &'a str, &'a [(&'a str, Value)]);

#[test]
fn testClassMapWithSeveralTargetsAppliesOnlyTheMappingsOfEachTarget() {
    // classMapWithSeveralTargetsProvider()
    let cases: [ClassMapCase<'_>; 6] = [
        (
            &["FormattedStatusTarget", "StatusTarget"],
            "FormattedStatusTarget",
            &[("status", s("Active"))],
        ),
        (
            &["FormattedStatusTarget", "StatusTarget"],
            "StatusTarget",
            &[("status", s("active"))],
        ),
        (
            &["StatusLabelTarget", "IntLabelTarget"],
            "StatusLabelTarget",
            &[("label", s("active"))],
        ),
        (
            &["StatusLabelTarget", "IntLabelTarget"],
            "IntLabelTarget",
            &[("label", Value::Int(0))],
        ),
        (
            &["StatusLabelTarget", "StatusTarget"],
            "StatusTarget",
            &[("status", s("active"))],
        ),
        (
            &["StatusAndLabelTarget", "StatusTarget"],
            "StatusAndLabelTarget",
            &[("status", s("active")), ("label", s("active"))],
        ),
    ];
    for (targets, target, expected) in cases {
        let class_map = [(
            fixture("EnumMapping\\StatusSource"),
            targets
                .iter()
                .map(|target| fixture(&format!("EnumMapping\\{target}")))
                .collect(),
        )];
        let reverse = ReverseClassObjectMapperMetadataFactory::new(
            Arc::new(ReflectionObjectMapperMetadataFactory::new()),
            class_map.into_iter().collect(),
        );
        let mapper = ObjectMapper::with_config(Config {
            metadata_factory: Some(Arc::new(EnumMappingMetadataFactory::new(Arc::new(reverse)))),
            ..Config::default()
        });
        assert_vars(
            expected,
            &map(&*mapper, &source("StatusSource", &[]), to(target)),
        );
    }
}

#[test]
fn testDefaultMapperConvertsBetweenBackedEnumAndScalar() {
    let source = source("ImplicitEnum", &active_high());

    let scalar = map(&*ObjectMapper::new(), &source, to("ImplicitScalar"));
    let target = map(&*ObjectMapper::new(), &scalar, to("ImplicitEnum"));

    assert_property("active", &scalar, "status");
    assert_property(2, &scalar, "priority");
    assert_property(status("Active"), &target, "status");
    assert_property(priority("High"), &target, "priority");
}

#[test]
fn testConvertsInheritedPrivateBackedEnumProperties() {
    let mapper = ObjectMapper::with_config(Config {
        metadata_factory: Some(Arc::new(EnumMappingMetadataFactory::new(Arc::new(
            ReflectionObjectMapperMetadataFactory::new(),
        )))),
        property_accessor: Some(accessor()),
        ..Config::default()
    });

    let child = source("InheritedPrivateStatusChild", &[]);
    let target = map(&*mapper, &child, to("StatusTarget"));
    assert_property("active", &target, "status");

    let source = anonymous(vec![Property(
        "status",
        "string",
        Some(s("inactive")),
        Some(arguments(&[("target", s("status"))])),
    )]);
    let child = map(
        &*mapper,
        &new(&source, &[]),
        to("InheritedPrivateStatusChild"),
    );
    assert_same(&status("Inactive"), &call(&child, "getStatus", &[]));
}

/// The default mapper, and one with an [`EnumMappingMetadataFactory`] that
/// knows the accessor, both with a property accessor.
fn accessor_mappers() -> [Arc<ObjectMapper>; 2] {
    let property_accessor = accessor();
    let factory =
        EnumMappingMetadataFactory::new(Arc::new(ReflectionObjectMapperMetadataFactory::new()))
            .with_property_accessor(Some(&property_accessor), None, None);
    [None, Some(Arc::new(factory) as _)].map(|metadata_factory| {
        ObjectMapper::with_config(Config {
            metadata_factory,
            property_accessor: Some(property_accessor.clone()),
            ..Config::default()
        })
    })
}

/// `new ObjectMapper(propertyAccessor: $propertyAccessor)`.
fn accessor_mapper() -> Arc<ObjectMapper> {
    let [mapper, _] = accessor_mappers();
    mapper
}

#[test]
fn testConvertsBackedEnumReturnedByAGetterWithoutProperty() {
    let inactive = new(
        &fixture("EnumMapping\\ComputedStatusSource"),
        &[Value::Bool(false)],
    );
    for mapper in accessor_mappers() {
        let active = source("ComputedStatusSource", &[]);
        let target = map(&*mapper, &active, to("StatusTarget"));
        assert_property("active", &target, "status");
        let target = map(&*mapper, &inactive, to("StatusTarget"));
        assert_property("inactive", &target, "status");
    }
}

#[test]
fn testKeepsTheScalarAGetterReturnsForABackedEnumProperty() {
    for mapper in accessor_mappers() {
        let source = source("ScalarGetterStatusSource", &[]);
        let target = map(&*mapper, &source, to("StatusTarget"));
        assert_property("active", &target, "status");
    }
}

#[rstest]
#[case::untyped("UntypedGetterStatusSource")]
#[case::mixed("MixedGetterStatusSource")]
fn testConvertsBackedEnumPropertyReadThroughAGetterWithoutReturnType(#[case] class: &str) {
    let target = map(&*accessor_mapper(), &source(class, &[]), to("StatusTarget"));
    assert_property("active", &target, "status");
}

#[test]
fn testKeepsTheScalarAnUntypedGetterReturnsForABackedEnumProperty() {
    for mapper in accessor_mappers() {
        let source = source("UntypedScalarGetterStatusSource", &[]);
        let target = map(&*mapper, &source, to("StatusTarget"));
        assert_property("active", &target, "status");
    }
}

#[test]
fn testKeepsTheBackedEnumAnUntypedGetterReturnsForAScalarProperty() {
    for mapper in accessor_mappers() {
        let source = source("UntypedEnumGetterStatusSource", &[]);
        let target = map(&*mapper, &source, to("ImplicitEnum"));
        assert_property(status("Active"), &target, "status");
    }
}

/// `$mapper->map(new $source(), $target::class)->getStatus()`.
fn status_of(source: &Object, target: &str) -> Value {
    let target = map(&*accessor_mapper(), source, to(target));
    call(&target, "getStatus", &[])
}

#[test]
fn testKeepsTheBackedEnumThatTheSetterOfAScalarPropertyExpects() {
    let source = source("ComputedStatusSource", &[]);
    assert_same(
        &status("Active"),
        &status_of(&source, "EnumSetterStatusTarget"),
    );
}

#[test]
fn testKeepsTheScalarThatTheSetterOfABackedEnumPropertyExpects() {
    let source = source("ScalarGetterStatusSource", &[]);
    assert_same(
        &status("Active"),
        &status_of(&source, "ScalarSetterStatusTarget"),
    );
}

#[rstest]
#[case::enum_setter("ScalarGetterStatusSource", "EnumSetterStatusTarget")]
#[case::scalar_setter("ComputedStatusSource", "ScalarSetterStatusTarget")]
fn testConvertsToTheTypeThatTheSetterExpects(#[case] class: &str, #[case] target: &str) {
    assert_same(&status("Active"), &status_of(&source(class, &[]), target));
}

#[test]
fn testDoesNotConvertTheValueOfASetterThatAcceptsSeveralTypes() {
    let class = anonymous(vec![Property("status", "string", Some(s("unknown")), None)]);
    assert_same(
        &status("Inactive"),
        &status_of(&new(&class, &[]), "UnionSetterStatusTarget"),
    );
}
